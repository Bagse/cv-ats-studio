//! Lectura de una oferta desde su enlace (fase 4).
//!
//! Descarga la página con `ureq`, intenta leer el bloque JSON-LD `JobPosting`
//! (el que usan muchos portales para Google for Jobs) y, si no existe,
//! convierte el HTML en texto legible. Algunos portales bloquean la lectura
//! automática: en ese caso la interfaz pide pegar el texto de la oferta.

use std::io::Read;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::CvError;

const MAX_BYTES: u64 = 2_500_000;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FetchedOffer {
    pub url: String,
    /// Texto listo para pegar en el analizador de ofertas.
    pub text: String,
    pub title: String,
    pub company: String,
    pub location: String,
    /// `json-ld` si se leyó el bloque estructurado o `html` si es texto de la página.
    pub source: String,
}

// ---------------------------------------------------------------------------
// Lectura del enlace
// ---------------------------------------------------------------------------

fn status_error(code: u16) -> CvError {
    match code {
        404 | 410 => CvError::new(
            "OFFER_FETCH_NOT_FOUND",
            format!("La oferta ya no existe o el enlace es incorrecto (HTTP {code})."),
        ),
        408 | 500..=599 => CvError::new(
            "OFFER_FETCH_NETWORK",
            format!("El portal no está disponible ahora mismo (HTTP {code}). Inténtalo de nuevo más tarde o pega el texto de la oferta."),
        ),
        _ => CvError::new(
            "OFFER_FETCH_BLOCKED",
            format!("El portal ha bloqueado la lectura automática (HTTP {code}). Copia el texto de la oferta y pégalo en el cuadro de texto."),
        ),
    }
}

fn decode_body(bytes: &[u8], content_type: &str) -> String {
    let lower = content_type.to_ascii_lowercase();
    if let Some(pos) = lower.find("charset=") {
        let rest = &content_type[pos + "charset=".len()..];
        let label = rest
            .split(|c| c == ';' || c == ' ' || c == '"' || c == '\'')
            .next()
            .unwrap_or("")
            .trim();
        if !label.is_empty() {
            if let Some(encoding) = encoding_rs::Encoding::for_label(label.as_bytes()) {
                if encoding != encoding_rs::UTF_8 {
                    let (text, _, _) = encoding.decode(bytes);
                    return text.into_owned();
                }
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// Descarga el enlace y devuelve el texto de la oferta. Bloqueante: desde
/// Tauri se llama dentro de `spawn_blocking`.
pub fn fetch(url: &str) -> Result<FetchedOffer, CvError> {
    let trimmed = url.trim();
    let lowered = trimmed.to_ascii_lowercase();
    if !(lowered.starts_with("http://") || lowered.starts_with("https://")) {
        return Err(CvError::new(
            "OFFER_FETCH_FORMAT",
            "La dirección debe empezar por http:// o https://. Si tienes el texto de la oferta, pégalo en el cuadro de texto.",
        ));
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .user_agent(USER_AGENT)
        .build();

    let response = match agent
        .get(trimmed)
        .set(
            "Accept",
            "text/html,application/xhtml+xml,application/json;q=0.9,text/plain;q=0.8,*/*;q=0.5",
        )
        .set("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .call()
    {
        Ok(response) => response,
        Err(ureq::Error::Status(code, _)) => return Err(status_error(code)),
        Err(ureq::Error::Transport(transport)) => {
            return Err(CvError::new(
                "OFFER_FETCH_NETWORK",
                format!("No se pudo conectar con el portal. Comprueba tu conexión y el enlace, o pega el texto de la oferta. ({transport})"),
            ))
        }
    };

    let final_url = response.get_url().to_string();
    let content_type = response.header("content-type").unwrap_or("").to_string();
    let lower_ct = content_type.to_ascii_lowercase();
    if !lower_ct.is_empty()
        && !(lower_ct.contains("html")
            || lower_ct.contains("text/plain")
            || lower_ct.contains("json")
            || lower_ct.contains("xml"))
    {
        return Err(CvError::new(
            "OFFER_FETCH_FORMAT",
            "El enlace apunta a un archivo o a un formato que no se puede leer como oferta (PDF, imagen, etc.). Abre la oferta, copia su texto y pégalo aquí.",
        ));
    }

    let mut bytes: Vec<u8> = Vec::new();
    response
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            CvError::new(
                "OFFER_FETCH_NETWORK",
                format!("La página se cortó antes de terminar de leerse: {error}"),
            )
        })?;

    let raw = decode_body(&bytes, &content_type);
    if raw.trim().is_empty() {
        return Err(CvError::new(
            "OFFER_FETCH_EMPTY",
            "La página llegó vacía. Prueba con otro enlace o pega el texto de la oferta.",
        ));
    }

    let fetched = parse_page(&raw, &final_url);
    if fetched.text.trim().chars().count() < 30 {
        return Err(CvError::new(
            "OFFER_FETCH_EMPTY",
            "La página no contiene texto legible de la oferta (puede que se cargue con JavaScript o pida iniciar sesión). Copia el texto y pégalo aquí.",
        ));
    }
    Ok(fetched)
}

/// Procesa el contenido de una página (HTML o JSON) sin tocar la red.
pub fn parse_page(raw: &str, url: &str) -> FetchedOffer {
    let trimmed = raw.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
            if let Some(ld) = job_from_ld(&value) {
                let text = text_from_ld(&ld, "");
                if text.chars().count() >= 30 {
                    return FetchedOffer {
                        url: url.to_string(),
                        text,
                        title: ld.title,
                        company: ld.company,
                        location: ld.location,
                        source: "json-ld".to_string(),
                    };
                }
            }
        }
        return FetchedOffer {
            url: url.to_string(),
            text: clean_lines(&html_to_text(trimmed)),
            title: String::new(),
            company: String::new(),
            location: String::new(),
            source: "html".to_string(),
        };
    }

    for block in json_ld_blocks(raw) {
        let Ok(value) = serde_json::from_str::<Value>(&block) else {
            continue;
        };
        let Some(ld) = job_from_ld(&value) else {
            continue;
        };
        let fallback = if ld.description.trim().is_empty() {
            html_to_text(raw)
        } else {
            String::new()
        };
        let text = text_from_ld(&ld, &fallback);
        if text.chars().count() >= 30 {
            return FetchedOffer {
                url: url.to_string(),
                text,
                title: ld.title,
                company: ld.company,
                location: ld.location,
                source: "json-ld".to_string(),
            };
        }
    }

    let page = html_offer_from(raw);
    FetchedOffer {
        url: url.to_string(),
        text: compose_offer_text(&page.title, &page.company, &page.location, &page.body),
        title: page.title,
        company: page.company,
        location: page.location,
        source: "html".to_string(),
    }
}

// ---------------------------------------------------------------------------
// JSON-LD JobPosting
// ---------------------------------------------------------------------------

struct JobLd {
    title: String,
    company: String,
    location: String,
    description: String,
}

fn find_job_posting(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(map) => {
            let is_posting = match map.get("@type") {
                Some(Value::String(kind)) => kind.eq_ignore_ascii_case("JobPosting"),
                Some(Value::Array(kinds)) => kinds.iter().any(|kind| {
                    kind.as_str()
                        .map_or(false, |kind| kind.eq_ignore_ascii_case("JobPosting"))
                }),
                _ => false,
            };
            if is_posting {
                return Some(value);
            }
            for key in ["@graph", "mainEntity", "itemListElement", "item"] {
                if let Some(child) = map.get(key) {
                    if let Some(found) = find_job_posting(child) {
                        return Some(found);
                    }
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_job_posting),
        _ => None,
    }
}

fn text_field(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => clean_spaces(&decode_entities(text)),
        Some(Value::Object(map)) => map
            .get("name")
            .and_then(Value::as_str)
            .map(|text| clean_spaces(&decode_entities(text)))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn extract_location(value: &Value) -> String {
    match value {
        Value::Array(items) => items
            .iter()
            .map(extract_location)
            .find(|text| !text.is_empty())
            .unwrap_or_default(),
        Value::Object(map) => {
            if let Some(address) = map.get("address") {
                match address {
                    Value::String(text) => return clean_spaces(text),
                    Value::Object(fields) => {
                        let mut parts: Vec<String> = Vec::new();
                        for key in ["addressLocality", "addressRegion", "addressCountry"] {
                            let part = text_field(fields.get(key));
                            if !part.is_empty() && !parts.iter().any(|p| p == &part) {
                                parts.push(part);
                            }
                        }
                        if !parts.is_empty() {
                            return parts.join(", ");
                        }
                    }
                    _ => {}
                }
            }
            text_field(Some(value))
        }
        Value::String(text) => clean_spaces(&decode_entities(text)),
        _ => String::new(),
    }
}

fn job_from_ld(value: &Value) -> Option<JobLd> {
    let posting = find_job_posting(value)?;
    let title = text_field(posting.get("title"));
    let company = text_field(posting.get("hiringOrganization"));
    let location = posting
        .get("jobLocation")
        .map(extract_location)
        .unwrap_or_default();
    let description_html = posting
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("");
    let description = clean_lines(&html_to_text(description_html));
    if title.is_empty() && description.trim().is_empty() {
        return None;
    }
    Some(JobLd {
        title: truncate_text(&title, 140),
        company: truncate_text(&company, 90),
        location: truncate_text(&location, 90),
        description,
    })
}

fn truncate_text(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    text.chars().take(max).collect::<String>().trim_end().to_string()
}

fn text_from_ld(ld: &JobLd, fallback_body: &str) -> String {
    let body = if ld.description.trim().is_empty() {
        fallback_body
    } else {
        &ld.description
    };
    compose_offer_text(&ld.title, &ld.company, &ld.location, body)
}

/// Antepone los datos básicos como líneas etiquetadas (`Puesto:`, `Empresa:`,
/// `Ubicación:`) para que el analizador de ofertas los reconozca aunque el
/// texto venga de una página HTML sin datos estructurados.
fn compose_offer_text(title: &str, company: &str, location: &str, body: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    if !title.is_empty() {
        lines.push(format!("Puesto: {title}"));
    }
    if !company.is_empty() {
        lines.push(format!("Empresa: {company}"));
    }
    if !location.is_empty() {
        lines.push(format!("Ubicación: {location}"));
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    let body = body.trim();
    if !body.is_empty() {
        lines.push(body.to_string());
    }
    clean_lines(&lines.join("\n"))
}

fn json_ld_blocks(html: &str) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    let mut from = 0usize;
    while let Some(start) = find_tag_ci(html, "<script", from) {
        let Some(open_end) = html[start..].find('>') else {
            break;
        };
        let tag = &html[start..start + open_end + 1];
        let content_start = start + open_end + 1;
        let Some(close_start) = find_ci(html, "</script", content_start) else {
            break;
        };
        if tag.to_ascii_lowercase().contains("ld+json") {
            blocks.push(html[content_start..close_start].to_string());
        }
        from = match html[close_start..].find('>') {
            Some(rel) => close_start + rel + 1,
            None => html.len(),
        };
    }
    blocks
}

fn raw_title_text(html: &str) -> String {
    let Some(start) = find_tag_ci(html, "<title", 0) else {
        return String::new();
    };
    let Some(open_end) = tag_end(html, start) else {
        return String::new();
    };
    let Some(close_start) = find_ci(html, "</title", open_end) else {
        return String::new();
    };
    clean_spaces(&decode_entities(&html[open_end..close_start]))
}

// ---------------------------------------------------------------------------
// HTML de una oferta sin JSON-LD
// ---------------------------------------------------------------------------

struct HtmlOffer {
    title: String,
    company: String,
    location: String,
    body: String,
}

/// Líneas de interfaz que muchos portales cuelan dentro del contenido
/// principal (botones, avisos, navegación) y que no forman parte de la oferta.
const BOILERPLATE_LINES: &[&str] = &[
    "back to jobs",
    "back to job search",
    "back to search results",
    "back to careers",
    "back to all jobs",
    "volver a la oferta",
    "volver a las ofertas",
    "volver al listado",
    "volver a empleos",
    "apply",
    "apply now",
    "apply for this job",
    "apply for this position",
    "easy apply",
    "autofill my application",
    "solicitar",
    "solicitar empleo",
    "solicitar esta oferta",
    "inscribirse",
    "postularme",
    "indicates a required field",
    "create alert",
    "crear alerta",
    "share",
    "share job",
    "save job",
    "print",
];

fn html_offer_from(raw: &str) -> HtmlOffer {
    let metas = meta_tags(raw);
    let cleaned = strip_noise(raw);
    let mut region = cleaned.as_str();
    for tag in ["main", "article"] {
        let blocks = top_level_blocks(&cleaned, tag);
        if let Some((start, end)) = blocks.into_iter().max_by_key(|(start, end)| end - start) {
            let candidate = &cleaned[start..end];
            let text = html_to_text(candidate);
            let chars = text.chars().filter(|c| !c.is_whitespace()).count();
            if chars >= 60 {
                region = candidate;
                break;
            }
        }
    }

    let page_title = raw_title_text(raw);
    let application_title = split_application_title(&page_title);
    let meta_value = |key: &str| -> String {
        metas
            .iter()
            .find(|(name, value)| name == key && !value.is_empty())
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    };

    let mut title = first_tag_text(region, "h1");
    if title.is_empty() {
        if let Some((position, _)) = &application_title {
            title = position.clone();
        }
    }
    if title.is_empty() {
        let og_title = meta_value("og:title");
        title = if og_title.is_empty() {
            page_title.clone()
        } else {
            og_title
        };
    }

    let mut company = application_title
        .as_ref()
        .map(|(_, company)| company.clone())
        .unwrap_or_default();
    if company.is_empty() {
        company = clean_spaces(&element_text_by_hint(region, "company", &["company:", "empresa:"]));
    }

    let mut location = element_text_by_hint(
        region,
        "location",
        &["location:", "ubicación:", "ubicacion:", "lugar:"],
    );
    if location.is_empty() {
        let og_description = meta_value("og:description");
        if looks_like_location(&og_description) {
            location = og_description;
        }
    }

    let title = truncate_text(&clean_spaces(&title), 140);
    let company = truncate_text(&clean_spaces(&company), 90);
    let location = truncate_text(&clean_spaces(&location), 90);
    let body = filter_offer_lines(&html_to_text(region), &title, &location);

    HtmlOffer {
        title,
        company,
        location,
        body,
    }
}

/// Reconoce títulos tipo «Job Application for Puesto at Empresa» (Greenhouse).
fn split_application_title(page_title: &str) -> Option<(String, String)> {
    const PREFIX: &str = "job application for ";
    let lower = page_title.to_ascii_lowercase();
    let rest_lower = lower.strip_prefix(PREFIX)?;
    let rest = &page_title[page_title.len() - rest_lower.len()..];
    let pos = rest_lower.rfind(" at ")?;
    let role = clean_spaces(&rest[..pos]);
    let company = clean_spaces(&rest[pos + " at ".len()..]);
    if role.is_empty()
        || company.is_empty()
        || role.chars().count() > 140
        || company.chars().count() > 60
        || company.contains('|')
    {
        return None;
    }
    Some((role, company))
}

fn looks_like_location(text: &str) -> bool {
    let text = clean_spaces(text);
    let len = text.chars().count();
    if !(2..=90).contains(&len) {
        return false;
    }
    if text.ends_with('.') || text.contains(". ") || text.contains('?') || text.contains('!') {
        return false;
    }
    if text.contains(',')
        || text.contains('•')
        || text.contains('·')
        || text.contains('|')
        || text.contains('–')
        || text.contains('—')
    {
        return true;
    }
    text.split_whitespace().count() <= 4
}

fn filter_offer_lines(text: &str, title: &str, location: &str) -> String {
    let title_key = clean_spaces(title).to_lowercase();
    let location_key = clean_spaces(location).to_lowercase();
    let mut kept: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = clean_spaces(raw);
        if line.is_empty() {
            kept.push(String::new());
            continue;
        }
        let lower = line.to_lowercase();
        let core = lower.trim_matches(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '←' | '→' | '«' | '»' | '<' | '>' | '·' | '•' | '-' | '–' | '—'
                )
        });
        if core.is_empty()
            || BOILERPLATE_LINES.contains(&core)
            || (!title_key.is_empty() && lower == title_key)
            || (!location_key.is_empty() && lower == location_key)
        {
            continue;
        }
        kept.push(line);
    }
    clean_lines(&kept.join("\n"))
}

/// Índice justo después del `>` que cierra la etiqueta que empieza en `start`,
/// ignorando los `>` que aparezcan dentro de comillas.
fn tag_end(html: &str, start: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i + 1),
            None => {}
        }
        i += 1;
    }
    None
}

/// Posición de la etiqueta de cierre que corresponde a la apertura en
/// `open_start`, contando anidamientos de la misma etiqueta.
fn matching_close(html: &str, open_start: usize, tag: &str) -> Option<usize> {
    let open = format!("<{tag}");
    let close = format!("</{tag}");
    let first_end = tag_end(html, open_start)?;
    if html[open_start..first_end].trim_end().ends_with("/>") {
        return Some(open_start);
    }
    let mut depth = 1usize;
    let mut pos = first_end;
    loop {
        let next_open = find_tag_ci(html, &open, pos);
        let next_close = find_tag_ci(html, &close, pos);
        match (next_open, next_close) {
            (Some(_), None) => {
                // Una apertura sin ningún cierre detrás: no hay bloque cerrado.
                return None;
            }
            (Some(o), Some(c)) if o < c => {
                let end = tag_end(html, o)?;
                if !html[o..end].trim_end().ends_with("/>") {
                    depth += 1;
                }
                pos = end;
            }
            (_, Some(c)) => {
                depth -= 1;
                if depth == 0 {
                    return Some(c);
                }
                pos = tag_end(html, c)?;
            }
            (None, None) => return None,
        }
    }
}

/// Bloques de nivel superior de una etiqueta (`<main>…</main>`, `<article>…</article>`).
fn top_level_blocks(html: &str, tag: &str) -> Vec<(usize, usize)> {
    let open = format!("<{tag}");
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while let Some(start) = find_tag_ci(html, &open, pos) {
        let Some(open_end) = tag_end(html, start) else {
            break;
        };
        if html[start..open_end].trim_end().ends_with("/>") {
            pos = open_end;
            continue;
        }
        match matching_close(html, start, tag) {
            Some(close_start) => {
                let Some(close_end) = tag_end(html, close_start) else {
                    break;
                };
                blocks.push((start, close_end));
                pos = close_end;
            }
            None => {
                blocks.push((start, html.len()));
                break;
            }
        }
    }
    blocks
}

fn first_tag_text(html: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let Some(start) = find_tag_ci(html, &open, 0) else {
        return String::new();
    };
    let Some(open_end) = tag_end(html, start) else {
        return String::new();
    };
    let Some(close_start) = matching_close(html, start, tag) else {
        return String::new();
    };
    if close_start < open_end {
        return String::new();
    }
    clean_spaces(&html_to_text(&html[open_end..close_start]))
}

/// Atributos `nombre="valor"` (también con comillas simples o sin comillas)
/// de una etiqueta de apertura.
fn parse_attrs(tag: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = tag.as_bytes();
    let mut i = 1usize;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/' {
        i += 1;
    }
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let key_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        let key = tag[key_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let value_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let value_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
            }
        }
        if !key.is_empty() {
            attrs.push((key, decode_entities(&value)));
        }
    }
    attrs
}

fn meta_tags(html: &str) -> Vec<(String, String)> {
    let mut metas = Vec::new();
    let mut from = 0usize;
    while let Some(start) = find_tag_ci(html, "<meta", from) {
        let Some(end) = tag_end(html, start) else {
            break;
        };
        let attrs = parse_attrs(&html[start..end]);
        let mut key = String::new();
        let mut content = String::new();
        for (name, value) in attrs {
            match name.as_str() {
                "property" | "name" | "itemprop" if key.is_empty() => {
                    key = value.to_ascii_lowercase();
                }
                "content" => content = value,
                _ => {}
            }
        }
        if !key.is_empty() && !content.trim().is_empty() {
            metas.push((key, clean_spaces(&content)));
        }
        from = end;
    }
    metas
}

/// Texto del primer elemento cuyo `class`/`id`/`itemprop` contiene `hint`
/// (por ejemplo `job__location` o `job__company`).
fn element_text_by_hint(html: &str, hint: &str, labels: &[&str]) -> String {
    let bytes = html.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(rel) = html[i..].find('<') else {
            break;
        };
        let start = i + rel;
        let after = start + 1;
        let Some(&first) = bytes.get(after) else {
            break;
        };
        if !first.is_ascii_alphabetic() {
            i = after;
            continue;
        }
        let Some(open_end) = tag_end(html, start) else {
            break;
        };
        let tag = &html[start..open_end];
        let name: String = tag[1..]
            .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let matched = parse_attrs(tag).iter().any(|(key, value)| {
            (key == "class" || key == "id" || key == "itemprop")
                && value.to_ascii_lowercase().contains(hint)
        });
        if matched && !name.is_empty() {
            if let Some(close_start) = matching_close(html, start, &name) {
                if close_start >= open_end {
                    let text = clean_spaces(&html_to_text(&html[open_end..close_start]));
                    let text = strip_label_prefix(&text, labels);
                    if valid_hint_text(&text) {
                        return text;
                    }
                }
            }
        }
        i = open_end;
    }
    String::new()
}

fn strip_label_prefix(text: &str, labels: &[&str]) -> String {
    let lower = text.to_lowercase();
    for label in labels {
        if lower.starts_with(label) {
            let rest = text[label.len()..].trim_start_matches(|c: char| {
                c == ':' || c == '：' || c.is_whitespace()
            });
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    text.to_string()
}

fn valid_hint_text(text: &str) -> bool {
    let len = text.chars().count();
    (2..=90).contains(&len)
        && !text.contains('\n')
        && !text.ends_with('.')
        && !text.contains(". ")
        && !text.contains('?')
        && !text.contains('!')
}

// ---------------------------------------------------------------------------
// HTML → texto
// ---------------------------------------------------------------------------

fn find_ci(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let hay = haystack.as_bytes();
    let ndl = needle.as_bytes();
    if ndl.is_empty() || from >= hay.len() || hay.len() - from < ndl.len() {
        return None;
    }
    let mut i = from;
    while i + ndl.len() <= hay.len() {
        if hay[i..i + ndl.len()].eq_ignore_ascii_case(ndl) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_tag_ci(haystack: &str, open_prefix: &str, from: usize) -> Option<usize> {
    let mut from = from;
    while let Some(pos) = find_ci(haystack, open_prefix, from) {
        let after = haystack.as_bytes().get(pos + open_prefix.len()).copied();
        if matches!(after, None | Some(b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r')) {
            return Some(pos);
        }
        from = pos + 1;
    }
    None
}

fn strip_blocks(html: &str, tag: &str) -> String {
    let mut out = html.to_string();
    let open = format!("<{tag}");
    let close = format!("</{tag}");
    loop {
        let Some(start) = find_tag_ci(&out, &open, 0) else {
            break;
        };
        let Some(open_rel) = out[start..].find('>') else {
            out.truncate(start);
            break;
        };
        let content_start = start + open_rel + 1;
        let end = match find_ci(&out, &close, content_start) {
            Some(close_start) => match out[close_start..].find('>') {
                Some(rel) => close_start + rel + 1,
                None => out.len(),
            },
            None => out.len(),
        };
        out.replace_range(start..end, " ");
    }
    out
}

fn strip_noise(html: &str) -> String {
    let mut cleaned = html.to_string();
    for tag in [
        "script", "style", "noscript", "svg", "template", "head", "nav", "footer", "form",
        "button", "select", "textarea", "dialog", "iframe",
    ] {
        cleaned = strip_blocks(&cleaned, tag);
    }
    // Comentarios HTML
    loop {
        let Some(start) = cleaned.find("<!--") else {
            break;
        };
        let Some(rel) = cleaned[start + 4..].find("-->") else {
            cleaned.truncate(start);
            break;
        };
        cleaned.replace_range(start..start + 4 + rel + 3, " ");
    }
    cleaned
}

fn block_tag(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "li"
            | "ul"
            | "ol"
            | "tr"
            | "td"
            | "th"
            | "table"
            | "section"
            | "article"
            | "blockquote"
            | "header"
            | "main"
            | "aside"
            | "dl"
            | "dt"
            | "dd"
    )
}

/// Convierte HTML en texto con una línea por bloque y viñetas `- ` para `<li>`.
pub fn html_to_text(html: &str) -> String {
    let cleaned = strip_noise(html);
    let mut out = String::with_capacity(cleaned.len());
    let mut rest = cleaned.as_str();

    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after = &rest[lt..];
        let Some(gt) = after.find('>') else {
            out.push_str(after);
            rest = "";
            break;
        };
        let tag = after[1..gt].trim();
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if closing {
            if block_tag(&name) {
                out.push('\n');
            }
        } else if matches!(name.as_str(), "br" | "hr") {
            out.push('\n');
        } else if name == "li" {
            out.push_str("\n- ");
        } else if block_tag(&name) {
            out.push('\n');
        }
        rest = &after[gt + 1..];
    }
    out.push_str(rest);

    let decoded = decode_entities(&out);
    clean_lines(&decoded)
}

fn clean_lines(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = clean_spaces(raw);
        if line.is_empty() {
            if !lines.is_empty() && !lines.last().map_or(true, |last| last.is_empty()) {
                lines.push(String::new());
            }
        } else {
            lines.push(line);
        }
    }
    while lines.first().map_or(false, |line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().map_or(false, |line| line.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

fn clean_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Decodifica entidades HTML con nombre y numéricas (`&amp;`, `&eacute;`, `&#8211;`).
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let semi = tail
            .char_indices()
            .take(14)
            .find(|(_, c)| *c == ';')
            .map(|(index, _)| index);
        let Some(semi) = semi else {
            out.push('&');
            rest = &rest[amp + 1..];
            continue;
        };
        let entity = &tail[1..semi];
        let decoded: Option<String> = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        } else {
            match entity {
                "amp" => Some("&".to_string()),
                "lt" => Some("<".to_string()),
                "gt" => Some(">".to_string()),
                "quot" => Some("\"".to_string()),
                "apos" => Some("'".to_string()),
                "nbsp" => Some(" ".to_string()),
                "ndash" => Some("–".to_string()),
                "mdash" => Some("—".to_string()),
                "laquo" => Some("«".to_string()),
                "raquo" => Some("»".to_string()),
                "hellip" => Some("…".to_string()),
                "bull" => Some("•".to_string()),
                "middot" => Some("·".to_string()),
                "rarr" => Some("→".to_string()),
                "larr" => Some("←".to_string()),
                "copy" => Some("©".to_string()),
                "reg" => Some("®".to_string()),
                "trade" => Some("™".to_string()),
                "euro" => Some("€".to_string()),
                "pound" => Some("£".to_string()),
                "aacute" => Some("á".to_string()),
                "eacute" => Some("é".to_string()),
                "iacute" => Some("í".to_string()),
                "oacute" => Some("ó".to_string()),
                "uacute" => Some("ú".to_string()),
                "ntilde" => Some("ñ".to_string()),
                "uuml" => Some("ü".to_string()),
                "ccedil" => Some("ç".to_string()),
                "Aacute" => Some("Á".to_string()),
                "Eacute" => Some("É".to_string()),
                "Iacute" => Some("Í".to_string()),
                "Oacute" => Some("Ó".to_string()),
                "Uacute" => Some("Ú".to_string()),
                "Ntilde" => Some("Ñ".to_string()),
                "Uuml" => Some("Ü".to_string()),
                "ordf" => Some("ª".to_string()),
                "ordm" => Some("º".to_string()),
                _ => None,
            }
        };

        if let Some(value) = decoded {
            out.push_str(&value);
            rest = &tail[semi + 1..];
        } else {
            out.push('&');
            rest = &rest[amp + 1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::parse_offer;

    #[test]
    fn extracts_job_posting_from_json_ld_and_html_description() {
        let html = r#"<!doctype html><html><head><title>Oferta - Portal</title>
            <script type="application/ld+json">
            {
              "@context": "https://schema.org",
              "@type": "JobPosting",
              "title": "Desarrolladora Frontend &amp; UI",
              "hiringOrganization": { "name": "Nova Salud" },
              "jobLocation": { "address": { "addressLocality": "Madrid", "addressRegion": "Madrid", "addressCountry": "ES" } },
              "description": "<p>En Nova Salud buscamos una desarrolladora frontend.</p><h2>Requisitos</h2><ul><li>React y TypeScript</li><li>Testing con Vitest &amp; Jest</li></ul>"
            }
            </script>
            </head><body><nav>Menú de navegación</nav><p>Ruido de página</p></body></html>"#;

        let fetched = parse_page(html, "https://example.com/oferta");
        assert_eq!(fetched.source, "json-ld");
        assert_eq!(fetched.title, "Desarrolladora Frontend & UI");
        assert_eq!(fetched.company, "Nova Salud");
        assert_eq!(fetched.location, "Madrid, ES");
        assert!(fetched.text.starts_with("Puesto: Desarrolladora Frontend & UI"));
        assert!(fetched.text.contains("Empresa: Nova Salud"));
        assert!(fetched.text.contains("- React y TypeScript"));
        assert!(fetched.text.contains("- Testing con Vitest & Jest"));
        assert!(!fetched.text.contains("<li>"));

        // El texto extraído se puede analizar directamente con el parser local.
        let offer = parse_offer(&fetched.text);
        assert_eq!(offer.title, "Desarrolladora Frontend & UI");
        assert_eq!(offer.company, "Nova Salud");
        assert_eq!(offer.must_have.len(), 2, "must: {:?}", offer.must_have);
    }

    #[test]
    fn converts_plain_html_to_text_and_decodes_entities() {
        let html = r#"<html><head><title>Backend Developer &amp; APIs</title>
            <style>.x { color: red; }</style>
            <script>var oculto = "no debe salir";</script></head>
            <body><nav><a href="/">Inicio</a></nav>
            <h1>Backend Developer &amp; APIs</h1>
            <p>Requisitos:</p><ul><li>Python &amp; Django</li><li>Ingl&eacute;s B2 &#8211; valorable</li></ul>
            <p>Beneficios: seguro m&eacute;dico &lt;privado&gt;</p>
            <footer>Aviso legal</footer></body></html>"#;

        let fetched = parse_page(html, "https://example.com/backend");
        assert_eq!(fetched.source, "html");
        assert_eq!(fetched.title, "Backend Developer & APIs");
        assert!(fetched.text.contains("Backend Developer & APIs"));
        assert!(fetched.text.contains("- Python & Django"));
        assert!(fetched.text.contains("- Inglés B2 – valorable"));
        assert!(fetched.text.contains("seguro médico <privado>"));
        assert!(!fetched.text.contains("oculto"));
        assert!(!fetched.text.contains("color: red"));
        assert!(!fetched.text.contains("Aviso legal"));
        assert!(!fetched.text.contains("Inicio"));

        let offer = parse_offer(&fetched.text);
        assert_eq!(offer.must_have.len(), 2, "must: {:?}", offer.must_have);
        assert_eq!(offer.language, "es");
    }

    #[test]
    fn reads_plain_json_job_posting() {
        let json = r#"{"@type":"JobPosting","title":"Data Analyst","hiringOrganization":{"name":"DataCo"},"description":"<p>Requirements</p><ul><li>SQL and Python</li><li>3+ years of experience</li></ul>"}"#;
        let fetched = parse_page(json, "https://api.example.com/job/1");
        assert_eq!(fetched.source, "json-ld");
        assert_eq!(fetched.title, "Data Analyst");
        assert!(fetched.text.contains("- SQL and Python"));
        assert!(fetched.text.contains("Puesto: Data Analyst"));
    }

    #[test]
    fn rejects_non_http_urls_before_network_access() {
        let error = fetch("file:///C:/ofertas/trabajo.html").unwrap_err();
        assert_eq!(error.code, "OFFER_FETCH_FORMAT");
        let error = fetch("ftp://example.com/oferta").unwrap_err();
        assert_eq!(error.code, "OFFER_FETCH_FORMAT");
        let error = fetch("").unwrap_err();
        assert_eq!(error.code, "OFFER_FETCH_FORMAT");
    }

    #[test]
    fn maps_http_errors_to_actionable_codes() {
        let not_found = status_error(404);
        assert_eq!(not_found.code, "OFFER_FETCH_NOT_FOUND");
        assert_eq!(status_error(410).code, "OFFER_FETCH_NOT_FOUND");

        let blocked = status_error(403);
        assert_eq!(blocked.code, "OFFER_FETCH_BLOCKED");
        assert!(blocked.message.contains("Copia el texto"));
        assert_eq!(status_error(429).code, "OFFER_FETCH_BLOCKED");

        let server = status_error(502);
        assert_eq!(server.code, "OFFER_FETCH_NETWORK");
    }

    #[test]
    fn decodes_named_and_numeric_entities() {
        assert_eq!(
            decode_entities("React &amp; TypeScript &lt;3 &#191;Listo? &#x20AC;5"),
            "React & TypeScript <3 ¿Listo? €5"
        );
        assert_eq!(decode_entities("A & B"), "A & B");
        assert_eq!(decode_entities("&nbsp;&aacute;&Ntilde;"), " áÑ");
        assert_eq!(decode_entities("texto &desconocido; más"), "texto &desconocido; más");
    }

    #[test]
    fn extracts_greenhouse_style_page_without_json_ld() {
        let html = r#"<!doctype html><html><head><meta charset="utf-8">
            <title>Job Application for Account Executive, Emerging Enterprise at Figma</title>
            <meta property="og:title" content="Account Executive, Emerging Enterprise"/>
            <meta property="og:description" content="San Francisco, CA • New York, NY • United States"/>
            </head><body>
            <main class="main font-secondary job-post"><div class="job-post-container">
              <div><a class="link" href="/figma">← Back to jobs</a></div>
              <div class="job__header"><div class="job__title">
                <h1 class="section-header">Account Executive, Emerging Enterprise</h1>
                <div class="job__location"><svg viewBox="0 0 24 24"><path d="M12 2"/></svg><div>San Francisco, CA • New York, NY • United States</div></div>
              </div></div>
              <button type="button" class="btn" aria-label="Apply">Apply</button>
              <div class="job__description body">
                <div><p>Figma is growing our team of passionate creatives and builders on a mission to make design accessible to all.</p></div>
                <h4>What you'll do at Figma:</h4>
                <ul><li>Maintaining and growing a targeted book of existing customers</li></ul>
                <h4>We'd love to hear from you if you have:</h4>
                <ul><li>Experience closing sales for a software or SaaS business</li><li>A sales methodology and process that creates value for customers</li></ul>
                <h4>While it's not required, it's an added plus if you also have:</h4>
                <ul><li>Experience selling solutions to technical audiences at executive level</li></ul>
              </div>
              <div class="job-alert"><p>Create a Job Alert</p><button class="link">Create alert</button></div>
              <div class="application--header"><h2>Apply for this job</h2>
                <p>indicates a required field</p><button type="button">Autofill my application</button></div>
              <form method="get" id="application-form" class="application--form">
                <label for="first_name">First Name<span>*</span></label><input id="first_name" type="text"/>
                <label for="preferred_name">Preferred First Name</label><input id="preferred_name" type="text"/>
                <label for="resume">Resume/CV</label><input id="resume" type="file"/>
                <select><option>Select...</option></select>
                <textarea>Cover letter</textarea>
                <button type="submit">Submit application</button>
              </form>
            </div></main>
            <footer class="footer"><p>Powered by Greenhouse</p></footer>
            </body></html>"#;

        let fetched = parse_page(html, "https://job-boards.greenhouse.io/figma/jobs/6280374004");
        assert_eq!(fetched.source, "html");
        assert_eq!(fetched.title, "Account Executive, Emerging Enterprise");
        assert_eq!(fetched.company, "Figma");
        assert_eq!(fetched.location, "San Francisco, CA • New York, NY • United States");
        assert!(fetched
            .text
            .starts_with("Puesto: Account Executive, Emerging Enterprise\nEmpresa: Figma\nUbicación: San Francisco, CA • New York, NY • United States"));
        assert!(fetched.text.contains("- Experience closing sales for a software or SaaS business"));
        assert!(fetched.text.contains("Figma is growing our team"));
        for noise in [
            "Back to jobs",
            "Apply for this job",
            "Autofill my application",
            "indicates a required field",
            "First Name",
            "Preferred First Name",
            "Resume/CV",
            "Submit application",
            "Powered by",
            "Create alert",
            "Select...",
        ] {
            assert!(!fetched.text.contains(noise), "noise «{noise}» en:\n{}", fetched.text);
        }

        let offer = parse_offer(&fetched.text);
        assert_eq!(offer.title, "Account Executive, Emerging Enterprise");
        assert_eq!(offer.company, "Figma");
        assert_eq!(offer.location, "San Francisco, CA • New York, NY • United States");
        for item in offer.must_have.iter().chain(offer.nice_to_have.iter()) {
            assert!(!item.contains("required field"), "basura en requisitos: {item}");
            assert!(!item.contains("First Name"), "basura en requisitos: {item}");
        }
    }

    #[test]
    fn html_prefers_main_or_article_and_drops_page_chrome() {
        let html = r#"<html><head><title>Data Analyst - Portal</title>
            <meta name="description" content="Oferta de empleo"></head>
            <body><div class="cookies">Aceptar cookies y política de privacidad</div>
            <article class="offer">
              <h1>Data Analyst</h1>
              <p>Empresa: DataCo</p>
              <p>Ubicación: Madrid (híbrido)</p>
              <p>Buscamos un analista de datos para nuestro equipo.</p>
              <h2>Requisitos</h2><ul><li>SQL y Python</li><li>Inglés B2</li></ul>
              <form><label>Email</label><input type="email"/><button>Enviar candidatura</button></form>
            </article>
            <aside class="related">Ofertas similares que quizá te interesen</aside>
            </body></html>"#;

        let fetched = parse_page(html, "https://example.com/oferta");
        assert_eq!(fetched.source, "html");
        assert_eq!(fetched.title, "Data Analyst");
        assert!(fetched.text.starts_with("Puesto: Data Analyst\n"));
        assert!(!fetched.text.contains("Aceptar cookies"));
        assert!(!fetched.text.contains("Ofertas similares"));
        assert!(!fetched.text.contains("Enviar candidatura"));
        assert!(!fetched.text.contains("Email"));

        let offer = parse_offer(&fetched.text);
        assert_eq!(offer.title, "Data Analyst");
        assert_eq!(offer.company, "DataCo");
        assert_eq!(offer.location, "Madrid (híbrido)");
        assert_eq!(offer.must_have, vec!["SQL y Python", "Inglés B2"]);
    }

    #[test]
    fn html_uses_og_title_and_og_description_as_fallback_metadata() {
        let html = r#"<html><head><title>Backend Engineer | Portal</title>
            <meta property="og:title" content="Backend Engineer"/>
            <meta property="og:description" content="Barcelona, España"/>
            </head><body><main>
            <h2>Backend Engineer</h2>
            <p>Buscamos un backend con experiencia en Go y PostgreSQL.</p>
            <ul><li>Go</li><li>PostgreSQL</li></ul>
            </main></body></html>"#;

        let fetched = parse_page(html, "https://example.com/backend");
        assert_eq!(fetched.title, "Backend Engineer");
        assert_eq!(fetched.company, "");
        assert_eq!(fetched.location, "Barcelona, España");
        assert!(fetched.text.starts_with("Puesto: Backend Engineer\nUbicación: Barcelona, España"));

        assert!(looks_like_location("Remoto"));
        assert!(looks_like_location("Madrid, España"));
        assert!(!looks_like_location("We are looking for a backend engineer to join our team."));
        assert!(!looks_like_location("Buscamos un desarrollador con ganas de aprender y crecer"));
    }
}
