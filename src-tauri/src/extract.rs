use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use crate::error::CvError;
use crate::models::{ExtractionResult, SourceSignals};
use crate::parser;
use crate::pdf_layout;

const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

pub fn extract_file(path: &Path) -> Result<ExtractionResult, CvError> {
    let metadata = fs::metadata(path).map_err(|error| {
        CvError::new(
            "FILE_READ_ERROR",
            format!("No se pudo abrir el archivo: {error}"),
        )
    })?;

    if metadata.len() > MAX_FILE_BYTES {
        return Err(CvError::new(
            "FILE_TOO_LARGE",
            "El archivo supera los 20 MB. Sube un CV más pequeño.",
        ));
    }

    let bytes = fs::read(path).map_err(|error| {
        CvError::new(
            "FILE_READ_ERROR",
            format!("No se pudo leer el archivo: {error}"),
        )
    })?;

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "CV".to_string());

    let kind = detect_kind(path, &bytes);
    let (raw, signals) = match kind {
        "PDF" => extract_pdf(&bytes)?,
        "DOCX" => extract_docx(&bytes)?,
        _ => (
            decode_text(&bytes),
            SourceSignals {
                known: true,
                ..SourceSignals::default()
            },
        ),
    };
    let raw_text = normalize_text(&raw);

    if raw_text.trim().is_empty() {
        return Err(if kind == "PDF" {
            CvError::new(
                "SCANNED_PDF",
                "El PDF no contiene texto seleccionable. Suele ocurrir con documentos escaneados: sube el DOCX original o un PDF con texto.",
            )
        } else {
            CvError::new(
                "EMPTY_DOCUMENT",
                "No se ha podido extraer texto del archivo. Comprueba que no esté vacío o dañado.",
            )
        });
    }

    let (profile, warnings) = parser::parse(&raw_text);

    Ok(ExtractionResult {
        file_name,
        file_type: kind.to_string(),
        profile,
        raw_text,
        warnings,
        signals,
    })
}

fn detect_kind(path: &Path, bytes: &[u8]) -> &'static str {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        "pdf" => "PDF",
        "docx" => "DOCX",
        "txt" | "text" | "md" => "TXT",
        _ => {
            if bytes.starts_with(b"%PDF") {
                "PDF"
            } else if bytes.starts_with(b"PK\x03\x04") {
                "DOCX"
            } else {
                "TXT"
            }
        }
    }
}

fn extract_pdf(bytes: &[u8]) -> Result<(String, SourceSignals), CvError> {
    let (text, two_columns) = pdf_layout::extract_layout(bytes)
        .map_err(|message| CvError::new("PDF_READ_ERROR", message))?;

    Ok((
        text,
        SourceSignals {
            known: true,
            two_columns,
            has_tables: false,
            has_images: contains_pdf_image(bytes),
        },
    ))
}

/// Busca el objeto de imagen típico de un PDF (`/Subtype /Image`).
fn contains_pdf_image(bytes: &[u8]) -> bool {
    let needle = b"/Subtype";
    bytes
        .windows(needle.len())
        .enumerate()
        .any(|(index, window)| {
            window == needle && {
                let start = index + needle.len();
                let end = (start + 16).min(bytes.len());
                bytes[start..end]
                    .windows(5)
                    .any(|candidate| candidate == b"/Image")
            }
        })
}

fn extract_docx(bytes: &[u8]) -> Result<(String, SourceSignals), CvError> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|error| {
        CvError::new(
            "DOCX_READ_ERROR",
            format!("No se pudo abrir el DOCX: {error}"),
        )
    })?;

    let has_images = (0..archive.len()).any(|index| {
        archive
            .by_index(index)
            .map(|entry| {
                entry
                    .name()
                    .map(|name| name.starts_with("word/media/"))
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    });

    let mut xml = String::new();
    {
        let mut document = archive.by_name("word/document.xml").map_err(|_| {
            CvError::new(
                "DOCX_READ_ERROR",
                "El archivo no parece un DOCX válido: falta word/document.xml.",
            )
        })?;
        document.read_to_string(&mut xml).map_err(|error| {
            CvError::new(
                "DOCX_READ_ERROR",
                format!("No se pudo leer el contenido del DOCX: {error}"),
            )
        })?;
    }

    let has_tables = xml.contains("<w:tbl") || xml.contains("<w:tbl>");
    let signals = SourceSignals {
        known: true,
        two_columns: false,
        has_tables,
        has_images,
    };

    Ok((docx_xml_to_text(&xml), signals))
}

fn decode_text(bytes: &[u8]) -> String {
    let (decoded, _, had_errors) = encoding_rs::UTF_8.decode(bytes);
    if had_errors {
        let (fallback, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
        fallback.into_owned()
    } else {
        decoded.into_owned()
    }
}

fn docx_xml_to_text(xml: &str) -> String {
    static TAB: OnceLock<Regex> = OnceLock::new();
    static BREAK: OnceLock<Regex> = OnceLock::new();
    static PARAGRAPH: OnceLock<Regex> = OnceLock::new();
    static CELL: OnceLock<Regex> = OnceLock::new();
    static TAG: OnceLock<Regex> = OnceLock::new();

    let tab = TAB.get_or_init(|| Regex::new(r"(?i)<w:tab[^>]*/>").expect("regex válida"));
    let line_break =
        BREAK.get_or_init(|| Regex::new(r"(?i)<w:br[^>]*/>").expect("regex válida"));
    let paragraph =
        PARAGRAPH.get_or_init(|| Regex::new(r"(?i)</w:p\s*>").expect("regex válida"));
    let cell = CELL.get_or_init(|| Regex::new(r"(?i)</w:tc\s*>").expect("regex válida"));
    let tag = TAG.get_or_init(|| Regex::new(r"(?s)<[^>]+>").expect("regex válida"));

    let mut text = tab.replace_all(xml, "\t").into_owned();
    text = line_break.replace_all(&text, "\n").into_owned();
    text = paragraph.replace_all(&text, "\n").into_owned();
    text = cell.replace_all(&text, "\t").into_owned();
    text = tag.replace_all(&text, "").into_owned();

    unescape_xml(&text)
}

fn unescape_xml(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();

    while let Some((index, character)) = chars.next() {
        if character != '&' {
            output.push(character);
            continue;
        }

        let rest = &input[index..];
        let Some(end) = rest.find(';') else {
            output.push('&');
            continue;
        };

        let entity = &rest[1..end];
        let replacement = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => None,
        };

        if let Some(value) = replacement {
            output.push(value);
            for _ in 0..end {
                chars.next();
            }
            continue;
        }

        let numeric = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .or_else(|| {
                entity
                    .strip_prefix('#')
                    .and_then(|decimal| decimal.parse::<u32>().ok())
            });

        if let Some(code) = numeric {
            if let Some(value) = char::from_u32(code) {
                output.push(value);
                for _ in 0..end {
                    chars.next();
                }
                continue;
            }
        }

        output.push('&');
    }

    output
}

pub fn normalize_text(text: &str) -> String {
    let text = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{00A0}', " ")
        .replace('\u{000C}', "\n");

    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0;

    for line in text.lines() {
        let cleaned = line.trim();
        if cleaned.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
            continue;
        }

        blank_run = 0;
        lines.push(cleaned.to_string());
    }

    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn normalizes_spaces_and_blank_lines() {
        let input = "  Nombre  \r\n\r\n\r\nExperiencia\u{00A0}laboral \r\n";
        assert_eq!(normalize_text(input), "Nombre\n\nExperiencia laboral");
    }

    #[test]
    fn unescapes_xml_entities() {
        assert_eq!(unescape_xml("A &amp; B &lt;C&gt;"), "A & B <C>");
    }

    #[test]
    fn extracts_text_from_docx() {
        let mut buffer = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buffer);
            zip.start_file("word/document.xml", SimpleFileOptions::default())
                .expect("archivo de prueba");
            zip.write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
                <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
                  <w:body>
                    <w:p><w:r><w:t>Ana Perez</w:t></w:r></w:p>
                    <w:p><w:r><w:t>Experiencia</w:t></w:r></w:p>
                  </w:body>
                </w:document>"#,
            )
            .expect("xml de prueba");
            zip.finish().expect("zip de prueba");
        }

        let (text, signals) = extract_docx(buffer.get_ref()).expect("extracción");
        assert!(text.contains("Ana Perez"));
        assert!(text.contains("Experiencia"));
        assert!(signals.known);
        assert!(!signals.has_tables);
        assert!(!signals.has_images);
    }

    /// Escribe un fixture en un archivo temporal para recorrer el mismo camino que la interfaz.
    fn extract_fixture(name: &str, bytes: &[u8]) -> ExtractionResult {
        let dir = std::env::temp_dir().join("cv-ats-studio-tests");
        fs::create_dir_all(&dir).expect("carpeta temporal");
        let path = dir.join(name);
        fs::write(&path, bytes).expect("fixture escrito");
        let result = extract_file(&path);
        let _ = fs::remove_file(&path);
        result.expect("extracción correcta")
    }

    #[test]
    fn extracts_and_parses_a_real_pdf() {
        let result = extract_fixture("cv-real.pdf", include_bytes!("../tests/fixtures/cv-real.pdf"));

        assert_eq!(result.file_type, "PDF");
        assert!(result.raw_text.contains("Carlos Ruiz Mendoza"));
        assert_eq!(result.profile.contact.full_name, "Carlos Ruiz Mendoza");
        assert_eq!(result.profile.contact.email, "carlos.ruiz@example.com");
        assert!(result.profile.contact.phone.contains("655"));
        assert!(result.profile.contact.linkedin.contains("carlosruizmendoza"));
        assert!(result.profile.contact.location.contains("Valencia"));
        assert_eq!(result.profile.language, "es");
        assert_eq!(result.profile.experience.len(), 1);
        assert!(result.profile.experience[0].role.contains("Ingeniero de Datos"));
        assert!(result.profile.experience[0].current);
        assert!(result.profile.experience[0].bullets.len() >= 2);
        assert_eq!(result.profile.education.len(), 1);
        assert!(result.profile.education[0]
            .degree
            .contains("Máster en Ciencia de Datos"));
        assert!(result.profile.education[0]
            .institution
            .contains("Universidad de Valencia"));
        assert!(result.profile.skills.len() >= 5);
        assert!(result.warnings.is_empty(), "avisos: {:?}", result.warnings);
    }

    #[test]
    fn extracts_and_parses_a_real_docx() {
        let result = extract_fixture("cv-real.docx", include_bytes!("../tests/fixtures/cv-real.docx"));

        assert_eq!(result.file_type, "DOCX");
        assert!(result.raw_text.contains("Marta López Serrano"));
        assert_eq!(result.profile.contact.full_name, "Marta López Serrano");
        assert_eq!(result.profile.contact.email, "marta.lopez@example.com");
        assert!(result.profile.contact.location.contains("Bilbao"));
        assert_eq!(result.profile.experience.len(), 1);
        assert!(result.profile.experience[0].company.contains("Estudio Norte"));
        assert_eq!(result.profile.education.len(), 1);
        assert_eq!(
            result.profile.education[0].degree,
            "Grado en Diseño Gráfico"
        );
        assert_eq!(result.profile.languages.len(), 2);
        assert!(result.warnings.is_empty(), "avisos: {:?}", result.warnings);
    }
}
