//! Integración con Gemini para la mejora del CV (fase 3).
//!
//! La clave de API se guarda en el Administrador de credenciales de Windows
//! (`keyring`), nunca en el proyecto ni en el borrador. Las sugerencias que
//! devuelve el modelo se validan contra el perfil: solo llevan parche
//! aplicable si el destino existe de verdad, y nunca se inventan datos.

use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde_json::{json, Value};

use crate::analysis::{Patch, Suggestion};
use crate::error::CvError;
use crate::models::CvProfile;
use crate::offers::{AiOffer, JobOffer, MatchReport};

pub const PROVIDER: &str = "gemini";
pub const MODEL: &str = "gemini-3.5-flash-lite";

const KEYRING_SERVICE: &str = "cv-ats-studio";
const KEYRING_ACCOUNT: &str = "gemini-api-key";
const ENDPOINT_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const MAX_SUGGESTIONS: usize = 10;

fn endpoint() -> String {
    format!("{ENDPOINT_BASE}/{MODEL}:generateContent")
}

// ---------------------------------------------------------------------------
// Clave de API en el Administrador de credenciales de Windows
// ---------------------------------------------------------------------------

fn key_entry() -> Result<keyring::Entry, CvError> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).map_err(|error| {
        CvError::new(
            "AI_KEY_SAVE_ERROR",
            format!(
                "No se pudo acceder al Administrador de credenciales de Windows: {error}"
            ),
        )
    })
}

/// Indica si hay una clave guardada. Nunca devuelve la clave.
pub fn has_key() -> bool {
    matches!(load_key(), Ok(Some(_)))
}

/// Devuelve la clave guardada, si existe.
pub fn load_key() -> Result<Option<String>, CvError> {
    let entry = key_entry()?;

    match entry.get_password() {
        Ok(password) => {
            let trimmed = password.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(CvError::new(
            "AI_KEY_READ_ERROR",
            format!(
                "No se pudo leer la clave desde el Administrador de credenciales de Windows: {error}"
            ),
        )),
    }
}

/// Guarda la clave en el Administrador de credenciales de Windows.
pub fn save_key(key: &str) -> Result<(), CvError> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err(CvError::new(
            "AI_KEY_EMPTY",
            "Pega una clave de API antes de guardar.",
        ));
    }

    let entry = key_entry()?;
    entry.set_password(trimmed).map_err(|error| {
        CvError::new(
            "AI_KEY_SAVE_ERROR",
            format!(
                "No se pudo guardar la clave en el Administrador de credenciales de Windows: {error}"
            ),
        )
    })
}

/// Borra la clave guardada. Si no había ninguna, no es un error.
pub fn delete_key() -> Result<(), CvError> {
    let entry = key_entry()?;

    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(CvError::new(
            "AI_KEY_DELETE_ERROR",
            format!(
                "No se pudo borrar la clave del Administrador de credenciales de Windows: {error}"
            ),
        )),
    }
}

// ---------------------------------------------------------------------------
// Petición a Gemini
// ---------------------------------------------------------------------------

fn system_instruction() -> &'static str {
    "Eres un asesor experto en currículums y en sistemas ATS (seguimiento de candidaturas). \
Recibirás un CV en JSON. Tu tarea es proponer mejoras concretas sin inventar nada.\n\
Reglas obligatorias:\n\
1. NUNCA inventes experiencia, empresas, puestos, fechas, cifras, porcentajes, importes, \
titulaciones, cursos, idiomas ni habilidades que no aparezcan ya en el CV. Si falta un dato \
(fechas, cifras, empresa, formación…), propón un consejo para que la persona lo complete; \
no lo rellenes tú.\n\
2. Escribe title, reason y category en español. El texto de «after» debe estar en el mismo \
idioma que el CV (campo «idioma») y conservar el tono profesional.\n\
3. Cada sugerencia debe indicar su destino en «target»: {\"type\": \"headline\"} para el titular \
profesional; {\"type\": \"summary\"} para el perfil profesional; {\"type\": \"experienceBullet\", \
\"id\": \"<id de la experiencia>\", \"index\": <índice de la viñeta>} para una viñeta concreta; \
{\"type\": \"otherLine\", \"id\": \"<id de la sección>\", \"index\": <índice de la línea>} para \
una línea de una sección adicional; o {\"type\": \"advice\"} para consejos que la persona debe \
completar a mano.\n\
4. En «before» copia el texto actual del destino (vacío si no existe o si es un consejo). \
En «after» escribe el texto completo propuesto (vacío si es un consejo). No cambies el \
significado ni añadas datos nuevos al reescribir.\n\
5. Cuando reescribas, prioriza logros medibles reales ya presentes, verbos de acción, \
claridad y palabras clave del sector que ya estén en el CV.\n\
6. «category» debe ser una de: summary, experience, clarity, keywords, skills, contact, \
format, structure, education.\n\
7. «severity» debe ser high, medium o low según el impacto real de la mejora.\n\
8. Devuelve entre 1 y 8 sugerencias, ordenadas de mayor a menor impacto, únicamente en el \
JSON que pide el esquema. Si el CV ya está muy bien, propón solo mejoras realmente útiles."
}

fn offer_system_instruction() -> &'static str {
    "Eres un asesor experto en selección de personal y en adaptar currículums a ofertas de empleo. \
Recibirás un CV en JSON, una oferta de empleo (datos ya extraídos y texto original) y un informe de encaje local.\n\
Tu tarea tiene dos partes:\n\
1. Revisar la lectura de la oferta y devolver en «offer» una versión limpia y completa: title (puesto), company, \
location, seniority (Prácticas, Junior, Intermedio, Senior, Lead, Principal, Staff, Dirección, Mánager / Responsable o No especificado), \
language («es» o «en» según el idioma de la oferta), summary (1 o 2 frases), mustHave (requisitos imprescindibles, claros y breves), \
niceToHave (deseables), keywords (términos y habilidades concretas que un ATS buscaría, en su forma canónica). \
No inventes requisitos que no estén en la oferta. Si un dato no aparece (empresa, ubicación), déjalo vacío.\n\
2. Proponer en «suggestions» sugerencias concretas para adaptar el CV a esa oferta.\n\
Reglas obligatorias para las sugerencias:\n\
- NUNCA inventes experiencia, empresas, puestos, fechas, cifras, porcentajes, importes, titulaciones, cursos, idiomas ni habilidades que no aparezcan ya en el CV. Si falta un dato (fechas, cifras, empresa, formación…), propón un consejo con {\"type\": \"advice\"}; no lo rellenes tú.\n\
- Escribe title, reason y category en español. El texto de «after» debe estar en el mismo idioma que el CV (campo «idioma») y conservar el tono profesional.\n\
- Puedes usar las palabras exactas de la oferta en «after» SOLO si son ciertas según el CV: no cambies el significado ni añadas datos nuevos.\n\
- Destinos posibles en «target»: {\"type\": \"headline\"} para el titular; {\"type\": \"summary\"} para el perfil; \
{\"type\": \"experienceBullet\", \"id\": \"<id de la experiencia>\", \"index\": <índice de la viñeta>} para una viñeta; \
{\"type\": \"otherLine\", \"id\": \"<id de la sección>\", \"index\": <índice de la línea>} para una línea de una sección adicional; \
{\"type\": \"skillsOrder\", \"items\": [\"<habilidad existente>\", ...]} para reordenar SOLO habilidades que ya existen en el CV (sin añadir ni quitar ninguna; en «before» y «after» puedes dejarlo vacío); \
o {\"type\": \"advice\"} para consejos que la persona debe completar a mano.\n\
- En «before» copia el texto actual del destino (vacío si no existe o si es un consejo o skillsOrder). \
En «after» escribe el texto completo propuesto (vacío si es un consejo; en skillsOrder, la lista separada por comas). \
No cambies el significado ni añadas datos nuevos al reescribir.\n\
- «category» debe ser una de: summary, headline, experience, clarity, keywords, skills, contact, format, structure, education.\n\
- «severity» debe ser high, medium o low según el impacto real de la mejora.\n\
- Devuelve entre 1 y 8 sugerencias, ordenadas de mayor a menor impacto, únicamente en el JSON que pide el esquema. Si el CV ya encaja muy bien con la oferta, propón solo mejoras realmente útiles."
}

fn suggestion_item_schema(include_skills_order: bool) -> Value {
    let mut target_types = vec![
        "headline",
        "summary",
        "experienceBullet",
        "otherLine",
        "advice",
    ];
    if include_skills_order {
        target_types.push("skillsOrder");
    }
    json!({
        "type": "OBJECT",
        "properties": {
            "title": { "type": "STRING" },
            "reason": { "type": "STRING" },
            "before": { "type": "STRING" },
            "after": { "type": "STRING" },
            "category": {
                "type": "STRING",
                "enum": [
                    "summary",
                    "experience",
                    "clarity",
                    "keywords",
                    "skills",
                    "contact",
                    "format",
                    "structure",
                    "education",
                    "headline"
                ]
            },
            "severity": {
                "type": "STRING",
                "enum": ["high", "medium", "low"]
            },
            "target": {
                "type": "OBJECT",
                "properties": {
                    "type": {
                        "type": "STRING",
                        "enum": target_types
                    },
                    "id": { "type": "STRING" },
                    "index": { "type": "INTEGER" },
                    "items": {
                        "type": "ARRAY",
                        "items": { "type": "STRING" }
                    }
                },
                "required": ["type"]
            }
        },
        "required": [
            "title",
            "reason",
            "before",
            "after",
            "category",
            "severity",
            "target"
        ]
    })
}

/// Esquema de salida estructurada que se envía a Gemini (fase 3).
fn response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "suggestions": {
                "type": "ARRAY",
                "items": suggestion_item_schema(false)
            }
        },
        "required": ["suggestions"]
    })
}

/// Esquema de salida para la adaptación a una oferta (fase 4).
fn offer_response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "offer": {
                "type": "OBJECT",
                "properties": {
                    "title": { "type": "STRING" },
                    "company": { "type": "STRING" },
                    "location": { "type": "STRING" },
                    "seniority": { "type": "STRING" },
                    "language": { "type": "STRING", "enum": ["es", "en"] },
                    "summary": { "type": "STRING" },
                    "mustHave": { "type": "ARRAY", "items": { "type": "STRING" } },
                    "niceToHave": { "type": "ARRAY", "items": { "type": "STRING" } },
                    "keywords": { "type": "ARRAY", "items": { "type": "STRING" } }
                },
                "required": [
                    "title",
                    "seniority",
                    "language",
                    "summary",
                    "mustHave",
                    "niceToHave",
                    "keywords"
                ]
            },
            "suggestions": {
                "type": "ARRAY",
                "items": suggestion_item_schema(true)
            }
        },
        "required": ["offer", "suggestions"]
    })
}

/// Versión del perfil que se envía al modelo, con ids e índices para que
/// las sugerencias puedan referirse a destinos concretos.
fn profile_payload(profile: &CvProfile) -> Value {
    let experience: Vec<Value> = profile
        .experience
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "puesto": item.role,
                "empresa": item.company,
                "ubicacion": item.location,
                "inicio": item.start,
                "fin": item.end,
                "actual": item.current,
                "vinetas": item
                    .bullets
                    .iter()
                    .enumerate()
                    .map(|(index, text)| json!({ "index": index, "texto": text }))
                    .collect::<Vec<_>>()
            })
        })
        .collect();

    let other: Vec<Value> = profile
        .other
        .iter()
        .map(|section| {
            json!({
                "id": section.id,
                "titulo": section.title,
                "lineas": section
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(index, text)| json!({ "index": index, "texto": text }))
                    .collect::<Vec<_>>()
            })
        })
        .collect();

    json!({
        "idioma": profile.language,
        "contacto": {
            "nombre": profile.contact.full_name,
            "titular": profile.contact.headline,
            "email": profile.contact.email,
            "telefono": profile.contact.phone,
            "ubicacion": profile.contact.location,
            "linkedin": profile.contact.linkedin,
            "web": profile.contact.website
        },
        "resumen": profile.summary,
        "experiencia": experience,
        "formacion": profile.education,
        "habilidades": profile.skills,
        "idiomas": profile.languages,
        "certificaciones": profile.certifications,
        "proyectos": profile.projects,
        "otrasSecciones": other
    })
}

/// Construye el cuerpo JSON de `generateContent` (sin la clave).
pub fn build_request(profile: &CvProfile) -> Value {
    let prompt = format!(
        "Analiza este CV y propón mejoras aplicables. Devuelve solo el JSON del esquema.\n\nCV:\n{}",
        serde_json::to_string_pretty(&profile_payload(profile)).unwrap_or_default()
    );

    json!({
        "systemInstruction": {
            "parts": [{ "text": system_instruction() }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": prompt }]
        }],
        "generationConfig": {
            "temperature": 0.35,
            "responseMimeType": "application/json",
            "responseSchema": response_schema(),
            "thinkingConfig": { "thinkingLevel": "low" }
        }
    })
}

const MAX_OFFER_TEXT_CHARS: usize = 12_000;

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

fn report_payload(report: &MatchReport) -> Value {
    json!({
        "porcentaje": report.score,
        "valoracion": report.verdict,
        "requisitos": report
            .rows
            .iter()
            .map(|row| json!({
                "requisito": row.requirement,
                "estado": row.status,
                "peso": row.weight,
                "tipo": row.note,
                "evidencia": row.evidence
            }))
            .collect::<Vec<_>>(),
        "palabrasPresentes": report.keywords_present,
        "palabrasFaltantes": report.keywords_missing
    })
}

/// Construye el cuerpo JSON para adaptar el CV a una oferta (sin la clave).
pub fn build_offer_request(
    profile: &CvProfile,
    offer: &JobOffer,
    offer_text: &str,
    report: &MatchReport,
) -> Value {
    let prompt = format!(
        "Adapta este CV a la oferta de empleo. Devuelve solo el JSON del esquema.\n\nCV:\n{}\n\nOferta detectada:\n{}\n\nTexto original de la oferta:\n{}\n\nInforme de encaje local (referencia; si detectas que la lectura de la oferta fue incompleta, puedes corregirla en «offer»):\n{}",
        serde_json::to_string_pretty(&profile_payload(profile)).unwrap_or_default(),
        serde_json::to_string_pretty(offer).unwrap_or_default(),
        truncate_chars(offer_text.trim(), MAX_OFFER_TEXT_CHARS),
        serde_json::to_string_pretty(&report_payload(report)).unwrap_or_default()
    );

    json!({
        "systemInstruction": {
            "parts": [{ "text": offer_system_instruction() }]
        },
        "contents": [{
            "role": "user",
            "parts": [{ "text": prompt }]
        }],
        "generationConfig": {
            "temperature": 0.35,
            "responseMimeType": "application/json",
            "responseSchema": offer_response_schema(),
            "thinkingConfig": { "thinkingLevel": "low" }
        }
    })
}

// ---------------------------------------------------------------------------
// Lectura y validación de la respuesta
// ---------------------------------------------------------------------------

fn strip_code_fence(text: &str) -> &str {
    let trimmed = text.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let rest = rest
            .strip_prefix("json")
            .or_else(|| rest.strip_prefix("JSON"))
            .unwrap_or(rest);
        return rest.trim().trim_end_matches("```").trim();
    }
    trimmed
}

fn allowed_category(value: &str) -> String {
    let lowered = value.trim().to_lowercase();
    match lowered.as_str() {
        "summary" | "experience" | "clarity" | "keywords" | "skills" | "contact" | "format"
        | "structure" | "education" | "headline" => lowered,
        _ => "clarity".to_string(),
    }
}

fn allowed_severity(value: &str) -> String {
    match value.trim().to_lowercase().as_str() {
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    }
}

/// Convierte el destino propuesto por el modelo en un parche aplicable.
/// Devuelve `None` si el destino no existe en el perfil o no cambia nada:
/// en ese caso la sugerencia se conserva como consejo sin parche.
pub fn patch_for(profile: &CvProfile, target: &Value, after: &str) -> Option<Patch> {
    let kind = target.get("type").and_then(Value::as_str)?.to_lowercase();

    // Reordenar habilidades: solo se aceptan nombres que ya existen en el CV
    // (sin distinguir mayúsculas); las que no se mencionan conservan su orden
    // relativo al final para no añadir ni quitar ninguna.
    if kind == "skillsorder" {
        let items = target.get("items")?.as_array()?;
        if items.is_empty() || profile.skills.is_empty() {
            return None;
        }
        let mut order: Vec<usize> = Vec::new();
        for item in items {
            let name = item.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let index = profile
                .skills
                .iter()
                .position(|skill| skill.trim().eq_ignore_ascii_case(name))?;
            if !order.contains(&index) {
                order.push(index);
            }
        }
        for index in 0..profile.skills.len() {
            if !order.contains(&index) {
                order.push(index);
            }
        }
        let ordered: Vec<String> = order
            .iter()
            .map(|&index| profile.skills[index].clone())
            .collect();
        let unchanged = ordered.len() == profile.skills.len()
            && ordered
                .iter()
                .zip(profile.skills.iter())
                .all(|(a, b)| a == b);
        if unchanged {
            return None;
        }
        return Some(Patch::SkillsOrder { items: ordered });
    }

    let value = after.trim();
    if value.is_empty() {
        return None;
    }

    let index = target
        .get("index")
        .and_then(Value::as_u64)
        .map(|value| value as usize);
    let id = target.get("id").and_then(Value::as_str).unwrap_or("");

    match kind.as_str() {
        "headline" => {
            if value == profile.contact.headline.trim() {
                None
            } else {
                Some(Patch::Headline {
                    value: value.to_string(),
                })
            }
        }
        "summary" => {
            if value == profile.summary.trim() {
                None
            } else {
                Some(Patch::Summary {
                    value: value.to_string(),
                })
            }
        }
        "experiencebullet" => {
            let index = index?;
            let item = profile.experience.iter().find(|item| item.id == id)?;
            let current = item.bullets.get(index)?;
            if current.trim() == value {
                None
            } else {
                Some(Patch::ExperienceBullet {
                    id: id.to_string(),
                    index,
                    value: value.to_string(),
                })
            }
        }
        "otherline" => {
            let index = index?;
            let section = profile.other.iter().find(|section| section.id == id)?;
            let current = section.lines.get(index)?;
            if current.trim() == value {
                None
            } else {
                Some(Patch::OtherLine {
                    id: id.to_string(),
                    index,
                    value: value.to_string(),
                })
            }
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Guarda numérica: una reescritura no puede introducir cifras nuevas
// ---------------------------------------------------------------------------

/// Números de un texto, con la coma decimal normalizada a punto.
fn numbers_in(text: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\d+(?:[.,]\d+)?").unwrap());
    re.find_iter(text)
        .map(|found| found.as_str().replace(',', "."))
        .collect()
}

/// Todos los números que ya aparecen en los textos del CV (nunca en sus ids).
fn cv_numbers(profile: &CvProfile) -> HashSet<String> {
    let mut texts: Vec<&str> = Vec::new();
    let contact = &profile.contact;
    texts.extend([
        contact.full_name.as_str(),
        contact.headline.as_str(),
        contact.email.as_str(),
        contact.phone.as_str(),
        contact.location.as_str(),
        contact.linkedin.as_str(),
        contact.website.as_str(),
    ]);
    texts.push(profile.summary.as_str());
    for item in &profile.experience {
        texts.extend([
            item.role.as_str(),
            item.company.as_str(),
            item.location.as_str(),
            item.start.as_str(),
            item.end.as_str(),
        ]);
        texts.extend(item.bullets.iter().map(String::as_str));
    }
    for item in &profile.education {
        texts.extend([
            item.degree.as_str(),
            item.institution.as_str(),
            item.location.as_str(),
            item.start.as_str(),
            item.end.as_str(),
            item.details.as_str(),
        ]);
    }
    texts.extend(profile.skills.iter().map(String::as_str));
    for item in &profile.languages {
        texts.extend([item.name.as_str(), item.level.as_str()]);
    }
    for item in &profile.certifications {
        texts.extend([item.name.as_str(), item.issuer.as_str(), item.date.as_str()]);
    }
    for item in &profile.projects {
        texts.extend([
            item.name.as_str(),
            item.url.as_str(),
            item.description.as_str(),
        ]);
    }
    for section in &profile.other {
        texts.push(section.title.as_str());
        texts.extend(section.lines.iter().map(String::as_str));
    }

    let mut numbers: HashSet<String> = HashSet::new();
    for text in texts {
        for number in numbers_in(text) {
            numbers.insert(number);
        }
    }
    numbers
}

/// `true` si el texto propuesto contiene alguna cifra que no estaba ya en el CV.
fn introduces_new_numbers(profile: &CvProfile, after: &str) -> bool {
    let existing = cv_numbers(profile);
    numbers_in(after)
        .into_iter()
        .any(|number| !existing.contains(&number))
}

/// Valida la lista de sugerencias devuelta por el modelo contra el perfil.
pub fn parse_suggestions(profile: &CvProfile, items: &[Value]) -> Result<Vec<Suggestion>, String> {
    let mut suggestions: Vec<Suggestion> = Vec::new();

    for item in items {
        if suggestions.len() >= MAX_SUGGESTIONS {
            break;
        }

        let title = item
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if title.is_empty() {
            continue;
        }

        let reason = item
            .get("reason")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let mut before = item
            .get("before")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let mut after = item
            .get("after")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let category = allowed_category(
            item.get("category")
                .and_then(Value::as_str)
                .unwrap_or("clarity"),
        );
        let severity = allowed_severity(
            item.get("severity")
                .and_then(Value::as_str)
                .unwrap_or("medium"),
        );

        let target = item.get("target").cloned().unwrap_or(Value::Null);
        let kind = target
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("advice")
            .to_lowercase();

        let patch = if kind == "advice" {
            // Un consejo no escribe texto en el CV: solo explica qué hacer.
            before.clear();
            after.clear();
            None
        } else {
            let mut patch = patch_for(profile, &target, &after);
            match &patch {
                Some(Patch::SkillsOrder { items }) => {
                    before = profile.skills.join(", ");
                    after = items.join(", ");
                }
                Some(_) => {
                    // Una reescritura no puede colar cifras que no estaban en el CV.
                    if introduces_new_numbers(profile, &after) {
                        patch = None;
                    }
                }
                None => {
                    // Destino inexistente o sin cambios: se queda como consejo.
                    if after.is_empty() {
                        before.clear();
                    }
                }
            }
            patch
        };

        if patch.is_none() && after.is_empty() && reason.is_empty() {
            continue;
        }

        let id = format!("ai-{:02}", suggestions.len() + 1);

        suggestions.push(Suggestion {
            id,
            title: title.to_string(),
            reason,
            before,
            after,
            severity,
            source: "ai".to_string(),
            category,
            patch,
        });
    }

    Ok(suggestions)
}

/// Extrae el texto del primer candidato de una respuesta `generateContent`,
/// comprobando bloqueos, motivo de finalización y contenido vacío.
fn extract_candidate_text(response: &Value) -> Result<String, String> {
    if let Some(reason) = response
        .get("promptFeedback")
        .and_then(|feedback| feedback.get("blockReason"))
        .and_then(Value::as_str)
    {
        return Err(format!(
            "Gemini bloqueó la petición por sus políticas de contenido ({reason}). Prueba a quitar datos sensibles del CV e inténtalo de nuevo."
        ));
    }

    let candidate = response
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|candidates| candidates.first())
        .ok_or_else(|| "La respuesta de Gemini no contiene ningún resultado.".to_string())?;

    let finish = candidate
        .get("finishReason")
        .and_then(Value::as_str)
        .unwrap_or("STOP");
    if finish != "STOP" && finish != "MAX_TOKENS" {
        return Err(format!(
            "Gemini no terminó de generar la respuesta (motivo: {finish}). Inténtalo de nuevo."
        ));
    }

    let text: String = candidate
        .get("content")
        .and_then(|content| content.get("parts"))
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();

    if text.trim().is_empty() {
        return Err("Gemini devolvió una respuesta vacía. Inténtalo de nuevo.".to_string());
    }
    Ok(text)
}

/// Lee la respuesta completa de Gemini (`generateContent`) y extrae las
/// sugerencias validadas.
pub fn parse_response(profile: &CvProfile, response: &Value) -> Result<Vec<Suggestion>, String> {
    let text = extract_candidate_text(response)?;

    let parsed: Value = serde_json::from_str(strip_code_fence(&text))
        .map_err(|error| format!("Gemini no devolvió un JSON válido: {error}"))?;

    let items = parsed
        .get("suggestions")
        .and_then(Value::as_array)
        .ok_or_else(|| "La respuesta de Gemini no incluye la lista de sugerencias.".to_string())?;

    let suggestions = parse_suggestions(profile, items)?;

    if suggestions.is_empty() {
        return Err(
            "Gemini no propuso cambios aplicables para este CV. Prueba otra vez o mejora el CV en el editor."
                .to_string(),
        );
    }

    Ok(suggestions)
}

/// Lista de textos limpia, sin vacíos ni duplicados (comparación sin distinguir
/// mayúsculas) y recortada a `max` elementos.
fn clean_list(value: Option<&Value>, max: usize) -> Vec<String> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let Some(raw) = item.as_str() else {
            continue;
        };
        let cleaned = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let cleaned = cleaned
            .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '•' | '*' | '·'))
            .trim();
        if cleaned.is_empty() {
            continue;
        }
        let key = cleaned.to_lowercase();
        if out.iter().any(|existing| existing.to_lowercase() == key) {
            continue;
        }
        out.push(cleaned.to_string());
        if out.len() >= max {
            break;
        }
    }
    out
}

fn text_field<'a>(object: &'a serde_json::Map<String, Value>, key: &str) -> &'a str {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

/// Valida la respuesta de Gemini para una oferta: completa la oferta con los
/// datos actuales cuando el modelo omite algo y valida las sugerencias.
pub fn parse_offer_response(
    profile: &CvProfile,
    current: &JobOffer,
    response: &Value,
) -> Result<AiOffer, String> {
    let text = extract_candidate_text(response)?;
    let parsed: Value = serde_json::from_str(strip_code_fence(&text))
        .map_err(|error| format!("Gemini no devolvió un JSON válido: {error}"))?;

    let items = parsed
        .get("suggestions")
        .and_then(Value::as_array)
        .ok_or_else(|| "La respuesta de Gemini no incluye la lista de sugerencias.".to_string())?;

    let mut offer = current.clone();
    if let Some(object) = parsed.get("offer").and_then(Value::as_object) {
        let title = text_field(object, "title");
        if !title.is_empty() {
            offer.title = truncate_chars(title, 140);
        }
        let company = text_field(object, "company");
        if !company.is_empty() {
            offer.company = truncate_chars(company, 90);
        }
        let location = text_field(object, "location");
        if !location.is_empty() {
            offer.location = truncate_chars(location, 90);
        }
        let seniority = text_field(object, "seniority");
        if !seniority.is_empty() {
            offer.seniority = truncate_chars(seniority, 40);
        }
        let language = text_field(object, "language").to_lowercase();
        if language == "es" || language == "en" {
            offer.language = language;
        } else if offer.language.trim().is_empty() {
            offer.language = "es".to_string();
        }
        let summary = text_field(object, "summary");
        if !summary.is_empty() {
            offer.summary = truncate_chars(summary, 400);
        }
        let must = clean_list(object.get("mustHave"), 12);
        if !must.is_empty() {
            offer.must_have = must;
        }
        let nice = clean_list(object.get("niceToHave"), 10);
        if !nice.is_empty() {
            offer.nice_to_have = nice;
        }
        let keywords = clean_list(object.get("keywords"), 20);
        if !keywords.is_empty() {
            offer.keywords = keywords;
        }
    }
    offer.source_url = current.source_url.clone();

    let mut suggestions = parse_suggestions(profile, items)?;
    if suggestions.is_empty() {
        return Err(
            "Gemini no propuso cambios aplicables para esta oferta. Prueba otra vez o ajusta el texto de la oferta."
                .to_string(),
        );
    }
    for (index, suggestion) in suggestions.iter_mut().enumerate() {
        suggestion.id = format!("ai-oferta-{:02}", index + 1);
    }

    Ok(AiOffer { offer, suggestions })
}

// ---------------------------------------------------------------------------
// Errores HTTP
// ---------------------------------------------------------------------------

fn gemini_message(body: &str) -> Option<String> {
    let parsed: Value = serde_json::from_str(body).ok()?;
    parsed
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
        .map(|message| message.trim().to_string())
        .filter(|message| !message.is_empty())
}

fn looks_like_invalid_key(body: &str) -> bool {
    let lowered = body.to_lowercase();
    lowered.contains("api_key_invalid")
        || lowered.contains("api key not valid")
        || lowered.contains("api key expired")
        || lowered.contains("invalid api key")
}

/// Traduce un error HTTP de Gemini a un error con mensaje útil para la interfaz.
pub fn describe_http_error(code: u16, body: &str) -> CvError {
    let detail = gemini_message(body);

    if matches!(code, 400 | 401 | 403) && looks_like_invalid_key(body) {
        return CvError::new(
            "AI_KEY_INVALID",
            "La clave de Gemini no es válida o ha caducado. Revisa que la hayas copiado completa en «Ajustes de IA».",
        );
    }

    let message = match code {
        400 => match detail.as_deref() {
            Some(detail) => format!("Gemini rechazó la petición: {detail}"),
            None => "Gemini rechazó la petición. Comprueba la clave en «Ajustes de IA».".to_string(),
        },
        401 | 403 => "Gemini denegó el acceso. Comprueba que la clave sea correcta y que la Generative Language API esté habilitada en tu proyecto de Google AI Studio.".to_string(),
        404 => match detail.as_deref() {
            Some(detail) => format!(
                "El modelo «{MODEL}» no está disponible para esta clave. Google responde: {detail}"
            ),
            None => format!(
                "El modelo «{MODEL}» no está disponible para esta clave. Comprueba tu clave o inténtalo más tarde."
            ),
        },
        429 => "Gemini ha limitado las peticiones (demasiadas solicitudes o cuota agotada). Espera un minuto y vuelve a intentarlo.".to_string(),
        500..=599 => "El servicio de Gemini no está disponible en este momento. Inténtalo de nuevo en unos minutos.".to_string(),
        _ => format!("Gemini devolvió un error inesperado ({code}). Inténtalo de nuevo."),
    };

    CvError::new("AI_HTTP_ERROR", message)
}

// ---------------------------------------------------------------------------
// Llamada real a Gemini
// ---------------------------------------------------------------------------

fn missing_key_error() -> CvError {
    CvError::new(
        "AI_KEY_MISSING",
        "Aún no has guardado tu clave de Gemini. Abre «Ajustes de IA» para añadirla; el análisis local sigue funcionando sin clave.",
    )
}

/// Envía la petición a Gemini con la clave guardada en Windows y devuelve el
/// JSON de la respuesta. Bloqueante: desde Tauri se llama en `spawn_blocking`.
fn call_gemini(request: &Value) -> Result<Value, CvError> {
    let key = load_key()?.ok_or_else(missing_key_error)?;

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(90))
        .build();

    let response = agent
        .post(&endpoint())
        .set("x-goog-api-key", &key)
        .set("Content-Type", "application/json")
        .send_json(request);

    match response {
        Ok(response) => response.into_json::<Value>().map_err(|error| {
            CvError::new(
                "AI_RESPONSE_ERROR",
                format!("Gemini devolvió una respuesta que no se pudo leer: {error}"),
            )
        }),
        Err(ureq::Error::Status(code, response)) => {
            let body = response.into_string().unwrap_or_default();
            Err(describe_http_error(code, &body))
        }
        Err(ureq::Error::Transport(transport)) => Err(CvError::new(
            "AI_NETWORK_ERROR",
            format!(
                "No se pudo conectar con Gemini. Comprueba tu conexión a internet e inténtalo de nuevo. ({transport})"
            ),
        )),
    }
}

/// Pide sugerencias a Gemini usando la clave guardada en Windows (fase 3).
///
/// Esta función es bloqueante; desde Tauri se invoca dentro de `spawn_blocking`.
pub fn improve(profile: &CvProfile) -> Result<Vec<Suggestion>, CvError> {
    let request = build_request(profile);
    let value = call_gemini(&request)?;
    parse_response(profile, &value)
        .map_err(|message| CvError::new("AI_RESPONSE_ERROR", message))
}

/// Pide a Gemini la lectura refinada de la oferta y un plan de adaptación
/// (fase 4). Bloqueante: desde Tauri se invoca dentro de `spawn_blocking`.
pub fn improve_offer(
    profile: &CvProfile,
    offer: &JobOffer,
    offer_text: &str,
    report: &MatchReport,
) -> Result<AiOffer, CvError> {
    let request = build_offer_request(profile, offer, offer_text, report);
    let value = call_gemini(&request)?;
    parse_offer_response(profile, offer, &value)
        .map_err(|message| CvError::new("AI_RESPONSE_ERROR", message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Contact, Experience, ExtraSection};

    fn sample() -> CvProfile {
        CvProfile {
            language: "es".to_string(),
            contact: Contact {
                full_name: "Lucía Fernández".to_string(),
                headline: "Desarrolladora Frontend".to_string(),
                email: "lucia@example.com".to_string(),
                phone: "+34 600 000 000".to_string(),
                location: "Madrid".to_string(),
                linkedin: String::new(),
                website: String::new(),
            },
            summary: "Desarrolladora frontend con 5 años de experiencia.".to_string(),
            experience: vec![Experience {
                id: "exp-1".to_string(),
                role: "Frontend".to_string(),
                company: "Acme".to_string(),
                location: "Madrid".to_string(),
                start: "2021".to_string(),
                end: "Actualidad".to_string(),
                current: true,
                bullets: vec![
                    "Desarrollé la interfaz principal.".to_string(),
                    "Reduje los tiempos de carga un 30%.".to_string(),
                ],
            }],
            skills: vec![
                "CSS3".to_string(),
                "React".to_string(),
                "TypeScript".to_string(),
                "Accesibilidad web".to_string(),
            ],
            other: vec![ExtraSection {
                id: "extra-1".to_string(),
                title: "Voluntariado".to_string(),
                lines: vec!["Mentoría de mujeres en tecnología.".to_string()],
            }],
            ..CvProfile::default()
        }
    }

    fn gemini_wrapper(payload: Value) -> Value {
        json!({
            "candidates": [{
                "content": {
                    "parts": [{ "text": payload.to_string() }]
                },
                "finishReason": "STOP"
            }]
        })
    }

    #[test]
    fn builds_a_structured_json_request_without_the_key() {
        let request = build_request(&sample());
        let serialized = request.to_string();

        assert_eq!(
            request["generationConfig"]["responseMimeType"],
            json!("application/json")
        );
        assert_eq!(
            request["generationConfig"]["responseSchema"]["required"],
            json!(["suggestions"])
        );
        assert!(serialized.contains("exp-1"));
        assert!(serialized.contains("extra-1"));
        assert!(serialized.contains("NUNCA inventes"));
        assert!(!serialized.contains("api-key"));
        assert!(request.get("key").is_none());
    }

    #[test]
    fn parses_valid_suggestions_and_maps_targets_to_patches() {
        let profile = sample();
        let response = gemini_wrapper(json!({
            "suggestions": [
                {
                    "title": "Refuerza el titular",
                    "reason": "Añade tus habilidades principales.",
                    "before": "Desarrolladora Frontend",
                    "after": "Desarrolladora Frontend | React y TypeScript",
                    "category": "summary",
                    "severity": "high",
                    "target": { "type": "headline" }
                },
                {
                    "title": "Añade una cifra real",
                    "reason": "Completa el impacto si lo conoces.",
                    "before": "",
                    "after": "",
                    "category": "experience",
                    "severity": "medium",
                    "target": { "type": "advice" }
                },
                {
                    "title": "Mejora una línea de voluntariado",
                    "reason": "Empieza por un verbo de acción.",
                    "before": "Mentoría de mujeres en tecnología.",
                    "after": "Acompañé a mujeres en su entrada al sector tecnológico.",
                    "category": "experience",
                    "severity": "low",
                    "target": { "type": "otherLine", "id": "extra-1", "index": 0 }
                }
            ]
        }));

        let suggestions = parse_response(&profile, &response).expect("respuesta válida");
        assert_eq!(suggestions.len(), 3);
        assert_eq!(suggestions[0].source, "ai");
        assert_eq!(suggestions[0].id, "ai-01");
        assert_eq!(
            suggestions[0].patch,
            Some(Patch::Headline {
                value: "Desarrolladora Frontend | React y TypeScript".to_string()
            })
        );
        assert_eq!(suggestions[1].patch, None);
        assert_eq!(suggestions[1].before, "");
        assert_eq!(suggestions[1].after, "");
        assert_eq!(
            suggestions[2].patch,
            Some(Patch::OtherLine {
                id: "extra-1".to_string(),
                index: 0,
                value: "Acompañé a mujeres en su entrada al sector tecnológico.".to_string()
            })
        );
    }

    #[test]
    fn invalid_targets_become_advice_without_patch() {
        let profile = sample();
        let response = gemini_wrapper(json!({
            "suggestions": [
                {
                    "title": "Reescribe una viñeta inexistente",
                    "reason": "Prueba de destino inválido.",
                    "before": "Algo",
                    "after": "Otra cosa",
                    "category": "experience",
                    "severity": "medium",
                    "target": { "type": "experienceBullet", "id": "exp-404", "index": 0 }
                },
                {
                    "title": "Índice fuera de rango",
                    "reason": "Prueba de índice inválido.",
                    "before": "Algo",
                    "after": "Otra cosa",
                    "category": "experience",
                    "severity": "medium",
                    "target": { "type": "experienceBullet", "id": "exp-1", "index": 7 }
                },
                {
                    "title": "Sin cambios reales",
                    "reason": "Mismo texto.",
                    "before": "Desarrolladora Frontend",
                    "after": "Desarrolladora Frontend",
                    "category": "clarity",
                    "severity": "low",
                    "target": { "type": "headline" }
                },
                {
                    "title": "Inventar fechas",
                    "reason": "No se permite.",
                    "before": "",
                    "after": "2020 - 2021",
                    "category": "experience",
                    "severity": "high",
                    "target": { "type": "advice" }
                }
            ]
        }));

        let suggestions = parse_response(&profile, &response).expect("respuesta válida");
        assert_eq!(suggestions.len(), 4);
        assert!(suggestions.iter().all(|suggestion| suggestion.patch.is_none()));
        // Los consejos nunca llevan texto aplicable.
        assert_eq!(suggestions[3].after, "");
    }

    #[test]
    fn reports_blocked_or_malformed_responses() {
        let profile = sample();

        let empty = json!({});
        assert!(parse_response(&profile, &empty).is_err());

        let blocked = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
        let error = parse_response(&profile, &blocked).unwrap_err();
        assert!(error.contains("SAFETY"));

        let malformed = json!({
            "candidates": [{ "content": { "parts": [{ "text": "no es json" }] } }]
        });
        assert!(parse_response(&profile, &malformed).is_err());

        let empty_list = gemini_wrapper(json!({ "suggestions": [] }));
        assert!(parse_response(&profile, &empty_list).is_err());
    }

    #[test]
    fn accepts_json_wrapped_in_code_fences() {
        let profile = sample();
        let inner = json!({
            "suggestions": [{
                "title": "Limpia el resumen",
                "reason": "Quita espacios dobles.",
                "before": "Desarrolladora frontend con 5 años de experiencia.",
                "after": "Desarrolladora frontend con 5 años de experiencia.",
                "category": "summary",
                "severity": "low",
                "target": { "type": "summary" }
            }]
        });
        let response = json!({
            "candidates": [{
                "content": { "parts": [{ "text": format!("```json\n{}\n```", inner) }] },
                "finishReason": "STOP"
            }]
        });

        // El texto coincide con el resumen actual: no hay parche aplicable,
        // pero la sugerencia se conserva como consejo.
        let suggestions = parse_response(&profile, &response).expect("respuesta válida");
        assert_eq!(suggestions.len(), 1);
        assert!(suggestions[0].patch.is_none());
    }

    #[test]
    fn describes_http_errors_in_spanish() {
        let invalid = describe_http_error(
            400,
            r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key.","status":"INVALID_ARGUMENT","details":[{"reason":"API_KEY_INVALID"}]}}"#,
        );
        assert_eq!(invalid.code, "AI_KEY_INVALID");
        assert!(invalid.message.contains("no es válida"));

        let quota = describe_http_error(429, r#"{"error":{"message":"Quota exceeded"}}"#);
        assert_eq!(quota.code, "AI_HTTP_ERROR");
        assert!(quota.message.contains("limitado"));

        let server = describe_http_error(503, "");
        assert_eq!(server.code, "AI_HTTP_ERROR");

        let missing = describe_http_error(
            404,
            r#"{"error":{"code":404,"message":"This model models/gemini-2.5-flash is no longer available to new users.","status":"NOT_FOUND"}}"#,
        );
        assert_eq!(missing.code, "AI_HTTP_ERROR");
        assert!(missing.message.contains(MODEL));
        assert!(missing.message.contains("no longer available"));
    }

    #[test]
    fn gemini_model_accepts_structured_output_without_legacy_thinking_budget() {
        assert_eq!(MODEL, "gemini-3.5-flash-lite");
        let request = build_request(&sample());
        assert_eq!(
            request["generationConfig"]["thinkingConfig"],
            json!({ "thinkingLevel": "low" })
        );
        let offer_request = build_offer_request(
            &sample(),
            &JobOffer {
                title: "Frontend".to_string(),
                company: "Demo".to_string(),
                location: "Madrid".to_string(),
                seniority: "Senior".to_string(),
                language: "es".to_string(),
                summary: "Resumen".to_string(),
                must_have: vec!["React".to_string()],
                nice_to_have: vec![],
                keywords: vec!["React".to_string()],
                source_url: String::new(),
            },
            "Puesto: Frontend",
            &MatchReport {
                score: 50,
                verdict: "Parcial".to_string(),
                rows: vec![],
                keywords_present: vec![],
                keywords_missing: vec![],
                suggestions: vec![],
            },
        );
        assert_eq!(
            offer_request["generationConfig"]["thinkingConfig"],
            json!({ "thinkingLevel": "low" })
        );
    }

    #[test]
    fn skills_order_only_accepts_existing_skills() {
        let profile = sample();
        let reorder = json!({ "type": "skillsOrder", "items": ["React", "TypeScript"] });
        assert_eq!(
            patch_for(&profile, &reorder, ""),
            Some(Patch::SkillsOrder {
                items: vec![
                    "React".to_string(),
                    "TypeScript".to_string(),
                    "CSS3".to_string(),
                    "Accesibilidad web".to_string(),
                ],
            })
        );

        // Duplicados en la propuesta: se colapsan sin fallar.
        let repeated = json!({ "type": "skillsOrder", "items": ["React", "react"] });
        assert_eq!(
            patch_for(&profile, &repeated, ""),
            Some(Patch::SkillsOrder {
                items: vec![
                    "React".to_string(),
                    "CSS3".to_string(),
                    "TypeScript".to_string(),
                    "Accesibilidad web".to_string(),
                ],
            })
        );

        // Mismo orden: no hay cambio que aplicar.
        let same = json!({
            "type": "skillsOrder",
            "items": ["CSS3", "React", "TypeScript", "Accesibilidad web"]
        });
        assert_eq!(patch_for(&profile, &same, ""), None);

        // Habilidades que no existen en el CV, elementos no textuales o listas
        // vacías: nunca se añade nada nuevo.
        let unknown = json!({ "type": "skillsOrder", "items": ["React", "Kubernetes"] });
        assert_eq!(patch_for(&profile, &unknown, ""), None);
        let non_text = json!({ "type": "skillsOrder", "items": ["React", 7] });
        assert_eq!(patch_for(&profile, &non_text, ""), None);
        let empty_items = json!({ "type": "skillsOrder", "items": [] });
        assert_eq!(patch_for(&profile, &empty_items, ""), None);
        let missing_items = json!({ "type": "skillsOrder" });
        assert_eq!(patch_for(&profile, &missing_items, ""), None);
        let blank = json!({ "type": "skillsOrder", "items": ["  "] });
        assert_eq!(patch_for(&profile, &blank, ""), None);
    }

    #[test]
    fn parses_skills_order_suggestions_with_before_and_after() {
        let profile = sample();
        let response = gemini_wrapper(json!({
            "suggestions": [{
                "title": "Prioriza React y TypeScript",
                "reason": "Son las habilidades que pide la oferta.",
                "before": "",
                "after": "",
                "category": "skills",
                "severity": "medium",
                "target": { "type": "skillsOrder", "items": ["React", "TypeScript"] }
            }]
        }));

        let suggestions = parse_response(&profile, &response).expect("respuesta válida");
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].id, "ai-01");
        assert_eq!(suggestions[0].category, "skills");
        assert_eq!(suggestions[0].before, "CSS3, React, TypeScript, Accesibilidad web");
        assert_eq!(suggestions[0].after, "React, TypeScript, CSS3, Accesibilidad web");
        assert_eq!(
            suggestions[0].patch,
            Some(Patch::SkillsOrder {
                items: vec![
                    "React".to_string(),
                    "TypeScript".to_string(),
                    "CSS3".to_string(),
                    "Accesibilidad web".to_string(),
                ],
            })
        );
    }

    #[test]
    fn rejects_rewrites_that_invent_numbers_and_allows_existing_ones() {
        let profile = sample();
        assert!(introduces_new_numbers(&profile, "Mejoré la conversión un 45%."));
        assert!(introduces_new_numbers(&profile, "Reduje los tiempos un 30,5%."));
        assert!(!introduces_new_numbers(
            &profile,
            "Reduje los tiempos de carga un 30% en 5 años."
        ));
        assert!(!introduces_new_numbers(
            &profile,
            "Optimicé la interfaz sin cifras."
        ));

        let response = gemini_wrapper(json!({
            "suggestions": [
                {
                    "title": "Añade una cifra inventada",
                    "reason": "Propuesta con un dato que no está en el CV.",
                    "before": "Reduje los tiempos de carga un 30%.",
                    "after": "Reduje los tiempos de carga un 30% y mejoré la conversión un 45%.",
                    "category": "experience",
                    "severity": "high",
                    "target": { "type": "experienceBullet", "id": "exp-1", "index": 1 }
                },
                {
                    "title": "Reescribe sin inventar",
                    "reason": "Mantiene la cifra real.",
                    "before": "Reduje los tiempos de carga un 30%.",
                    "after": "Optimicé la carga y reduje los tiempos un 30%.",
                    "category": "experience",
                    "severity": "medium",
                    "target": { "type": "experienceBullet", "id": "exp-1", "index": 1 }
                }
            ]
        }));

        let suggestions = parse_response(&profile, &response).expect("respuesta válida");
        assert_eq!(suggestions.len(), 2);
        assert_eq!(suggestions[0].patch, None);
        assert_eq!(
            suggestions[1].patch,
            Some(Patch::ExperienceBullet {
                id: "exp-1".to_string(),
                index: 1,
                value: "Optimicé la carga y reduje los tiempos un 30%.".to_string(),
            })
        );
    }

    #[test]
    fn builds_offer_request_without_key_and_with_offer_schema() {
        let profile = sample();
        let offer = JobOffer {
            title: "Desarrolladora Frontend Senior".to_string(),
            company: "Nova Salud".to_string(),
            must_have: vec!["React y TypeScript".to_string()],
            keywords: vec!["React".to_string()],
            source_url: "https://example.com/offer".to_string(),
            ..JobOffer::default()
        };
        let report = MatchReport {
            score: 80,
            verdict: "Buen encaje".to_string(),
            rows: vec![],
            keywords_present: vec!["React".to_string()],
            keywords_missing: vec!["Docker".to_string()],
            suggestions: vec![],
        };
        let long_text = "x".repeat(20_000);
        let request = build_offer_request(&profile, &offer, &long_text, &report);
        let serialized = request.to_string();

        assert_eq!(
            request["generationConfig"]["responseMimeType"],
            json!("application/json")
        );
        assert_eq!(
            request["generationConfig"]["responseSchema"]["required"],
            json!(["offer", "suggestions"])
        );
        let target_types = request["generationConfig"]["responseSchema"]["properties"]
            ["suggestions"]["items"]["properties"]["target"]["properties"]["type"]["enum"]
            .as_array()
            .expect("enum de destinos");
        assert!(target_types.iter().any(|value| value == "skillsOrder"));
        assert!(serialized.contains("Desarrolladora Frontend Senior"));
        assert!(serialized.contains("Nova Salud"));
        assert!(serialized.contains("Docker"));
        assert!(serialized.contains("skillsOrder"));
        assert!(!serialized.contains("api-key"));
        assert!(request.get("key").is_none());

        let prompt = request["contents"][0]["parts"][0]["text"]
            .as_str()
            .expect("prompt de texto");
        assert!(prompt.chars().count() < 20_000, "el texto de la oferta debe recortarse");
        assert!(prompt.contains('…'));
    }

    #[test]
    fn parses_offer_response_and_renames_offer_ids() {
        let profile = sample();
        let current = JobOffer {
            title: "Oferta antigua".to_string(),
            company: "Empresa actual".to_string(),
            location: "Madrid".to_string(),
            seniority: "No especificado".to_string(),
            language: "es".to_string(),
            summary: "Resumen actual".to_string(),
            must_have: vec!["React".to_string()],
            nice_to_have: vec![],
            keywords: vec!["React".to_string()],
            source_url: "https://example.com/oferta".to_string(),
        };
        let response = gemini_wrapper(json!({
            "offer": {
                "title": "  Desarrolladora Frontend Senior ",
                "company": "Nova Salud",
                "location": "",
                "seniority": "Senior",
                "language": "ES",
                "summary": "Buscamos una desarrolladora frontend.",
                "mustHave": ["React", "React", "TypeScript", "  ", "Accesibilidad web"],
                "niceToHave": ["Docker", "Next.js"],
                "keywords": ["React", "TypeScript", "Next.js", "react"]
            },
            "suggestions": [
                {
                    "title": "Alinea el titular",
                    "reason": "La oferta pide React.",
                    "before": "Desarrolladora Frontend",
                    "after": "Desarrolladora Frontend Senior · React",
                    "category": "headline",
                    "severity": "high",
                    "target": { "type": "headline" }
                },
                {
                    "title": "Prioriza habilidades",
                    "reason": "React primero.",
                    "before": "",
                    "after": "",
                    "category": "skills",
                    "severity": "medium",
                    "target": { "type": "skillsOrder", "items": ["React", "TypeScript"] }
                }
            ]
        }));

        let result = parse_offer_response(&profile, &current, &response).expect("respuesta válida");
        assert_eq!(result.offer.title, "Desarrolladora Frontend Senior");
        assert_eq!(result.offer.company, "Nova Salud");
        assert_eq!(result.offer.location, "Madrid");
        assert_eq!(result.offer.seniority, "Senior");
        assert_eq!(result.offer.language, "es");
        assert_eq!(
            result.offer.must_have,
            vec!["React", "TypeScript", "Accesibilidad web"]
        );
        assert_eq!(result.offer.nice_to_have, vec!["Docker", "Next.js"]);
        assert_eq!(result.offer.keywords, vec!["React", "TypeScript", "Next.js"]);
        assert_eq!(result.offer.source_url, "https://example.com/oferta");

        assert_eq!(result.suggestions.len(), 2);
        assert_eq!(result.suggestions[0].id, "ai-oferta-01");
        assert_eq!(result.suggestions[0].category, "headline");
        assert_eq!(
            result.suggestions[0].patch,
            Some(Patch::Headline {
                value: "Desarrolladora Frontend Senior · React".to_string()
            })
        );
        assert_eq!(result.suggestions[1].id, "ai-oferta-02");
        assert_eq!(result.suggestions[1].before, "CSS3, React, TypeScript, Accesibilidad web");
        assert_eq!(result.suggestions[1].after, "React, TypeScript, CSS3, Accesibilidad web");
        assert_eq!(
            result.suggestions[1].patch,
            Some(Patch::SkillsOrder {
                items: vec![
                    "React".to_string(),
                    "TypeScript".to_string(),
                    "CSS3".to_string(),
                    "Accesibilidad web".to_string(),
                ],
            })
        );
    }

    #[test]
    fn offer_response_falls_back_when_fields_are_missing_and_reports_errors() {
        let profile = sample();
        let current = JobOffer {
            title: "Título actual".to_string(),
            company: "Empresa".to_string(),
            must_have: vec!["React".to_string()],
            keywords: vec!["React".to_string()],
            language: "en".to_string(),
            ..JobOffer::default()
        };
        let response = gemini_wrapper(json!({
            "offer": { "title": "", "mustHave": [], "keywords": [], "language": "fr" },
            "suggestions": [{
                "title": "Consejo",
                "reason": "Falta un dato.",
                "before": "",
                "after": "",
                "category": "experience",
                "severity": "low",
                "target": { "type": "advice" }
            }]
        }));
        let result = parse_offer_response(&profile, &current, &response).expect("respuesta válida");
        assert_eq!(result.offer.title, "Título actual");
        assert_eq!(result.offer.must_have, vec!["React"]);
        assert_eq!(result.offer.keywords, vec!["React"]);
        assert_eq!(result.offer.language, "en");
        assert_eq!(result.suggestions[0].id, "ai-oferta-01");
        assert_eq!(result.suggestions[0].patch, None);

        let blocked = json!({ "promptFeedback": { "blockReason": "SAFETY" } });
        let error = parse_offer_response(&profile, &current, &blocked).unwrap_err();
        assert!(error.contains("SAFETY"));

        let empty = gemini_wrapper(json!({ "offer": {}, "suggestions": [] }));
        assert!(parse_offer_response(&profile, &current, &empty).is_err());

        let no_list = gemini_wrapper(json!({ "offer": {} }));
        assert!(parse_offer_response(&profile, &current, &no_list).is_err());
    }
}
