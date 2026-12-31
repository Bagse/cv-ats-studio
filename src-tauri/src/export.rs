//! Exportación del CV a DOCX y PDF con formato compatible con ATS.
//!
//! Ambos formatos comparten una lista de bloques para que el contenido sea
//! idéntico: una sola columna, texto real (sin imágenes ni tablas) y títulos de
//! sección estándar. Después de escribir el archivo se vuelve a leer con el
//! mismo extractor de la fase 1 para comprobar que un ATS puede interpretarlo.

use std::fs;
use std::path::Path;

use docx_rs::{
    AlignmentType, Docx, LineSpacing, PageMargin, Paragraph, ParagraphBorder,
    ParagraphBorderPosition, ParagraphBorders, Run, RunFonts,
};
use printpdf::{
    BuiltinFont, Color, Line, LinePoint, Mm, Op, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, Point, Pt, Rgb, TextItem,
};

use crate::error::CvError;
use crate::extract;
use crate::models::CvProfile;
use crate::templates::{hex, Rgb as SpecRgb, Spec, Template};

const A4_WIDTH_MM: f64 = 210.0;
const A4_HEIGHT_MM: f64 = 297.0;

/// Estilo tipográfico de un fragmento de texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextStyle {
    Regular,
    Bold,
    Italic,
}

/// Bloques neutros que después se pintan en DOCX o PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Name(String),
    Headline(String),
    Contact(String),
    Section(String),
    Entry {
        title: String,
        subtitle: String,
        dates: String,
    },
    Paragraph(String),
    Bullet(String),
    Line(String),
}

#[derive(Debug, Clone)]
struct Labels {
    summary: &'static str,
    experience: &'static str,
    education: &'static str,
    skills: &'static str,
    languages: &'static str,
    certifications: &'static str,
    projects: &'static str,
    present: &'static str,
}

fn labels(language: &str) -> Labels {
    if language == "en" {
        Labels {
            summary: "Professional Summary",
            experience: "Work Experience",
            education: "Education",
            skills: "Skills",
            languages: "Languages",
            certifications: "Certifications",
            projects: "Projects",
            present: "Present",
        }
    } else {
        Labels {
            summary: "Perfil profesional",
            experience: "Experiencia profesional",
            education: "Formación académica",
            skills: "Habilidades",
            languages: "Idiomas",
            certifications: "Certificaciones",
            projects: "Proyectos",
            present: "Actualidad",
        }
    }
}

fn clean(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn date_range(start: &str, end: &str, current: bool, present: &str) -> String {
    let end = if current { present } else { end };
    match (start.trim(), end.trim()) {
        ("", "") => String::new(),
        (start, "") => start.to_string(),
        ("", end) => end.to_string(),
        (start, end) => format!("{start} — {end}"),
    }
}

/// Convierte el perfil en la lista de bloques que comparten los dos formatos.
pub fn blocks(profile: &CvProfile) -> Vec<Block> {
    let labels = labels(&profile.language);
    let mut output: Vec<Block> = Vec::new();

    if !profile.contact.full_name.trim().is_empty() {
        output.push(Block::Name(clean(&profile.contact.full_name)));
    }
    if !profile.contact.headline.trim().is_empty() {
        output.push(Block::Headline(clean(&profile.contact.headline)));
    }

    let contact: Vec<String> = [
        profile.contact.email.trim(),
        profile.contact.phone.trim(),
        profile.contact.location.trim(),
        profile.contact.linkedin.trim(),
        profile.contact.website.trim(),
    ]
    .into_iter()
    .filter(|item| !item.is_empty())
    .map(|item| item.to_string())
    .collect();

    if !contact.is_empty() {
        output.push(Block::Contact(contact.join("  •  ")));
    }

    if !profile.summary.trim().is_empty() {
        output.push(Block::Section(labels.summary.to_string()));
        output.push(Block::Paragraph(clean(&profile.summary)));
    }

    let experience: Vec<&crate::models::Experience> = profile
        .experience
        .iter()
        .filter(|item| !(item.role.trim().is_empty() && item.company.trim().is_empty()))
        .collect();

    if !experience.is_empty() {
        output.push(Block::Section(labels.experience.to_string()));
        for item in experience {
            let subtitle = [item.company.trim(), item.location.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");

            output.push(Block::Entry {
                title: clean(&item.role),
                subtitle: subtitle,
                dates: date_range(&item.start, &item.end, item.current, labels.present),
            });

            for bullet in &item.bullets {
                let bullet = clean(bullet);
                if !bullet.is_empty() {
                    output.push(Block::Bullet(bullet));
                }
            }
        }
    }

    let education: Vec<&crate::models::Education> = profile
        .education
        .iter()
        .filter(|item| !(item.degree.trim().is_empty() && item.institution.trim().is_empty()))
        .collect();

    if !education.is_empty() {
        output.push(Block::Section(labels.education.to_string()));
        for item in education {
            let subtitle = [item.institution.trim(), item.location.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");

            output.push(Block::Entry {
                title: clean(&item.degree),
                subtitle,
                dates: date_range(&item.start, &item.end, item.current, labels.present),
            });

            let details = clean(&item.details);
            if !details.is_empty() {
                output.push(Block::Paragraph(details));
            }
        }
    }

    let skills: Vec<String> = profile
        .skills
        .iter()
        .map(|skill| clean(skill))
        .filter(|skill| !skill.is_empty())
        .collect();

    if !skills.is_empty() {
        output.push(Block::Section(labels.skills.to_string()));
        output.push(Block::Line(skills.join(" · ")));
    }

    let languages: Vec<String> = profile
        .languages
        .iter()
        .filter(|item| !item.name.trim().is_empty())
        .map(|item| {
            let level = clean(&item.level);
            if level.is_empty() {
                clean(&item.name)
            } else {
                format!("{} — {}", clean(&item.name), level)
            }
        })
        .collect();

    if !languages.is_empty() {
        output.push(Block::Section(labels.languages.to_string()));
        output.push(Block::Line(languages.join("   ·   ")));
    }

    let certifications: Vec<&crate::models::Certification> = profile
        .certifications
        .iter()
        .filter(|item| !item.name.trim().is_empty())
        .collect();

    if !certifications.is_empty() {
        output.push(Block::Section(labels.certifications.to_string()));
        for item in certifications {
            output.push(Block::Entry {
                title: clean(&item.name),
                subtitle: clean(&item.issuer),
                dates: clean(&item.date),
            });
        }
    }

    let projects: Vec<&crate::models::Project> = profile
        .projects
        .iter()
        .filter(|item| !item.name.trim().is_empty())
        .collect();

    if !projects.is_empty() {
        output.push(Block::Section(labels.projects.to_string()));
        for item in projects {
            output.push(Block::Entry {
                title: clean(&item.name),
                subtitle: clean(&item.url),
                dates: String::new(),
            });
            let description = clean(&item.description);
            if !description.is_empty() {
                output.push(Block::Paragraph(description));
            }
        }
    }

    for section in &profile.other {
        let lines: Vec<String> = section
            .lines
            .iter()
            .map(|line| clean(line))
            .filter(|line| !line.is_empty())
            .collect();

        if lines.is_empty() {
            continue;
        }

        let title = clean(&section.title);
        output.push(Block::Section(if title.is_empty() {
            "Información adicional".to_string()
        } else {
            title
        }));

        for line in lines {
            output.push(Block::Bullet(line));
        }
    }

    output
}

// ---------------------------------------------------------
// DOCX
// ---------------------------------------------------------

const DOCX_SANS: &str = "Calibri";
const DOCX_SERIF: &str = "Cambria";

fn mm_to_twips(value: f64) -> i32 {
    (value * 56.692_913).round().max(0.0) as i32
}

fn half_points(value: f64) -> usize {
    (value * 2.0).round().max(1.0) as usize
}

fn docx_run(text: &str, size_pt: f64, style: TextStyle, color: SpecRgb, font: &str) -> Run {
    let run = Run::new()
        .add_text(text.to_string())
        .size(half_points(size_pt))
        .color(hex(color))
        .fonts(RunFonts::new().ascii(font).hi_ansi(font));

    match style {
        TextStyle::Bold => run.bold(),
        TextStyle::Italic => run.italic(),
        TextStyle::Regular => run,
    }
}

fn docx_paragraph(
    text: &str,
    size_pt: f64,
    style: TextStyle,
    color: SpecRgb,
    font: &str,
    line_ratio: f64,
) -> Paragraph {
    Paragraph::new()
        .add_run(docx_run(text, size_pt, style, color, font))
        .line_spacing(
            LineSpacing::new()
                .line((line_ratio * 240.0).round() as i32)
                .after(20),
        )
}

/// Filete inferior de párrafo (los ATS lo ignoran; solo es decoración).
fn with_bottom_border(paragraph: Paragraph, spec: &Spec) -> Paragraph {
    if spec.rule_thickness <= 0.0 {
        return paragraph;
    }

    let border = ParagraphBorders::with_empty().set(
        ParagraphBorder::new(ParagraphBorderPosition::Bottom)
            .size(((spec.rule_thickness * 8.0).round() as usize).max(2))
            .space(1)
            .color(hex(spec.rule)),
    );

    let mut paragraph = paragraph;
    paragraph.property.borders = Some(border);
    paragraph
}

pub fn export_docx(
    profile: &CvProfile,
    template: Template,
    path: &Path,
) -> Result<Vec<String>, CvError> {
    let spec = template.spec();
    let font = if spec.serif { DOCX_SERIF } else { DOCX_SANS };
    let header_align = if spec.header_center {
        AlignmentType::Center
    } else {
        AlignmentType::Left
    };

    let mut document = Docx::new()
        .page_size(11906, 16838)
        .page_margin(
            PageMargin::new()
                .top(mm_to_twips(spec.margin_top))
                .bottom(mm_to_twips(spec.margin_bottom))
                .left(mm_to_twips(spec.margin_side))
                .right(mm_to_twips(spec.margin_side)),
        )
        .default_fonts(RunFonts::new().ascii(font).hi_ansi(font));

    let mut blocks = blocks(profile).into_iter().peekable();

    while let Some(block) = blocks.next() {
        let next_is_contact = matches!(blocks.peek(), Some(Block::Contact(_)));

        let paragraph = match block {
            Block::Name(text) => {
                let text = if spec.name_uppercase {
                    text.to_uppercase()
                } else {
                    text
                };

                let paragraph = docx_paragraph(
                    &text,
                    spec.name_size,
                    TextStyle::Bold,
                    spec.name_color(),
                    font,
                    1.1,
                )
                .align(header_align);

                if spec.header_rule && !next_is_contact {
                    with_bottom_border(paragraph, &spec)
                } else {
                    paragraph
                }
            }
            Block::Headline(text) => docx_paragraph(
                &text,
                spec.headline_size,
                if spec.headline_italic {
                    TextStyle::Italic
                } else {
                    TextStyle::Bold
                },
                spec.body,
                font,
                1.2,
            )
            .align(header_align),
            Block::Contact(text) => {
                let paragraph = docx_paragraph(
                    &text,
                    spec.contact_size,
                    TextStyle::Regular,
                    spec.muted,
                    font,
                    1.2,
                )
                .align(header_align);

                if spec.header_rule {
                    with_bottom_border(paragraph, &spec)
                } else {
                    paragraph
                }
            }
            Block::Section(text) => {
                let text = if spec.section_uppercase {
                    text.to_uppercase()
                } else {
                    text
                };

                let paragraph = docx_paragraph(
                    &text,
                    spec.section_size,
                    TextStyle::Bold,
                    spec.section_color(),
                    font,
                    1.2,
                )
                .line_spacing(
                    LineSpacing::new()
                        .before(mm_to_twips(spec.section_before) as u32)
                        .after(30),
                );

                if spec.section_rule {
                    with_bottom_border(paragraph, &spec)
                } else {
                    paragraph
                }
            }
            Block::Entry {
                title,
                subtitle,
                dates,
            } => {
                let mut paragraph = Paragraph::new();
                if !title.is_empty() {
                    paragraph = paragraph.add_run(docx_run(
                        &title,
                        spec.role_size,
                        TextStyle::Bold,
                        spec.dark,
                        font,
                    ));
                }
                if !dates.is_empty() {
                    paragraph = paragraph.add_run(docx_run(
                        &format!("    {dates}"),
                        spec.dates_size,
                        TextStyle::Regular,
                        spec.muted,
                        font,
                    ));
                }
                if !subtitle.is_empty() {
                    paragraph = paragraph.add_run(docx_run(
                        &subtitle,
                        spec.subtitle_size,
                        TextStyle::Regular,
                        spec.muted,
                        font,
                    ));
                }
                paragraph.line_spacing(
                    LineSpacing::new()
                        .line((spec.line_ratio * 240.0).round() as i32)
                        .before(mm_to_twips(spec.entry_before) as u32)
                        .after(10),
                )
            }
            Block::Paragraph(text) => docx_paragraph(
                &text,
                spec.body_size,
                TextStyle::Regular,
                spec.body,
                font,
                spec.line_ratio,
            ),
            Block::Bullet(text) => docx_paragraph(
                &format!("• {text}"),
                spec.body_size,
                TextStyle::Regular,
                spec.body,
                font,
                spec.line_ratio,
            )
            .indent(Some(mm_to_twips(spec.bullet_indent)), None, None, None),
            Block::Line(text) => docx_paragraph(
                &text,
                spec.body_size,
                TextStyle::Regular,
                spec.body,
                font,
                spec.line_ratio,
            ),
        };

        document = document.add_paragraph(paragraph);
    }

    let mut buffer = std::io::Cursor::new(Vec::new());
    document.pack(&mut buffer).map_err(|error| {
        CvError::new(
            "EXPORT_DOCX_ERROR",
            format!("No se pudo generar el DOCX: {error}"),
        )
    })?;

    fs::write(path, buffer.into_inner()).map_err(|error| {
        CvError::new(
            "EXPORT_WRITE_ERROR",
            format!("No se pudo guardar el archivo: {error}"),
        )
    })?;

    Ok(Vec::new())
}

// ---------------------------------------------------------
// PDF
// ---------------------------------------------------------

/// Anchos de los caracteres de Helvetica y Helvetica-Bold (unidades de 1/1000 em).
fn ascii_width(character: char, bold: bool) -> Option<u16> {
    let value = match character {
        ' ' => 278,
        '!' => {
            if bold {
                333
            } else {
                278
            }
        }
        '"' => {
            if bold {
                474
            } else {
                355
            }
        }
        '#' | '$' => 556,
        '%' => 889,
        '&' => {
            if bold {
                722
            } else {
                667
            }
        }
        '\'' => {
            if bold {
                238
            } else {
                191
            }
        }
        '(' | ')' => 333,
        '*' => 389,
        '+' => 584,
        ',' | '.' => 278,
        '-' => 333,
        '/' => 278,
        '0'..='9' => 556,
        ':' | ';' => {
            if bold {
                333
            } else {
                278
            }
        }
        '<' | '=' | '>' => 584,
        '?' => {
            if bold {
                611
            } else {
                556
            }
        }
        '@' => {
            if bold {
                975
            } else {
                1015
            }
        }
        'A' => {
            if bold {
                722
            } else {
                667
            }
        }
        'B' | 'C' | 'D' => 722,
        'E' => 667,
        'F' => {
            if bold {
                611
            } else {
                611
            }
        }
        'G' => 778,
        'H' => 722,
        'I' => 278,
        'J' => {
            if bold {
                556
            } else {
                500
            }
        }
        'K' => {
            if bold {
                722
            } else {
                667
            }
        }
        'L' => {
            if bold {
                611
            } else {
                556
            }
        }
        'M' => 833,
        'N' => 722,
        'O' => 778,
        'P' => 667,
        'Q' => 778,
        'R' => 722,
        'S' => 667,
        'T' => 611,
        'U' => 722,
        'V' => 667,
        'W' => 944,
        'X' | 'Y' => 667,
        'Z' => 611,
        '[' | ']' => {
            if bold {
                333
            } else {
                278
            }
        }
        '\\' => {
            if bold {
                278
            } else {
                278
            }
        }
        '^' => {
            if bold {
                584
            } else {
                469
            }
        }
        '_' => 556,
        '`' => 333,
        'a' => {
            if bold {
                556
            } else {
                556
            }
        }
        'b' => {
            if bold {
                611
            } else {
                556
            }
        }
        'c' => {
            if bold {
                556
            } else {
                500
            }
        }
        'd' => {
            if bold {
                611
            } else {
                556
            }
        }
        'e' => 556,
        'f' => {
            if bold {
                333
            } else {
                278
            }
        }
        'g' => {
            if bold {
                611
            } else {
                556
            }
        }
        'h' => {
            if bold {
                611
            } else {
                556
            }
        }
        'i' => {
            if bold {
                278
            } else {
                222
            }
        }
        'j' => {
            if bold {
                278
            } else {
                222
            }
        }
        'k' => {
            if bold {
                556
            } else {
                500
            }
        }
        'l' => {
            if bold {
                278
            } else {
                222
            }
        }
        'm' => {
            if bold {
                889
            } else {
                833
            }
        }
        'n' => {
            if bold {
                611
            } else {
                556
            }
        }
        'o' => {
            if bold {
                611
            } else {
                556
            }
        }
        'p' => {
            if bold {
                611
            } else {
                556
            }
        }
        'q' => {
            if bold {
                611
            } else {
                556
            }
        }
        'r' => {
            if bold {
                389
            } else {
                333
            }
        }
        's' => {
            if bold {
                556
            } else {
                500
            }
        }
        't' => {
            if bold {
                333
            } else {
                278
            }
        }
        'u' => {
            if bold {
                611
            } else {
                556
            }
        }
        'v' => {
            if bold {
                556
            } else {
                500
            }
        }
        'w' => {
            if bold {
                778
            } else {
                722
            }
        }
        'x' => {
            if bold {
                556
            } else {
                500
            }
        }
        'y' => {
            if bold {
                556
            } else {
                500
            }
        }
        'z' => {
            if bold {
                500
            } else {
                500
            }
        }
        '{' | '}' => {
            if bold {
                389
            } else {
                334
            }
        }
        '|' => {
            if bold {
                280
            } else {
                260
            }
        }
        '~' => 584,
        _ => return None,
    };

    Some(value)
}

fn base_character(character: char) -> char {
    match character {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ñ' => 'n',
        'Ñ' => 'N',
        'ç' => 'c',
        'Ç' => 'C',
        '–' | '—' => '-',
        '“' | '”' | '„' => '"',
        '‘' | '’' => '\'',
        '•' | '·' => '*',
        other => other,
    }
}

fn text_width_mm(text: &str, size_pt: f64, bold: bool) -> f64 {
    let units: f64 = text
        .chars()
        .map(|character| {
            let base = base_character(character);
            ascii_width(base, bold).unwrap_or(556) as f64
        })
        .sum();

    units / 1000.0 * size_pt * (25.4 / 72.0)
}

fn wrap_text(text: &str, size_pt: f64, bold: bool, max_width_mm: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };

        if text_width_mm(&candidate, size_pt, bold) <= max_width_mm || current.is_empty() {
            current = candidate;
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

struct PdfWriter<'a> {
    spec: &'a Spec,
    pages: Vec<Vec<Op>>,
    current: Vec<Op>,
    y: f64,
}

/// printpdf trabaja con `f32` en sus unidades tipográficas.
fn mm(value: f64) -> Mm {
    Mm(value as f32)
}

fn pt(value: f64) -> Pt {
    Pt(value as f32)
}

impl<'a> PdfWriter<'a> {
    fn new(spec: &'a Spec) -> Self {
        Self {
            spec,
            pages: Vec::new(),
            current: Vec::new(),
            y: spec.top_y(),
        }
    }

    /// Cierra la página en curso y devuelve todas las páginas con contenido.
    fn finish(mut self) -> Vec<Vec<Op>> {
        let last = std::mem::take(&mut self.current);
        if !last.is_empty() {
            self.pages.push(last);
        }

        self.pages
            .into_iter()
            .filter(|ops| !ops.is_empty())
            .collect()
    }

    fn color(value: SpecRgb) -> Color {
        Color::Rgb(Rgb::new(value.0, value.1, value.2, None))
    }

    fn start_page(&mut self) {
        let finished = std::mem::take(&mut self.current);
        self.pages.push(finished);
        self.y = self.spec.top_y();
    }

    /// Reserva espacio vertical y empieza página si no cabe.
    fn reserve(&mut self, height_mm: f64) {
        if self.y - height_mm < self.spec.margin_bottom {
            self.start_page();
        }
    }

    fn font(&self, style: TextStyle) -> BuiltinFont {
        match (self.spec.serif, style) {
            (false, TextStyle::Bold) => BuiltinFont::HelveticaBold,
            (false, TextStyle::Italic) => BuiltinFont::HelveticaOblique,
            (false, TextStyle::Regular) => BuiltinFont::Helvetica,
            (true, TextStyle::Bold) => BuiltinFont::TimesBold,
            (true, TextStyle::Italic) => BuiltinFont::TimesItalic,
            (true, TextStyle::Regular) => BuiltinFont::TimesRoman,
        }
    }

    fn text_at(
        &mut self,
        x_mm: f64,
        text: &str,
        size_pt: f64,
        style: TextStyle,
        color: SpecRgb,
    ) {
        if text.is_empty() {
            return;
        }

        self.current.push(Op::SetFillColor {
            col: Self::color(color),
        });
        self.current.push(Op::StartTextSection);
        self.current.push(Op::SetTextCursor {
            pos: Point::new(mm(x_mm), mm(self.y)),
        });
        self.current.push(Op::SetFont {
            font: PdfFontHandle::Builtin(self.font(style)),
            size: pt(size_pt),
        });
        self.current.push(Op::ShowText {
            items: vec![TextItem::Text(text.to_string())],
        });
        self.current.push(Op::EndTextSection);
    }

    fn rule(&mut self, color: SpecRgb) {
        if self.spec.rule_thickness <= 0.0 {
            return;
        }

        self.current.push(Op::SetOutlineColor {
            col: Self::color(color),
        });
        self.current
            .push(Op::SetOutlineThickness { pt: pt(self.spec.rule_thickness) });
        self.current.push(Op::DrawLine {
            line: Line {
                points: vec![
                    LinePoint {
                        p: Point::new(mm(self.spec.margin_side), mm(self.y)),
                        bezier: false,
                    },
                    LinePoint {
                        p: Point::new(mm(A4_WIDTH_MM - self.spec.margin_side), mm(self.y)),
                        bezier: false,
                    },
                ],
                is_closed: false,
            },
        });
    }

    /// Escribe un párrafo con salto de línea y devuelve el alto consumido.
    fn paragraph(
        &mut self,
        text: &str,
        size_pt: f64,
        style: TextStyle,
        color: SpecRgb,
        indent_mm: f64,
        line_ratio: f64,
    ) {
        let bold = style == TextStyle::Bold;
        let max_width = A4_WIDTH_MM - 2.0 * self.spec.margin_side - indent_mm;
        let lines = wrap_text(text, size_pt, bold, max_width);
        let line_height = size_pt * (25.4 / 72.0) * line_ratio;

        for line in &lines {
            self.reserve(line_height);
            self.y -= line_height;
            let x = self.spec.margin_side + indent_mm;
            self.text_at(x, line, size_pt, style, color);
        }
    }

    /// Párrafo centrado (cabecera de las plantillas con encabezado centrado).
    fn centered_paragraph(
        &mut self,
        text: &str,
        size_pt: f64,
        style: TextStyle,
        color: SpecRgb,
        line_ratio: f64,
    ) {
        let bold = style == TextStyle::Bold;
        let max_width = A4_WIDTH_MM - 2.0 * self.spec.margin_side;
        let lines = wrap_text(text, size_pt, bold, max_width);
        let line_height = size_pt * (25.4 / 72.0) * line_ratio;

        for line in &lines {
            self.reserve(line_height);
            self.y -= line_height;
            let width = text_width_mm(line, size_pt, bold);
            let x = ((A4_WIDTH_MM - width) / 2.0).max(self.spec.margin_side);
            self.text_at(x, line, size_pt, style, color);
        }
    }

    fn header_paragraph(
        &mut self,
        text: &str,
        size_pt: f64,
        style: TextStyle,
        color: SpecRgb,
        line_ratio: f64,
    ) {
        if self.spec.header_center {
            self.centered_paragraph(text, size_pt, style, color, line_ratio);
        } else {
            self.paragraph(text, size_pt, style, color, 0.0, line_ratio);
        }
    }
}

pub fn export_pdf(
    profile: &CvProfile,
    template: Template,
    path: &Path,
) -> Result<Vec<String>, CvError> {
    let spec = template.spec();
    let mut writer = PdfWriter::new(&spec);
    let content_width = A4_WIDTH_MM - 2.0 * spec.margin_side;
    let mut previous_was_section = false;

    for block in blocks(profile) {
        let is_section = matches!(&block, Block::Section(_));
        match block {
            Block::Name(text) => {
                let text = if spec.name_uppercase {
                    text.to_uppercase()
                } else {
                    text
                };
                writer.reserve(10.0);
                writer.header_paragraph(
                    &text,
                    spec.name_size,
                    TextStyle::Bold,
                    spec.name_color(),
                    1.12,
                );
            }
            Block::Headline(text) => {
                let style = if spec.headline_italic {
                    TextStyle::Italic
                } else {
                    TextStyle::Bold
                };
                writer.header_paragraph(&text, spec.headline_size, style, spec.body, 1.2);
            }
            Block::Contact(text) => {
                writer.header_paragraph(
                    &text,
                    spec.contact_size,
                    TextStyle::Regular,
                    spec.muted,
                    1.2,
                );
                if spec.header_rule {
                    writer.y -= 1.5;
                    writer.rule(spec.rule);
                    writer.y -= 1.0;
                }
            }
            Block::Section(text) => {
                let text = if spec.section_uppercase {
                    text.to_uppercase()
                } else {
                    text
                };
                writer.reserve(14.0);
                writer.y -= spec.section_before;
                writer.paragraph(
                    &text,
                    spec.section_size,
                    TextStyle::Bold,
                    spec.section_color(),
                    0.0,
                    1.2,
                );
                if spec.section_rule {
                    writer.y -= 1.0;
                    writer.rule(spec.rule);
                }
                writer.y -= 1.0;
            }
            Block::Entry {
                title,
                subtitle,
                dates,
            } => {
                if !previous_was_section {
                    writer.reserve(spec.entry_before + 1.5);
                    writer.y -= spec.entry_before;
                }
                writer.reserve(12.0);

                if dates.is_empty() {
                    writer.paragraph(
                        &title,
                        spec.role_size,
                        TextStyle::Bold,
                        spec.dark,
                        0.0,
                        1.2,
                    );
                } else {
                    let dates_width = text_width_mm(&dates, spec.dates_size, false);
                    let title_width = text_width_mm(&title, spec.role_size, true);
                    let available = content_width - dates_width - 4.0;

                    if title_width <= available {
                        writer.y -= spec.role_size * (25.4 / 72.0) * 1.2;
                        writer.text_at(
                            spec.margin_side,
                            &title,
                            spec.role_size,
                            TextStyle::Bold,
                            spec.dark,
                        );
                        writer.text_at(
                            A4_WIDTH_MM - spec.margin_side - dates_width,
                            &dates,
                            spec.dates_size,
                            TextStyle::Regular,
                            spec.muted,
                        );
                    } else {
                        writer.paragraph(
                            &title,
                            spec.role_size,
                            TextStyle::Bold,
                            spec.dark,
                            0.0,
                            1.2,
                        );
                        writer.paragraph(
                            &dates,
                            spec.dates_size,
                            TextStyle::Regular,
                            spec.muted,
                            0.0,
                            1.2,
                        );
                    }
                }

                if !subtitle.is_empty() {
                    writer.paragraph(
                        &subtitle,
                        spec.subtitle_size,
                        TextStyle::Regular,
                        spec.muted,
                        0.0,
                        1.2,
                    );
                }
            }
            Block::Paragraph(text) => {
                writer.paragraph(
                    &text,
                    spec.body_size,
                    TextStyle::Regular,
                    spec.body,
                    0.0,
                    spec.line_ratio,
                );
            }
            Block::Bullet(text) => {
                writer.paragraph(
                    &format!("•  {text}"),
                    spec.body_size,
                    TextStyle::Regular,
                    spec.body,
                    spec.bullet_indent,
                    spec.line_ratio,
                );
            }
            Block::Line(text) => {
                writer.paragraph(
                    &text,
                    spec.body_size,
                    TextStyle::Regular,
                    spec.body,
                    0.0,
                    spec.line_ratio,
                );
            }
        }

        previous_was_section = is_section;
    }

    let pages = writer.finish();
    let pdf_pages: Vec<PdfPage> = pages
        .into_iter()
        .map(|ops| PdfPage::new(mm(A4_WIDTH_MM), mm(A4_HEIGHT_MM), ops))
        .collect();

    let mut document = PdfDocument::new("Curriculum");
    let mut warnings: Vec<printpdf::PdfWarnMsg> = Vec::new();
    let bytes = document
        .with_pages(pdf_pages)
        .save(&PdfSaveOptions::default(), &mut warnings);

    fs::write(path, bytes).map_err(|error| {
        CvError::new(
            "EXPORT_WRITE_ERROR",
            format!("No se pudo guardar el archivo: {error}"),
        )
    })?;

    Ok(warnings
        .iter()
        .map(|warning| format!("{warning:?}"))
        .collect())
}

// ---------------------------------------------------------
// Comprobación de lectura (lo que vería un ATS)
// ---------------------------------------------------------

/// Vuelve a leer el archivo generado y comprueba que se entiende bien.
pub fn verify(path: &Path, profile: &CvProfile) -> (Vec<String>, bool) {
    let mut checks: Vec<String> = Vec::new();
    let mut ok = true;

    let extracted = match extract::extract_file(path) {
        Ok(result) => result,
        Err(error) => {
            return (
                vec![format!("No se pudo releer el archivo: {}", error.message)],
                false,
            )
        }
    };

    let raw = normalize(&extracted.raw_text);

    let name = profile.contact.full_name.trim();
    if !name.is_empty() {
        let found = raw.contains(&normalize(name));
        ok &= found;
        checks.push(if found {
            format!("Nombre reconocido: {name}")
        } else {
            "No se ha podido releer el nombre".to_string()
        });
    }

    let email = profile.contact.email.trim();
    if !email.is_empty() {
        let found = raw.contains(&normalize(email));
        ok &= found;
        checks.push(if found {
            format!("Email reconocido: {email}")
        } else {
            "No se ha podido releer el email".to_string()
        });
    }

    let phone = profile.contact.phone.trim();
    if !phone.is_empty() {
        let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
        let raw_digits: String = extracted
            .raw_text
            .chars()
            .filter(|character| character.is_ascii_digit())
            .collect();
        let found = digits.len() >= 6 && raw_digits.contains(&digits);
        if found {
            checks.push("Teléfono reconocido".to_string());
        } else {
            checks.push("El teléfono se ha escrito, pero no se ha podido releer".to_string());
        }
    }

    let expected_experience = profile
        .experience
        .iter()
        .filter(|item| !item.role.trim().is_empty())
        .count();
    if expected_experience > 0 {
        let found = extracted.profile.experience.len() >= expected_experience;
        ok &= found;
        checks.push(if found {
            format!("{expected_experience} puestos detectados al releer")
        } else {
            format!(
                "Se esperaban {expected_experience} puestos y se han releído {}",
                extracted.profile.experience.len()
            )
        });
    }

    let titles = section_titles(profile);
    if !titles.is_empty() {
        let missing: Vec<String> = titles
            .iter()
            .filter(|title| !raw.contains(&normalize(title)))
            .cloned()
            .collect();

        if missing.is_empty() {
            checks.push(format!("{} secciones localizadas", titles.len()));
        } else {
            checks.push(format!(
                "No se localizaron estas secciones: {}",
                missing.join(", ")
            ));
        }
    }

    (checks, ok)
}

fn section_titles(profile: &CvProfile) -> Vec<String> {
    let labels = labels(&profile.language);
    let mut titles: Vec<String> = Vec::new();

    if !profile.summary.trim().is_empty() {
        titles.push(labels.summary.to_string());
    }
    if !profile.experience.is_empty() {
        titles.push(labels.experience.to_string());
    }
    if !profile.education.is_empty() {
        titles.push(labels.education.to_string());
    }
    if !profile.skills.is_empty() {
        titles.push(labels.skills.to_string());
    }
    if !profile.languages.is_empty() {
        titles.push(labels.languages.to_string());
    }
    if !profile.certifications.is_empty() {
        titles.push(labels.certifications.to_string());
    }
    if !profile.projects.is_empty() {
        titles.push(labels.projects.to_string());
    }

    for section in &profile.other {
        if !section.lines.is_empty() && !section.title.trim().is_empty() {
            titles.push(section.title.clone());
        }
    }

    titles
}

fn normalize(value: &str) -> String {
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
            '•' | '·' | '–' | '—' => ' ',
            other => other,
        };

        if mapped.is_alphanumeric() || mapped.is_whitespace() || mapped == '@' || mapped == '.' {
            output.push(mapped);
        } else {
            output.push(' ');
        }
    }

    output.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Certification, Contact, Education, Experience, LanguageItem, Project};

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
                details: "Especialidad en Ingeniería del Software.".to_string(),
            }],
            skills: vec![
                "React".to_string(),
                "TypeScript".to_string(),
                "Accesibilidad web".to_string(),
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

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("cv-ats-studio-export");
        fs::create_dir_all(&dir).expect("carpeta temporal");
        dir.join(name)
    }

    #[test]
    fn blocks_cover_every_section() {
        let blocks = blocks(&sample());
        let sections: Vec<&str> = blocks
            .iter()
            .filter_map(|block| match block {
                Block::Section(title) => Some(title.as_str()),
                _ => None,
            })
            .collect();

        assert_eq!(
            sections,
            vec![
                "Perfil profesional",
                "Experiencia profesional",
                "Formación académica",
                "Habilidades",
                "Idiomas",
                "Proyectos"
            ]
        );
    }

    #[test]
    fn wraps_text_without_cutting_words() {
        let lines = wrap_text(
            "Desarrolladora frontend con seis años de experiencia creando interfaces accesibles",
            9.4,
            false,
            60.0,
        );

        assert!(lines.len() > 1);
        assert!(lines
            .iter()
            .all(|line| text_width_mm(line, 9.4, false) <= 60.5));
        assert_eq!(lines.join(" "), "Desarrolladora frontend con seis años de experiencia creando interfaces accesibles");
    }

    #[test]
    fn exports_docx_and_reads_it_back() {
        let profile = sample();
        let path = temp_path("cv-test.docx");

        export_docx(&profile, Template::Classic, &path).expect("exportación DOCX");
        let (checks, ok) = verify(&path, &profile);
        let _ = fs::remove_file(&path);

        assert!(ok, "comprobaciones: {checks:?}");
        assert!(checks.iter().any(|check| check.contains("Lucía")));
        assert!(checks.iter().any(|check| check.contains("secciones localizadas")));
    }

    #[test]
    fn exports_pdf_and_reads_it_back() {
        let profile = sample();
        let path = temp_path("cv-test.pdf");

        export_pdf(&profile, Template::Classic, &path).expect("exportación PDF");
        let (checks, ok) = verify(&path, &profile);
        let _ = fs::remove_file(&path);

        assert!(ok, "comprobaciones: {checks:?}");
        assert!(checks.iter().any(|check| check.contains("Lucía")));
    }

    #[test]
    fn every_template_stays_readable() {
        let profile = sample();

        for template in [
            Template::Classic,
            Template::Compact,
            Template::Executive,
            Template::Modern,
            Template::Minimal,
        ] {
            let pdf = temp_path(&format!("cv-{}.pdf", template.id()));
            export_pdf(&profile, template, &pdf).expect("exportación PDF");
            let (checks, ok) = verify(&pdf, &profile);
            let _ = fs::remove_file(&pdf);
            assert!(ok, "{:?} no se relee bien: {checks:?}", template);

            let docx = temp_path(&format!("cv-{}.docx", template.id()));
            export_docx(&profile, template, &docx).expect("exportación DOCX");
            let (checks, ok) = verify(&docx, &profile);
            let _ = fs::remove_file(&docx);
            assert!(ok, "{:?} no se relee bien en DOCX: {checks:?}", template);
        }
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
            summary: "Senior frontend engineer with 6 years of experience building accessible, fast and maintainable web applications. Specialized in React, TypeScript and component design systems.".to_string(),
            experience: vec![Experience {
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
                ],
            }],
            education: vec![Education {
                id: "edu-1".to_string(),
                degree: "B.S. in Computer Science".to_string(),
                institution: "University of Texas at Austin".to_string(),
                location: "Austin, TX".to_string(),
                start: "2015".to_string(),
                end: "2019".to_string(),
                current: false,
                details: "Focus on software engineering.".to_string(),
            }],
            skills: vec![
                "React".to_string(),
                "TypeScript".to_string(),
                "Next.js".to_string(),
                "Accessibility (WCAG)".to_string(),
            ],
            languages: vec![LanguageItem {
                id: "lang-1".to_string(),
                name: "English".to_string(),
                level: "Native".to_string(),
            }],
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
                description: "Desktop application to analyze and tailor resumes to job offers.".to_string(),
            }],
            other: vec![],
        }
    }

    #[test]
    fn english_profile_exports_readably_in_every_template() {
        let profile = english_sample();
        let exported = blocks(&profile);
        let sections: Vec<&str> = exported
            .iter()
            .filter_map(|block| match block {
                Block::Section(title) => Some(title.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            sections,
            vec![
                "Professional Summary",
                "Work Experience",
                "Education",
                "Skills",
                "Languages",
                "Certifications",
                "Projects"
            ]
        );

        for template in [
            Template::Classic,
            Template::Compact,
            Template::Executive,
            Template::Modern,
            Template::Minimal,
        ] {
            let pdf = temp_path(&format!("cv-en-{}.pdf", template.id()));
            export_pdf(&profile, template, &pdf).expect("exportación PDF");
            let (checks, ok) = verify(&pdf, &profile);
            let _ = fs::remove_file(&pdf);
            assert!(ok, "{:?} no se relee bien en inglés (PDF): {checks:?}", template);
            assert!(checks.iter().any(|check| check.contains("Alex Morgan")));
            assert!(
                checks.iter().any(|check| check == "7 secciones localizadas"),
                "faltan secciones en inglés (PDF) para {:?}: {checks:?}",
                template
            );

            let docx = temp_path(&format!("cv-en-{}.docx", template.id()));
            export_docx(&profile, template, &docx).expect("exportación DOCX");
            let (checks, ok) = verify(&docx, &profile);
            let _ = fs::remove_file(&docx);
            assert!(ok, "{:?} no se relee bien en inglés (DOCX): {checks:?}", template);
            assert!(
                checks.iter().any(|check| check == "7 secciones localizadas"),
                "faltan secciones en inglés (DOCX) para {:?}: {checks:?}",
                template
            );
        }
    }
}
