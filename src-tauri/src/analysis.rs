//! Motor de reglas local para la fase 3.
//!
//! Calcula una nota orientativa, un semáforo ATS y sugerencias aplicables sin
//! usar internet ni IA. La nota es una métrica propia y explicable: no es una
//! puntuación oficial de los ATS de las empresas.

use serde::{Deserialize, Serialize};

use crate::models::{CvProfile, SourceSignals};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisReport {
    pub score: u32,
    pub verdict: String,
    pub categories: Vec<CategoryScore>,
    pub ats: Vec<AtsCheck>,
    pub suggestions: Vec<Suggestion>,
    pub stats: CvStats,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryScore {
    pub id: String,
    pub label: String,
    pub score: u32,
    pub weight: u32,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AtsCheck {
    pub id: String,
    pub label: String,
    /// `ok`, `warn` o `unknown`.
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    pub reason: String,
    pub before: String,
    pub after: String,
    /// `high`, `medium` o `low`.
    pub severity: String,
    /// `local` o `ai`.
    pub source: String,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<Patch>,
}

/// Cambio concreto que la interfaz puede aplicar al perfil.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Patch {
    Headline { value: String },
    Summary { value: String },
    ExperienceBullet { id: String, index: usize, value: String },
    OtherLine { id: String, index: usize, value: String },
    /// Reordena las habilidades existentes (nunca añade ni quita ninguna).
    SkillsOrder { items: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CvStats {
    pub words: usize,
    pub estimated_pages: u32,
    pub experience_roles: usize,
    pub bullets: usize,
    pub quantified_bullets: usize,
    pub skills: usize,
    pub sections: usize,
}

pub fn analyze(profile: &CvProfile, signals: &SourceSignals) -> AnalysisReport {
    let mut suggestions: Vec<Suggestion> = Vec::new();

    let bullets: Vec<&str> = profile
        .experience
        .iter()
        .flat_map(|item| item.bullets.iter().map(|bullet| bullet.as_str()))
        .map(str::trim)
        .filter(|bullet| !bullet.is_empty())
        .collect();
    let quantified = bullets
        .iter()
        .filter(|bullet| is_quantified(bullet))
        .count();
    let action_bullets = bullets
        .iter()
        .filter(|bullet| starts_with_action_verb(bullet))
        .count();
    let missing_dates = profile
        .experience
        .iter()
        .filter(|item| {
            !(item.role.trim().is_empty() && item.company.trim().is_empty())
                && (item.start.trim().is_empty() || (!item.current && item.end.trim().is_empty()))
        })
        .count();

    let contact_items = [
        !profile.contact.full_name.trim().is_empty(),
        !profile.contact.email.trim().is_empty(),
        !profile.contact.phone.trim().is_empty(),
        !profile.contact.location.trim().is_empty(),
        !profile.contact.linkedin.trim().is_empty(),
        !profile.contact.website.trim().is_empty(),
    ];
    let contact_present = contact_items.iter().filter(|present| **present).count();

    let section_count = count_sections(profile);
    let has_core_sections = !profile.summary.trim().is_empty()
        && !profile.experience.is_empty()
        && !profile.education.is_empty()
        && !profile.skills.is_empty();
    let words = total_words(profile);
    let estimated_pages = ((words as f32 / 470.0).ceil() as u32).max(1);

    // --- Categorías -------------------------------------------------------

    let contact_score = contact_category(profile, &mut suggestions);
    let structure_score = structure_category(profile, missing_dates, section_count, &mut suggestions);
    let impact_score = impact_category(profile, &bullets, quantified, action_bullets, &mut suggestions);
    let clarity_score = clarity_category(profile, &mut suggestions);
    let keywords_score = keywords_category(profile, &mut suggestions);
    let length_score = length_category(words, &mut suggestions);
    let ats_score = ats_category(profile, signals, missing_dates, has_core_sections);

    let categories = vec![
        CategoryScore {
            id: "ats".to_string(),
            label: "Compatibilidad ATS".to_string(),
            score: ats_score,
            weight: 20,
            summary: ats_summary(ats_score, signals, missing_dates, has_core_sections),
        },
        CategoryScore {
            id: "impact".to_string(),
            label: "Impacto y logros".to_string(),
            score: impact_score,
            weight: 20,
            summary: impact_summary(impact_score, bullets.len(), quantified, action_bullets),
        },
        CategoryScore {
            id: "structure".to_string(),
            label: "Estructura".to_string(),
            score: structure_score,
            weight: 15,
            summary: structure_summary(structure_score, section_count, missing_dates),
        },
        CategoryScore {
            id: "clarity".to_string(),
            label: "Claridad".to_string(),
            score: clarity_score,
            weight: 15,
            summary: clarity_summary(clarity_score),
        },
        CategoryScore {
            id: "keywords".to_string(),
            label: "Palabras clave".to_string(),
            score: keywords_score,
            weight: 10,
            summary: keywords_summary(keywords_score, profile.skills.len()),
        },
        CategoryScore {
            id: "length".to_string(),
            label: "Extensión".to_string(),
            score: length_score,
            weight: 10,
            summary: format!(
                "{} palabras; unas {} página(s) estimadas.",
                words, estimated_pages
            ),
        },
        CategoryScore {
            id: "contact".to_string(),
            label: "Datos de contacto".to_string(),
            score: contact_score,
            weight: 10,
            summary: contact_summary(
                contact_present,
                !profile.contact.full_name.trim().is_empty()
                    && !profile.contact.email.trim().is_empty()
                    && !profile.contact.phone.trim().is_empty(),
            ),
        },
    ];

    let total_weight: u32 = categories.iter().map(|category| category.weight).sum();
    let weighted: u32 = categories
        .iter()
        .map(|category| category.score * category.weight)
        .sum();
    let score = if total_weight > 0 {
        (weighted as f32 / total_weight as f32).round() as u32
    } else {
        0
    };

    let ats = build_ats_checks(
        profile,
        signals,
        missing_dates,
        has_core_sections,
        estimated_pages,
        clarity_score,
    );

    sort_suggestions(&mut suggestions);

    AnalysisReport {
        score,
        verdict: verdict(score).to_string(),
        categories,
        ats,
        suggestions,
        stats: CvStats {
            words,
            estimated_pages,
            experience_roles: profile.experience.len(),
            bullets: bullets.len(),
            quantified_bullets: quantified,
            skills: profile.skills.len(),
            sections: section_count,
        },
    }
}

// ---------------------------------------------------------------------------
// Utilidades de texto
// ---------------------------------------------------------------------------

fn norm(value: &str) -> String {
    let lowered = value.to_lowercase();
    let mut output = String::with_capacity(lowered.len());

    for character in lowered.chars() {
        let mapped = match character {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        };

        if mapped.is_alphanumeric() {
            output.push(mapped);
        } else {
            output.push(' ');
        }
    }

    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_spaces(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn word_count(value: &str) -> usize {
    value.split_whitespace().count()
}

fn is_quantified(bullet: &str) -> bool {
    bullet.chars().any(|character| character.is_ascii_digit())
        || bullet.contains('%')
        || bullet.contains('€')
        || bullet.contains('$')
}

const ACTION_STEMS: &[&str] = &[
    "lider", "dirig", "gestion", "desarroll", "implement", "disen", "coord", "optimiz", "mejor",
    "reduj", "reduc", "aument", "increment", "logr", "impuls", "negoci", "automatiz", "analiz",
    "manten", "mantuv", "supervis", "administr", "atenc", "atend", "resolv", "resol", "planific",
    "organiz", "migr", "moderniz", "constru", "construi", "integr", "capacit", "asesor", "repon",
    "reposic", "almacen", "recib", "prepar", "elabor", "control", "verific", "registr", "apoy",
    "colabor", "particip", "foment", "promov", "present", "expuse", "redact", "traduj", "traduc",
    "ensen", "docen", "form", "cre", "lider", "establec", "consolid", "fortalec", "agiliz",
    "simplific", "estandaric", "digitaliz", "led", "manag", "develop", "design", "built", "creat",
    "improv", "increas", "optimi", "coordinat", "deliver", "achiev", "automat", "analyz", "maint",
    "supervis", "support", "assist", "handl", "resolv", "plan", "organiz", "direct", "driv",
    "launch", "establish", "streamlin", "spearhead", "reduc", "grew", "grow", "boost", "cut",
    "mentor", "partner", "introduc", "rewrit", "rewrot", "refactor", "redesign", "scal",
    "research", "test", "wrote", "author", "coach", "train", "lead", "build", "document",
    "translat", "migrat", "moderniz", "modernis", "integrat", "pioneer", "orchestrat", "own",
    "drove", "facilitat", "standardiz", "standardis", "prioritiz", "prioritis", "transform",
    "accelerat", "strengthen", "expand", "initiat", "champion", "roll", "shipped", "ship",
    "collabor", "collab", "facilitat", "volunteer", "organis", "optimis", "prioritis",
];

fn starts_with_action_verb(bullet: &str) -> bool {
    let normalized = norm(bullet);
    let Some(first) = normalized.split_whitespace().next() else {
        return false;
    };

    ACTION_STEMS
        .iter()
        .any(|stem| first.len() >= 3 && first.starts_with(stem))
}

fn capitalize_first(value: &str) -> String {
    let trimmed = value.trim();
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) if first.is_lowercase() => {
            let mut output: String = first.to_uppercase().collect();
            output.push_str(chars.as_str());
            output
        }
        _ => trimmed.to_string(),
    }
}

fn starts_with_lowercase(value: &str) -> bool {
    value
        .trim()
        .chars()
        .next()
        .is_some_and(|character| character.is_alphabetic() && character.is_lowercase())
}

fn has_first_person(bullet: &str) -> bool {
    let normalized = norm(bullet);
    let words: Vec<&str> = normalized.split_whitespace().collect();
    matches!(
        words.first().copied(),
        Some("yo") | Some("me") | Some("he") | Some("i") | Some("my") | Some("we")
    ) || words.contains(&"yo")
}

fn shorten_summary(summary: &str, max_chars: usize) -> String {
    let cleaned = clean_spaces(summary);
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }

    let mut output = String::new();
    for sentence in split_sentences(&cleaned) {
        let candidate = if output.is_empty() {
            sentence.clone()
        } else {
            format!("{output} {sentence}")
        };

        if candidate.chars().count() > max_chars && !output.is_empty() {
            break;
        }
        output = candidate;
    }

    if output.is_empty() {
        output = cleaned.chars().take(max_chars).collect::<String>();
        if let Some(index) = output.rfind(' ') {
            output.truncate(index);
        }
        output.push('…');
    }

    output
}

fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut current = String::new();

    for character in text.chars() {
        current.push(character);
        if matches!(character, '.' | '!' | '?') {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                sentences.push(trimmed.to_string());
            }
            current.clear();
        }
    }

    let trimmed = current.trim();
    if !trimmed.is_empty() {
        sentences.push(trimmed.to_string());
    }

    sentences
}

fn count_sections(profile: &CvProfile) -> usize {
    [
        !profile.summary.trim().is_empty(),
        !profile.experience.is_empty(),
        !profile.education.is_empty(),
        !profile.skills.is_empty(),
        !profile.languages.is_empty(),
        !profile.certifications.is_empty(),
        !profile.projects.is_empty(),
        profile.other.iter().any(|section| !section.lines.is_empty()),
    ]
    .into_iter()
    .filter(|present| *present)
    .count()
}

fn total_words(profile: &CvProfile) -> usize {
    let mut parts: Vec<String> = vec![
        profile.summary.clone(),
        profile.skills.join(" "),
        profile.contact.headline.clone(),
    ];

    for item in &profile.experience {
        parts.push(format!("{} {} {}", item.role, item.company, item.bullets.join(" ")));
    }
    for item in &profile.education {
        parts.push(format!("{} {} {}", item.degree, item.institution, item.details));
    }
    for item in &profile.languages {
        parts.push(format!("{} {}", item.name, item.level));
    }
    for item in &profile.certifications {
        parts.push(format!("{} {}", item.name, item.issuer));
    }
    for item in &profile.projects {
        parts.push(format!("{} {}", item.name, item.description));
    }
    for section in &profile.other {
        parts.push(section.lines.join(" "));
    }

    parts.iter().map(|part| word_count(part)).sum()
}

// ---------------------------------------------------------------------------
// Puntuaciones por categoría
// ---------------------------------------------------------------------------

fn contact_category(profile: &CvProfile, suggestions: &mut Vec<Suggestion>) -> u32 {
    let mut score = 0;
    let name = !profile.contact.full_name.trim().is_empty();
    let email = !profile.contact.email.trim().is_empty();
    let phone = !profile.contact.phone.trim().is_empty();
    let location = !profile.contact.location.trim().is_empty();
    let linkedin = !profile.contact.linkedin.trim().is_empty();
    let website = !profile.contact.website.trim().is_empty();

    if name {
        score += 25;
    }
    if email {
        score += 25;
    }
    if phone {
        score += 20;
    }
    if location {
        score += 15;
    }
    if linkedin {
        score += 10;
    }
    if website {
        score += 5;
    }

    if profile.contact.headline.trim().is_empty() {
        score = score.min(95);
        suggestions.push(headline_suggestion(profile));
    }

    if !location {
        suggestions.push(Suggestion {
            id: "local-contacto-ubicacion".to_string(),
            title: "Añade tu ubicación".to_string(),
            reason: "Los ATS y los reclutadores suelen filtrar por ciudad o disponibilidad. Indica al menos «Ciudad, País».".to_string(),
            before: String::new(),
            after: String::new(),
            severity: "medium".to_string(),
            source: "local".to_string(),
            category: "contact".to_string(),
            patch: None,
        });
    }

    if !linkedin && !website {
        suggestions.push(Suggestion {
            id: "local-contacto-linkedin".to_string(),
            title: "Añade tu LinkedIn o tu web".to_string(),
            reason: "Un enlace profesional en la cabecera refuerza tu candidatura y muchos ATS lo guardan como dato de contacto.".to_string(),
            before: String::new(),
            after: String::new(),
            severity: "low".to_string(),
            source: "local".to_string(),
            category: "contact".to_string(),
            patch: None,
        });
    }

    score.min(100)
}

fn headline_suggestion(profile: &CvProfile) -> Suggestion {
    let role = profile
        .experience
        .iter()
        .find(|item| !item.role.trim().is_empty())
        .map(|item| clean_spaces(&item.role))
        .unwrap_or_default();
    let skills: Vec<String> = profile
        .skills
        .iter()
        .map(|skill| clean_spaces(skill))
        .filter(|skill| !skill.is_empty())
        .take(3)
        .collect();

    let after = match (role.is_empty(), skills.is_empty()) {
        (false, false) => format!("{role} | {}", skills.join(", ")),
        (false, true) => role,
        (true, false) => skills.join(", "),
        (true, true) => String::new(),
    };

    let (before, after, patch, severity) = if after.is_empty() {
        (
            String::new(),
            String::new(),
            None,
            "medium".to_string(),
        )
    } else {
        (
            clean_spaces(&profile.contact.headline),
            after.clone(),
            Some(Patch::Headline { value: after }),
            "medium".to_string(),
        )
    };

    Suggestion {
        id: "local-contacto-titular".to_string(),
        title: "Añade un titular profesional".to_string(),
        reason: "Debajo del nombre, un titular con tu puesto y tus mejores habilidades ayuda al ATS y al reclutador a ubicarte en segundos.".to_string(),
        before,
        after,
        severity,
        source: "local".to_string(),
        category: "contact".to_string(),
        patch,
    }
}

fn structure_category(
    profile: &CvProfile,
    missing_dates: usize,
    section_count: usize,
    suggestions: &mut Vec<Suggestion>,
) -> u32 {
    let mut score = 0;

    if !profile.summary.trim().is_empty() {
        score += 15;
    } else {
        suggestions.push(Suggestion {
            id: "local-resumen-falta".to_string(),
            title: "Añade un perfil profesional".to_string(),
            reason: "Un párrafo de 2 a 4 líneas al principio resume tu especialidad, años de experiencia y mayor logro. Es lo primero que leen el ATS y el reclutador.".to_string(),
            before: String::new(),
            after: String::new(),
            severity: "high".to_string(),
            source: "local".to_string(),
            category: "summary".to_string(),
            patch: None,
        });
    }

    if !profile.experience.is_empty() {
        score += 25;
        let dated = profile
            .experience
            .iter()
            .filter(|item| {
                item.role.trim().is_empty() && item.company.trim().is_empty()
                    || !(item.start.trim().is_empty()
                        || (!item.current && item.end.trim().is_empty()))
            })
            .count();
        score += ((dated as f32 / profile.experience.len() as f32) * 15.0).round() as u32;

        for item in &profile.experience {
            if item.role.trim().is_empty() && item.company.trim().is_empty() {
                continue;
            }

            let label = if item.role.trim().is_empty() {
                clean_spaces(&item.company)
            } else {
                clean_spaces(&item.role)
            };

            let bullets = item
                .bullets
                .iter()
                .filter(|bullet| !bullet.trim().is_empty())
                .count();

            if bullets == 0 {
                suggestions.push(Suggestion {
                    id: format!("local-experiencia-sin-logros-{}", item.id),
                    title: format!("Añade logros a «{}»", label),
                    reason: "Cada puesto debería tener al menos 2 viñetas con responsabilidades o resultados concretos.".to_string(),
                    before: String::new(),
                    after: String::new(),
                    severity: "medium".to_string(),
                    source: "local".to_string(),
                    category: "experience".to_string(),
                    patch: None,
                });
            }

            if item.company.trim().is_empty() {
                suggestions.push(Suggestion {
                    id: format!("local-experiencia-sin-empresa-{}", item.id),
                    title: format!("Completa la empresa de «{}»", label),
                    reason: "Indica el nombre de la empresa (y la ciudad si aporta contexto). Los ATS suelen extraerlo como campo independiente.".to_string(),
                    before: String::new(),
                    after: String::new(),
                    severity: "medium".to_string(),
                    source: "local".to_string(),
                    category: "experience".to_string(),
                    patch: None,
                });
            }
        }
    }

    if !profile.education.is_empty() {
        score += 15;
        let education_dated = profile.education.iter().any(|item| {
            !item.start.trim().is_empty() || (!item.current && !item.end.trim().is_empty())
        });
        if education_dated {
            score += 5;
        } else {
            suggestions.push(Suggestion {
                id: "local-formacion-sin-fechas".to_string(),
                title: "Añade los años de tu formación".to_string(),
                reason: "Los periodos académicos ayudan al ATS a ordenar tu trayectoria y a comprobar que la titulación está completa.".to_string(),
                before: String::new(),
                after: String::new(),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "education".to_string(),
                patch: None,
            });
        }
    } else {
        suggestions.push(Suggestion {
            id: "local-formacion-falta".to_string(),
            title: "Añade tu formación académica".to_string(),
            reason: "Aunque tengas mucha experiencia, muchos ATS esperan una sección de formación con titulación e institución.".to_string(),
            before: String::new(),
            after: String::new(),
            severity: "high".to_string(),
            source: "local".to_string(),
            category: "education".to_string(),
            patch: None,
        });
    }

    if !profile.skills.is_empty() {
        score += 15;
    }

    if !profile.languages.is_empty() || !profile.certifications.is_empty() || !profile.projects.is_empty()
    {
        score += 5;
    }

    if missing_dates > 0 {
        suggestions.push(Suggestion {
            id: "local-experiencia-sin-fechas".to_string(),
            title: "Añade las fechas de cada puesto".to_string(),
            reason: format!(
                "Hay {} puesto(s) sin periodo. Escribe mes y año de inicio y fin (o «Actualidad») para que el ATS calcule tu experiencia.",
                missing_dates
            ),
            before: String::new(),
            after: String::new(),
            severity: "high".to_string(),
            source: "local".to_string(),
            category: "experience".to_string(),
            patch: None,
        });
    }

    if section_count < 4 && !profile.experience.is_empty() && !profile.skills.is_empty() {
        score = score.min(85);
    }

    score.min(100)
}

fn impact_category(
    profile: &CvProfile,
    bullets: &[&str],
    quantified: usize,
    action_bullets: usize,
    suggestions: &mut Vec<Suggestion>,
) -> u32 {
    if bullets.is_empty() {
        if !profile.experience.is_empty() {
            return 25;
        }
        return 30;
    }

    let total = bullets.len() as f32;
    let quantified_ratio = quantified as f32 / total;
    let action_ratio = action_bullets as f32 / total;

    let roles_with_depth = profile
        .experience
        .iter()
        .filter(|item| {
            item.bullets
                .iter()
                .filter(|bullet| !bullet.trim().is_empty())
                .count()
                >= 2
        })
        .count();
    let depth_ratio = if profile.experience.is_empty() {
        0.0
    } else {
        roles_with_depth as f32 / profile.experience.len() as f32
    };

    let score =
        (quantified_ratio * 55.0 + action_ratio * 25.0 + depth_ratio * 20.0).round() as u32;

    if quantified == 0 {
        suggestions.push(Suggestion {
            id: "local-impacto-sin-cifras".to_string(),
            title: "Añade cifras reales a tus logros".to_string(),
            reason: "Ninguna viñeta incluye números. Los logros con porcentajes, importes, plazos o personas impactadas son más creíbles y suelen puntuar mejor. Añade solo cifras que sean ciertas."
                .to_string(),
            before: String::new(),
            after: String::new(),
            severity: "high".to_string(),
            source: "local".to_string(),
            category: "experience".to_string(),
            patch: None,
        });
    } else if quantified_ratio < 0.3 {
        suggestions.push(Suggestion {
            id: "local-impacto-pocas-cifras".to_string(),
            title: "Cuantifica más viñetas".to_string(),
            reason: format!(
                "Solo {} de {} viñetas tienen cifras. Intenta añadir un resultado medible (real) a las que describan logros importantes.",
                quantified, bullets.len()
            ),
            before: String::new(),
            after: String::new(),
            severity: "medium".to_string(),
            source: "local".to_string(),
            category: "experience".to_string(),
            patch: None,
        });
    }

    if action_ratio < 0.5 {
        suggestions.push(Suggestion {
            id: "local-impacto-verbos".to_string(),
            title: "Empieza las viñetas con un verbo de acción".to_string(),
            reason: "Formas como «Lideré», «Reduje», «Implementé» o «Coordiné» hacen que el logro suene tuyo y directo. Evita «Responsable de…» o «Encargado de…».".to_string(),
            before: String::new(),
            after: String::new(),
            severity: "medium".to_string(),
            source: "local".to_string(),
            category: "experience".to_string(),
            patch: None,
        });
    }

    score.min(100)
}

fn clarity_category(profile: &CvProfile, suggestions: &mut Vec<Suggestion>) -> u32 {
    let mut score: i32 = 100;

    let summary_clean = clean_spaces(&profile.summary);
    let summary_words = word_count(&summary_clean);

    if !summary_clean.is_empty() && summary_words > 110 {
        let shortened = shorten_summary(&summary_clean, 620);
        if shortened != summary_clean {
            score -= 12;
            suggestions.push(Suggestion {
                id: "local-claridad-resumen-largo".to_string(),
                title: "Acorta tu perfil profesional".to_string(),
                reason: "El resumen supera las 110 palabras. Un perfil de 2 a 4 líneas (unas 40-90 palabras) se lee antes y retiene lo esencial."
                    .to_string(),
                before: summary_clean.clone(),
                after: shortened.clone(),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "summary".to_string(),
                patch: Some(Patch::Summary { value: shortened }),
            });
        }
    } else if !summary_clean.is_empty() && summary_words < 15 {
        score -= 8;
    }

    let mut short_bullets = 0;
    let mut first_person = 0;

    for item in &profile.experience {
        for (index, bullet) in item.bullets.iter().enumerate() {
            let cleaned = clean_spaces(bullet);
            if cleaned.is_empty() {
                continue;
            }

            let lower = cleaned.to_lowercase();
            let starts_lowercase = starts_with_lowercase(&cleaned);

            if cleaned != bullet.trim() {
                suggestions.push(Suggestion {
                    id: format!("local-claridad-espacios-{}-{}", item.id, index),
                    title: "Limpia espacios innecesarios".to_string(),
                    reason: "Se han detectado espacios dobles o saltos dentro de la viñeta.".to_string(),
                    before: bullet.trim().to_string(),
                    after: cleaned.clone(),
                    severity: "low".to_string(),
                    source: "local".to_string(),
                    category: "clarity".to_string(),
                    patch: Some(Patch::ExperienceBullet {
                        id: item.id.clone(),
                        index,
                        value: cleaned.clone(),
                    }),
                });
            }

            if starts_lowercase {
                let capitalized = capitalize_first(&cleaned);
                score -= 1;
                suggestions.push(Suggestion {
                    id: format!("local-claridad-mayuscula-{}-{}", item.id, index),
                    title: "Empieza la viñeta con mayúscula".to_string(),
                    reason: "Cada viñeta es una frase independiente; empezar con mayúscula mejora la lectura y la limpieza del texto."
                        .to_string(),
                    before: cleaned.clone(),
                    after: capitalized.clone(),
                    severity: "low".to_string(),
                    source: "local".to_string(),
                    category: "clarity".to_string(),
                    patch: Some(Patch::ExperienceBullet {
                        id: item.id.clone(),
                        index,
                        value: capitalized,
                    }),
                });
            }

            let words = word_count(&cleaned);
            if words > 45 {
                score -= 6;
                suggestions.push(Suggestion {
                    id: format!("local-claridad-viñeta-larga-{}-{}", item.id, index),
                    title: "Acorta una viñeta demasiado larga".to_string(),
                    reason: format!(
                        "Esta viñeta tiene {} palabras. Divide la idea en dos o quédate con el resultado principal: «{}».",
                        words,
                        cleaned.chars().take(90).collect::<String>()
                    ),
                    before: String::new(),
                    after: String::new(),
                    severity: "low".to_string(),
                    source: "local".to_string(),
                    category: "clarity".to_string(),
                    patch: None,
                });
            }

            if words > 0 && words <= 3 {
                short_bullets += 1;
                score -= 3;
            }

            if has_first_person(&cleaned)
                || lower.starts_with("responsable de")
                || lower.starts_with("encargado de")
                || lower.starts_with("encargada de")
            {
                first_person += 1;
            }
        }
    }

    if short_bullets > 0 {
        suggestions.push(Suggestion {
            id: "local-claridad-viñetas-cortas".to_string(),
            title: "Desarrolla las viñetas demasiado breves".to_string(),
            reason: format!(
                "Hay {} viñeta(s) de 3 palabras o menos. Añade contexto o resultado para que aporten información útil.",
                short_bullets
            ),
            before: String::new(),
            after: String::new(),
            severity: "low".to_string(),
            source: "local".to_string(),
            category: "clarity".to_string(),
            patch: None,
        });
    }

    if first_person > 0 {
        score -= 5.min(first_person as i32 * 2);
        suggestions.push(Suggestion {
            id: "local-claridad-tercera-persona".to_string(),
            title: "Escribe los logros sin «yo» ni «responsable de»".to_string(),
            reason: format!(
                "Hay {} viñeta(s) en primera persona o con fórmulas pasivas. Empieza directamente por el verbo: «Lideré…», «Coordiné…».",
                first_person
            ),
            before: String::new(),
            after: String::new(),
            severity: "low".to_string(),
            source: "local".to_string(),
            category: "clarity".to_string(),
            patch: None,
        });
    }

    score.clamp(50, 100) as u32
}

fn keywords_category(profile: &CvProfile, suggestions: &mut Vec<Suggestion>) -> u32 {
    let skill_count = profile.skills.len();
    let skill_points = match skill_count {
        0 => 0,
        1..=2 => 20,
        3..=5 => 40,
        6..=9 => 60,
        _ => 75,
    };

    let mut source_text = format!(
        "{} {}",
        profile.summary,
        profile.contact.headline
    );
    for item in &profile.experience {
        source_text.push(' ');
        source_text.push_str(&item.role);
        source_text.push(' ');
        source_text.push_str(&item.bullets.join(" "));
    }
    for item in &profile.projects {
        source_text.push(' ');
        source_text.push_str(&item.description);
    }
    let source_key = format!(" {} ", norm(&source_text));

    let mut mentioned = 0;
    let mut missing: Vec<String> = Vec::new();
    for skill in &profile.skills {
        let key = norm(skill);
        if key.is_empty() {
            continue;
        }
        if source_key.contains(&format!(" {key} ")) {
            mentioned += 1;
        } else {
            missing.push(clean_spaces(skill));
        }
    }

    let mention_ratio = if skill_count > 0 {
        mentioned as f32 / skill_count as f32
    } else {
        0.0
    };
    let score = (skill_points as f32 + mention_ratio * 25.0).round() as u32;

    if skill_count == 0 {
        suggestions.push(Suggestion {
            id: "local-habilidades-falta".to_string(),
            title: "Añade una sección de habilidades".to_string(),
            reason: "Los ATS buscan palabras clave técnicas y competencias. Incluye herramientas, tecnologías y habilidades que uses de verdad."
                .to_string(),
            before: String::new(),
            after: String::new(),
            severity: "high".to_string(),
            source: "local".to_string(),
            category: "skills".to_string(),
            patch: None,
        });
    } else if skill_count < 6 {
        suggestions.push(Suggestion {
            id: "local-habilidades-pocas".to_string(),
            title: "Amplía tu lista de habilidades".to_string(),
            reason: format!(
                "Solo hay {} habilidad(es). Reúne entre 8 y 12 competencias y herramientas reales que aparezcan en las ofertas que te interesan.",
                skill_count
            ),
            before: String::new(),
            after: String::new(),
            severity: "medium".to_string(),
            source: "local".to_string(),
            category: "skills".to_string(),
            patch: None,
        });
    }

    if skill_count > 0 && !missing.is_empty() && mention_ratio < 0.6 {
        let examples: Vec<String> = missing.iter().take(3).cloned().collect();
        suggestions.push(Suggestion {
            id: "local-habilidades-sin-contexto".to_string(),
            title: "Conecta tus habilidades con tu experiencia".to_string(),
            reason: format!(
                "Estas habilidades no aparecen en tu resumen ni en tus logros: {}. Menciónalas en una viñeta o en el perfil si las has usado de verdad.",
                examples.join(", ")
            ),
            before: String::new(),
            after: String::new(),
            severity: "low".to_string(),
            source: "local".to_string(),
            category: "keywords".to_string(),
            patch: None,
        });
    }

    score.min(100)
}

fn length_category(words: usize, suggestions: &mut Vec<Suggestion>) -> u32 {
    match words {
        0 => 0,
        1..=149 => {
            suggestions.push(Suggestion {
                id: "local-extension-corto".to_string(),
                title: "Tu CV se queda corto".to_string(),
                reason: format!(
                    "Solo hay {} palabras. Desarrolla tu perfil, tus logros y tus habilidades; un CV de una página suele tener entre 300 y 600 palabras.",
                    words
                ),
                before: String::new(),
                after: String::new(),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "format".to_string(),
                patch: None,
            });
            40
        }
        150..=299 => {
            suggestions.push(Suggestion {
                id: "local-extension-breve".to_string(),
                title: "Puedes aportar más detalle".to_string(),
                reason: format!(
                    "Hay {} palabras. Si tienes más experiencia real, añade logros y resultados hasta acercarte a una página completa.",
                    words
                ),
                before: String::new(),
                after: String::new(),
                severity: "low".to_string(),
                source: "local".to_string(),
                category: "format".to_string(),
                patch: None,
            });
            80
        }
        300..=850 => 100,
        851..=1000 => 80,
        _ => {
            suggestions.push(Suggestion {
                id: "local-extension-largo".to_string(),
                title: "Condensa el CV para no pasar de 2 páginas".to_string(),
                reason: format!(
                    "Hay {} palabras y puede superar las 2 páginas. Prioriza lo relevante para el puesto, recorta tareas repetidas y deja los logros más recientes.",
                    words
                ),
                before: String::new(),
                after: String::new(),
                severity: "medium".to_string(),
                source: "local".to_string(),
                category: "format".to_string(),
                patch: None,
            });
            60
        }
    }
}

fn ats_category(
    profile: &CvProfile,
    signals: &SourceSignals,
    missing_dates: usize,
    has_core_sections: bool,
) -> u32 {
    let mut score: i32 = 100;

    if signals.known {
        if signals.two_columns {
            score -= 25;
        }
        if signals.has_tables {
            score -= 20;
        }
        if signals.has_images {
            score -= 15;
        }
    }

    if missing_dates > 0 {
        score -= 12;
    }
    if !has_core_sections {
        score -= 15;
    }
    if profile.contact.email.trim().is_empty() {
        score -= 10;
    }
    if profile.contact.phone.trim().is_empty() {
        score -= 8;
    }
    if profile.contact.full_name.trim().is_empty() {
        score -= 10;
    }

    score.clamp(0, 100) as u32
}

fn build_ats_checks(
    profile: &CvProfile,
    signals: &SourceSignals,
    missing_dates: usize,
    has_core_sections: bool,
    estimated_pages: u32,
    clarity_score: u32,
) -> Vec<AtsCheck> {
    let mut checks: Vec<AtsCheck> = Vec::new();

    let signal_check = |id: &str,
                        label: &str,
                        flag: Option<bool>,
                        ok_text: &str,
                        warn_text: &str|
     -> AtsCheck {
        match flag {
            None => AtsCheck {
                id: id.to_string(),
                label: label.to_string(),
                status: "unknown".to_string(),
                detail: "Vuelve a subir el archivo para inspeccionar su diseño original.".to_string(),
            },
            Some(false) => AtsCheck {
                id: id.to_string(),
                label: label.to_string(),
                status: "ok".to_string(),
                detail: ok_text.to_string(),
            },
            Some(true) => AtsCheck {
                id: id.to_string(),
                label: label.to_string(),
                status: "warn".to_string(),
                detail: warn_text.to_string(),
            },
        }
    };

    let known = signals.known;
    checks.push(signal_check(
        "columnas",
        "Columnas",
        known.then_some(signals.two_columns),
        "Una sola columna de texto.",
        "El archivo original usa dos columnas; algunos ATS mezclan su contenido. El CV que exportas ya va en una sola columna.",
    ));
    checks.push(signal_check(
        "tablas",
        "Tablas",
        known.then_some(signals.has_tables),
        "Sin tablas detectadas.",
        "El archivo original contiene tablas; algunos ATS leen mal las celdas. El CV que exportas no usa tablas.",
    ));
    checks.push(signal_check(
        "imagenes",
        "Imágenes y fotos",
        known.then_some(signals.has_images),
        "Sin imágenes detectadas.",
        "El archivo original incluye imágenes o fotos; los ATS no las leen. El CV que exportas es solo texto.",
    ));

    checks.push(AtsCheck {
        id: "formato".to_string(),
        label: "Formato de exportación".to_string(),
        status: "ok".to_string(),
        detail: "El CV exportado es texto real, en una columna, sin tablas ni imágenes.".to_string(),
    });

    checks.push(AtsCheck {
        id: "titulos".to_string(),
        label: "Títulos de sección".to_string(),
        status: if has_core_sections { "ok" } else { "warn" }.to_string(),
        detail: if has_core_sections {
            "Se detectan las secciones clave con títulos estándar.".to_string()
        } else {
            "Faltan una o más secciones clave (perfil, experiencia, formación o habilidades).".to_string()
        },
    });

    let dated = profile
        .experience
        .iter()
        .all(|item| item.start.trim().is_empty() && item.company.trim().is_empty() || !item.start.trim().is_empty());
    checks.push(AtsCheck {
        id: "fechas".to_string(),
        label: "Fechas".to_string(),
        status: if missing_dates == 0 && dated { "ok" } else { "warn" }.to_string(),
        detail: if missing_dates == 0 && dated {
            "Los puestos tienen periodo de inicio y fin.".to_string()
        } else {
            format!("Hay {} puesto(s) sin fechas completas; el ATS no puede calcular tu experiencia.", missing_dates)
        },
    });

    let contact_ok = !profile.contact.full_name.trim().is_empty()
        && !profile.contact.email.trim().is_empty()
        && !profile.contact.phone.trim().is_empty();
    checks.push(AtsCheck {
        id: "contacto".to_string(),
        label: "Datos de contacto".to_string(),
        status: if contact_ok { "ok" } else { "warn" }.to_string(),
        detail: if contact_ok {
            "Nombre, email y teléfono presentes en texto.".to_string()
        } else {
            "Falta el nombre, el email o el teléfono; los ATS los necesitan para contactar.".to_string()
        },
    });

    checks.push(AtsCheck {
        id: "extension".to_string(),
        label: "Extensión".to_string(),
        status: if estimated_pages <= 2 { "ok" } else { "warn" }.to_string(),
        detail: if estimated_pages <= 2 {
            format!("Unas {} página(s) estimadas (máximo recomendado: 2).", estimated_pages)
        } else {
            format!("Unas {} páginas estimadas; intenta no pasar de 2.", estimated_pages)
        },
    });

    checks.push(AtsCheck {
        id: "legibilidad".to_string(),
        label: "Legibilidad".to_string(),
        status: if clarity_score >= 70 { "ok" } else { "warn" }.to_string(),
        detail: if clarity_score >= 70 {
            "Frases claras y viñetas con una longitud razonable.".to_string()
        } else {
            "Hay viñetas demasiado largas, frases muy breves o primera persona. Revisa las sugerencias de claridad.".to_string()
        },
    });

    checks
}

fn ats_summary(score: u32, signals: &SourceSignals, missing_dates: usize, has_core_sections: bool) -> String {
    let mut issues: Vec<String> = Vec::new();
    if signals.known {
        if signals.two_columns {
            issues.push("dos columnas en el original".to_string());
        }
        if signals.has_tables {
            issues.push("tablas en el original".to_string());
        }
        if signals.has_images {
            issues.push("imágenes en el original".to_string());
        }
    }
    if missing_dates > 0 {
        issues.push("faltan fechas en la experiencia".to_string());
    }
    if !has_core_sections {
        issues.push("faltan secciones clave".to_string());
    }

    if score >= 85 {
        "Buen formato para ATS; el archivo exportado es limpio y legible.".to_string()
    } else if issues.is_empty() {
        "Revisa el formato y completa los datos que faltan.".to_string()
    } else {
        format!("Aspectos a revisar: {}.", issues.join(", "))
    }
}

fn impact_summary(score: u32, bullets: usize, quantified: usize, action_bullets: usize) -> String {
    if bullets == 0 {
        return "Sin viñetas de logros: añade resultados concretos en cada puesto.".to_string();
    }
    let base = format!(
        "{} viñeta(s); {} con cifras y {} empiezan por verbo de acción.",
        bullets, quantified, action_bullets
    );
    if score >= 75 {
        base
    } else {
        format!("{base} Cuantifica y usa verbos de acción.")
    }
}

fn structure_summary(score: u32, sections: usize, missing_dates: usize) -> String {
    if missing_dates > 0 {
        format!("{} secciones detectadas; faltan fechas en {} puesto(s).", sections, missing_dates)
    } else if score >= 80 {
        format!("{} secciones bien organizadas y con fechas.", sections)
    } else {
        format!("{} secciones detectadas; completa las secciones clave.", sections)
    }
}

fn clarity_summary(score: u32) -> String {
    if score >= 85 {
        "Frases claras y con longitud adecuada.".to_string()
    } else if score >= 70 {
        "Legible, con algún punto por pulir.".to_string()
    } else {
        "Hay viñetas o párrafos que conviene acortar o reescribir.".to_string()
    }
}

fn keywords_summary(score: u32, skills: usize) -> String {
    if skills == 0 {
        "Sin habilidades declaradas.".to_string()
    } else if score >= 75 {
        format!("{} habilidades y buena parte aparecen también en tu experiencia.", skills)
    } else {
        format!("{} habilidades; algunas no aparecen en tu resumen ni en tus logros.", skills)
    }
}

fn contact_summary(present: usize, has_core: bool) -> String {
    if present == 6 {
        "Todos los datos de contacto están completos.".to_string()
    } else if !has_core {
        "Faltan datos de contacto importantes (nombre, email o teléfono).".to_string()
    } else if present >= 4 {
        "Datos de contacto suficientes; puedes añadir un enlace profesional.".to_string()
    } else {
        "Faltan datos de contacto importantes (email, teléfono o ubicación).".to_string()
    }
}

fn verdict(score: u32) -> &'static str {
    match score {
        85..=100 => "Excelente",
        70..=84 => "Bueno",
        55..=69 => "Mejorable",
        _ => "Débil",
    }
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

fn sort_suggestions(suggestions: &mut [Suggestion]) {
    suggestions.sort_by_key(|suggestion| severity_rank(&suggestion.severity));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        Certification, Contact, Education, Experience, ExtraSection, LanguageItem, Project,
    };

    fn sample() -> CvProfile {
        CvProfile {
            language: "es".to_string(),
            contact: Contact {
                full_name: "Lucía Fernández García".to_string(),
                headline: "Desarrolladora Frontend · React y TypeScript".to_string(),
                email: "lucia.fernandez@example.com".to_string(),
                phone: "+34 612 345 678".to_string(),
                location: "Madrid, España".to_string(),
                linkedin: "https://www.linkedin.com/in/lucia-fernandez".to_string(),
                website: "https://github.com/luciafernandez".to_string(),
            },
            summary: "Desarrolladora frontend con 6 años de experiencia creando interfaces accesibles y rápidas. He liderado migraciones de aplicaciones legacy y mejoras de rendimiento.".to_string(),
            experience: vec![Experience {
                id: "exp-1".to_string(),
                role: "Desarrolladora Frontend Senior".to_string(),
                company: "Acme Digital".to_string(),
                location: "Madrid".to_string(),
                start: "Ene 2022".to_string(),
                end: "Actualidad".to_string(),
                current: true,
                bullets: vec![
                    "Lideré la migración a React y TypeScript, reduciendo los errores en producción un 38%.".to_string(),
                    "Optimicé el tiempo de carga inicial un 42% con code splitting y caché.".to_string(),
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
                "React".to_string(),
                "TypeScript".to_string(),
                "Accesibilidad web".to_string(),
                "CSS".to_string(),
                "Testing".to_string(),
                "Git".to_string(),
            ],
            languages: vec![LanguageItem {
                id: "lang-1".to_string(),
                name: "Inglés".to_string(),
                level: "B2".to_string(),
            }],
            certifications: vec![],
            projects: vec![Project {
                id: "proj-1".to_string(),
                name: "CV ATS Studio".to_string(),
                url: "https://github.com/luciafernandez/cv-ats-studio".to_string(),
                description: "Aplicación de escritorio para analizar y adaptar currículums.".to_string(),
            }],
            other: vec![],
        }
    }

    #[test]
    fn scores_a_complete_cv_high() {
        let report = analyze(&sample(), &SourceSignals::default());

        assert!(report.score >= 80, "nota: {}", report.score);
        assert_eq!(report.verdict, "Excelente");
        assert_eq!(report.categories.len(), 7);
        assert!(report.categories.iter().all(|category| category.score <= 100));
        assert_eq!(report.stats.experience_roles, 1);
        assert_eq!(report.stats.bullets, 2);
        assert_eq!(report.stats.quantified_bullets, 2);
    }

    #[test]
    fn flags_two_column_source_but_keeps_export_clean() {
        let signals = SourceSignals {
            known: true,
            two_columns: true,
            has_tables: false,
            has_images: false,
        };
        let report = analyze(&sample(), &signals);

        let ats = report
            .categories
            .iter()
            .find(|category| category.id == "ats")
            .unwrap();
        assert_eq!(ats.score, 75);

        let columns = report.ats.iter().find(|check| check.id == "columnas").unwrap();
        assert_eq!(columns.status, "warn");
        let format = report.ats.iter().find(|check| check.id == "formato").unwrap();
        assert_eq!(format.status, "ok");
    }

    #[test]
    fn empty_profile_scores_low_and_suggests_key_sections() {
        let report = analyze(&CvProfile::default(), &SourceSignals::default());

        assert!(report.score < 40, "nota: {}", report.score);
        assert!(report
            .suggestions
            .iter()
            .any(|suggestion| suggestion.title.contains("perfil profesional")));
        assert!(report
            .suggestions
            .iter()
            .any(|suggestion| suggestion.title.contains("habilidades")));
    }

    #[test]
    fn generates_applicable_patches_without_inventing_data() {
        let mut profile = sample();
        profile.summary = "  Desarrolladora   frontend con experiencia. ".to_string();
        profile.experience[0].bullets = vec![
            "  lideré la migración a React, reduciendo errores un 38%. ".to_string(),
            "Coordine al equipo de diseño.".to_string(),
        ];
        profile.contact.headline = String::new();

        let report = analyze(&profile, &SourceSignals::default());

        let headline = report
            .suggestions
            .iter()
            .find(|suggestion| suggestion.id == "local-contacto-titular")
            .expect("sugerencia de titular");
        match &headline.patch {
            Some(Patch::Headline { value }) => {
                assert_eq!(value, "Desarrolladora Frontend Senior | React, TypeScript, Accesibilidad web");
            }
            other => panic!("parche inesperado: {other:?}"),
        }

        let capital = report
            .suggestions
            .iter()
            .find(|suggestion| suggestion.title == "Empieza la viñeta con mayúscula")
            .expect("sugerencia de mayúscula");
        match &capital.patch {
            Some(Patch::ExperienceBullet { id, index, value }) => {
                assert_eq!(id, "exp-1");
                assert_eq!(*index, 0);
                assert!(value.starts_with("Lideré la migración"));
                assert!(!value.contains("  "));
            }
            other => panic!("parche inesperado: {other:?}"),
        }

        // Las sugerencias que serían inventar datos no llevan parche aplicable.
        for suggestion in &report.suggestions {
            if let Some(Patch::Summary { value }) | Some(Patch::Headline { value }) = &suggestion.patch {
                assert!(!value.trim().is_empty());
            }
        }
    }

    #[test]
    fn shortens_an_overlong_summary() {
        let mut profile = sample();
        profile.summary = "Desarrolladora frontend con amplia experiencia en React y TypeScript. \
            He liderado equipos de hasta ocho personas y proyectos internacionales para clientes de banca y comercio electrónico. \
            Me especializo en accesibilidad, rendimiento y diseño de sistemas de componentes reutilizables. \
            Además colaboro con producto y diseño para priorizar el impacto en las personas usuarias. \
            Busco un nuevo reto profesional donde seguir creciendo y aportando valor medible al negocio. \
            Disponibilidad para viajar y trabajar en remoto. \
            Tengo experiencia mentorizando perfiles junior y documentando decisiones técnicas. \
            También he impartido formación interna sobre buenas prácticas de desarrollo y pruebas automatizadas. \
            Me considero una persona organizada, comunicativa y orientada a resultados, acostumbrada a trabajar con metodologías ágiles y equipos distribuidos."
            .to_string();

        let report = analyze(&profile, &SourceSignals::default());
        let suggestion = report
            .suggestions
            .iter()
            .find(|suggestion| suggestion.id == "local-claridad-resumen-largo")
            .expect("sugerencia de resumen largo");

        match &suggestion.patch {
            Some(Patch::Summary { value }) => {
                assert!(value.chars().count() < profile.summary.chars().count());
                assert!(profile.summary.starts_with(value.as_str()));
            }
            other => panic!("parche inesperado: {other:?}"),
        }
    }

    #[test]
    fn flags_missing_dates_and_advice_without_patch() {
        let mut profile = sample();
        profile.experience[0].start = String::new();
        profile.experience[0].end = String::new();
        profile.experience[0].current = false;

        let report = analyze(&profile, &SourceSignals::default());
        let dates = report.ats.iter().find(|check| check.id == "fechas").unwrap();
        assert_eq!(dates.status, "warn");

        let suggestion = report
            .suggestions
            .iter()
            .find(|suggestion| suggestion.id == "local-experiencia-sin-fechas")
            .expect("sugerencia de fechas");
        assert!(suggestion.patch.is_none());
    }

    fn english_sample() -> CvProfile {
        CvProfile {
            language: "en".to_string(),
            contact: Contact {
                full_name: "Alex Morgan".to_string(),
                headline: "Senior Frontend Engineer · React & TypeScript".to_string(),
                email: "alex.morgan@example.com".to_string(),
                phone: "+1 415 555 0134".to_string(),
                location: "Austin, TX, USA".to_string(),
                linkedin: "https://www.linkedin.com/in/alexmorgan".to_string(),
                website: "https://github.com/alexmorgan".to_string(),
            },
            summary: "Senior frontend engineer with 6 years of experience building accessible, fast and maintainable web applications. Specialized in React, TypeScript and component design systems. Led legacy application migrations and web performance improvements across product teams.".to_string(),
            experience: vec![
                Experience {
                    id: "exp-1".to_string(),
                    role: "Senior Frontend Engineer".to_string(),
                    company: "Acme Digital".to_string(),
                    location: "Austin, TX".to_string(),
                    start: "Jan 2022".to_string(),
                    end: "Present".to_string(),
                    current: true,
                    bullets: vec![
                        "Led the migration of a legacy application to React and TypeScript, reducing production errors by 38%.".to_string(),
                        "Improved initial load time by 42% through code splitting, lazy loading and resource caching.".to_string(),
                        "Built an accessible component system (WCAG 2.1 AA) reused by four product teams.".to_string(),
                        "Mentored three junior engineers and established code review guidelines.".to_string(),
                    ],
                },
                Experience {
                    id: "exp-2".to_string(),
                    role: "Frontend Engineer".to_string(),
                    company: "Startup XYZ".to_string(),
                    location: "Denver, CO".to_string(),
                    start: "Jun 2019".to_string(),
                    end: "Dec 2021".to_string(),
                    current: false,
                    bullets: vec![
                        "Developed an analytics dashboard with React, TypeScript and D3.js for more than 15,000 users.".to_string(),
                        "Implemented automated testing with Vitest and Testing Library, raising coverage to 85%.".to_string(),
                        "Collaborated with design and product to define the interface and onboarding flow.".to_string(),
                    ],
                },
            ],
            education: vec![Education {
                id: "edu-1".to_string(),
                degree: "B.S. in Computer Science".to_string(),
                institution: "University of Texas at Austin".to_string(),
                location: "Austin, TX".to_string(),
                start: "2015".to_string(),
                end: "2019".to_string(),
                current: false,
                details: "Focus on software engineering. Capstone project on web accessibility.".to_string(),
            }],
            skills: vec![
                "React".to_string(),
                "TypeScript".to_string(),
                "Next.js".to_string(),
                "Tailwind CSS".to_string(),
                "Vitest".to_string(),
                "Docker".to_string(),
                "AWS".to_string(),
                "Accessibility (WCAG)".to_string(),
            ],
            languages: vec![
                LanguageItem {
                    id: "lang-1".to_string(),
                    name: "English".to_string(),
                    level: "Native".to_string(),
                },
                LanguageItem {
                    id: "lang-2".to_string(),
                    name: "Spanish".to_string(),
                    level: "B1".to_string(),
                },
            ],
            certifications: vec![Certification {
                id: "cert-1".to_string(),
                name: "AWS Certified Cloud Practitioner".to_string(),
                issuer: "Amazon Web Services".to_string(),
                date: "2023".to_string(),
            }],
            projects: vec![Project {
                id: "proj-1".to_string(),
                name: "CV ATS Studio".to_string(),
                url: "https://github.com/alexmorgan/cv-ats-studio".to_string(),
                description: "Desktop application to analyze and tailor resumes to job offers, built with Rust, Tauri and React.".to_string(),
            }],
            other: vec![],
        }
    }

    #[test]
    fn flags_tables_and_images_in_the_original_layout() {
        let signals = SourceSignals {
            known: true,
            two_columns: false,
            has_tables: true,
            has_images: true,
        };
        let report = analyze(&sample(), &signals);

        let ats = report
            .categories
            .iter()
            .find(|category| category.id == "ats")
            .unwrap();
        assert_eq!(ats.score, 65, "100 - 20 tablas - 15 imágenes");

        let tables = report.ats.iter().find(|check| check.id == "tablas").unwrap();
        assert_eq!(tables.status, "warn");
        let images = report
            .ats
            .iter()
            .find(|check| check.id == "imagenes")
            .unwrap();
        assert_eq!(images.status, "warn");
        let columns = report
            .ats
            .iter()
            .find(|check| check.id == "columnas")
            .unwrap();
        assert_eq!(columns.status, "ok");
        assert!(ats.summary.contains("tablas"));
        assert!(ats.summary.contains("imágenes"));
    }

    #[test]
    fn marks_layout_checks_unknown_without_source_signals() {
        let report = analyze(&sample(), &SourceSignals::default());

        for id in ["columnas", "tablas", "imagenes"] {
            let check = report.ats.iter().find(|check| check.id == id).unwrap();
            assert_eq!(check.status, "unknown", "comprobación {id}");
            assert!(check.detail.contains("Vuelve a subir el archivo"));
        }

        let ats = report
            .categories
            .iter()
            .find(|category| category.id == "ats")
            .unwrap();
        assert_eq!(ats.score, 100);
        let format = report.ats.iter().find(|check| check.id == "formato").unwrap();
        assert_eq!(format.status, "ok");
    }

    #[test]
    fn flags_incomplete_contact_details() {
        let mut profile = sample();
        profile.contact.email = String::new();
        profile.contact.phone = "   ".to_string();

        let report = analyze(&profile, &SourceSignals::default());

        let contact = report.ats.iter().find(|check| check.id == "contacto").unwrap();
        assert_eq!(contact.status, "warn");
        assert!(contact.detail.contains("email"));

        let ats = report
            .categories
            .iter()
            .find(|category| category.id == "ats")
            .unwrap();
        assert_eq!(ats.score, 82, "100 - 10 email - 8 teléfono");

        let contact_category = report
            .categories
            .iter()
            .find(|category| category.id == "contact")
            .unwrap();
        assert_eq!(contact_category.score, 55, "25 nombre + 15 ubicación + 10 LinkedIn + 5 web");
        assert!(contact_category.summary.contains("Faltan datos de contacto"));
    }

    #[test]
    fn flags_an_overlong_cv() {
        let mut profile = sample();
        let long_line = vec!["experiencia relevante en producto digital".to_string(); 120].join(" ");
        profile.other.push(ExtraSection {
            id: "extra-1".to_string(),
            title: "Formación complementaria".to_string(),
            lines: vec![long_line.clone(), long_line],
        });

        let report = analyze(&profile, &SourceSignals::default());

        let extension = report
            .ats
            .iter()
            .find(|check| check.id == "extension")
            .unwrap();
        assert_eq!(extension.status, "warn");
        assert!(extension.detail.contains("intenta no pasar de 2"));
        assert!(report.stats.estimated_pages > 2);

        let length = report
            .categories
            .iter()
            .find(|category| category.id == "length")
            .unwrap();
        assert_eq!(length.score, 60);
        assert!(report
            .suggestions
            .iter()
            .any(|suggestion| suggestion.id == "local-extension-largo"));
    }

    #[test]
    fn scores_an_english_cv_with_action_verbs_and_numbers() {
        let report = analyze(&english_sample(), &SourceSignals::default());

        assert!(report.score >= 85, "nota: {} ({:?})", report.score, report.categories);
        assert_eq!(report.verdict, "Excelente");
        assert_eq!(report.stats.experience_roles, 2);
        assert_eq!(report.stats.bullets, 7);
        assert_eq!(report.stats.quantified_bullets, 5);

        let impact = report
            .categories
            .iter()
            .find(|category| category.id == "impact")
            .unwrap();
        assert!(
            impact.summary.contains("7 empiezan por verbo de acción"),
            "resumen: {}",
            impact.summary
        );
        assert!(!report
            .suggestions
            .iter()
            .any(|suggestion| suggestion.category == "clarity" && suggestion.severity == "medium"));
    }
}
