//! Extracción de texto de PDF con control propio del espaciado.
//!
//! `pdf_extract::extract_text_from_mem` usa un umbral de 0,1 em para decidir
//! cuándo hay un espacio entre caracteres. Muchos PDF generados por navegadores
//! y procesadores de texto colocan cada grupo de glifos con su propia matriz, así
//! que ese umbral tan bajo termina partiendo palabras («C arlo s»). Aquí
//! recogemos la posición real de cada glifo y reconstruimos el texto con un
//! umbral relativo al tamaño de la fuente, que separa palabras sin romperlas.

use euclid::vec2;
use pdf_extract::{output_doc, Document, MediaBox, OutputDev, OutputError, Transform};

/// Fracción del tamaño de fuente a partir de la cual un hueco es un espacio.
const SPACE_RATIO: f64 = 0.18;
/// Diferencia vertical (relativa) que se considera un salto de línea.
const ROW_RATIO: f64 = 0.5;
/// Hueco (en em) que separa dos bloques de texto de la misma fila, como dos columnas.
const SEGMENT_GAP_RATIO: f64 = 2.6;
/// Ancho mínimo del pasillo entre columnas (en puntos).
const MIN_GUTTER_PT: f64 = 18.0;
/// Fracción del ancho del contenido que debe ocupar el pasillo como mínimo.
const MIN_GUTTER_RATIO: f64 = 0.045;
/// Fracción mínima del ancho que debe ocupar cada columna.
const MIN_COLUMN_RATIO: f64 = 0.2;

#[derive(Debug, Clone)]
pub struct Glyph {
    pub text: String,
    pub x: f64,
    pub end: f64,
    pub y: f64,
    pub size: f64,
}

struct Collector {
    pages: Vec<Vec<Glyph>>,
    flip: Transform,
}

impl Collector {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            flip: Transform::identity(),
        }
    }
}

impl OutputDev for Collector {
    fn begin_page(
        &mut self,
        _page_num: u32,
        media_box: &MediaBox,
        _art_box: Option<(f64, f64, f64, f64)>,
    ) -> Result<(), OutputError> {
        self.flip = Transform::row_major(
            1.,
            0.,
            0.,
            -1.,
            0.,
            media_box.ury - media_box.lly,
        );
        self.pages.push(Vec::new());
        Ok(())
    }

    fn end_page(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        _spacing: f64,
        font_size: f64,
        character: &str,
    ) -> Result<(), OutputError> {
        let position = trm.post_transform(&self.flip);
        let scaled = trm.transform_vector(vec2(font_size, font_size));
        let mut size = scaled.y.abs();
        if !size.is_finite() || size <= 0.0 {
            size = font_size.abs();
        }
        if !size.is_finite() || size <= 0.0 {
            size = 10.0;
        }
        let x = if position.m31.is_finite() { position.m31 } else { 0.0 };
        let y = if position.m32.is_finite() { position.m32 } else { 0.0 };
        let width = if width.is_finite() { width } else { 0.0 };

        if let Some(page) = self.pages.last_mut() {
            page.push(Glyph {
                text: character.to_string(),
                x,
                end: x + width * size,
                y,
                size,
            });
        }

        Ok(())
    }

    fn begin_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_word(&mut self) -> Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Bloque de texto reconstruido a partir de glifos de una misma fila.
#[derive(Debug, Clone)]
struct TextLine {
    y: f64,
    x: f64,
    end: f64,
    size: f64,
    text: String,
}

/// Agrupa los glifos en filas y separa los bloques que comparten fila pero
/// pertenecen a sitios distintos (columnas, títulos con fechas a la derecha...).
fn build_lines(page: &[Glyph], space_ratio: f64) -> Vec<TextLine> {
    let glyphs: Vec<&Glyph> = page
        .iter()
        .filter(|glyph| glyph.text != "\u{0}" && !glyph.text.is_empty())
        .collect();

    if glyphs.is_empty() {
        return Vec::new();
    }

    // Muchos PDF escriben los espacios como glifos propios. Cuando es así,
    // las métricas de fuente pueden venir incompletas (sobre todo en negrita)
    // y los huecos calculados no son fiables: solo se usa un hueco muy grande.
    let explicit_spaces = glyphs.iter().filter(|glyph| glyph.text == " ").count();
    let threshold = if explicit_spaces >= 2 { 1.0 } else { space_ratio };

    let sample = (glyphs.len() / 5).clamp(2, 12);
    let head: f64 = glyphs.iter().take(sample).map(|glyph| glyph.y).sum::<f64>() / sample as f64;
    let tail: f64 = glyphs.iter().rev().take(sample).map(|glyph| glyph.y).sum::<f64>() / sample as f64;
    let descending = head > tail;

    let mut indexed: Vec<(f64, &Glyph)> = glyphs
        .into_iter()
        .map(|glyph| {
            // Se normaliza el eje vertical para poder ordenar siempre de arriba abajo.
            let y = if descending { glyph.y } else { -glyph.y };
            (y, glyph)
        })
        .collect();

    indexed.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut rows: Vec<Vec<(f64, &Glyph)>> = Vec::new();
    for entry in indexed {
        let size = glyph_size(entry.1, 10.0);
        let same_row = rows.last().is_some_and(|row| {
            let reference = row[0];
            let reference_size = glyph_size(reference.1, 10.0);
            (reference.0 - entry.0).abs() <= reference_size.max(size) * ROW_RATIO
        });

        if same_row {
            rows.last_mut().expect("fila existente").push(entry);
        } else {
            rows.push(vec![entry]);
        }
    }

    let mut lines: Vec<TextLine> = Vec::new();

    for mut row in rows {
        row.sort_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap_or(std::cmp::Ordering::Equal));
        let row_y = row[0].0;
        let mut current: Option<TextLine> = None;

        for (_, glyph) in row {
            let size = glyph_size(glyph, 10.0);

            match current.as_mut() {
                Some(line) => {
                    let gap = glyph.x - line.end;
                    if gap > size.max(line.size) * SEGMENT_GAP_RATIO {
                        lines.push(line.clone());
                        current = Some(TextLine {
                            y: row_y,
                            x: glyph.x,
                            end: glyph.end,
                            size,
                            text: glyph.text.clone(),
                        });
                        continue;
                    }

                    if gap > size * threshold && !line.text.ends_with(' ') {
                        line.text.push(' ');
                    }

                    line.text.push_str(&glyph.text);
                    line.end = glyph.end.max(line.end);
                    line.size = line.size.max(size);
                }
                None => {
                    current = Some(TextLine {
                        y: row_y,
                        x: glyph.x,
                        end: glyph.end,
                        size,
                        text: glyph.text.clone(),
                    });
                }
            }
        }

        if let Some(line) = current {
            lines.push(line);
        }
    }

    lines
}

fn glyph_size(glyph: &Glyph, fallback: f64) -> f64 {
    if glyph.size > 0.1 {
        glyph.size
    } else {
        fallback
    }
}

/// Busca un pasillo vertical libre que separe dos columnas de texto.
///
/// Devuelve el rango `(inicio, fin)` del hueco. Solo acepta huecos donde ambos
/// lados contienen suficiente texto y que no parezcan una tabla (título a la
/// izquierda y fecha alineada a la derecha).
fn find_gutter(lines: &[TextLine]) -> Option<(f64, f64)> {
    if lines.len() < 6 {
        return None;
    }

    let min_x = lines.iter().map(|line| line.x).fold(f64::INFINITY, f64::min);
    let max_x = lines.iter().map(|line| line.end).fold(f64::NEG_INFINITY, f64::max);
    let content_width = max_x - min_x;

    if !content_width.is_finite() || content_width <= 0.0 {
        return None;
    }

    // Mapa de ocupación horizontal en franjas de 1 punto.
    let bins = content_width.ceil() as usize + 1;
    let mut covered = vec![false; bins];
    for line in lines {
        let start = ((line.x.min(line.end) - min_x).max(0.0)) as usize;
        let end = (((line.end.max(line.x) - min_x).max(0.0)) as usize).min(bins - 1);
        for bin in covered.iter_mut().take(end + 1).skip(start) {
            *bin = true;
        }
    }

    let min_gutter = MIN_GUTTER_PT.max(content_width * MIN_GUTTER_RATIO);
    let mut best: Option<(f64, f64)> = None;

    let mut index = 0;
    while index < bins {
        if covered[index] {
            index += 1;
            continue;
        }

        let start = index;
        while index < bins && !covered[index] {
            index += 1;
        }
        let width = (index - start) as f64;

        if width < min_gutter {
            continue;
        }

        let gap_start = min_x + start as f64;
        let gap_end = min_x + index as f64;

        let mut left = 0usize;
        let mut right = 0usize;
        let mut crossing = 0usize;

        for line in lines {
            if line.end.max(line.x) <= gap_start + 1.0 {
                left += 1;
            } else if line.x.min(line.end) >= gap_end - 1.0 {
                right += 1;
            } else {
                crossing += 1;
            }
        }

        // Una tabla de título y fecha alinea los finales de la columna derecha.
        // En un CV a dos columnas la columna derecha tiene finales muy variados.
        let right_ends: Vec<f64> = lines
            .iter()
            .filter(|line| line.x.min(line.end) >= gap_end - 1.0)
            .map(|line| line.end.max(line.x))
            .collect();
        let right_spread = match (
            right_ends.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            right_ends.iter().copied().fold(f64::INFINITY, f64::min),
        ) {
            (max, min) if max.is_finite() && min.is_finite() => max - min,
            _ => 0.0,
        };

        let table_like = right_spread < content_width * 0.08;
        let left_width = gap_start - min_x;
        let right_width = max_x - gap_end;
        let viable = !table_like
            && left >= 3
            && right >= 3
            && crossing * 4 <= lines.len()
            && left_width >= content_width * MIN_COLUMN_RATIO
            && right_width >= content_width * MIN_COLUMN_RATIO;

        if viable && best.is_none_or(|(best_start, best_end)| width > best_end - best_start) {
            best = Some((gap_start, gap_end));
        }
    }

    best
}

/// Une las líneas que usan la tipografía más grande de la página: suelen ser
/// el nombre completo repartido en varias líneas.
fn merge_display_lines(mut column: Vec<TextLine>) -> Vec<TextLine> {
    if column.len() < 2 {
        return column;
    }

    let max_size = column.iter().map(|line| line.size).fold(0.0, f64::max);
    if max_size <= 0.0 {
        return column;
    }

    let mut sizes: Vec<f64> = column.iter().map(|line| line.size).collect();
    sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let reference = sizes[sizes.len() / 4];

    // Solo se unen si destacan claramente sobre el texto normal.
    if reference <= 0.0 || max_size < reference * 1.5 {
        return column;
    }

    let is_display = |line: &TextLine| line.size >= max_size * 0.85;

    let mut merged: Vec<TextLine> = Vec::new();
    let mut pending: Option<TextLine> = None;

    for line in column.drain(..) {
        match pending.as_mut() {
            Some(previous) if is_display(previous) && is_display(&line) => {
                previous.text.push(' ');
                previous.text.push_str(&line.text);
                previous.end = previous.end.max(line.end);
                previous.size = previous.size.max(line.size);
            }
            Some(_) => {
                merged.push(pending.take().expect("línea pendiente"));
                pending = Some(line);
            }
            None => pending = Some(line),
        }
    }

    if let Some(line) = pending {
        merged.push(line);
    }

    merged
}

fn order_columns(lines: Vec<TextLine>) -> Vec<TextLine> {
    let Some((_gap_start, gap_end)) = find_gutter(&lines) else {
        return merge_display_lines(lines);
    };

    let mut left: Vec<TextLine> = Vec::new();
    let mut right: Vec<TextLine> = Vec::new();

    for line in lines {
        let start = line.x.min(line.end);
        if start < gap_end {
            left.push(line);
        } else {
            right.push(line);
        }
    }

    let sort = |column: &mut Vec<TextLine>| {
        column.sort_by(|a, b| {
            b.y.partial_cmp(&a.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });
    };

    sort(&mut left);
    sort(&mut right);

    let left_chars: usize = left.iter().map(|line| line.text.len()).sum();
    let right_chars: usize = right.iter().map(|line| line.text.len()).sum();

    // La columna con más texto suele ser la principal y contiene el nombre.
    let (first, second) = if left_chars >= right_chars {
        (left, right)
    } else {
        (right, left)
    };

    let mut ordered = merge_display_lines(first);
    ordered.extend(merge_display_lines(second));
    ordered
}

/// Reconstruye el texto a partir de la posición de cada glifo.
#[allow(dead_code)]
pub fn layout_text(pages: &[Vec<Glyph>], space_ratio: f64) -> String {
    layout_with_signals(pages, space_ratio).0
}

/// Como `layout_text`, pero indica también si había dos columnas.
pub fn layout_with_signals(pages: &[Vec<Glyph>], space_ratio: f64) -> (String, bool) {
    let mut output = String::new();
    let mut two_columns = false;

    for (page_index, page) in pages.iter().enumerate() {
        if page_index > 0 {
            output.push('\n');
        }

        let raw_lines = build_lines(page, space_ratio);
        if find_gutter(&raw_lines).is_some() {
            two_columns = true;
        }
        let lines = order_columns(raw_lines);
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                output.push('\n');
            }
            output.push_str(line.text.trim_end());
        }
    }

    (output, two_columns)
}

/// Extrae el texto de un PDF en memoria conservando palabras completas.
#[allow(dead_code)]
pub fn extract_text(bytes: &[u8]) -> Result<String, String> {
    extract_layout(bytes).map(|(text, _)| text)
}

/// Extrae el texto y las señales de formato (dos columnas) de un PDF.
pub fn extract_layout(bytes: &[u8]) -> Result<(String, bool), String> {
    let mut doc = Document::load_mem(bytes).map_err(|error| error.to_string())?;

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if doc.is_encrypted() {
            doc.decrypt("").map_err(|error| error.to_string())?;
        }

        let mut collector = Collector::new();
        output_doc(&doc, &mut collector).map_err(|error| error.to_string())?;
        Ok::<_, String>(layout_with_signals(&collector.pages, SPACE_RATIO))
    }));

    match result {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(error),
        Err(_) => Err("El PDF está dañado o usa un formato que no se puede leer.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilds_words_from_positions() {
        let glyphs: Vec<Glyph> = [
            ("C", 10.0, 7.0),
            ("a", 17.0, 5.5),
            ("r", 22.5, 3.5),
            ("l", 26.0, 2.5),
            ("o", 28.5, 5.5),
            ("s", 34.0, 5.0),
            ("R", 45.0, 7.0),
            ("u", 52.0, 5.5),
        ]
        .iter()
        .map(|(text, x, width)| Glyph {
            text: text.to_string(),
            x: *x,
            end: x + width,
            y: 700.0,
            size: 11.0,
        })
        .collect();

        assert_eq!(layout_text(&[glyphs], SPACE_RATIO), "Carlos Ru");
    }

    #[test]
    fn keeps_explicit_spaces_and_breaks_lines() {
        let glyphs: Vec<Glyph> = [("A", 10.0, 7.0, 700.0), ("B", 18.0, 7.0, 700.0), ("C", 10.0, 7.0, 685.0)]
            .iter()
            .map(|(text, x, width, y)| Glyph {
                text: text.to_string(),
                x: *x,
                end: x + width,
                y: *y,
                size: 11.0,
            })
            .collect();

        assert_eq!(layout_text(&[glyphs], SPACE_RATIO), "AB\nC");
    }

    /// Coloca una línea de texto con glifos separados como los de un PDF real.
    fn line_glyphs(text: &str, x: f64, y: f64, size: f64) -> Vec<Glyph> {
        let mut glyphs = Vec::new();
        let mut cursor = x;

        for character in text.chars() {
            glyphs.push(Glyph {
                text: character.to_string(),
                x: cursor,
                end: cursor + size * 0.5,
                y,
                size,
            });
            cursor += size * 0.55;
        }

        glyphs
    }

    #[test]
    fn reads_two_columns_separately_and_joins_large_name() {
        let mut page: Vec<Glyph> = Vec::new();
        page.extend(line_glyphs("NOMBRE", 200.0, 760.0, 24.0));
        page.extend(line_glyphs("APELLIDO", 200.0, 730.0, 24.0));
        page.extend(line_glyphs("Experiencia laboral y mas texto", 200.0, 700.0, 10.0));
        page.extend(line_glyphs("Puesto de ejemplo amplio", 200.0, 685.0, 10.0));
        page.extend(line_glyphs("Contacto", 10.0, 750.0, 10.0));
        page.extend(line_glyphs("telefono de contacto", 10.0, 730.0, 10.0));
        page.extend(line_glyphs("correo electronico", 10.0, 710.0, 10.0));

        let text = layout_text(&[page], SPACE_RATIO);

        assert_eq!(
            text,
            "NOMBRE APELLIDO\nExperiencia laboral y mas texto\nPuesto de ejemplo amplio\nContacto\ntelefono de contacto\ncorreo electronico"
        );
    }
}
