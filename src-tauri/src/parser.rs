use std::sync::OnceLock;

use regex::Regex;

use crate::models::{
    Certification, Contact, CvProfile, Education, Experience, ExtraSection, LanguageItem, Project,
};

struct Patterns {
    email: Regex,
    phone: Regex,
    linkedin: Regex,
    url: Regex,
    date_range: Regex,
    year: Regex,
}

fn patterns() -> &'static Patterns {
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        const MONTH: &str =
            r"(?:ene|feb|mar|abr|may|jun|jul|ago|sept?|oct|nov|dic|jan|apr|aug|dec)[a-záéíóúñ]*\.?";
        Patterns {
            email: Regex::new(r"(?i)[A-Z0-9._%+\-]+@[A-Z0-9.\-]+\.[A-Z]{2,}")
                .expect("regex de email válida"),
            phone: Regex::new(r"(?:\+?\d{1,3}[\s.\-]?)?(?:\(?\d{2,4}\)?[\s.\-]?){2,4}\d{2,4}")
                .expect("regex de teléfono válida"),
            linkedin: Regex::new(
                r"(?i)(?:https?://)?(?:[a-z]{2,3}\.)?linkedin\.com/in/[A-Za-z0-9_%\-]+/?",
            )
            .expect("regex de LinkedIn válida"),
            url: Regex::new(r"(?i)\b(?:https?://|www\.)[^\s<>()]+")
                .expect("regex de URL válida"),
            date_range: Regex::new(&format!(
                r"(?i)(?P<start>(?:{MONTH}\s+(?:de\s+)?)?(?:\d{{4}}|\d{{1,2}}/\d{{4}}))\s*(?:[-–—]\s*|\s+(?:a|to|hasta)\s+)(?P<end>actual(?:idad)?|presente?|present|hoy|now|en\s+curso|(?:{MONTH}\s+(?:de\s+)?)?(?:\d{{4}}|\d{{1,2}}/\d{{4}}))"
            ))
            .expect("regex de fechas válida"),
            year: Regex::new(r"\b(?:19|20)\d{2}\b").expect("regex de año válida"),
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Section {
    Summary,
    Experience,
    Education,
    Skills,
    Languages,
    Certifications,
    Projects,
    Contact,
    Other(String),
}

#[derive(Debug, Clone)]
struct DateRange {
    start: String,
    end: String,
    current: bool,
    prefix: String,
}

pub fn parse(text: &str) -> (CvProfile, Vec<String>) {
    let mut warnings: Vec<String> = Vec::new();
    let language = detect_language(text);
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();

    if lines.is_empty() {
        return (
            CvProfile {
                language,
                ..CvProfile::default()
            },
            vec!["No se ha encontrado texto en el archivo.".to_string()],
        );
    }

    let mut header_lines: Vec<String> = Vec::new();
    let mut sections: Vec<(Section, Vec<String>)> = Vec::new();
    let mut current: Option<Section> = None;
    let mut buffer: Vec<String> = Vec::new();

    for line in &lines {
        if let Some(kind) = heading_kind(line) {
            if let Some(previous) = current.take() {
                sections.push((previous, std::mem::take(&mut buffer)));
            }
            current = Some(kind);
        } else if current.is_some() {
            buffer.push(line.clone());
        } else {
            header_lines.push(line.clone());
        }
    }

    if let Some(previous) = current {
        sections.push((previous, buffer));
    }

    let mut summary_lines: Vec<String> = Vec::new();
    let mut experience_lines: Vec<String> = Vec::new();
    let mut education_lines: Vec<String> = Vec::new();
    let mut skill_lines: Vec<String> = Vec::new();
    let mut language_lines: Vec<String> = Vec::new();
    let mut certification_lines: Vec<String> = Vec::new();
    let mut project_lines: Vec<String> = Vec::new();
    let mut contact_lines: Vec<String> = Vec::new();
    let mut other: Vec<ExtraSection> = Vec::new();

    for (section, section_lines) in sections {
        match section {
            Section::Summary => summary_lines.extend(section_lines),
            Section::Experience => experience_lines.extend(section_lines),
            Section::Education => education_lines.extend(section_lines),
            Section::Skills => skill_lines.extend(section_lines),
            Section::Languages => language_lines.extend(section_lines),
            Section::Certifications => certification_lines.extend(section_lines),
            Section::Projects => project_lines.extend(section_lines),
            Section::Contact => contact_lines.extend(section_lines),
            Section::Other(title) => {
                let cleaned: Vec<String> = section_lines
                    .iter()
                    .filter_map(|line| clean_bullet(line))
                    .collect();
                if !cleaned.is_empty() {
                    other.push(ExtraSection {
                        id: format!("other-{}", other.len() + 1),
                        title,
                        lines: cleaned,
                    });
                }
            }
        }
    }

    let summary = summary_lines
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let email = patterns()
        .email
        .find(text)
        .map(|value| value.as_str().trim().to_string())
        .unwrap_or_default();
    let linkedin = find_linkedin(text);
    let website = find_website(text);
    let phone = find_phone(&header_lines, &contact_lines, text);

    let mut identity_lines = header_lines.clone();
    identity_lines.extend(contact_lines.clone());

    let full_name = identity_lines
        .iter()
        .find_map(|line| clean_name(line))
        .unwrap_or_default();

    let location = find_location(&identity_lines);

    let headline = identity_lines
        .iter()
        .find_map(|line| clean_headline(line, &full_name, &location))
        .unwrap_or_default();

    let experience = parse_experience(&experience_lines, &language, &mut warnings);
    let education = parse_education(&education_lines, &language, &mut warnings);
    let skills = parse_skills(&skill_lines);
    let languages = parse_languages(&language_lines);
    let certifications = parse_certifications(&certification_lines);
    let projects = parse_projects(&project_lines);

    if full_name.is_empty() {
        warnings.push("No se detectó el nombre. Añádelo en Datos personales.".to_string());
    }
    if email.is_empty() {
        warnings.push("No se detectó un email. Los ATS lo necesitan para contactar.".to_string());
    }
    if phone.is_empty() {
        warnings.push("No se detectó un teléfono. Añádelo en Datos personales.".to_string());
    }
    if experience.is_empty() {
        warnings.push(
            "No se detectó experiencia laboral. Revisa la sección o añádela manualmente."
                .to_string(),
        );
    }
    if education.is_empty() {
        warnings.push("No se detectó formación académica.".to_string());
    }
    if skills.is_empty() {
        warnings.push(
            "No se detectaron habilidades. Añádelas para mejorar la compatibilidad ATS."
                .to_string(),
        );
    }
    if text.len() < 200 {
        warnings.push(
            "El texto extraído es muy corto. Revisa que el archivo contenga todo el CV."
                .to_string(),
        );
    }

    (
        CvProfile {
            language,
            contact: Contact {
                full_name,
                headline,
                email,
                phone,
                location,
                linkedin,
                website,
            },
            summary,
            experience,
            education,
            skills,
            languages,
            certifications,
            projects,
            other,
        },
        warnings,
    )
}

fn detect_language(text: &str) -> String {
    let normalized = normalize_key(text);
    let spanish = [
        "experiencia",
        "formacion",
        "habilidades",
        "idiomas",
        "resumen",
        "perfil",
        "educacion",
        "certificaciones",
        "proyectos",
        "contacto",
    ];
    let english = [
        "experience",
        "education",
        "skills",
        "languages",
        "summary",
        "profile",
        "certifications",
        "projects",
        "contact",
    ];

    let spanish_score = spanish
        .iter()
        .filter(|word| normalized.contains(**word))
        .count();
    let english_score = english
        .iter()
        .filter(|word| normalized.contains(**word))
        .count();

    if english_score > spanish_score {
        "en".to_string()
    } else {
        "es".to_string()
    }
}

fn normalize_key(value: &str) -> String {
    let lowered = value.to_lowercase();
    let mut output = String::with_capacity(lowered.len());

    for character in lowered.chars() {
        let mapped = match character {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            _ => character,
        };

        if mapped.is_alphanumeric() || mapped.is_whitespace() {
            output.push(mapped);
        } else {
            output.push(' ');
        }
    }

    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn heading_kind(line: &str) -> Option<Section> {
    let trimmed = line
        .trim()
        .trim_matches(|character: char| {
            matches!(character, ':' | '•' | '-' | '–' | '—' | '|')
        })
        .trim();

    if trimmed.is_empty() || trimmed.len() > 50 {
        return None;
    }
    if trimmed.split_whitespace().count() > 6 || trimmed.ends_with('.') {
        return None;
    }

    let key = normalize_key(trimmed);
    if key.is_empty() {
        return None;
    }

    let section = match key.as_str() {
        "perfil" | "perfil profesional" | "perfil personal" | "perfil laboral"
        | "resumen" | "resumen profesional" | "resumen de perfil" | "sobre mi"
        | "acerca de mi" | "quien soy" | "presentacion" | "objetivo"
        | "objetivo profesional" | "profile" | "personal profile" | "professional summary"
        | "summary" | "about me" | "objective" => Section::Summary,
        "experiencia" | "experiencia laboral" | "experiencia profesional"
        | "experiencia de trabajo" | "experiencia relevante" | "historial laboral"
        | "trayectoria" | "trayectoria profesional" | "work experience"
        | "professional experience" | "experience" | "employment history" => {
            Section::Experience
        }
        "educacion" | "formacion" | "formacion academica" | "formacion reglada"
        | "estudios" | "titulacion" | "titulaciones" | "education"
        | "academic background" | "academic" => Section::Education,
        "habilidades" | "habilidades tecnicas" | "habilidades y competencias" | "aptitudes"
        | "aptitud" | "competencias" | "competencias clave" | "conocimientos"
        | "conocimientos tecnicos" | "areas de especializacion" | "herramientas"
        | "tecnologias" | "skills" | "technical skills" | "core skills" | "expertise" => {
            Section::Skills
        }
        "idiomas" | "lenguas" | "languages" => Section::Languages,
        "certificaciones" | "certificados" | "cursos" | "cursos y certificaciones"
        | "formacion complementaria" | "certifications" | "certificates" | "courses" => {
            Section::Certifications
        }
        "proyectos" | "proyectos personales" | "projects" | "portfolio" => Section::Projects,
        "contacto" | "datos de contacto" | "datos personales" | "informacion personal"
        | "informacion de contacto" | "contact" | "personal details" | "contact details" => {
            Section::Contact
        }
        "publicaciones" | "publications" => Section::Other("Publicaciones".to_string()),
        "voluntariado" | "volunteering" | "volunteer experience" => {
            Section::Other("Voluntariado".to_string())
        }
        "logros" | "achievements" | "premios" | "awards" => {
            Section::Other("Logros".to_string())
        }
        "referencias" | "references" => Section::Other("Referencias".to_string()),
        "intereses" | "interests" | "hobbies" | "aficiones" => {
            Section::Other("Intereses".to_string())
        }
        "informacion adicional" | "additional information" | "otros datos" | "otros" => {
            Section::Other("Información adicional".to_string())
        }
        _ => return fuzzy_heading(&key),
    };

    Some(section)
}

/// Detección tolerante para títulos que no están en la lista exacta:
/// «Competencias técnicas», «Estudios universitarios», «Lenguas extranjeras»…
fn fuzzy_heading(key: &str) -> Option<Section> {
    let words = key.split_whitespace().count();
    if words == 0 || words > 4 {
        return None;
    }

    // «Experiencia en atención al cliente» es una frase, no un título.
    if [" en ", " con ", " para "]
        .iter()
        .any(|separator| key.contains(separator))
    {
        return None;
    }

    // Solo si el título empieza por la palabra clave: así «Estudio Norte»
    // (una empresa) no se confunde con un título de sección.
    let begins = |needle: &str| key.starts_with(needle);

    let section = if key == "estudios"
        || key == "estudios superiores"
        || key.starts_with("estudios universit")
        || begins("formacion")
        || begins("educacion")
        || begins("education")
        || begins("academic")
        || begins("titulacion")
        || begins("universitar")
    {
        Section::Education
    } else if begins("certificac")
        || begins("certificad")
        || begins("certificat")
        || begins("curso")
        || begins("course")
        || begins("acreditac")
    {
        Section::Certifications
    } else if begins("habilidad")
        || begins("aptitud")
        || begins("competencia")
        || begins("skill")
        || begins("conocimiento")
        || begins("herramienta")
        || begins("tecnologia")
        || begins("expertise")
    {
        Section::Skills
    } else if begins("idioma") || begins("lengua") || begins("language") {
        Section::Languages
    } else if begins("perfil")
        || begins("resumen")
        || begins("summary")
        || begins("profile")
        || begins("sobre mi")
        || begins("quien soy")
        || begins("objetivo")
        || begins("objective")
        || begins("about")
    {
        Section::Summary
    } else if begins("experiencia")
        || begins("experience")
        || begins("trayectoria")
        || begins("historial")
        || begins("employment")
    {
        Section::Experience
    } else if begins("proyecto") || begins("project") || begins("portfolio") {
        Section::Projects
    } else if begins("contacto")
        || begins("contact")
        || begins("datos personales")
        || begins("datos del candidato")
        || begins("informacion personal")
    {
        Section::Contact
    } else if begins("publicacion") || begins("publication") {
        Section::Other("Publicaciones".to_string())
    } else if begins("voluntariado") || begins("volunteer") {
        Section::Other("Voluntariado".to_string())
    } else if begins("logro") || begins("achievement") || begins("premio") || begins("award") {
        Section::Other("Logros".to_string())
    } else if begins("referencia") || begins("reference") {
        Section::Other("Referencias".to_string())
    } else if begins("interes") || begins("hobby") || begins("hobbies") || begins("aficion") {
        Section::Other("Intereses".to_string())
    } else {
        return None;
    };

    Some(section)
}

fn looks_like_contact_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains('@')
        || lower.contains("linkedin.com")
        || lower.contains("http")
        || lower.contains("www.")
        || lower.contains("tel:")
        || lower.contains("telefono")
        || lower.contains("teléfono")
        || lower.contains("movil")
        || lower.contains("móvil")
        || lower.contains("phone")
        || lower.contains("email")
        || lower.contains("correo")
}

fn looks_like_location(line: &str) -> bool {
    if line.len() > 70 {
        return false;
    }

    let key = normalize_key(line);
    let markers = [
        "espana",
        "spain",
        "madrid",
        "barcelona",
        "valencia",
        "sevilla",
        "malaga",
        "bilbao",
        "zaragoza",
        "murcia",
        "alicante",
        "granada",
        "vigo",
        "gijon",
        "a coruna",
        "palma",
        "las palmas",
        "santander",
        "pamplona",
        "san sebastian",
        "toledo",
        "salamanca",
        "valladolid",
        "cordoba",
        "remoto",
        "remote",
        "hibrido",
        "hybrid",
        "oviedo",
        "logrono",
        "badajoz",
        "huelva",
        "almeria",
        "jaen",
        "leon",
        "cadiz",
        "tarragona",
        "lleida",
        "girona",
        "castellon",
        "albacete",
        "burgos",
        "baleares",
        "canarias",
        "galicia",
        "andalucia",
        "cataluna",
        "pais vasco",
        "mexico",
        "colombia",
        "argentina",
        "chile",
        "peru",
        "uruguay",
        "ecuador",
        "venezuela",
        "bolivia",
        "paraguay",
        "costa rica",
        "panama",
        "cuba",
        "republica dominicana",
        "guatemala",
        "honduras",
        "nicaragua",
        "el salvador",
        "brasil",
        "italia",
        "francia",
        "alemania",
        "portugal",
        "reino unido",
        "estados unidos",
        "canada",
    ];

    markers.iter().any(|marker| key.contains(marker))
}

fn find_location(lines: &[String]) -> String {
    for line in lines {
        let cleaned = strip_label(line.trim());

        for part in cleaned.split(|character: char| {
            matches!(character, '|' | '•' | '·' | ';' | '\t')
        }) {
            let candidate = part.trim();
            if !candidate.is_empty() && looks_like_location(candidate) {
                return candidate
                    .trim_matches(|character: char| matches!(character, ',' | '.' | '-'))
                    .trim()
                    .to_string();
            }
        }
    }

    String::new()
}

fn strip_label(value: &str) -> &str {
    if value.to_lowercase().starts_with("http") {
        return value;
    }

    if let Some((label, rest)) = value.split_once(':') {
        if label.split_whitespace().count() <= 3 && label.len() <= 30 {
            return rest.trim();
        }
    }

    value
}

fn clean_name(line: &str) -> Option<String> {
    let trimmed = line
        .trim()
        .trim_matches(|character: char| matches!(character, '-' | '|' | '•' | '·'))
        .trim();
    if trimmed.is_empty() || trimmed.len() > 60 {
        return None;
    }

    let candidate = split_once_any(trimmed, &[" | ", " — ", " – "])
        .map(|(left, _)| left)
        .unwrap_or(trimmed);
    let candidate = strip_label(candidate).trim();

    let key = normalize_key(candidate);
    if key.is_empty()
        || ["curriculum vitae", "curriculum", "cv", "resume", "hoja de vida"].contains(&key.as_str())
    {
        return None;
    }

    if looks_like_contact_line(candidate) || heading_kind(candidate).is_some() {
        return None;
    }

    let words = candidate.split_whitespace().count();
    if !(1..=6).contains(&words) || !candidate.chars().any(|character| character.is_alphabetic()) {
        return None;
    }

    Some(candidate.to_string())
}

fn clean_headline(line: &str, name: &str, location: &str) -> Option<String> {
    let trimmed = strip_label(line.trim()).trim();
    if trimmed.is_empty()
        || trimmed.len() > 110
        || trimmed == name
        || trimmed == location
        || looks_like_contact_line(trimmed)
        || looks_like_location(trimmed)
        || heading_kind(trimmed).is_some()
    {
        return None;
    }

    if trimmed.split_whitespace().count() < 2
        || trimmed.ends_with(':')
        || !trimmed.chars().any(|character| character.is_alphabetic())
    {
        return None;
    }

    Some(trimmed.to_string())
}

fn find_linkedin(text: &str) -> String {
    patterns()
        .linkedin
        .find(text)
        .map(|value| {
            let cleaned = value
                .as_str()
                .trim_end_matches(|character: char| matches!(character, '.' | ',' | ';' | ')' | ']'));
            if cleaned.to_lowercase().starts_with("http") {
                cleaned.to_string()
            } else {
                format!("https://{cleaned}")
            }
        })
        .unwrap_or_default()
}

fn find_website(text: &str) -> String {
    let mut fallback = String::new();

    for value in patterns().url.find_iter(text) {
        let cleaned = value.as_str().trim_end_matches(|character: char| {
            matches!(character, '.' | ',' | ';' | ':' | ')' | ']' | '}')
        });
        let lower = cleaned.to_lowercase();
        if lower.contains("linkedin.com") {
            continue;
        }

        let url = if lower.starts_with("www.") {
            format!("https://{cleaned}")
        } else {
            cleaned.to_string()
        };

        if lower.contains("github.com")
            || lower.contains("gitlab.com")
            || lower.contains("behance.net")
            || lower.contains("dribbble.com")
        {
            return url;
        }

        if fallback.is_empty() {
            fallback = url;
        }
    }

    fallback
}

fn find_phone(header: &[String], contact: &[String], all_text: &str) -> String {
    for line in header.iter().chain(contact.iter()) {
        if let Some(phone) = phone_in_line(line) {
            return phone;
        }
    }

    for line in all_text.lines() {
        let key = normalize_key(line);
        if key.contains("telefono")
            || key.contains("phone")
            || key.contains("movil")
            || key.contains("celular")
            || key.contains("whatsapp")
        {
            if let Some(phone) = phone_in_line(line) {
                return phone;
            }
        }
    }

    String::new()
}

fn phone_in_line(line: &str) -> Option<String> {
    for value in patterns().phone.find_iter(line) {
        let candidate = value.as_str().trim();
        let digits = candidate
            .chars()
            .filter(|character| character.is_ascii_digit())
            .count();

        if !(9..=15).contains(&digits) {
            continue;
        }
        if patterns().date_range.is_match(candidate) {
            continue;
        }

        return Some(candidate.to_string());
    }

    None
}

fn parse_date_range(line: &str) -> Option<DateRange> {
    let captures = patterns().date_range.captures(line)?;
    let whole = captures.get(0)?;
    let start = captures.name("start")?.as_str().trim().to_string();
    let end_raw = captures.name("end")?.as_str().trim().to_string();
    let key = normalize_key(&end_raw);
    let current = key.starts_with("actual")
        || key.starts_with("present")
        || key == "hoy"
        || key == "now"
        || key == "en curso";
    let prefix = line[..whole.start()]
        .trim()
        .trim_matches(|character: char| matches!(character, '|' | '-' | '–' | '—' | ',' | '·'))
        .trim()
        .to_string();

    Some(DateRange {
        start,
        end: end_raw,
        current,
        prefix,
    })
}

fn current_label(language: &str) -> String {
    if language == "en" {
        "Present".to_string()
    } else {
        "Actualidad".to_string()
    }
}

fn is_bullet(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with('-')
        || trimmed.starts_with('•')
        || trimmed.starts_with('*')
        || trimmed.starts_with('·')
        || trimmed.starts_with('▪')
        || trimmed.starts_with('–')
        || trimmed.starts_with('—')
        || trimmed.starts_with('>')
}

fn clean_bullet(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let cleaned = trimmed
        .trim_start_matches(|character: char| {
            matches!(
                character,
                '-' | '•' | '*' | '·' | '▪' | '–' | '—' | '>' | '\t'
            )
        })
        .trim();

    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn split_once_any<'a>(value: &'a str, separators: &[&str]) -> Option<(&'a str, &'a str)> {
    let mut best: Option<(usize, &str)> = None;

    for separator in separators {
        if let Some(index) = value.find(separator) {
            if best.is_none_or(|(best_index, _)| index < best_index) {
                best = Some((index, separator));
            }
        }
    }

    best.map(|(index, separator)| {
        (
            value[..index].trim(),
            value[index + separator.len()..].trim(),
        )
    })
}

const ROLE_SEPARATORS: &[&str] = &[" | ", " — ", " – ", " - ", " en ", " at "];
/// En formación no se parte por «en»: «Máster en Ciencia de Datos» es un título.
const STUDIES_SEPARATORS: &[&str] = &[" | ", " — ", " – ", " - "];

/// Palabras que indican que una línea continúa en la siguiente.
const CONNECTORS: &[&str] = &[
    "de", "del", "en", "y", "e", "la", "las", "los", "el", "para", "con", "and", "of", "the",
];

fn ends_with_connector(line: &str) -> bool {
    line.split_whitespace()
        .last()
        .map(|word| {
            let key = normalize_key(word.trim_matches(|character: char| !character.is_alphabetic()));
            CONNECTORS.contains(&key.as_str())
        })
        .unwrap_or(false)
}

/// Vuelve a juntar los títulos que el PDF parte en varias líneas.
fn join_continuations(lines: &[String]) -> Vec<String> {
    let mut output: Vec<String> = Vec::new();
    let mut pending: Option<String> = None;

    for line in lines {
        let cleaned = line.trim();
        if cleaned.is_empty() {
            continue;
        }

        match pending.as_mut() {
            Some(current) if ends_with_connector(current) => {
                current.push(' ');
                current.push_str(cleaned);
            }
            Some(_) => {
                output.push(pending.take().expect("línea pendiente"));
                pending = Some(cleaned.to_string());
            }
            None => pending = Some(cleaned.to_string()),
        }
    }

    if let Some(line) = pending {
        output.push(line);
    }

    output
}

fn is_uppercase_heading(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 3 || trimmed.ends_with('.') {
        return false;
    }

    let letters: Vec<char> = trimmed.chars().filter(|character| character.is_alphabetic()).collect();
    letters.len() >= 3 && letters.iter().all(|character| character.is_uppercase())
}

/// «Makro, Perú» o «IES Alisal, Santander»: nombre corto y una ubicación detrás.
fn is_company_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() > 60 || trimmed.ends_with('.') || is_bullet(trimmed) {
        return false;
    }

    trimmed
        .split_once(',')
        .is_some_and(|(left, right)| !left.trim().is_empty() && looks_like_location(right))
}

/// Línea que abre un bloque de formación.
fn is_institution_line(line: &str) -> bool {
    let key = normalize_key(line);
    let keywords = [
        "ies ",
        "universidad",
        "escuela",
        "instituto",
        "colegio",
        "centro",
        "academia",
        "campus",
        "facultad",
        "conservatorio",
        "university",
        "college",
        "school",
        "institute",
    ];

    if keywords
        .iter()
        .any(|keyword| key.starts_with(keyword) || key.contains(&format!(" {keyword}")))
    {
        return true;
    }

    is_company_line(line)
}

fn split_header(header: &[String], separators: &[&str]) -> (String, String, String) {
    let mut parts: Vec<String> = Vec::new();

    for cleaned in join_continuations(header) {
        if cleaned.is_empty() {
            continue;
        }

        if let Some((left, right)) = split_once_any(&cleaned, separators) {
            if !left.is_empty() {
                parts.push(left.to_string());
            }
            if !right.is_empty() {
                parts.push(right.to_string());
            }
        } else {
            parts.push(cleaned);
        }
    }

    let role = parts.first().cloned().unwrap_or_default();
    let company = parts.get(1).cloned().unwrap_or_default();
    let location = parts.get(2).cloned().unwrap_or_default();

    (
        clean_field(&role),
        clean_field(&company),
        clean_field(&location),
    )
}

fn clean_field(value: &str) -> String {
    value
        .trim()
        .trim_matches(|character: char| {
            matches!(
                character,
                '|' | '-' | '–' | '—' | ',' | ';' | ':' | '•' | '·'
            )
        })
        .trim()
        .to_string()
}

fn parse_experience(
    lines: &[String],
    language: &str,
    warnings: &mut Vec<String>,
) -> Vec<Experience> {
    if lines.is_empty() {
        return Vec::new();
    }

    let dates: Vec<(usize, DateRange)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| parse_date_range(line).map(|range| (index, range)))
        .collect();

    if dates.is_empty() {
        return parse_experience_without_dates(lines, warnings);
    }

    let header_starts: Vec<usize> = dates
        .iter()
        .map(|(date_index, _)| {
            let mut start = *date_index;
            let mut taken = 0;
            while start > 0 && taken < 3 {
                let previous = &lines[start - 1];
                if is_bullet(previous) || parse_date_range(previous).is_some() {
                    break;
                }
                start -= 1;
                taken += 1;
            }
            start
        })
        .collect();

    let mut output = Vec::new();

    for (index, (date_index, range)) in dates.iter().enumerate() {
        let header_start = header_starts[index];
        let mut header: Vec<String> = lines[header_start..*date_index].to_vec();
        if !range.prefix.is_empty() {
            header.push(range.prefix.clone());
        }

        let bullets_end = header_starts.get(index + 1).copied().unwrap_or(lines.len());
        let raw_bullets: Vec<String> = lines[date_index + 1..bullets_end]
            .iter()
            .filter_map(|line| clean_bullet(line))
            .collect();
        let bullets = merge_bullet_lines(&raw_bullets);

        let (mut role, company, location) = split_header(&header, ROLE_SEPARATORS);
        if role.is_empty() {
            role = "Puesto".to_string();
        }
        if company.is_empty() {
            warnings.push(format!("No se detectó la empresa del puesto «{role}»."));
        }

        output.push(Experience {
            id: format!("exp-{}", index + 1),
            role,
            company,
            location,
            start: range.start.clone(),
            end: if range.current {
                current_label(language)
            } else {
                range.end.clone()
            },
            current: range.current,
            bullets,
        });
    }

    output
}

/// Experiencia sin fechas: se separa por títulos en mayúsculas y su empresa.
fn parse_experience_without_dates(lines: &[String], warnings: &mut Vec<String>) -> Vec<Experience> {
    warnings.push(
        "No se detectaron fechas en la experiencia. Revisa los periodos de cada puesto."
            .to_string(),
    );

    let cleaned: Vec<String> = lines
        .iter()
        .filter_map(|line| clean_bullet(line))
        .collect();

    if cleaned.is_empty() {
        return Vec::new();
    }

    let starts: Vec<usize> = (0..cleaned.len())
        .filter(|&index| {
            is_uppercase_heading(&cleaned[index])
                && (index == 0 || !is_uppercase_heading(&cleaned[index - 1]))
                && (index == 0
                    || cleaned[index + 1..cleaned.len().min(index + 4)]
                        .iter()
                        .any(|line| is_company_line(line)))
        })
        .collect();

    if starts.is_empty() {
        let header: Vec<String> = cleaned.iter().take(2).cloned().collect();
        let (mut role, company, location) = split_header(&header, ROLE_SEPARATORS);
        if role.is_empty() {
            role = cleaned[0].clone();
        }
        let bullets = cleaned.get(2..).unwrap_or_default().to_vec();

        return vec![Experience {
            id: "exp-1".to_string(),
            role,
            company,
            location,
            start: String::new(),
            end: String::new(),
            current: false,
            bullets,
        }];
    }

    let mut output: Vec<Experience> = Vec::new();

    for (position, start) in starts.iter().enumerate() {
        let end = starts.get(position + 1).copied().unwrap_or(cleaned.len());
        let block = &cleaned[*start..end];

        let mut index = 0;
        let mut role_parts: Vec<String> = Vec::new();
        while index < block.len() && is_uppercase_heading(&block[index]) {
            role_parts.push(block[index].clone());
            index += 1;
        }

        let role = clean_field(&role_parts.join(" "));

        let mut company = String::new();
        let mut location = String::new();
        if index < block.len() && is_company_line(&block[index]) {
            let (name, place) = split_institution(&block[index]);
            company = name;
            location = place;
            index += 1;
        } else if index < block.len() {
            company = clean_field(&block[index]);
            index += 1;
        }

        let raw_bullets: Vec<String> = block[index..]
            .iter()
            .filter_map(|line| clean_bullet(line))
            .collect();
        let bullets = merge_bullet_lines(&raw_bullets);

        output.push(Experience {
            id: format!("exp-{}", position + 1),
            role: if role.is_empty() {
                "Puesto".to_string()
            } else {
                role
            },
            company,
            location,
            start: String::new(),
            end: String::new(),
            current: false,
            bullets,
        });
    }

    output
}

fn parse_education(
    lines: &[String],
    language: &str,
    warnings: &mut Vec<String>,
) -> Vec<Education> {
    if lines.is_empty() {
        return Vec::new();
    }

    let dates: Vec<(usize, DateRange)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| parse_date_range(line).map(|range| (index, range)))
        .collect();

    if dates.is_empty() {
        warnings.push(
            "No se detectaron fechas en la formación. Revisa los periodos académicos.".to_string(),
        );

        return parse_education_without_dates(lines, language);
    }

    let starts: Vec<usize> = dates
        .iter()
        .map(|(date_index, _)| education_header_start(lines, *date_index))
        .collect();

    let mut output: Vec<Education> = Vec::new();

    if let Some(first) = starts.first() {
        if *first > 0 {
            if let Some(education) = build_education(&lines[..*first], None, language, 1) {
                output.push(education);
            }
        }
    }

    for (position, (_date_index, range)) in dates.iter().enumerate() {
        let start = starts[position];
        let end = starts.get(position + 1).copied().unwrap_or(lines.len());

        let mut block: Vec<String> = lines[start..end].to_vec();
        block.retain(|line| parse_date_range(line).is_none());

        if let Some(education) =
            build_education(&block, Some(range), language, output.len() + 1)
        {
            output.push(education);
        }
    }

    output
}

/// Indica si la línea parece el comienzo de una titulación.
fn starts_like_degree(line: &str) -> bool {
    let key = normalize_key(line);
    let prefixes = [
        "grado",
        "master",
        "licenciatura",
        "diplomatura",
        "ingenier",
        "tecnic",
        "titulo",
        "bachiller",
        "fp ",
        "formacion profesional",
        "curso",
        "certificado",
        "doctorado",
        "postgrado",
        "posgrado",
        "mba",
        "degree",
        "bachelor",
        "phd",
        "associate",
    ];

    prefixes.iter().any(|prefix| key.starts_with(prefix))
}

/// Formación sin fechas: separa cada entrada por institución o titulación.
fn parse_education_without_dates(lines: &[String], language: &str) -> Vec<Education> {
    let joined = join_continuations(lines);
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut has_institution = false;
    let mut has_degree = false;

    for line in joined {
        let institution = is_institution_line(&line);
        let degree = starts_like_degree(&line);
        let starts_new = !current.is_empty()
            && ((institution && has_institution) || (degree && has_institution && has_degree));

        if starts_new {
            blocks.push(std::mem::take(&mut current));
            has_institution = false;
            has_degree = false;
        }

        if institution {
            has_institution = true;
        }
        if degree {
            has_degree = true;
        }
        current.push(line);
    }

    if !current.is_empty() {
        blocks.push(current);
    }

    blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| build_education(block, None, language, index + 1))
        .collect()
}

/// Retrocede desde la fecha hasta el principio del título y su institución.
fn education_header_start(lines: &[String], date_index: usize) -> usize {
    let mut start = date_index;
    let mut steps = 0;

    while start > 0 && steps < 4 {
        let previous = &lines[start - 1];
        if is_bullet(previous) || parse_date_range(previous).is_some() {
            break;
        }

        start -= 1;
        steps += 1;

        if is_institution_line(previous) {
            break;
        }
    }

    // «Escuela Profesional de» + «Bartender y Flair, Perú» son una sola línea.
    if start > 0 && ends_with_connector(&lines[start - 1]) {
        start -= 1;
    }

    start
}

fn build_education(
    lines: &[String],
    range: Option<&DateRange>,
    language: &str,
    index: usize,
) -> Option<Education> {
    let cleaned: Vec<String> = lines
        .iter()
        .filter(|line| parse_date_range(line).is_none())
        .filter_map(|line| clean_bullet(line))
        .collect();

    if cleaned.is_empty() && range.is_none() {
        return None;
    }

    let (degree, institution, location, details) = education_fields(&cleaned);

    if degree.is_empty() && institution.is_empty() {
        return None;
    }

    Some(Education {
        id: format!("edu-{index}"),
        degree,
        institution,
        location,
        start: range.map(|value| value.start.clone()).unwrap_or_default(),
        end: range
            .map(|value| {
                if value.current {
                    current_label(language)
                } else {
                    value.end.clone()
                }
            })
            .unwrap_or_default(),
        current: range.is_some_and(|value| value.current),
        details,
    })
}

fn education_fields(lines: &[String]) -> (String, String, String, String) {
    let mut parts: Vec<String> = Vec::new();

    for line in join_continuations(lines) {
        if let Some((left, right)) = split_once_any(&line, STUDIES_SEPARATORS) {
            if !left.is_empty() {
                parts.push(left.to_string());
            }
            if !right.is_empty() {
                parts.push(right.to_string());
            }
        } else if !line.is_empty() {
            parts.push(line);
        }
    }

    let institution_index = parts.iter().position(|part| is_institution_line(part));
    let mut institution = String::new();

    if let Some(index) = institution_index {
        institution = parts.remove(index);
    }

    let mut degree_parts: Vec<String> = Vec::new();
    let mut details_parts: Vec<String> = Vec::new();

    for part in parts {
        let is_status = part.starts_with('-') || part.starts_with('–');
        if !is_status && degree_parts.len() < 2 {
            degree_parts.push(part);
        } else {
            details_parts.push(part);
        }
    }

    if institution.is_empty() && degree_parts.is_empty() {
        if let Some(first) = details_parts.first().cloned() {
            return (clean_field(&first), String::new(), String::new(), String::new());
        }
    }

    let degree = clean_field(&degree_parts.join(" "));
    let details = details_parts
        .iter()
        .map(|part| part.trim_end_matches(|character: char| matches!(character, '-' | '–' | '—' | ' ')))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let (institution, location) = split_institution(&institution);

    (degree, institution, location, details)
}

fn split_institution(value: &str) -> (String, String) {
    if let Some((left, right)) = value.split_once(',') {
        if !left.trim().is_empty() && looks_like_location(right) {
            return (clean_field(left), clean_field(right));
        }
    }

    (clean_field(value), String::new())
}

fn merge_bullet_lines(lines: &[String]) -> Vec<String> {
    let mut output: Vec<String> = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let starts_lowercase = trimmed
            .chars()
            .next()
            .is_some_and(|character| character.is_lowercase());
        let previous_is_open = output.last().is_some_and(|previous: &String| {
            !previous.ends_with(['.', '!', '?', ':', ';'])
        });

        if starts_lowercase && previous_is_open {
            let previous = output.last_mut().expect("viñeta anterior");
            previous.push(' ');
            previous.push_str(trimmed);
        } else {
            output.push(trimmed.to_string());
        }
    }

    output
}

fn parse_skills(lines: &[String]) -> Vec<String> {
    let mut skills: Vec<String> = Vec::new();

    for line in lines {
        let Some(cleaned) = clean_bullet(line) else {
            continue;
        };

        let value = cleaned.split_once(':').map(|(_, rest)| rest).unwrap_or(&cleaned);

        for part in value.split(|character: char| {
            matches!(character, ',' | ';' | '|' | '•' | '·')
        }) {
            let skill = part
                .trim()
                .trim_matches(|character: char| matches!(character, '.' | '-' | '–' | '—'))
                .trim();

            if skill.is_empty() || skill.len() > 60 {
                continue;
            }

            let key = normalize_key(skill);
            if !skills
                .iter()
                .any(|existing| normalize_key(existing) == key)
            {
                skills.push(skill.to_string());
            }
        }
    }

    skills
}

fn split_language_level(value: &str) -> Option<(String, String)> {
    const LEVELS: &[&str] = &[
        "nativo",
        "nativa",
        "bilingue",
        "fluido",
        "fluida",
        "avanzado",
        "avanzada",
        "intermedio",
        "intermedia",
        "basico",
        "basica",
        "elemental",
        "principiante",
        "a1",
        "a2",
        "b1",
        "b2",
        "c1",
        "c2",
    ];

    let words: Vec<&str> = value.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }

    let clean_word = |word: &str| {
        normalize_key(word.trim_matches(|character: char| !character.is_alphanumeric()))
    };

    let last = words.len() - 1;
    if words.len() >= 3 && clean_word(words[last - 1]) == "nivel" {
        return Some((words[..last - 1].join(" "), words[last - 1..].join(" ")));
    }

    if LEVELS.contains(&clean_word(words[last]).as_str()) {
        return Some((words[..last].join(" "), words[last].to_string()));
    }

    None
}

fn parse_languages(lines: &[String]) -> Vec<LanguageItem> {
    let mut languages: Vec<LanguageItem> = Vec::new();

    for line in lines {
        let Some(cleaned) = clean_bullet(line) else {
            continue;
        };

        let (name, level) = if let Some((name, level)) = split_language_level(&cleaned) {
            (name, level)
        } else if let Some((left, right)) =
            split_once_any(&cleaned, &[":", " – ", " — ", " - ", " | "])
        {
            (left.to_string(), right.to_string())
        } else if let (Some(open), Some(close)) = (cleaned.find('('), cleaned.rfind(')')) {
            if close > open {
                (
                    cleaned[..open].trim().to_string(),
                    cleaned[open + 1..close].trim().to_string(),
                )
            } else {
                (cleaned.clone(), String::new())
            }
        } else {
            (cleaned.clone(), String::new())
        };

        if name.is_empty() {
            continue;
        }

        let key = normalize_key(&name);
        if languages
            .iter()
            .any(|existing| normalize_key(&existing.name) == key)
        {
            continue;
        }

        languages.push(LanguageItem {
            id: format!("lang-{}", languages.len() + 1),
            name,
            level,
        });
    }

    languages
}

fn parse_certifications(lines: &[String]) -> Vec<Certification> {
    let mut certifications: Vec<Certification> = Vec::new();

    for line in lines {
        let Some(cleaned) = clean_bullet(line) else {
            continue;
        };

        let (name, issuer) = split_once_any(&cleaned, &[" | ", " – ", " — ", " - "])
            .map(|(left, right)| (left.to_string(), right.to_string()))
            .unwrap_or((cleaned.clone(), String::new()));

        let date = patterns()
            .year
            .find(&cleaned)
            .map(|value| value.as_str().to_string())
            .unwrap_or_default();

        let issuer = issuer
            .replace(&date, "")
            .trim_matches(|character: char| matches!(character, '(' | ')' | ' ' | '-' | '–' | '—'))
            .trim()
            .to_string();

        certifications.push(Certification {
            id: format!("cert-{}", certifications.len() + 1),
            name: if name.is_empty() { cleaned } else { name },
            issuer,
            date,
        });
    }

    certifications
}

fn parse_projects(lines: &[String]) -> Vec<Project> {
    let mut projects: Vec<Project> = Vec::new();
    let mut current: Option<Project> = None;

    for line in lines {
        let Some(cleaned) = clean_bullet(line) else {
            continue;
        };

        if is_bullet(line) {
            if let Some(project) = current.as_mut() {
                if !project.description.is_empty() {
                    project.description.push(' ');
                }
                project.description.push_str(&cleaned);
            } else {
                let url = find_website(&cleaned);
                current = Some(Project {
                    id: "proj-1".to_string(),
                    name: "Proyecto".to_string(),
                    url,
                    description: cleaned,
                });
            }
            continue;
        }

        if let Some(project) = current.take() {
            projects.push(project);
        }

        let url = find_website(&cleaned);
        let name = if url.is_empty() {
            cleaned.clone()
        } else {
            cleaned
                .replace(&url, "")
                .trim_matches(|character: char| matches!(character, '-' | '–' | '—' | '|' | ' '))
                .to_string()
        };

        current = Some(Project {
            id: format!("proj-{}", projects.len() + 1),
            name: if name.is_empty() {
                "Proyecto".to_string()
            } else {
                name
            },
            url,
            description: String::new(),
        });
    }

    if let Some(project) = current {
        projects.push(project);
    }

    projects
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
Ana Pérez García
Desarrolladora Frontend · React y TypeScript
ana.perez@example.com | +34 600 123 456 | Madrid, España
linkedin.com/in/anaperez

Perfil profesional
Desarrolladora frontend con 5 años de experiencia creando interfaces accesibles y rápidas.

Experiencia profesional
Desarrolladora Frontend | Acme Digital
Ene 2021 - Actualidad
- Desarrollé una plataforma con React y TypeScript usada por 20.000 personas.
- Reduje el tiempo de carga un 35% con optimización de bundles.

Desarrolladora Junior | Startup XYZ
Jun 2019 - Dic 2020
- Implementé componentes reutilizables y pruebas con Vitest.

Formación académica
Grado en Ingeniería Informática | Universidad Politécnica de Madrid
2015 - 2019

Habilidades
React, TypeScript, CSS, Node.js, Git, Testing

Idiomas
Español (nativo)
Inglés - B2

Certificaciones
AWS Certified Cloud Practitioner - Amazon Web Services (2023)
"#;

    #[test]
    fn parses_basic_spanish_cv() {
        let (profile, warnings) = parse(SAMPLE);

        assert_eq!(profile.language, "es");
        assert_eq!(profile.contact.full_name, "Ana Pérez García");
        assert_eq!(profile.contact.email, "ana.perez@example.com");
        assert!(profile.contact.phone.contains("600"));
        assert!(profile.contact.linkedin.contains("linkedin.com/in/anaperez"));
        assert_eq!(profile.contact.location, "Madrid, España");
        assert!(profile.summary.contains("5 años"));
        assert_eq!(profile.experience.len(), 2);
        assert_eq!(profile.experience[0].role, "Desarrolladora Frontend");
        assert_eq!(profile.experience[0].company, "Acme Digital");
        assert!(profile.experience[0].current);
        assert_eq!(profile.experience[0].bullets.len(), 2);
        assert_eq!(profile.education.len(), 1);
        assert_eq!(profile.skills.len(), 6);
        assert_eq!(profile.languages.len(), 2);
        assert_eq!(profile.certifications.len(), 1);
        assert!(warnings.is_empty());
    }

    #[test]
    fn detects_english_sections() {
        let (profile, _) = parse(
            "John Smith\nSoftware Engineer\njohn@example.com\n\nSummary\nEngineer with 4 years of experience.\n\nExperience\nEngineer | Acme\n2020 - Present\n- Built APIs.\n\nSkills\nRust, SQL\n",
        );

        assert_eq!(profile.language, "en");
        assert_eq!(profile.contact.full_name, "John Smith");
        assert_eq!(profile.experience.len(), 1);
        assert_eq!(profile.experience[0].end, "Present");
        assert_eq!(profile.skills, vec!["Rust", "SQL"]);
    }

    /// Texto tal y como sale de un CV a dos columnas, con el nombre partido.
    const TWO_COLUMN: &str = "\
BRIAN ARON GOMEZ SEQUEIROS
Perfil Personal
Experiencia en atención al cliente en tiendas de ropa y
asesoramiento en electrónica.
Disponibilidad inmediata.
Experiencia Laboral
ASESOR DE VENTAS Y REPONEDOR DE
ELECTRODOMÉSTICOS
Makro, Perú
Atención al cliente personalizada con asesoramiento
técnico en línea blanca
AUXILIAR DE ALMACÉN Y REPOSICIÓN
(SECTOR TEXTIL)
Oechsle, Perú
Recepción y desembalaje de mercancía.
Idiomas
Español Nativo
Inglés Nivel A2
Contacto
612201773
brian@example.com
Santander, España
Formación
IES Alisal, Santander
Grado Medio en Sistemas
Microinformáticos y Redes
-Actualmente cursando-
Escuela Profesional de
Bartender y Flair, Perú
Bartender Profesional
02/2024 - 08/2024
Aptitudes
Trabajo en equipo
Habilidades
Uso de Excel y Word";

    #[test]
    fn reads_sections_of_a_two_column_cv() {
        let (profile, warnings) = parse(TWO_COLUMN);

        assert_eq!(profile.contact.full_name, "BRIAN ARON GOMEZ SEQUEIROS");
        assert_eq!(profile.contact.email, "brian@example.com");
        assert_eq!(profile.contact.phone, "612201773");
        assert_eq!(profile.contact.location, "Santander, España");
        assert!(profile.summary.starts_with("Experiencia en atención al cliente"));
        assert_eq!(profile.experience.len(), 2);
        assert_eq!(
            profile.experience[0].role,
            "ASESOR DE VENTAS Y REPONEDOR DE ELECTRODOMÉSTICOS"
        );
        assert_eq!(profile.experience[0].company, "Makro");
        assert_eq!(profile.experience[0].location, "Perú");
        assert_eq!(
            profile.experience[0].bullets,
            vec![
                "Atención al cliente personalizada con asesoramiento técnico en línea blanca"
                    .to_string()
            ]
        );
        assert_eq!(profile.experience[1].company, "Oechsle");
        assert_eq!(
            profile.experience[1].role,
            "AUXILIAR DE ALMACÉN Y REPOSICIÓN (SECTOR TEXTIL)"
        );
        assert_eq!(profile.education.len(), 2);
        assert_eq!(profile.education[0].institution, "IES Alisal");
        assert_eq!(profile.education[0].location, "Santander");
        assert_eq!(
            profile.education[0].degree,
            "Grado Medio en Sistemas Microinformáticos y Redes"
        );
        assert_eq!(
            profile.education[1].institution,
            "Escuela Profesional de Bartender y Flair"
        );
        assert_eq!(profile.education[1].degree, "Bartender Profesional");
        assert_eq!(profile.education[1].start, "02/2024");
        assert_eq!(profile.education[1].end, "08/2024");
        assert!(profile.skills.contains(&"Trabajo en equipo".to_string()));
        assert_eq!(profile.languages[0].name, "Español");
        assert_eq!(profile.languages[0].level, "Nativo");
        assert_eq!(profile.languages[1].name, "Inglés");
        assert_eq!(profile.languages[1].level, "Nivel A2");
        assert!(warnings
            .iter()
            .any(|warning| warning.contains("No se detectaron fechas en la experiencia")));
    }

    #[test]
    fn detects_section_titles_by_keyword() {
        let (profile, _) = parse(
            "Ana Pérez García\nana@example.com\n\n\
             Resumen de mi trayectoria\n\
             Desarrolladora frontend con 5 años de experiencia.\n\n\
             Competencias técnicas\n\
             React, SQL\n\n\
             Estudios universitarios\n\
             Grado en Ingeniería Informática | Universidad de Cantabria\n\
             2015 - 2019\n\n\
             Lenguas extranjeras\n\
             Inglés B2\n\n\
             Cursos complementarios\n\
             Scrum Foundation | Scrum Alliance (2022)\n",
        );

        assert!(profile.summary.contains("Desarrolladora frontend"));
        assert_eq!(profile.skills, vec!["React", "SQL"]);
        assert_eq!(profile.education.len(), 1);
        assert_eq!(profile.education[0].institution, "Universidad de Cantabria");
        assert_eq!(profile.languages.len(), 1);
        assert_eq!(profile.languages[0].name, "Inglés");
        assert_eq!(profile.languages[0].level, "B2");
        assert_eq!(profile.certifications.len(), 1);
        assert_eq!(profile.certifications[0].name, "Scrum Foundation");
        assert_eq!(profile.certifications[0].date, "2022");
    }

    #[test]
    fn does_not_confuse_phrases_with_section_titles() {
        let (profile, _) = parse(
            "Ana Pérez\nana@example.com\n\n\
             Perfil profesional\n\
             Experiencia en atención al cliente y ventas.\n\
             Formación en cocina y repostería.\n",
        );

        assert!(profile.summary.contains("Experiencia en atención al cliente"));
        assert!(profile.summary.contains("Formación en cocina"));
        assert!(profile.experience.is_empty());
        assert!(profile.education.is_empty());
    }

    #[test]
    fn splits_multiple_education_entries_without_dates() {
        let (profile, warnings) = parse(
            "Ana Pérez\nana@example.com\n\n\
             Formación\n\
             IES Alisal, Santander\n\
             Grado Medio en Sistemas Microinformáticos y Redes\n\
             Universidad de Cantabria\n\
             Grado en Ingeniería Informática\n",
        );

        assert_eq!(profile.education.len(), 2);
        assert_eq!(profile.education[0].institution, "IES Alisal");
        assert_eq!(profile.education[0].location, "Santander");
        assert_eq!(profile.education[0].degree, "Grado Medio en Sistemas Microinformáticos y Redes");
        assert_eq!(profile.education[1].institution, "Universidad de Cantabria");
        assert_eq!(profile.education[1].degree, "Grado en Ingeniería Informática");
        assert!(warnings
            .iter()
            .any(|warning| warning.contains("No se detectaron fechas en la formación")));
    }
}
