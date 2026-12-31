//! Motor local de la fase 4: lectura de ofertas y cálculo de encaje.
//!
//! Todo funciona sin internet ni IA: extrae los datos básicos de la oferta a
//! partir de su texto, compara requisitos y palabras clave con el CV y propone
//! un plan de adaptación con cambios aplicables y comprobables. El porcentaje
//! de encaje es una métrica propia y explicable, no una puntuación oficial.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::analysis::{Patch, Suggestion};
use crate::models::CvProfile;

// ---------------------------------------------------------------------------
// Estructuras públicas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct JobOffer {
    pub title: String,
    pub company: String,
    pub location: String,
    pub seniority: String,
    /// Idioma detectado en la oferta: `es` o `en`.
    pub language: String,
    pub summary: String,
    pub must_have: Vec<String>,
    pub nice_to_have: Vec<String>,
    pub keywords: Vec<String>,
    pub source_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    pub requirement: String,
    /// `cumple`, `parcial` o `no_cumple`.
    pub status: String,
    /// 3 para los requisitos imprescindibles y 1 para los deseables.
    pub weight: u32,
    pub evidence: String,
    /// `Imprescindible` o `Deseable`.
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchReport {
    pub score: u32,
    pub verdict: String,
    pub rows: Vec<MatchRow>,
    pub keywords_present: Vec<String>,
    pub keywords_missing: Vec<String>,
    pub suggestions: Vec<Suggestion>,
}

/// Respuesta de Gemini para una oferta: oferta refinada y sugerencias.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiOffer {
    pub offer: JobOffer,
    pub suggestions: Vec<Suggestion>,
}

// ---------------------------------------------------------------------------
// Diccionario de habilidades y términos (ES/EN)
// ---------------------------------------------------------------------------

/// Cada entrada es (término canónico, alias). Los alias se comparan sin
/// mayúsculas ni acentos y con límites de palabra.
pub static SKILLS: &[(&str, &[&str])] = &[
    ("React", &["react", "react.js", "reactjs"]),
    ("React Native", &["react native"]),
    ("TypeScript", &["typescript", "type script"]),
    ("JavaScript", &["javascript", "ecmascript"]),
    ("Node.js", &["node.js", "nodejs", "node js"]),
    ("Next.js", &["next.js", "nextjs"]),
    ("Vue.js", &["vue", "vue.js", "vuejs"]),
    ("Angular", &["angular", "angularjs"]),
    ("Redux", &["redux", "redux toolkit"]),
    ("HTML", &["html", "html5"]),
    ("CSS", &["css", "css3"]),
    ("Sass", &["sass", "scss"]),
    ("Tailwind CSS", &["tailwind", "tailwindcss", "tailwind css"]),
    ("GraphQL", &["graphql"]),
    ("REST API", &["rest", "restful", "api rest", "rest api", "apis rest", "rest apis"]),
    ("Microservicios", &["microservicios", "microservices", "microservicio", "microservice"]),
    ("Frontend", &["frontend", "front-end", "front end", "desarrollo frontend"]),
    ("Backend", &["backend", "back-end", "back end", "desarrollo backend"]),
    ("Full Stack", &["full stack", "fullstack", "full-stack"]),
    ("Testing", &["testing", "pruebas unitarias", "pruebas automatizadas", "pruebas", "unit test", "unit tests", "unit testing", "vitest", "jest", "cypress", "playwright", "testing library"]),
    ("Jest", &["jest"]),
    ("Vitest", &["vitest"]),
    ("Cypress", &["cypress"]),
    ("Playwright", &["playwright"]),
    ("Testing Library", &["testing library"]),
    ("Accesibilidad web", &["accesibilidad", "accessibility", "wcag", "a11y"]),
    ("Rendimiento web", &["rendimiento", "performance", "core web vitals", "web vitals", "optimizacion"]),
    ("Diseño de sistemas", &["design system", "design systems", "sistema de diseno", "sistemas de diseno", "diseno de sistemas", "diseno de sistema", "storybook"]),
    ("Python", &["python"]),
    ("Java", &["java"]),
    ("C#", &["c#", "c sharp", "csharp"]),
    ("C++", &["c++", "cpp"]),
    ("Rust", &["rust"]),
    ("Go", &["golang"]),
    ("Kotlin", &["kotlin"]),
    ("Swift", &["swift"]),
    ("PHP", &["php"]),
    ("Laravel", &["laravel"]),
    ("Django", &["django"]),
    ("Spring Boot", &["spring boot", "spring"]),
    (".NET", &[".net", "dotnet", "asp.net"]),
    ("Flutter", &["flutter"]),
    ("SQL", &["sql"]),
    ("PostgreSQL", &["postgresql", "postgres"]),
    ("MySQL", &["mysql"]),
    ("MongoDB", &["mongodb", "mongo"]),
    ("Redis", &["redis"]),
    ("Docker", &["docker"]),
    ("Kubernetes", &["kubernetes", "k8s"]),
    ("AWS", &["aws", "amazon web services"]),
    ("Azure", &["azure"]),
    ("Google Cloud", &["gcp", "google cloud"]),
    ("Git", &["git"]),
    ("GitHub", &["github"]),
    ("GitLab", &["gitlab"]),
    ("CI/CD", &["ci/cd", "ci-cd", "integracion continua", "continuous integration"]),
    ("Linux", &["linux"]),
    ("Terraform", &["terraform"]),
    ("DevOps", &["devops"]),
    ("Figma", &["figma"]),
    ("Jira", &["jira"]),
    ("Confluence", &["confluence"]),
    ("Scrum", &["scrum"]),
    ("Agile", &["agile", "agil", "agiles", "metodologias agiles"]),
    ("Kanban", &["kanban"]),
    ("Power BI", &["power bi", "powerbi"]),
    ("Tableau", &["tableau"]),
    ("Excel", &["excel", "hojas de calculo"]),
    ("Machine Learning", &["machine learning", "aprendizaje automatico"]),
    ("Análisis de datos", &["analisis de datos", "data analysis", "analitica de datos"]),
    ("Automatización", &["automatizacion", "automation"]),
    ("Ciberseguridad", &["ciberseguridad", "cybersecurity", "seguridad informatica"]),
    ("SEO", &["seo", "posicionamiento seo"]),
    ("Google Analytics", &["google analytics", "ga4"]),
    ("Marketing digital", &["marketing digital", "digital marketing"]),
    ("Ventas", &["ventas", "sales"]),
    ("Atención al cliente", &["atencion al cliente", "customer service", "customer support"]),
    ("Gestión de proyectos", &["gestion de proyectos", "project management"]),
    ("Liderazgo", &["liderazgo", "leadership"]),
    ("Mentoría", &["mentoria", "mentoring"]),
    ("Comunicación", &["comunicacion", "communication"]),
    ("Resolución de problemas", &["resolucion de problemas", "problem solving"]),
    ("Inglés", &["ingles", "english"]),
    ("Español", &["espanol", "spanish"]),
    ("Francés", &["frances", "french"]),
    ("Alemán", &["aleman", "german"]),
    ("Portugués", &["portugues", "portuguese"]),
    ("Italiano", &["italiano", "italian"]),
];

const LANGUAGE_KEYWORDS: &[&str] = &[
    "Inglés",
    "Español",
    "Francés",
    "Alemán",
    "Portugués",
    "Italiano",
];

// ---------------------------------------------------------------------------
// Utilidades de texto
// ---------------------------------------------------------------------------

/// Minúsculas y sin acentos, un carácter de salida por cada carácter de
/// entrada (así los índices coinciden con el texto original).
fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

fn fold(s: &str) -> String {
    s.chars().map(fold_char).collect()
}

fn clean_spaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_ws(s: &str) -> String {
    clean_spaces(s)
}

fn lookup_word(folded: &str, term: &str) -> Option<usize> {
    if term.is_empty() {
        return None;
    }
    let mut from = 0;
    while from <= folded.len() {
        let rel = folded[from..].find(term)?;
        let start = from + rel;
        let end = start + term.len();
        let before_ok = folded[..start]
            .chars()
            .next_back()
            .map_or(true, |c| !c.is_alphanumeric());
        let after_ok = folded[end..]
            .chars()
            .next()
            .map_or(true, |c| !c.is_alphanumeric());
        if before_ok && after_ok {
            return Some(start);
        }
        let step = folded[start..].chars().next().map_or(1, |c| c.len_utf8());
        from = start + step;
    }
    None
}

/// Términos (canónico y alias) con los que buscar un término de la oferta.
fn resolve_terms(name: &str) -> Vec<String> {
    let own = normalize_ws(&fold(name));
    if own.is_empty() {
        return Vec::new();
    }
    let mut terms = vec![own.clone()];
    let mut push = |t: &str| {
        let f = normalize_ws(&fold(t));
        if !f.is_empty() && !terms.contains(&f) {
            terms.push(f);
        }
    };
    if let Some((_, aliases)) = SKILLS
        .iter()
        .find(|(canonical, _)| fold(canonical) == own)
    {
        for alias in *aliases {
            push(alias);
        }
    } else if let Some((canonical, aliases)) = SKILLS
        .iter()
        .find(|(_, aliases)| aliases.iter().any(|alias| fold(alias) == own))
    {
        push(canonical);
        for alias in *aliases {
            push(alias);
        }
    }
    terms
}

fn text_has_term(folded_text: &str, term: &str) -> bool {
    lookup_word(folded_text, term).is_some()
}

fn text_has_any(folded_text: &str, terms: &[String]) -> bool {
    terms.iter().any(|term| text_has_term(folded_text, term))
}

fn adapt_case(text: &str, uppercase_first: bool) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let head: String = if uppercase_first {
                first.to_uppercase().collect()
            } else {
                first.to_lowercase().collect()
            };
            format!("{head}{}", chars.as_str())
        }
    }
}

// ---------------------------------------------------------------------------
// Stopwords y tokens para requisitos sin términos del diccionario
// ---------------------------------------------------------------------------

const STOPWORDS: &[&str] = &[
    "para", "como", "con", "por", "que", "los", "las", "una", "uno", "unos", "unas", "del",
    "se", "en", "el", "la", "un", "es", "son", "y", "o", "a", "de", "al", "su", "sus", "lo",
    "mas", "muy", "sin", "sobre", "entre", "este", "esta", "estos", "estas", "ese", "esa",
    "ser", "estar", "has", "han", "hay", "fue", "era", "tiene", "tener", "hacer", "todo",
    "toda", "todos", "todas", "otro", "otra", "otros", "otras", "cada", "desde", "hasta",
    "donde", "cuando", "cual", "cuales", "quien", "nos", "te", "tu", "tus", "mi", "mis", "le",
    "les", "ya", "tambien", "ademas", "solo", "segun", "mediante", "nivel", "niveles", "anos",
    "ano", "meses", "mes", "experiencia", "minima", "minimo", "deseable", "valorable",
    "imprescindible", "requisito", "requisitos", "conocimiento", "conocimientos", "dominio",
    "manejo", "the", "and", "to", "of", "in", "for", "with", "you", "your", "yours", "we",
    "our", "are", "is", "be", "will", "have", "has", "this", "that", "these", "those", "from",
    "or", "an", "as", "at", "by", "on", "it", "its", "their", "they", "them", "can", "should",
    "would", "could", "may", "might", "must", "not", "no", "but", "if", "then", "than",
    "into", "about", "who", "what", "which", "when", "where", "how", "all", "any", "more",
    "most", "other", "such", "also", "using", "use", "used", "well", "strong", "good",
    "experience", "experienced", "years", "year", "minimum", "required", "requirements",
    "requirement", "preferred", "nice", "have", "plus", "bonus", "skills", "skill",
    "knowledge", "working", "work", "ability", "able", "degree", "background", "including",
    "etc", "andor", "team", "teams",
];

fn is_stopword(token: &str) -> bool {
    STOPWORDS.contains(&token)
}

/// Raíz muy ligera: quita plurales simples en español e inglés.
fn stem(token: &str) -> String {
    if token.len() > 4 {
        if let Some(rest) = token.strip_suffix("es") {
            if rest.len() >= 3 {
                return rest.to_string();
            }
        }
        if let Some(rest) = token.strip_suffix('s') {
            if rest.len() >= 3 {
                return rest.to_string();
            }
        }
    }
    token.to_string()
}

fn raw_tokens(folded: &str) -> Vec<String> {
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

fn content_tokens(folded: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in raw_tokens(folded) {
        if token.chars().count() < 3 || token.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if is_stopword(&token) {
            continue;
        }
        let stemmed = stem(&token);
        if is_stopword(&stemmed) {
            continue;
        }
        if !out.contains(&stemmed) {
            out.push(stemmed);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Vista del CV para comparar
// ---------------------------------------------------------------------------

pub(crate) struct CvView {
    full: String,
    tokens: HashSet<String>,
    token_list: Vec<String>,
}

impl CvView {
    pub(crate) fn new(profile: &CvProfile) -> Self {
        let mut parts: Vec<String> = Vec::new();
        parts.push(profile.contact.headline.clone());
        parts.push(profile.summary.clone());
        for item in &profile.experience {
            parts.push(item.role.clone());
            parts.push(item.company.clone());
            parts.push(item.location.clone());
            parts.extend(item.bullets.iter().cloned());
        }
        for item in &profile.education {
            parts.push(item.degree.clone());
            parts.push(item.institution.clone());
            parts.push(item.details.clone());
        }
        parts.push(profile.skills.join(" "));
        for item in &profile.languages {
            parts.push(format!("{} {}", item.name, item.level));
        }
        for item in &profile.certifications {
            parts.push(format!("{} {}", item.name, item.issuer));
        }
        for item in &profile.projects {
            parts.push(item.name.clone());
            parts.push(item.description.clone());
        }
        for section in &profile.other {
            parts.push(section.title.clone());
            parts.extend(section.lines.iter().cloned());
        }

        let full = normalize_ws(&fold(&parts.join(" \n ")));

        let mut tokens: HashSet<String> = HashSet::new();
        let mut token_list: Vec<String> = Vec::new();
        for token in raw_tokens(&full) {
            if token.chars().count() < 3 {
                continue;
            }
            for variant in [token.clone(), stem(&token)] {
                if tokens.insert(variant.clone()) {
                    token_list.push(variant);
                }
            }
        }

        Self {
            full,
            tokens,
            token_list,
        }
    }

    fn has_keyword(&self, name: &str) -> bool {
        text_has_any(&self.full, &resolve_terms(name))
    }

    fn token_matches(&self, requirement_token: &str) -> bool {
        if self.tokens.contains(requirement_token) {
            return true;
        }
        let chars: Vec<char> = requirement_token.chars().collect();
        if chars.len() < 5 {
            return false;
        }
        let prefix: String = chars[..5].iter().collect();
        self.token_list.iter().any(|token| {
            let token_chars: Vec<char> = token.chars().collect();
            token_chars.len() >= 5 && token.starts_with(&prefix)
        })
    }
}

// ---------------------------------------------------------------------------
// Palabras clave de la oferta
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct KeywordCheck {
    pub(crate) keyword: String,
    pub(crate) present: bool,
}

fn offer_full_text(offer: &JobOffer, offer_text: &str) -> String {
    let mut parts: Vec<String> = vec![offer_text.to_string()];
    parts.push(offer.title.clone());
    parts.push(offer.company.clone());
    parts.push(offer.location.clone());
    parts.push(offer.seniority.clone());
    parts.push(offer.summary.clone());
    parts.extend(offer.must_have.iter().cloned());
    parts.extend(offer.nice_to_have.iter().cloned());
    parts.push(offer.keywords.join(" ; "));
    parts.join("\n")
}

fn keywords_in_folded(folded: &str) -> Vec<&'static str> {
    let mut hits: Vec<(usize, usize, &'static str)> = Vec::new();
    for (index, (canonical, aliases)) in SKILLS.iter().enumerate() {
        let mut best: Option<usize> = None;
        for term in std::iter::once(*canonical).chain(aliases.iter().copied()) {
            let folded_term = normalize_ws(&fold(term));
            if let Some(pos) = lookup_word(folded, &folded_term) {
                best = Some(match best {
                    Some(current) => current.min(pos),
                    None => pos,
                });
            }
        }
        if let Some(pos) = best {
            hits.push((pos, index, *canonical));
        }
    }
    hits.sort_by_key(|(pos, index, _)| (*pos, *index));
    hits.into_iter().map(|(_, _, canonical)| canonical).collect()
}

fn fallback_keywords(offer_text: &str) -> Vec<String> {
    let folded = normalize_ws(&fold(offer_text));
    let tokens = raw_tokens(&folded);
    let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
    for (pos, token) in tokens.iter().enumerate() {
        if token.chars().count() < 4 || token.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if is_stopword(token) {
            continue;
        }
        counts
            .entry(token.clone())
            .and_modify(|entry| entry.0 += 1)
            .or_insert((1, pos));
    }
    let mut repeated: Vec<(String, usize, usize)> = counts
        .iter()
        .filter(|(_, (count, _))| *count >= 2)
        .map(|(token, (count, pos))| (token.clone(), *count, *pos))
        .collect();
    repeated.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));

    let mut out: Vec<String> = Vec::new();
    for (token, _, _) in repeated {
        if out.len() >= 8 {
            break;
        }
        out.push(adapt_case(&token, true));
    }
    if out.len() < 4 {
        let mut singles: Vec<(String, usize)> = counts
            .iter()
            .filter(|(token, (count, _))| *count < 2 && !out.iter().any(|x| fold(x) == **token))
            .map(|(token, (_, pos))| (token.clone(), *pos))
            .collect();
        singles.sort_by_key(|(_, pos)| *pos);
        for (token, _) in singles {
            if out.len() >= 8 {
                break;
            }
            out.push(adapt_case(&token, true));
        }
    }
    out
}

pub(crate) fn keyword_checks(offer: &JobOffer, offer_text: &str, cv: &CvView) -> Vec<KeywordCheck> {
    let folded = normalize_ws(&fold(&offer_full_text(offer, offer_text)));
    let mut names: Vec<String> = keywords_in_folded(&folded)
        .into_iter()
        .map(str::to_string)
        .collect();
    if names.is_empty() {
        names = fallback_keywords(offer_text);
    }

    names
        .into_iter()
        .map(|keyword| {
            let terms = resolve_terms(&keyword);
            KeywordCheck {
                present: text_has_any(&cv.full, &terms),
                keyword,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Evaluación de requisitos
// ---------------------------------------------------------------------------

fn current_year() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    1970 + (secs / 31_556_952) as u32
}

fn parse_years(requirement_folded: &str) -> Option<u32> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(\d{1,2})\s*(?:\+|a|-|to|hasta)?\s*(?:\d{1,2}\s*)?(?:anos|years?)").unwrap()
    });
    re.captures(requirement_folded)
        .and_then(|caps| caps.get(1))
        .and_then(|m| m.as_str().parse::<u32>().ok())
        .filter(|years| (1..=40).contains(years))
}

fn year_from_text(text: &str) -> Option<u32> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(19|20)\d{2}\b").unwrap());
    re.find(text).and_then(|m| m.as_str().parse::<u32>().ok())
}

fn cv_years(profile: &CvProfile, current: u32) -> Option<u32> {
    let mut min_start: Option<u32> = None;
    let mut max_end: Option<u32> = None;
    let mut dated_roles = 0usize;

    for item in &profile.experience {
        if item.role.trim().is_empty() && item.company.trim().is_empty() {
            continue;
        }
        let start = year_from_text(&item.start);
        let end = if item.current {
            Some(current)
        } else {
            year_from_text(&item.end)
        };
        if let Some(start) = start {
            dated_roles += 1;
            min_start = Some(min_start.map_or(start, |value| value.min(start)));
            if let Some(end) = end {
                max_end = Some(max_end.map_or(end, |value| value.max(end)));
            } else {
                max_end = Some(max_end.map_or(current, |value| value.max(current)));
            }
        }
    }

    if dated_roles == 0 {
        return None;
    }
    let start = min_start?;
    let end = max_end.unwrap_or(current).max(start);
    Some(end.saturating_sub(start))
}

fn evaluate_years(profile: &CvProfile, years_min: u32, current: u32) -> (f32, String) {
    let has_experience = profile
        .experience
        .iter()
        .any(|item| !(item.role.trim().is_empty() && item.company.trim().is_empty()));
    if !has_experience {
        return (
            0.0,
            format!("Sin experiencia registrada en tu CV (la oferta pide {years_min} años)."),
        );
    }
    match cv_years(profile, current) {
        Some(years) if years >= years_min => {
            (1.0, format!("Experiencia: ~{years} años en tu CV (pide {years_min})."))
        }
        Some(years) if years * 2 >= years_min => (
            0.5,
            format!("Experiencia: ~{years} años en tu CV; la oferta pide {years_min}."),
        ),
        Some(years) => (
            0.0,
            format!("Experiencia: ~{years} años en tu CV; la oferta pide {years_min}."),
        ),
        None => (
            0.5,
            format!("La oferta pide {years_min} años; tu CV no tiene fechas suficientes para calcularlos."),
        ),
    }
}

fn level_rank(text_folded: &str) -> Option<u32> {
    for token in raw_tokens(text_folded) {
        match token.as_str() {
            "a1" => return Some(1),
            "a2" => return Some(2),
            "b1" => return Some(3),
            "b2" => return Some(4),
            "c1" => return Some(5),
            "c2" => return Some(6),
            _ => {}
        }
    }
    if ["nativo", "native", "bilingue", "bilingual", "b2/c1", "c1/c2"]
        .iter()
        .any(|word| text_has_term(text_folded, word))
    {
        return Some(7);
    }
    if ["avanzado", "advanced", "fluido", "fluent", "alto", "high"]
        .iter()
        .any(|word| text_has_term(text_folded, word))
    {
        return Some(6);
    }
    if ["intermedio", "intermediate", "medio"]
        .iter()
        .any(|word| text_has_term(text_folded, word))
    {
        return Some(4);
    }
    if ["basico", "basic", "elemental"]
        .iter()
        .any(|word| text_has_term(text_folded, word))
    {
        return Some(2);
    }
    None
}

fn has_cefr_level(text_folded: &str) -> bool {
    raw_tokens(text_folded)
        .iter()
        .any(|token| matches!(token.as_str(), "a1" | "a2" | "b1" | "b2" | "c1" | "c2"))
}

fn required_level_label(requirement_folded: &str) -> String {
    for token in raw_tokens(requirement_folded) {
        if matches!(token.as_str(), "a1" | "a2" | "b1" | "b2" | "c1" | "c2") {
            return token.to_uppercase();
        }
    }
    for word in [
        "nativo", "native", "bilingue", "bilingual", "avanzado", "advanced", "fluido", "fluent",
        "alto", "high", "intermedio", "intermediate", "medio", "basico", "basic", "elemental",
    ] {
        if text_has_term(requirement_folded, word) {
            return word.to_string();
        }
    }
    String::new()
}

/// Comprueba requisitos de idioma con nivel (por ejemplo «Inglés B2»).
/// Devuelve `None` si el requisito no es de idioma o no pide nivel.
fn language_check(profile: &CvProfile, requirement_folded: &str) -> Option<(String, String)> {
    let languages: &[(&str, &[&str])] = &[
        ("Inglés", &["ingles", "english"]),
        ("Español", &["espanol", "spanish"]),
        ("Francés", &["frances", "french"]),
        ("Alemán", &["aleman", "german"]),
        ("Portugués", &["portugues", "portuguese"]),
        ("Italiano", &["italiano", "italian"]),
    ];
    let (display, aliases) = languages
        .iter()
        .find(|(_, aliases)| aliases.iter().any(|alias| text_has_term(requirement_folded, alias)))?;
    let required = level_rank(requirement_folded)?;
    let required_label = required_level_label(requirement_folded);

    let found = profile.languages.iter().find(|item| {
        let name_f = normalize_ws(&fold(&item.name));
        !name_f.is_empty()
            && aliases.iter().any(|alias| {
                name_f == *alias || name_f.contains(alias) || alias.contains(&name_f.as_str())
            })
    });

    let Some(item) = found else {
        return Some((
            "no_cumple".to_string(),
            format!("No aparece «{display}» en tus idiomas."),
        ));
    };

    match level_rank(&fold(&item.level)) {
        Some(have) if have >= required => Some((
            "cumple".to_string(),
            format!("Idiomas: {} {} (pide {required_label}).", item.name, item.level),
        )),
        Some(_) => Some((
            "parcial".to_string(),
            format!(
                "Tu nivel de {} es {} y la oferta pide {required_label} o superior.",
                item.name, item.level
            ),
        )),
        None => Some((
            "parcial".to_string(),
            format!(
                "Tienes {} ({}), pero no se pudo comparar con el nivel pedido ({required_label}).",
                item.name, item.level
            ),
        )),
    }
}

fn keyword_areas(profile: &CvProfile, canonical: &str) -> Vec<&'static str> {
    let terms = resolve_terms(canonical);
    let has = |text: &str| text_has_any(&normalize_ws(&fold(text)), &terms);
    let mut areas: Vec<&'static str> = Vec::new();

    if has(&profile.contact.headline) {
        areas.push("titular");
    }
    if has(&profile.summary) {
        areas.push("perfil");
    }
    if profile.experience.iter().any(|item| {
        has(&item.role) || has(&item.company) || item.bullets.iter().any(|bullet| has(bullet))
    }) {
        areas.push("experiencia");
    }
    if profile.education.iter().any(|item| {
        has(&item.degree) || has(&item.institution) || has(&item.details)
    }) {
        areas.push("formación");
    }
    if profile.skills.iter().any(|skill| has(skill)) {
        areas.push("habilidades");
    }
    if profile
        .languages
        .iter()
        .any(|item| has(&format!("{} {}", item.name, item.level)))
    {
        areas.push("idiomas");
    }
    if profile
        .certifications
        .iter()
        .any(|item| has(&item.name) || has(&item.issuer))
    {
        areas.push("certificaciones");
    }
    if profile
        .projects
        .iter()
        .any(|item| has(&item.name) || has(&item.description))
    {
        areas.push("proyectos");
    }
    if profile
        .other
        .iter()
        .any(|section| has(&section.title) || section.lines.iter().any(|line| has(line)))
    {
        areas.push("otras secciones");
    }
    areas
}

fn status_rank(status: &str) -> u8 {
    match status {
        "cumple" => 2,
        "parcial" => 1,
        _ => 0,
    }
}

/// Separa un requisito con alternativas («React o Angular», «Docker or AWS»).
/// Si la oferta dice «o», basta con cumplir una de las partes.
fn split_alternatives(folded: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\s+(?:o|or)\s+").unwrap());
    re.split(folded)
        .map(|part| normalize_ws(part))
        .filter(|part| !part.is_empty())
        .collect()
}

fn evaluate_requirement(
    profile: &CvProfile,
    cv: &CvView,
    requirement: &str,
    current: u32,
) -> (String, String) {
    let folded = normalize_ws(&fold(requirement));
    let alternatives = split_alternatives(&folded);
    if alternatives.len() > 1 {
        let mut best: Option<(String, String)> = None;
        for alternative in alternatives {
            let result = evaluate_requirement(profile, cv, &alternative, current);
            let is_better = match &best {
                None => true,
                Some((status, _)) => status_rank(&result.0) > status_rank(status),
            };
            if is_better {
                best = Some(result);
            }
        }
        if let Some((status, evidence)) = best {
            let text = if status == "cumple" {
                format!("Se cumple una de las alternativas: {evidence}")
            } else {
                evidence
            };
            return (status, text);
        }
    }
    let dict_hits = keywords_in_folded(&folded);

    let only_language = !dict_hits.is_empty()
        && dict_hits
            .iter()
            .all(|keyword| LANGUAGE_KEYWORDS.contains(keyword));
    if dict_hits.is_empty() || only_language {
        if let Some(result) = language_check(profile, &folded) {
            return result;
        }
    }

    let years_min = parse_years(&folded);
    let years_eval = years_min.map(|min| evaluate_years(profile, min, current));

    if !dict_hits.is_empty() {
        let total = dict_hits.len();
        let found: Vec<&str> = dict_hits
            .iter()
            .copied()
            .filter(|keyword| cv.has_keyword(keyword))
            .collect();
        let missing: Vec<&str> = dict_hits
            .iter()
            .copied()
            .filter(|keyword| !cv.has_keyword(keyword))
            .collect();

        let mut evidence_parts: Vec<String> = Vec::new();
        for keyword in &found {
            let areas = keyword_areas(profile, keyword);
            if areas.is_empty() {
                evidence_parts.push(format!("{keyword}: en tu CV"));
            } else {
                evidence_parts.push(format!("{keyword}: {}", areas.join(", ")));
            }
        }
        if !missing.is_empty() {
            evidence_parts.push(format!("Falta: {}", missing.join(", ")));
        }

        let mut points = found.len() as f32;
        let mut units = total as f32;
        if let Some((fraction, note)) = &years_eval {
            points += *fraction;
            units += 1.0;
            evidence_parts.push(note.clone());
        }
        let ratio = if units > 0.0 { points / units } else { 0.0 };
        let status = if ratio >= 0.999 {
            "cumple"
        } else if ratio >= 0.34 {
            "parcial"
        } else {
            "no_cumple"
        };
        return (status.to_string(), evidence_parts.join("; "));
    }

    // Sin términos del diccionario: comparación por palabras clave del texto.
    if let Some((fraction, note)) = &years_eval {
        let req_tokens = content_tokens(&folded);
        if req_tokens.is_empty() {
            let status = if *fraction >= 0.999 {
                "cumple"
            } else if *fraction >= 0.5 {
                "parcial"
            } else {
                "no_cumple"
            };
            return (status.to_string(), note.clone());
        }
    }

    let req_tokens = content_tokens(&folded);
    let matched: Vec<&String> = req_tokens
        .iter()
        .filter(|token| cv.token_matches(token))
        .collect();
    let missing: Vec<&String> = req_tokens
        .iter()
        .filter(|token| !cv.token_matches(token))
        .collect();

    if req_tokens.is_empty() {
        return (
            "no_cumple".to_string(),
            "No se pudo relacionar este requisito con tu CV.".to_string(),
        );
    }

    let coverage = matched.len() as f32 / req_tokens.len() as f32;
    let mut points = matched.len() as f32;
    let mut units = req_tokens.len() as f32;
    let mut evidence_parts: Vec<String> = Vec::new();

    if let Some((fraction, note)) = &years_eval {
        points += *fraction;
        units += 1.0;
        evidence_parts.push(note.clone());
    }
    let ratio = points / units;

    if !matched.is_empty() {
        evidence_parts.insert(
            0,
            format!(
                "Coincide con tu CV: {}.",
                matched
                    .iter()
                    .take(5)
                    .map(|token| format!("«{token}»"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }
    if !missing.is_empty() && !matched.is_empty() {
        evidence_parts.insert(
            1.min(evidence_parts.len()),
            format!(
                "Sin coincidencia: {}.",
                missing
                    .iter()
                    .take(4)
                    .map(|token| format!("«{token}»"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }

    let status = if ratio >= 0.6 && coverage >= 0.6 {
        "cumple"
    } else if ratio >= 0.25 || coverage >= 0.25 {
        "parcial"
    } else {
        "no_cumple"
    };
    if evidence_parts.is_empty() {
        evidence_parts.push("Sin coincidencias con tu CV.".to_string());
    }
    (status.to_string(), evidence_parts.join("; "))
}

fn status_factor(status: &str) -> f32 {
    match status {
        "cumple" => 1.0,
        "parcial" => 0.5,
        _ => 0.0,
    }
}

fn score_rows(rows: &[MatchRow]) -> (u32, String) {
    let total: u32 = rows.iter().map(|row| row.weight).sum();
    if total == 0 {
        return (0, "Sin requisitos detectados".to_string());
    }
    let points: f32 = rows
        .iter()
        .map(|row| row.weight as f32 * status_factor(&row.status))
        .sum();
    let score = ((points / total as f32) * 100.0).round().clamp(0.0, 100.0) as u32;
    let verdict = match score {
        85..=100 => "Encaje alto",
        70..=84 => "Buen encaje",
        50..=69 => "Encaje parcial",
        _ => "Encaje bajo",
    };
    (score, verdict.to_string())
}

/// Compara el CV con la oferta: requisitos, palabras clave y plan local.
pub fn match_offer(profile: &CvProfile, offer: &JobOffer, offer_text: &str) -> MatchReport {
    let cv = CvView::new(profile);
    let current = current_year();
    let mut rows: Vec<MatchRow> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    for (list, weight, note) in [
        (&offer.must_have, 3u32, "Imprescindible"),
        (&offer.nice_to_have, 1u32, "Deseable"),
    ] {
        for requirement in list {
            let text = clean_spaces(requirement);
            if text.is_empty() {
                continue;
            }
            let key = normalize_ws(&fold(&text));
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            let (status, evidence) = evaluate_requirement(profile, &cv, &text, current);
            rows.push(MatchRow {
                requirement: text,
                status,
                weight,
                evidence,
                note: note.to_string(),
            });
        }
    }

    let (score, verdict) = score_rows(&rows);
    let checks = keyword_checks(offer, offer_text, &cv);
    let keywords_present = checks
        .iter()
        .filter(|check| check.present)
        .map(|check| check.keyword.clone())
        .collect();
    let keywords_missing = checks
        .iter()
        .filter(|check| !check.present)
        .map(|check| check.keyword.clone())
        .collect();
    let suggestions = local_offer_suggestions(profile, &cv, offer, &checks);

    MatchReport {
        score,
        verdict,
        rows,
        keywords_present,
        keywords_missing,
        suggestions,
    }
}

// ---------------------------------------------------------------------------
// Plan de adaptación local (prefijo `local-oferta-`)
// ---------------------------------------------------------------------------

fn keyword_is_must(offer: &JobOffer, keyword: &str) -> bool {
    let terms = resolve_terms(keyword);
    offer.must_have.iter().any(|requirement| {
        let folded = normalize_ws(&fold(requirement));
        terms.iter().any(|term| text_has_term(&folded, term))
    })
}

/// Busca en una viñeta un alias de una palabra clave de la oferta que no use
/// el término exacto y lo sustituye por el canónico (misma verdad, otra palabra).
fn rewrite_bullet(bullet: &str, checks: &[KeywordCheck]) -> Option<(String, String)> {
    let original: Vec<char> = bullet.chars().collect();
    if original.is_empty() {
        return None;
    }
    let folded: String = original
        .iter()
        .map(|c| fold_char(*c))
        .collect::<String>();

    for check in checks {
        let canonical_f = normalize_ws(&fold(&check.keyword));
        if canonical_f.is_empty() || text_has_term(&folded, &canonical_f) {
            continue;
        }
        let mut aliases: Vec<String> = resolve_terms(&check.keyword)
            .into_iter()
            .filter(|term| term != &canonical_f)
            .collect();
        aliases.sort_by_key(|alias| std::cmp::Reverse(alias.chars().count()));
        for alias in aliases {
            if alias.chars().count() < 3 {
                continue;
            }
            let Some(byte_idx) = lookup_word(&folded, &alias) else {
                continue;
            };
            let char_start = folded[..byte_idx].chars().count();
            let char_end = char_start + alias.chars().count();
            if char_end > original.len() {
                continue;
            }
            let replacement = adapt_case(&check.keyword, original[char_start].is_uppercase());
            let mut rebuilt: Vec<char> = Vec::with_capacity(original.len() + replacement.len());
            rebuilt.extend_from_slice(&original[..char_start]);
            rebuilt.extend(replacement.chars());
            rebuilt.extend_from_slice(&original[char_end..]);
            let candidate: String = rebuilt.into_iter().collect();
            if candidate != bullet {
                return Some((clean_spaces(&candidate), check.keyword.clone()));
            }
        }
    }
    None
}

fn local_offer_suggestions(
    profile: &CvProfile,
    _cv: &CvView,
    offer: &JobOffer,
    checks: &[KeywordCheck],
) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();

    // Habilidades del CV que aparecen en las palabras clave de la oferta.
    let mut matched_skills: Vec<String> = Vec::new();
    for check in checks {
        let terms = resolve_terms(&check.keyword);
        for skill in &profile.skills {
            let skill_f = normalize_ws(&fold(skill));
            if skill_f.is_empty()
                || matched_skills
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(skill))
            {
                continue;
            }
            if terms.iter().any(|term| text_has_term(&skill_f, term)) {
                matched_skills.push(skill.clone());
            }
        }
    }

    // 1. Titular con el puesto exacto de la oferta y habilidades que ya tiene.
    let offer_title = clean_spaces(&offer.title);
    let current_headline = clean_spaces(&profile.contact.headline);
    if !offer_title.is_empty() {
        let current_f = normalize_ws(&fold(&current_headline));
        let title_f = normalize_ws(&fold(&offer_title));
        if !title_f.is_empty() && !current_f.contains(&title_f) {
            let mut parts: Vec<String> = vec![offer_title.clone()];
            for skill in matched_skills.iter().take(3) {
                parts.push(skill.clone());
            }
            let after = parts.join(" · ");
            if normalize_ws(&fold(&after)) != current_f {
                let reason = if matched_skills.is_empty() {
                    format!(
                        "La oferta se titula «{offer_title}». Se propone ese titular exacto; revisa que refleje tu experiencia real (puedes editarlo antes de aplicar)."
                    )
                } else {
                    format!(
                        "La oferta se titula «{offer_title}» y pide términos que ya están en tu CV ({}). Se combinan en el titular; revisa que refleje tu experiencia real (puedes editarlo antes de aplicar).",
                        matched_skills
                            .iter()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                out.push(Suggestion {
                    id: "local-oferta-titular".to_string(),
                    title: "Alinea tu titular con el puesto".to_string(),
                    reason,
                    before: current_headline.clone(),
                    after: after.clone(),
                    severity: "high".to_string(),
                    source: "local".to_string(),
                    category: "headline".to_string(),
                    patch: Some(Patch::Headline { value: after }),
                });
            }
        }
    }

    // 2. Perfil: añade solo términos que ya están demostrados en el CV.
    let summary = profile.summary.trim().to_string();
    let summary_f = normalize_ws(&fold(&summary));
    let mut missing_in_summary: Vec<String> = Vec::new();
    for check in checks {
        if !check.present || missing_in_summary.contains(&check.keyword) {
            continue;
        }
        let terms = resolve_terms(&check.keyword);
        if !terms.iter().any(|term| text_has_term(&summary_f, term)) {
            missing_in_summary.push(check.keyword.clone());
        }
    }
    if !missing_in_summary.is_empty() {
        let list: Vec<String> = missing_in_summary.iter().take(4).cloned().collect();
        let english = profile.language.trim().to_lowercase().starts_with("en");
        let sentence = if english {
            format!("Experience in {}.", list.join(", "))
        } else {
            format!("Experiencia en {}.", list.join(", "))
        };
        let after = if summary.is_empty() {
            sentence.clone()
        } else {
            let base = if summary.ends_with('.') || summary.ends_with('!') || summary.ends_with('?')
            {
                summary.clone()
            } else {
                format!("{summary}.")
            };
            format!("{base} {sentence}")
        };
        if normalize_ws(&fold(&after)) != summary_f {
            out.push(Suggestion {
                id: "local-oferta-resumen".to_string(),
                title: "Refuerza tu perfil con las palabras de la oferta".to_string(),
                reason: format!(
                    "Tu CV ya demuestra estos términos que pide la oferta y aún no aparecen en tu perfil: {}. Solo se añaden términos que ya están en tu CV.",
                    list.join(", ")
                ),
                before: summary.clone(),
                after: after.clone(),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "summary".to_string(),
                patch: Some(Patch::Summary { value: after }),
            });
        }
    }

    // 3. Reordenar habilidades existentes (sin añadir ni quitar ninguna).
    if !matched_skills.is_empty() && profile.skills.len() > 1 {
        let mut ordered: Vec<String> = Vec::new();
        for skill in matched_skills.iter().chain(profile.skills.iter()) {
            if !ordered
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(skill))
            {
                ordered.push(skill.clone());
            }
        }
        let same = ordered.len() == profile.skills.len()
            && ordered
                .iter()
                .zip(profile.skills.iter())
                .all(|(a, b)| a == b);
        if !same && ordered.len() == profile.skills.len() {
            out.push(Suggestion {
                id: "local-oferta-habilidades".to_string(),
                title: "Prioriza las habilidades que pide la oferta".to_string(),
                reason: "Coloca primero las habilidades que aparecen en la oferta y conserva el resto en su orden. No se añade ni se quita ninguna habilidad; puedes editar la lista separada por comas.".to_string(),
                before: profile.skills.join(", "),
                after: ordered.join(", "),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "skills".to_string(),
                patch: Some(Patch::SkillsOrder { items: ordered }),
            });
        }
    }

    // 4. Reformular hasta tres viñetas con el término exacto de la oferta.
    let mut bullet_count = 0usize;
    'outer: for item in &profile.experience {
        for (index, bullet) in item.bullets.iter().enumerate() {
            if bullet_count >= 3 {
                break 'outer;
            }
            if bullet.trim().is_empty() {
                continue;
            }
            if let Some((new_bullet, keyword)) = rewrite_bullet(bullet, checks) {
                let must = keyword_is_must(offer, &keyword);
                bullet_count += 1;
                out.push(Suggestion {
                    id: format!("local-oferta-vineta-{}-{}", item.id, index),
                    title: "Usa el término exacto de la oferta en una viñeta".to_string(),
                    reason: format!(
                        "La oferta usa «{keyword}» y esta viñeta ya habla de ello con otra expresión. Se cambia solo esa palabra; comprueba que la frase siga siendo cierta y natural."
                    ),
                    before: bullet.clone(),
                    after: new_bullet.clone(),
                    severity: if must { "medium" } else { "low" }.to_string(),
                    source: "local".to_string(),
                    category: "experience".to_string(),
                    patch: Some(Patch::ExperienceBullet {
                        id: item.id.clone(),
                        index,
                        value: new_bullet,
                    }),
                });
            }
        }
    }

    out
}

// ---------------------------------------------------------------------------
// Lectura local del texto de una oferta
// ---------------------------------------------------------------------------

const MAX_MUST: usize = 10;
const MAX_NICE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    None,
    Must,
    Nice,
    Ignore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Company,
    Location,
}

const NICE_HEADERS: &[&str] = &[
    "deseable",
    "deseables",
    "valorable",
    "valorables",
    "se valorara",
    "se valoraran",
    "nice to have",
    "nice-to-have",
    "preferred",
    "bonus",
    "a plus",
    "plus",
];

const MUST_HEADERS: &[&str] = &[
    "requisito",
    "imprescindible",
    "must have",
    "must-have",
    "requirements",
    "required",
    "qualifications",
    "what you need",
    "what you'll need",
    "what we need",
    "what we're looking for",
    "you have",
    "you bring",
    "about you",
    "who you are",
    "your profile",
    "lo que buscamos",
    "que buscamos",
    "perfil buscado",
    "perfil requerido",
    "necesitas tener",
    "debes tener",
    "debes contar",
    "requerimos",
    "minimum",
];

const IGNORE_HEADERS: &[&str] = &[
    "ofrecemos",
    "beneficios",
    "benefits",
    "perks",
    "what we offer",
    "responsabilidades",
    "funciones",
    "responsibilities",
    "what you'll do",
    "what you will do",
    "the role",
    "about the role",
    "sobre el puesto",
    "sobre la empresa",
    "sobre nosotros",
    "about us",
    "who we are",
    "nuestra empresa",
    "proceso de seleccion",
    "hiring process",
    "como aplicar",
    "how to apply",
    "equal opportunity",
    "igualdad de oportunidades",
    "otros datos",
    "el puesto",
    "la empresa",
    "condiciones",
    "que ofrecemos",
    "que te ofrecemos",
    "our offer",
    "why join us",
    "por que unirte",
    "tus funciones",
    "your responsibilities",
    "day to day",
    "dia a dia",
    "que haras",
];

const PURE_NICE: &[&str] = &[
    "deseable",
    "deseables",
    "valorable",
    "valorables",
    "se valorara",
    "se valoraran",
    "nice to have",
    "nice-to-have",
    "plus",
    "a plus",
    "bonus",
    "bonus points",
    "preferred",
    "preferred qualifications",
];

const PURE_MUST: &[&str] = &[
    "requisitos",
    "requisitos minimos",
    "requisitos imprescindibles",
    "requisitos necesarios",
    "requisitos del puesto",
    "requisitos tecnicos",
    "requisitos y habilidades",
    "imprescindible",
    "imprescindibles",
    "must have",
    "must-have",
    "must haves",
    "requirements",
    "required",
    "required skills",
    "minimum requirements",
    "minimum qualifications",
    "basic qualifications",
    "qualifications",
    "about you",
    "who you are",
    "your profile",
    "what you need",
    "what you'll need",
    "what we need",
    "what we're looking for",
    "lo que buscamos",
    "que buscamos",
    "perfil buscado",
    "perfil requerido",
    "lo que necesitas",
    "que necesitas",
    "necesitas",
    "debes tener",
    "debes contar",
    "requerimos",
];

const PURE_IGNORE: &[&str] = &[
    "ofrecemos",
    "que ofrecemos",
    "que te ofrecemos",
    "beneficios",
    "benefits",
    "perks",
    "what we offer",
    "responsabilidades",
    "funciones",
    "responsibilities",
    "what you'll do",
    "what you will do",
    "the role",
    "about the role",
    "sobre el puesto",
    "sobre la empresa",
    "sobre nosotros",
    "about us",
    "who we are",
    "nuestra empresa",
    "proceso de seleccion",
    "hiring process",
    "como aplicar",
    "how to apply",
    "equal opportunity",
    "igualdad de oportunidades",
    "otros datos",
    "el puesto",
    "la empresa",
    "condiciones",
    "our offer",
    "why join us",
    "por que unirte",
    "tus funciones",
    "your responsibilities",
    "day to day",
    "dia a dia",
    "que haras",
    "descripcion del puesto",
    "descripcion",
    "job description",
];

const NICE_INLINE: &[&str] = &[
    "deseable",
    "deseables",
    "valorable",
    "valorables",
    "se valorara",
    "se valoraran",
    "nice to have",
    "nice-to-have",
    "a plus",
    "es un plus",
    "sera un plus",
    "preferred",
    "bonus",
];

const MUST_INLINE: &[&str] = &[
    "imprescindible",
    "imprescindibles",
    "requisito",
    "requisitos",
    "requerido",
    "requerida",
    "must have",
    "required",
    "experiencia",
    "conocimientos",
    "conocimiento",
    "dominio",
    "manejo de",
    "proficiency",
    "experience with",
    "experience in",
    "knowledge of",
    "years of experience",
    "strong experience",
    "degree in",
    "background in",
    "ability to",
    "formacion",
    "titulacion",
    "grado en",
    "licenciatura",
    "bilingue",
    "fluent",
    "fluido",
];

/// Clasifica un encabezado ya plegado (sin acentos ni mayúsculas).
fn section_for_header(folded_header: &str) -> Option<Section> {
    let header = folded_header
        .trim()
        .trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, ':' | '.' | '!' | '?' | '*' | '#' | '-' | '–' | '—' | '•' | '·')
        });
    if header.is_empty() {
        return None;
    }
    if NICE_HEADERS.iter().any(|pattern| header.contains(pattern)) {
        return Some(Section::Nice);
    }
    if MUST_HEADERS.iter().any(|pattern| header.contains(pattern)) {
        return Some(Section::Must);
    }
    if IGNORE_HEADERS.iter().any(|pattern| header.contains(pattern)) {
        return Some(Section::Ignore);
    }
    None
}

fn pure_header(folded_line: &str) -> Option<Section> {
    if PURE_NICE.contains(&folded_line) {
        Some(Section::Nice)
    } else if PURE_MUST.contains(&folded_line) {
        Some(Section::Must)
    } else if PURE_IGNORE.contains(&folded_line) {
        Some(Section::Ignore)
    } else {
        None
    }
}

fn labeled_field(line: &str) -> Option<(Field, String)> {
    let trimmed = line.trim_start_matches(|c: char| matches!(c, '#' | '*' | '>') || c.is_whitespace());
    let idx = trimmed.find(|c| c == ':' || c == '：')?;
    let prefix = clean_spaces(&trimmed[..idx]);
    if prefix.is_empty()
        || prefix.chars().count() > 40
        || prefix.split_whitespace().count() > 5
    {
        return None;
    }
    let colon_len = trimmed[idx..].chars().next().map_or(1, |c| c.len_utf8());
    let value = trimmed[idx + colon_len..].trim().to_string();
    if value.is_empty() {
        return None;
    }
    let key = normalize_ws(&fold(&prefix));
    let field = match key.as_str() {
        "puesto" | "puesto vacante" | "puesto de trabajo" | "job title" | "position" | "role"
        | "title" | "cargo" | "vacante" | "nombre del puesto" => Field::Title,
        "empresa" | "company" | "employer" | "organizacion" | "compania" | "negocio"
        | "empresa contratante" => Field::Company,
        "ubicacion" | "location" | "city" | "ciudad" | "localizacion" | "lugar" | "place"
        | "workplace" => Field::Location,
        _ => return None,
    };
    Some((field, value))
}

/// Separa un encabezado de sección y, si lleva texto tras los dos puntos, sus
/// elementos (por ejemplo «Requisitos: React; TypeScript»).
fn header_split(content: &str) -> Option<(Section, Vec<String>)> {
    let trimmed = content.trim().trim_matches(|c| c == '*' || c == '#').trim();
    if trimmed.is_empty() || trimmed.chars().count() > 140 {
        return None;
    }
    if let Some(idx) = trimmed.find(':') {
        let head = clean_spaces(&trimmed[..idx]);
        let head_words = head.split_whitespace().count();
        // Encabezados reales como «We'd love to hear from you if you have:»
        // o «While it's not required, it's an added plus if you also have:».
        if (1..=14).contains(&head_words) {
            if let Some(kind) = section_for_header(&fold(&head)) {
                let rest = trimmed[idx + 1..].trim();
                let items = if kind == Section::Ignore || rest.is_empty() {
                    Vec::new()
                } else {
                    split_inline_items(rest)
                };
                return Some((kind, items));
            }
        }
        return None;
    }
    let folded = normalize_ws(&fold(trimmed.trim_end_matches('.')));
    pure_header(&folded).map(|kind| (kind, Vec::new()))
}

fn cue_prefix(content: &str) -> Option<(Section, Vec<String>)> {
    let idx = content.find(':')?;
    let prefix = clean_spaces(&content[..idx]);
    if prefix.is_empty() || prefix.split_whitespace().count() > 5 {
        return None;
    }
    let kind = section_for_header(&fold(&prefix))?;
    if kind == Section::Ignore {
        return Some((Section::Ignore, Vec::new()));
    }
    let rest = content[idx + 1..].trim();
    let items = if rest.is_empty() {
        vec![content.to_string()]
    } else {
        split_inline_items(rest)
    };
    Some((kind, items))
}

fn split_inline_items(rest: &str) -> Vec<String> {
    rest.split(|c| c == ';' || c == '•' || c == '·' || c == '|')
        .map(|item| clean_spaces(item))
        .filter(|item| !item.is_empty())
        .collect()
}

fn strip_bullet(line: &str) -> (bool, String) {
    let trimmed = line.trim_start();
    let Some(first) = trimmed.chars().next() else {
        return (false, String::new());
    };
    if matches!(first, '-' | '–' | '—' | '•' | '·' | '▪' | '◦' | '●' | '○') {
        let rest = &trimmed[first.len_utf8()..];
        if rest.starts_with(char::is_whitespace) || (first == '-' && !rest.is_empty()) {
            return (true, rest.trim_start().to_string());
        }
    }
    if first == '*' {
        let rest = trimmed[1..].trim_start();
        if !rest.is_empty() {
            return (true, rest.to_string());
        }
    }
    if (first == 'o' || first == 'O') && trimmed[1..].starts_with(' ') {
        let rest = trimmed[1..].trim_start();
        if rest.chars().count() >= 3 {
            return (true, rest.to_string());
        }
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_digit() {
        let mut digits = 0usize;
        while digits < bytes.len() && bytes[digits].is_ascii_digit() && digits < 3 {
            digits += 1;
        }
        if digits <= 2 && digits < bytes.len() && (bytes[digits] == b'.' || bytes[digits] == b')') {
            let rest = &trimmed[digits + 1..];
            if rest.starts_with(char::is_whitespace) {
                return (true, rest.trim_start().to_string());
            }
        }
    }
    if bytes.len() >= 4
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b')'
        && bytes[2].is_ascii_whitespace()
    {
        return (true, trimmed[2..].trim_start().to_string());
    }
    (false, trimmed.to_string())
}

fn cue_kind(content: &str) -> Option<Section> {
    let folded = normalize_ws(&fold(content));
    if NICE_INLINE
        .iter()
        .any(|cue| lookup_word(&folded, cue).is_some())
    {
        return Some(Section::Nice);
    }
    if MUST_INLINE
        .iter()
        .any(|cue| lookup_word(&folded, cue).is_some())
        || has_cefr_level(&folded)
    {
        return Some(Section::Must);
    }
    None
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

fn clean_item(raw: &str) -> Option<String> {
    let mut text = clean_spaces(raw);
    text = text
        .trim_matches(|c: char| matches!(c, '*' | '#' | '-' | '–' | '—') || c.is_whitespace())
        .to_string();
    let text = text
        .trim_matches(|c: char| matches!(c, '.' | ';' | ':' | ',' | '!' | '•' | ' '))
        .trim();
    if text.chars().count() < 3 {
        return None;
    }
    let key = normalize_ws(&fold(text));
    if matches!(
        key.as_str(),
        "los siguientes"
            | "las siguientes"
            | "the following"
            | "siguientes"
            | "a continuacion"
            | "requisitos"
            | "deseable"
            | "imprescindible"
            | "requirements"
            | "benefits"
    ) {
        return None;
    }
    Some(truncate_chars(text, 230))
}

fn push_item(section: Section, raw: &str, must: &mut Vec<String>, nice: &mut Vec<String>) {
    if section != Section::Must && section != Section::Nice {
        return;
    }
    let Some(item) = clean_item(raw) else {
        return;
    };
    let key = normalize_ws(&fold(&item));
    if section == Section::Must {
        nice.retain(|existing| normalize_ws(&fold(existing)) != key);
        if must.len() >= 16 || must.iter().any(|existing| normalize_ws(&fold(existing)) == key) {
            return;
        }
        must.push(item);
    } else {
        if must.iter().any(|existing| normalize_ws(&fold(existing)) == key)
            || nice.iter().any(|existing| normalize_ws(&fold(existing)) == key)
            || nice.len() >= 14
        {
            return;
        }
        nice.push(item);
    }
}

fn detect_seniority(folded: &str) -> String {
    let checks: &[(&[&str], &str)] = &[
        (&["head of", "director", "directora", "direccion"], "Dirección"),
        (
            &["practicas", "becario", "becaria", "internship", "intern", "trainee"],
            "Prácticas",
        ),
        (&["tech lead", "team lead", "lead developer", "lead engineer", "lead"], "Lead"),
        (&["principal"], "Principal"),
        (&["staff"], "Staff"),
        (&["senior", "sr"], "Senior"),
        (&["junior", "jr"], "Junior"),
        (&["mid level", "mid-level", "intermedio", "intermedia"], "Intermedio"),
        (&["manager", "responsable", "gerente"], "Mánager / Responsable"),
    ];
    for (needles, label) in checks {
        if needles
            .iter()
            .any(|needle| lookup_word(folded, needle).is_some())
        {
            return (*label).to_string();
        }
    }
    "No especificado".to_string()
}

fn detect_language(folded: &str) -> String {
    const ES_WORDS: &[&str] = &[
        "de", "la", "el", "los", "las", "que", "y", "en", "con", "para", "por", "una", "un",
        "del", "se", "al", "como", "mas", "su", "sus", "experiencia", "requisitos", "buscamos",
        "ofrecemos", "puesto", "empresa", "anos", "conocimientos", "equipo", "incorporacion",
        "salario", "jornada", "remoto", "hibrido", "valorable", "deseable", "imprescindible",
        "funciones", "beneficios", "sobre", "nuestro", "nuestra", "tu", "tus", "sera", "seran",
        "trabajaras", "buscamos", "ofrecemos", "formacion", "ingles",
    ];
    const EN_WORDS: &[&str] = &[
        "the", "and", "to", "of", "in", "for", "with", "you", "your", "we", "our", "are",
        "will", "experience", "requirements", "must", "have", "skills", "team", "role",
        "company", "years", "benefits", "what", "who", "this", "that", "work", "about",
        "join", "looking", "strong", "knowledge", "ability", "plus", "preferred", "required",
        "responsibilities", "you'll", "we're", "our", "office", "remote", "hybrid", "salary",
        "english", "fluent",
    ];
    let tokens = raw_tokens(folded);
    let mut es = 0i32;
    let mut en = 0i32;
    for token in &tokens {
        if EN_WORDS.contains(&token.as_str()) {
            en += 1;
        }
        if ES_WORDS.contains(&token.as_str()) {
            es += 1;
        }
    }
    if en > es {
        "en".to_string()
    } else {
        "es".to_string()
    }
}

fn fallback_title(text: &str, company: &mut String) -> String {
    let mut index = 0usize;
    for raw in text.lines() {
        let line = clean_spaces(raw);
        if line.is_empty() {
            continue;
        }
        index += 1;
        if index > 8 {
            break;
        }
        if labeled_field(&line).is_some() {
            continue;
        }
        let (is_bullet, content) = strip_bullet(&line);
        if is_bullet {
            continue;
        }
        let length = content.chars().count();
        if !(3..=95).contains(&length) || content.ends_with('.') {
            continue;
        }
        if header_split(&content).is_some() || pure_header(&normalize_ws(&fold(&content))).is_some() {
            continue;
        }
        let folded = fold(&content);
        // «Senior Frontend Engineer at Acme» → puesto y empresa.
        if let Some(pos) = folded.find(" at ") {
            let chars: Vec<char> = content.chars().collect();
            let start = folded[..pos].chars().count();
            let end = start + " at ".chars().count();
            let left: String = chars[..start].iter().collect::<String>().trim().to_string();
            let right: String = chars[end..].iter().collect::<String>().trim().to_string();
            if left.chars().count() >= 3
                && right.chars().count() >= 2
                && left.split_whitespace().count() <= 8
                && right.split_whitespace().count() <= 5
                && !right.contains('.')
            {
                if company.is_empty() {
                    *company = right;
                }
                return left;
            }
        }
        return content;
    }
    String::new()
}

fn fallback_requirements(text: &str, must: &mut Vec<String>, nice: &mut Vec<String>) {
    for line in text.lines() {
        let line = clean_spaces(line);
        if line.is_empty() {
            continue;
        }
        let (_, content) = strip_bullet(&line);
        for sentence in content.split(". ") {
            let sentence = clean_spaces(sentence);
            if sentence.chars().count() < 12 || sentence.chars().count() > 220 {
                continue;
            }
            if header_split(&sentence).is_some() {
                continue;
            }
            if let Some(kind) = cue_kind(&sentence) {
                push_item(kind, &sentence, must, nice);
            }
        }
    }
}

/// Divide un párrafo en frases (corta tras `. `, `! ` o `? `).
fn split_sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        current.push(c);
        if matches!(c, '.' | '!' | '?') && chars.peek().map_or(false, |next| next.is_whitespace()) {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            current.clear();
            while chars.peek().map_or(false, |next| next.is_whitespace()) {
                chars.next();
            }
        }
    }
    let rest = current.trim();
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

/// Extrae los datos básicos de una oferta a partir de su texto.
pub fn parse_offer(text: &str) -> JobOffer {
    let mut title = String::new();
    let mut company = String::new();
    let mut location = String::new();
    let mut must: Vec<String> = Vec::new();
    let mut nice: Vec<String> = Vec::new();
    let mut summary = String::new();
    let mut section = Section::None;
    let mut lines_seen = 0usize;

    for raw in text.lines() {
        let line = clean_spaces(raw);
        if line.is_empty() {
            continue;
        }
        lines_seen += 1;

        if let Some((field, value)) = labeled_field(&line) {
            let value = value
                .trim()
                .trim_end_matches(|c| matches!(c, '.' | ';'))
                .trim()
                .to_string();
            if value.chars().count() >= 2 {
                match field {
                    Field::Title if title.is_empty() => title = truncate_chars(&value, 120),
                    Field::Company if company.is_empty() => company = truncate_chars(&value, 80),
                    Field::Location if location.is_empty() => location = truncate_chars(&value, 80),
                    _ => {}
                }
            }
            continue;
        }

        let (is_bullet, content) = strip_bullet(&line);
        if content.is_empty() {
            continue;
        }

        // Un párrafo sin viñeta ni sección puede contener varias frases con
        // requisitos inline («Buscamos… Imprescindible: …»).
        if section == Section::None && !is_bullet {
            let sentences = split_sentences(&content);
            if sentences.len() > 1 {
                // En párrafos largos (beneficios, avisos legales, transparencia
                // salarial) las frases sueltas con «required» o «bonus» no son
                // requisitos; solo se respetan las señales explícitas.
                let long_paragraph = content.chars().count() > 200;
                for sentence in sentences {
                    if let Some((field, value)) = labeled_field(&sentence) {
                        let value = value
                            .trim()
                            .trim_end_matches(|c| matches!(c, '.' | ';'))
                            .trim()
                            .to_string();
                        if value.chars().count() >= 2 {
                            match field {
                                Field::Title if title.is_empty() => {
                                    title = truncate_chars(&value, 120)
                                }
                                Field::Company if company.is_empty() => {
                                    company = truncate_chars(&value, 80)
                                }
                                Field::Location if location.is_empty() => {
                                    location = truncate_chars(&value, 80)
                                }
                                _ => {}
                            }
                        }
                        continue;
                    }
                    if let Some((kind, items)) = header_split(&sentence) {
                        for item in items {
                            push_item(kind, &item, &mut must, &mut nice);
                        }
                        continue;
                    }
                    if let Some((kind, items)) = cue_prefix(&sentence) {
                        for item in items {
                            push_item(kind, &item, &mut must, &mut nice);
                        }
                        continue;
                    }
                    if !long_paragraph {
                        if let Some(kind) = cue_kind(&sentence) {
                            push_item(kind, &sentence, &mut must, &mut nice);
                            continue;
                        }
                    }
                    if summary.is_empty()
                        && !is_bullet
                        && lines_seen > 2
                        && sentence.chars().count() >= 50
                    {
                        summary = truncate_chars(&sentence, 240);
                    }
                }
                continue;
            }
        }

        if !is_bullet {
            if let Some((kind, items)) = header_split(&content) {
                section = kind;
                for item in items {
                    push_item(kind, &item, &mut must, &mut nice);
                }
                continue;
            }
            // Un párrafo largo sin viñeta (beneficios, transparencia salarial,
            // avisos legales…) cierra la lista de requisitos anterior.
            if matches!(section, Section::Must | Section::Nice)
                && content.chars().count() >= 180
            {
                section = Section::None;
            }
        }

        match section {
            Section::Ignore => continue,
            Section::Must | Section::Nice => {
                if !is_bullet {
                    let starts_lower = content
                        .chars()
                        .next()
                        .map_or(false, |c| c.is_lowercase());
                    let target = if section == Section::Must {
                        &mut must
                    } else {
                        &mut nice
                    };
                    if starts_lower
                        && target.last().map_or(false, |last| last.chars().count() < 180)
                    {
                        let last = target.last_mut().unwrap();
                        *last = truncate_chars(&format!("{last} {content}"), 230);
                        continue;
                    }
                }
                push_item(section, &content, &mut must, &mut nice);
            }
            Section::None => {
                if let Some((kind, items)) = cue_prefix(&content) {
                    for item in items {
                        push_item(kind, &item, &mut must, &mut nice);
                    }
                    continue;
                }
                if content.chars().count() <= 240 {
                    if let Some(kind) = cue_kind(&content) {
                        push_item(kind, &content, &mut must, &mut nice);
                        continue;
                    }
                }
                if summary.is_empty()
                    && !is_bullet
                    && lines_seen > 2
                    && content.chars().count() >= 50
                {
                    summary = truncate_chars(&content, 240);
                }
            }
        }
    }

    if must.is_empty() && nice.is_empty() {
        fallback_requirements(text, &mut must, &mut nice);
    }
    must.truncate(MAX_MUST);
    nice.truncate(MAX_NICE);

    if title.is_empty() {
        title = fallback_title(text, &mut company);
    }

    let folded_all = normalize_ws(&fold(text));
    let seniority = detect_seniority(&folded_all);
    let language = detect_language(&folded_all);

    let mut offer = JobOffer {
        title,
        company,
        location,
        seniority,
        language,
        summary,
        must_have: must,
        nice_to_have: nice,
        keywords: Vec::new(),
        source_url: String::new(),
    };

    let cv = CvView::new(&CvProfile::default());
    offer.keywords = keyword_checks(&offer, text, &cv)
        .into_iter()
        .map(|check| check.keyword)
        .collect();
    offer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Certification, Contact, Education, Experience, LanguageItem};

    fn sample_profile() -> CvProfile {
        CvProfile {
            language: "es".to_string(),
            contact: Contact {
                full_name: "Lucía Fernández García".to_string(),
                headline: "Desarrolladora Frontend · React y TypeScript".to_string(),
                email: "lucia@example.com".to_string(),
                phone: "+34 600 000 000".to_string(),
                location: "Madrid, España".to_string(),
                linkedin: String::new(),
                website: String::new(),
            },
            summary: "Desarrolladora frontend con 6 años de experiencia creando interfaces accesibles y rápidas. Especializada en React, TypeScript y diseño de sistemas de componentes.".to_string(),
            experience: vec![Experience {
                id: "exp-1".to_string(),
                role: "Desarrolladora Frontend Senior".to_string(),
                company: "Acme Digital".to_string(),
                location: "Madrid".to_string(),
                start: "Ene 2019".to_string(),
                end: "Actualidad".to_string(),
                current: true,
                bullets: vec![
                    "Lideré la migración de una aplicación legacy a React y TypeScript, reduciendo los errores en producción un 38%.".to_string(),
                    "Diseñé un sistema de componentes accesible (WCAG 2.1 AA) reutilizado por cuatro equipos.".to_string(),
                ],
            }],
            education: vec![Education {
                id: "edu-1".to_string(),
                degree: "Grado en Ingeniería Informática".to_string(),
                institution: "Universidad Politécnica de Madrid".to_string(),
                location: "Madrid".to_string(),
                start: "2015".to_string(),
                end: "2019".to_string(),
                current: false,
                details: String::new(),
            }],
            skills: vec![
                "Accesibilidad web".to_string(),
                "CSS3".to_string(),
                "React".to_string(),
                "TypeScript".to_string(),
                "Vitest".to_string(),
                "Git".to_string(),
            ],
            languages: vec![
                LanguageItem {
                    id: "lang-1".to_string(),
                    name: "Español".to_string(),
                    level: "Nativo".to_string(),
                },
                LanguageItem {
                    id: "lang-2".to_string(),
                    name: "Inglés".to_string(),
                    level: "B2".to_string(),
                },
            ],
            certifications: vec![Certification {
                id: "cert-1".to_string(),
                name: "AWS Certified Cloud Practitioner".to_string(),
                issuer: "Amazon Web Services".to_string(),
                date: "2023".to_string(),
            }],
            ..CvProfile::default()
        }
    }

    fn spanish_offer_text() -> String {
        [
            "Puesto: Desarrolladora Frontend Senior",
            "Empresa: Nova Salud",
            "Ubicación: Madrid (híbrido)",
            "",
            "En Nova Salud buscamos una persona para liderar la evolución de nuestra plataforma de salud digital.",
            "",
            "Requisitos imprescindibles",
            "- Experiencia de al menos 4 años como desarrolladora frontend con React y TypeScript.",
            "- Accesibilidad web (WCAG) aplicada a componentes reutilizables.",
            "- Testing automatizado con Vitest o Jest.",
            "- Inglés B2 para trabajar con equipos internacionales.",
            "",
            "Deseable",
            "- Experiencia con Next.js y rendimiento web.",
            "- Conocimientos de Docker y AWS.",
            "- Diseño de sistemas de componentes.",
            "",
            "Ofrecemos",
            "- Salario competitivo y trabajo remoto.",
            "- Seguro médico privado.",
        ]
        .join("\n")
    }

    fn english_offer_text() -> String {
        [
            "Senior Frontend Engineer at Acme",
            "",
            "Requirements",
            "- 3+ years of experience with React and TypeScript.",
            "- Knowledge of accessibility (WCAG) and testing.",
            "- English B2.",
            "",
            "Nice to have",
            "- Experience with Next.js.",
            "- Docker and AWS.",
            "",
            "Benefits",
            "- Remote friendly.",
        ]
        .join("\n")
    }

    #[test]
    fn parses_a_spanish_offer_with_labeled_fields_and_sections() {
        let offer = parse_offer(&spanish_offer_text());

        assert_eq!(offer.title, "Desarrolladora Frontend Senior");
        assert_eq!(offer.company, "Nova Salud");
        assert_eq!(offer.location, "Madrid (híbrido)");
        assert_eq!(offer.seniority, "Senior");
        assert_eq!(offer.language, "es");
        assert_eq!(offer.must_have.len(), 4, "must: {:?}", offer.must_have);
        assert_eq!(offer.nice_to_have.len(), 3, "nice: {:?}", offer.nice_to_have);
        assert!(offer.must_have.iter().any(|item| item.contains("4 años")));
        assert!(offer.nice_to_have.iter().any(|item| item.contains("Docker")));
        // «Ofrecemos» no debe colarse como requisito.
        assert!(!offer.must_have.iter().any(|item| item.contains("Salario")));
        assert!(offer.summary.contains("plataforma de salud digital"));
        for keyword in ["React", "TypeScript", "Accesibilidad web", "Inglés", "Next.js", "Docker", "AWS"] {
            assert!(
                offer.keywords.iter().any(|item| item == keyword),
                "falta {keyword} en {:?}",
                offer.keywords
            );
        }
    }

    #[test]
    fn parses_an_english_offer_and_detects_english() {
        let offer = parse_offer(&english_offer_text());

        assert_eq!(offer.title, "Senior Frontend Engineer");
        assert_eq!(offer.company, "Acme");
        assert_eq!(offer.seniority, "Senior");
        assert_eq!(offer.language, "en");
        assert_eq!(offer.must_have.len(), 3, "must: {:?}", offer.must_have);
        assert_eq!(offer.nice_to_have.len(), 2, "nice: {:?}", offer.nice_to_have);
        assert!(offer.keywords.iter().any(|item| item == "React"));
        assert!(offer.keywords.iter().any(|item| item == "Next.js"));
    }

    #[test]
    fn parses_phrased_english_headers_and_stops_at_prose_after_lists() {
        let text = [
            "Puesto: Account Executive, Emerging Enterprise",
            "Empresa: Figma",
            "Ubicación: San Francisco, CA • New York, NY • United States",
            "",
            "Figma is growing our team of passionate creatives and builders on a mission to make design accessible to all.",
            "",
            "What you'll do at Figma:",
            "- Maintaining and growing a targeted book of existing customers",
            "- Collaborate with cross-functional partners to position Figma",
            "",
            "We'd love to hear from you if you have:",
            "- Experience closing sales for a software or SaaS business",
            "- Consistent performance meeting pipeline generation targets",
            "- A sales methodology and process that creates value for customers",
            "",
            "While it's not required, it's an added plus if you also have:",
            "- Experience selling solutions to technical audiences at executive level",
            "- Certified in deal qualification and prospect discovery",
            "",
            "At Figma, one of our values is Grow as you go. We believe in hiring smart, curious people who are excited to learn and develop their skills. If you are excited about this role but your past experience does not align perfectly with the points outlined in the job description, we encourage you to apply anyways.",
            "",
            "Pay Transparency Disclosure",
            "Figma offers equity to employees, as well as a competitive package of additional benefits, including health, dental, and vision coverage and retirement benefits with company contributions for eligible employees in this role.",
            "Annual Base Salary Range:",
            "$125,000 - $125,000 USD",
            "To ensure the integrity of our hiring process and facilitate a more personal connection, we require all candidates keep their cameras on during video interviews. Additionally, if hired you will be required to attend in person onboarding.",
            "Figma offers equity to employees, as well as a competitive package of additional benefits, including health, dental, and vision coverage; retirement benefits with company contributions; parental leave and support; paid time off. Figma also offers sales incentive compensation for most sales roles and an annual bonus plan for eligible non-sales roles.",
        ]
        .join("\n");

        let offer = parse_offer(&text);
        assert_eq!(offer.title, "Account Executive, Emerging Enterprise");
        assert_eq!(offer.company, "Figma");
        assert_eq!(offer.must_have.len(), 3, "must: {:?}", offer.must_have);
        assert_eq!(offer.nice_to_have.len(), 2, "nice: {:?}", offer.nice_to_have);
        assert!(offer
            .must_have
            .iter()
            .any(|item| item.contains("Experience closing sales")));
        assert!(offer
            .nice_to_have
            .iter()
            .any(|item| item.contains("Certified in deal qualification")));
        assert!(!offer.must_have.iter().any(|item| item.contains("added plus")));
        assert!(!offer.must_have.iter().any(|item| item.contains("Pay Transparency")));
        assert!(!offer.must_have.iter().any(|item| item.contains("equity")));
        assert!(!offer.must_have.iter().any(|item| item.contains("onboarding")));
        assert!(!offer.nice_to_have.iter().any(|item| item.contains("Grow as you go")));
        assert!(!offer.nice_to_have.iter().any(|item| item.contains("equity")));
        assert!(!offer.nice_to_have.iter().any(|item| item.contains("bonus plan")));
    }

    #[test]
    fn handles_inline_requirements_without_sections() {
        let text = "Buscamos desarrollador con experiencia en React. Imprescindible: TypeScript; Inglés B2.";
        let offer = parse_offer(text);
        assert!(offer.must_have.iter().any(|item| item.contains("React")));
        assert!(offer.must_have.iter().any(|item| item == "TypeScript"));
        assert!(offer.must_have.iter().any(|item| item.contains("Inglés B2")));
    }

    #[test]
    fn matches_offer_against_cv_with_weighted_score_and_keywords() {
        let profile = sample_profile();
        let text = spanish_offer_text();
        let offer = parse_offer(&text);
        let report = match_offer(&profile, &offer, &text);

        assert_eq!(report.rows.len(), 7);
        assert!(report.score >= 85, "puntuación: {} ({:?})", report.score, report.rows);
        assert_eq!(report.verdict, "Encaje alto");

        let react = report
            .rows
            .iter()
            .find(|row| row.requirement.contains("React"))
            .unwrap();
        assert_eq!(react.status, "cumple");
        assert_eq!(react.weight, 3);
        assert!(react.evidence.contains("React"));

        let english = report
            .rows
            .iter()
            .find(|row| row.requirement.contains("Inglés"))
            .unwrap();
        assert_eq!(english.status, "cumple");

        let cloud = report
            .rows
            .iter()
            .find(|row| row.requirement.contains("Docker"))
            .unwrap();
        assert_eq!(cloud.status, "parcial", "AWS sí está y Docker no: {}", cloud.evidence);
        assert_eq!(cloud.weight, 1);

        assert!(report.keywords_present.iter().any(|item| item == "React"));
        assert!(report.keywords_missing.iter().any(|item| item == "Docker"));
        assert!(report.keywords_missing.iter().any(|item| item == "Next.js"));
        assert!(!report.keywords_missing.iter().any(|item| item == "AWS"));
    }

    #[test]
    fn flags_low_match_when_requirements_are_missing() {
        let mut profile = sample_profile();
        profile.experience.clear();
        profile.skills.clear();
        profile.languages.clear();
        profile.summary.clear();
        profile.certifications.clear();

        let text = "Puesto: Backend Developer\nRequisitos\n- Experiencia con Python y Django\n- Inglés C1\n- Experiencia de 3 años en backend";
        let offer = parse_offer(text);
        let report = match_offer(&profile, &offer, text);

        assert!(report.score < 50, "puntuación: {}", report.score);
        assert_eq!(report.verdict, "Encaje bajo");
        assert!(report.rows.iter().any(|row| row.status == "no_cumple"));
        assert!(report.keywords_present.is_empty());
    }

    #[test]
    fn suggests_headline_summary_skills_order_and_bullet_rewrites() {
        let profile = sample_profile();
        let text = spanish_offer_text();
        let offer = parse_offer(&text);
        let report = match_offer(&profile, &offer, &text);

        let headline = report
            .suggestions
            .iter()
            .find(|item| item.id == "local-oferta-titular")
            .expect("sugerencia de titular");
        assert!(headline.after.starts_with("Desarrolladora Frontend Senior · "));
        assert_eq!(
            headline.patch,
            Some(Patch::Headline {
                value: headline.after.clone()
            })
        );

        let summary = report
            .suggestions
            .iter()
            .find(|item| item.id == "local-oferta-resumen")
            .expect("sugerencia de perfil");
        assert!(summary.after.starts_with(&profile.summary));
        assert!(summary.after.contains("Experiencia en "));

        let skills = report
            .suggestions
            .iter()
            .find(|item| item.id == "local-oferta-habilidades")
            .expect("sugerencia de habilidades");
        match &skills.patch {
            Some(Patch::SkillsOrder { items }) => {
                assert_eq!(items.len(), profile.skills.len());
                assert_eq!(items[0], "React");
                assert_eq!(items[1], "TypeScript");
                assert_eq!(items[2], "Accesibilidad web");
                assert!(items.contains(&"Git".to_string()));
            }
            other => panic!("parche inesperado: {other:?}"),
        }

        let bullet = report
            .suggestions
            .iter()
            .find(|item| item.id.starts_with("local-oferta-vineta-"))
            .expect("sugerencia de viñeta");
        assert!(bullet.after.contains("Accesibilidad web"));
        assert!(bullet.before.contains("WCAG"));
        assert!(matches!(bullet.patch, Some(Patch::ExperienceBullet { .. })));
    }

    #[test]
    fn every_local_suggestion_id_uses_the_offer_prefix() {
        let profile = sample_profile();
        let text = spanish_offer_text();
        let offer = parse_offer(&text);
        let report = match_offer(&profile, &offer, &text);
        assert!(!report.suggestions.is_empty());
        assert!(report
            .suggestions
            .iter()
            .all(|item| item.id.starts_with("local-oferta-") && item.source == "local"));
    }

    #[test]
    fn skills_order_patch_serializes_for_the_frontend() {
        let value = serde_json::to_value(Patch::SkillsOrder {
            items: vec!["React".to_string(), "TypeScript".to_string()],
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "type": "skillsOrder", "items": ["React", "TypeScript"] })
        );
    }
}
