//! Historial local de versiones adaptadas por oferta (fase 4).
//!
//! Guarda en SQLite (archivo `cv-ats-studio.db` dentro de la carpeta de datos
//! de la app) una copia del CV adaptado, la oferta, su texto y el informe de
//! match. El CV base del borrador nunca se modifica al guardar una versión.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::CvError;
use crate::models::CvProfile;
use crate::offers::{JobOffer, MatchReport};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSummary {
    pub id: i64,
    pub created_at: String,
    pub company: String,
    pub title: String,
    pub match_score: u32,
    pub template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationDetail {
    pub id: i64,
    pub created_at: String,
    pub company: String,
    pub title: String,
    pub match_score: u32,
    pub template: String,
    pub profile: CvProfile,
    pub offer: JobOffer,
    pub offer_text: String,
    pub report: MatchReport,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationInput {
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub match_score: u32,
    #[serde(default)]
    pub template: String,
    #[serde(default)]
    pub profile: CvProfile,
    #[serde(default)]
    pub offer: JobOffer,
    #[serde(default)]
    pub offer_text: String,
    #[serde(default)]
    pub report: MatchReport,
}

fn db_error(error: impl std::fmt::Display) -> CvError {
    CvError::new(
        "DB_ERROR",
        format!("No se pudo acceder al historial local: {error}"),
    )
}

fn open(db_path: &Path) -> Result<Connection, CvError> {
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(db_error)?;
        }
    }
    let conn = Connection::open(db_path).map_err(db_error)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS applications (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
            company TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL DEFAULT '',
            match_score INTEGER NOT NULL DEFAULT 0,
            template TEXT NOT NULL DEFAULT 'classic',
            profile_json TEXT NOT NULL,
            offer_json TEXT NOT NULL,
            offer_text TEXT NOT NULL DEFAULT '',
            report_json TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_applications_created ON applications (created_at DESC, id DESC);",
    )
    .map_err(db_error)?;
    Ok(conn)
}

fn normalize_template(template: &str) -> &'static str {
    match template.trim().to_lowercase().as_str() {
        "compact" | "compacto" => "compact",
        "executive" | "ejecutivo" => "executive",
        "modern" | "moderno" => "modern",
        "minimal" | "minimalista" => "minimal",
        _ => "classic",
    }
}

#[allow(clippy::type_complexity)]
fn get_with(conn: &Connection, id: i64) -> Result<Option<ApplicationDetail>, CvError> {
    let row = conn
        .query_row(
            "SELECT id, created_at, company, title, match_score, template,
                    profile_json, offer_json, offer_text, report_json
             FROM applications WHERE id = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                ))
            },
        )
        .optional()
        .map_err(db_error)?;

    let Some((
        id,
        created_at,
        company,
        title,
        match_score,
        template,
        profile_json,
        offer_json,
        offer_text,
        report_json,
    )) = row
    else {
        return Ok(None);
    };

    let profile: CvProfile = serde_json::from_str(&profile_json)
        .map_err(|error| db_error(format!("versión guardada con CV ilegible: {error}")))?;
    let offer: JobOffer = serde_json::from_str(&offer_json)
        .map_err(|error| db_error(format!("versión guardada con oferta ilegible: {error}")))?;
    let report: MatchReport = serde_json::from_str(&report_json)
        .map_err(|error| db_error(format!("versión guardada con informe ilegible: {error}")))?;

    Ok(Some(ApplicationDetail {
        id,
        created_at,
        company,
        title,
        match_score: match_score.clamp(0, 100) as u32,
        template,
        profile,
        offer,
        offer_text,
        report,
    }))
}

/// Guarda una versión adaptada nueva y la devuelve con su id y fecha.
pub fn save(db_path: &Path, input: &ApplicationInput) -> Result<ApplicationDetail, CvError> {
    let conn = open(db_path)?;
    let template = normalize_template(&input.template);
    let score = input.match_score.min(100) as i64;
    let profile_json = serde_json::to_string(&input.profile).map_err(db_error)?;
    let offer_json = serde_json::to_string(&input.offer).map_err(db_error)?;
    let report_json = serde_json::to_string(&input.report).map_err(db_error)?;

    conn.execute(
        "INSERT INTO applications
            (company, title, match_score, template, profile_json, offer_json, offer_text, report_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            input.company.trim(),
            input.title.trim(),
            score,
            template,
            profile_json,
            offer_json,
            input.offer_text,
            report_json
        ],
    )
    .map_err(db_error)?;

    let id = conn.last_insert_rowid();
    get_with(&conn, id)?
        .ok_or_else(|| CvError::new("DB_ERROR", "No se pudo recuperar la versión guardada."))
}

/// Lista las versiones guardadas de la más reciente a la más antigua.
pub fn list(db_path: &Path) -> Result<Vec<ApplicationSummary>, CvError> {
    let conn = open(db_path)?;
    let mut statement = conn
        .prepare(
            "SELECT id, created_at, company, title, match_score, template
             FROM applications ORDER BY id DESC",
        )
        .map_err(db_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok(ApplicationSummary {
                id: row.get(0)?,
                created_at: row.get(1)?,
                company: row.get(2)?,
                title: row.get(3)?,
                match_score: row.get::<_, i64>(4)?.clamp(0, 100) as u32,
                template: row.get(5)?,
            })
        })
        .map_err(db_error)?;

    let mut out: Vec<ApplicationSummary> = Vec::new();
    for row in rows {
        out.push(row.map_err(db_error)?);
    }
    Ok(out)
}

/// Recupera una versión guardada completa.
pub fn get(db_path: &Path, id: i64) -> Result<ApplicationDetail, CvError> {
    let conn = open(db_path)?;
    get_with(&conn, id)?.ok_or_else(|| {
        CvError::new(
            "DB_NOT_FOUND",
            "La versión guardada ya no existe. Actualiza el historial.",
        )
    })
}

/// Borra una versión guardada. Si ya no existía, no es un error.
pub fn delete(db_path: &Path, id: i64) -> Result<(), CvError> {
    let conn = open(db_path)?;
    conn.execute("DELETE FROM applications WHERE id = ?1", params![id])
        .map_err(db_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{Patch, Suggestion};
    use crate::offers::MatchRow;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_db() -> std::path::PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "cv-ats-studio-store-test-{}-{}-{}.db",
            std::process::id(),
            n,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    fn sample_input(company: &str, score: u32) -> ApplicationInput {
        ApplicationInput {
            company: company.to_string(),
            title: "Desarrolladora Frontend Senior".to_string(),
            match_score: score,
            template: "compact".to_string(),
            profile: CvProfile {
                language: "es".to_string(),
                summary: "Perfil adaptado a la oferta.".to_string(),
                skills: vec!["React".to_string(), "TypeScript".to_string()],
                ..CvProfile::default()
            },
            offer: JobOffer {
                title: "Desarrolladora Frontend Senior".to_string(),
                company: company.to_string(),
                language: "es".to_string(),
                must_have: vec!["React y TypeScript".to_string()],
                nice_to_have: vec!["Docker".to_string()],
                keywords: vec!["React".to_string(), "TypeScript".to_string()],
                ..JobOffer::default()
            },
            offer_text: "Requisitos\n- React y TypeScript".to_string(),
            report: MatchReport {
                score,
                verdict: "Buen encaje".to_string(),
                rows: vec![MatchRow {
                    requirement: "React y TypeScript".to_string(),
                    status: "cumple".to_string(),
                    weight: 3,
                    evidence: "React: habilidades".to_string(),
                    note: "Imprescindible".to_string(),
                }],
                keywords_present: vec!["React".to_string()],
                keywords_missing: vec!["Docker".to_string()],
                suggestions: vec![Suggestion {
                    id: "local-oferta-habilidades".to_string(),
                    title: "Prioriza habilidades".to_string(),
                    reason: "Reason".to_string(),
                    before: "TypeScript, React".to_string(),
                    after: "React, TypeScript".to_string(),
                    severity: "medium".to_string(),
                    source: "local".to_string(),
                    category: "skills".to_string(),
                    patch: Some(Patch::SkillsOrder {
                        items: vec!["React".to_string(), "TypeScript".to_string()],
                    }),
                }],
            },
        }
    }

    #[test]
    fn saves_lists_recovers_and_deletes_versions() {
        let db = temp_db();
        let _ = std::fs::remove_file(&db);

        let first = save(&db, &sample_input("Acme", 72)).unwrap();
        assert!(first.id > 0);
        assert_eq!(first.company, "Acme");
        assert_eq!(first.match_score, 72);
        assert_eq!(first.template, "compact");
        assert!(!first.created_at.is_empty());

        let second = save(&db, &sample_input("Nova Salud", 91)).unwrap();
        assert!(second.id > first.id);

        let listed = list(&db).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, second.id);
        assert_eq!(listed[0].company, "Nova Salud");
        assert_eq!(listed[0].match_score, 91);
        assert_eq!(listed[1].company, "Acme");

        let loaded = get(&db, first.id).unwrap();
        assert_eq!(loaded.profile.summary, "Perfil adaptado a la oferta.");
        assert_eq!(loaded.offer.must_have, vec!["React y TypeScript".to_string()]);
        assert_eq!(loaded.offer_text, "Requisitos\n- React y TypeScript");
        assert_eq!(loaded.report.rows.len(), 1);
        assert_eq!(
            loaded.report.suggestions[0].patch,
            Some(Patch::SkillsOrder {
                items: vec!["React".to_string(), "TypeScript".to_string()]
            })
        );

        delete(&db, second.id).unwrap();
        let listed = list(&db).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, first.id);

        let missing = get(&db, second.id).unwrap_err();
        assert_eq!(missing.code, "DB_NOT_FOUND");

        // Borrar una versión inexistente no falla.
        delete(&db, 9999).unwrap();

        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn normalizes_unknown_templates_and_clamps_scores() {
        let db = temp_db();
        let _ = std::fs::remove_file(&db);

        let mut input = sample_input("Acme", 250);
        input.template = "desconocida".to_string();
        let saved = save(&db, &input).unwrap();
        assert_eq!(saved.match_score, 100);
        assert_eq!(saved.template, "classic");

        let _ = std::fs::remove_file(&db);
    }
}
