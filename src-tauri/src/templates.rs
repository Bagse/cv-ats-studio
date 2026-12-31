//! Plantillas visuales del CV.
//!
//! Todas comparten la misma estructura de bloques (una columna, texto real y
//! títulos estándar) para que sigan siendo legibles por un ATS. Lo que cambia
//! es la tipografía, los tamaños, los colores y los filetes de separación.

pub type Rgb = (f32, f32, f32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Template {
    #[default]
    Classic,
    Compact,
    Executive,
    Modern,
    Minimal,
}

impl Template {
    pub fn from_id(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "compact" | "compacto" => Self::Compact,
            "executive" | "ejecutivo" => Self::Executive,
            "modern" | "moderno" => Self::Modern,
            "minimal" | "minimalista" => Self::Minimal,
            _ => Self::Classic,
        }
    }

    #[allow(dead_code)]
    pub fn id(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Compact => "compact",
            Self::Executive => "executive",
            Self::Modern => "modern",
            Self::Minimal => "minimal",
        }
    }

    pub fn spec(self) -> Spec {
        match self {
            Self::Classic => classic(),
            Self::Compact => compact(),
            Self::Executive => executive(),
            Self::Modern => modern(),
            Self::Minimal => minimal(),
        }
    }
}

/// Parámetros de una plantilla. Las medidas están en milímetros o puntos
/// tipográficos, según el nombre del campo.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub serif: bool,
    pub header_center: bool,
    pub name_uppercase: bool,
    pub name_accent: bool,
    pub name_size: f64,
    pub headline_size: f64,
    pub headline_italic: bool,
    pub contact_size: f64,
    pub section_size: f64,
    pub section_uppercase: bool,
    pub section_accent: bool,
    pub section_rule: bool,
    pub header_rule: bool,
    pub section_before: f64,
    pub entry_before: f64,
    pub body_size: f64,
    pub role_size: f64,
    pub subtitle_size: f64,
    pub dates_size: f64,
    pub line_ratio: f64,
    pub bullet_indent: f64,
    pub margin_side: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub dark: Rgb,
    pub body: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub rule: Rgb,
    pub rule_thickness: f64,
}

impl Spec {
    /// Coordenada `y` (desde abajo) donde empieza el contenido en el PDF.
    pub fn top_y(&self) -> f64 {
        297.0 - self.margin_top
    }

    pub fn name_color(&self) -> Rgb {
        if self.name_accent {
            self.accent
        } else {
            self.dark
        }
    }

    pub fn section_color(&self) -> Rgb {
        if self.section_accent {
            self.accent
        } else {
            self.dark
        }
    }
}

pub fn hex(color: Rgb) -> String {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "{:02x}{:02x}{:02x}",
        channel(color.0),
        channel(color.1),
        channel(color.2)
    )
}

const DARK: Rgb = (0.06, 0.09, 0.16);
const BODY: Rgb = (0.16, 0.19, 0.24);
const MUTED: Rgb = (0.39, 0.45, 0.55);

fn classic() -> Spec {
    Spec {
        serif: false,
        header_center: false,
        name_uppercase: false,
        name_accent: false,
        name_size: 21.0,
        headline_size: 11.0,
        headline_italic: false,
        contact_size: 8.6,
        section_size: 9.6,
        section_uppercase: true,
        section_accent: false,
        section_rule: true,
        header_rule: true,
        section_before: 4.0,
        entry_before: 2.2,
        body_size: 9.4,
        role_size: 10.4,
        subtitle_size: 9.4,
        dates_size: 8.6,
        line_ratio: 1.3,
        bullet_indent: 4.0,
        margin_side: 15.0,
        margin_top: 14.0,
        margin_bottom: 15.0,
        dark: DARK,
        body: BODY,
        muted: MUTED,
        accent: DARK,
        rule: MUTED,
        rule_thickness: 0.5,
    }
}

fn compact() -> Spec {
    Spec {
        name_size: 18.5,
        headline_size: 10.0,
        contact_size: 8.0,
        section_size: 8.8,
        section_before: 2.8,
        entry_before: 1.4,
        body_size: 8.8,
        role_size: 9.8,
        subtitle_size: 8.8,
        dates_size: 8.0,
        line_ratio: 1.22,
        bullet_indent: 3.5,
        margin_side: 13.0,
        margin_top: 12.0,
        margin_bottom: 12.0,
        rule: (0.65, 0.70, 0.78),
        rule_thickness: 0.4,
        ..classic()
    }
}

fn executive() -> Spec {
    Spec {
        serif: true,
        header_center: true,
        name_size: 24.0,
        headline_size: 11.5,
        headline_italic: true,
        contact_size: 9.0,
        section_size: 10.5,
        section_uppercase: false,
        section_rule: true,
        section_before: 5.2,
        entry_before: 2.8,
        body_size: 9.8,
        role_size: 10.8,
        subtitle_size: 9.8,
        dates_size: 9.0,
        line_ratio: 1.34,
        margin_side: 18.0,
        margin_top: 15.0,
        margin_bottom: 16.0,
        dark: (0.10, 0.12, 0.16),
        body: (0.18, 0.20, 0.24),
        muted: (0.42, 0.45, 0.50),
        accent: (0.12, 0.23, 0.37),
        rule: (0.72, 0.68, 0.60),
        rule_thickness: 0.6,
        ..classic()
    }
}

fn modern() -> Spec {
    Spec {
        name_size: 22.0,
        name_accent: true,
        section_size: 9.4,
        section_accent: true,
        section_before: 4.2,
        entry_before: 2.4,
        margin_top: 14.0,
        accent: (0.26, 0.22, 0.79),
        rule: (0.55, 0.52, 0.93),
        rule_thickness: 0.7,
        ..classic()
    }
}

fn minimal() -> Spec {
    Spec {
        header_center: true,
        name_uppercase: true,
        name_size: 20.0,
        headline_size: 10.5,
        contact_size: 8.4,
        section_size: 8.8,
        section_rule: false,
        header_rule: false,
        section_before: 6.0,
        entry_before: 2.6,
        body_size: 9.4,
        role_size: 10.2,
        subtitle_size: 9.4,
        dates_size: 8.6,
        line_ratio: 1.38,
        margin_side: 20.0,
        margin_top: 18.0,
        margin_bottom: 18.0,
        dark: (0.12, 0.12, 0.13),
        body: (0.20, 0.20, 0.22),
        muted: (0.48, 0.48, 0.50),
        accent: (0.12, 0.12, 0.13),
        rule: (0.80, 0.80, 0.80),
        rule_thickness: 0.0,
        ..classic()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_template_ids() {
        assert_eq!(Template::from_id("modern"), Template::Modern);
        assert_eq!(Template::from_id("Ejecutivo"), Template::Executive);
        assert_eq!(Template::from_id("desconocida"), Template::Classic);
        assert_eq!(Template::Modern.id(), "modern");
    }

    #[test]
    fn all_templates_keep_ats_safe_typography() {
        for template in [
            Template::Classic,
            Template::Compact,
            Template::Executive,
            Template::Modern,
            Template::Minimal,
        ] {
            let spec = template.spec();
            assert!(spec.body_size >= 8.5, "{:?} usa letra demasiado pequeña", template);
            assert!(spec.margin_side >= 10.0, "{:?} deja poco margen", template);
            assert!(spec.line_ratio >= 1.15, "{:?} comprime demasiado", template);
        }
    }
}
