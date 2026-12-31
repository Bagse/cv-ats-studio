use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::Manager;

use crate::analysis::{self, AnalysisReport, Suggestion};
use crate::error::CvError;
use crate::fetch_offer::FetchedOffer;
use crate::models::{CvProfile, ExtractionResult, SourceSignals};
use crate::offers::{AiOffer, JobOffer, MatchReport};
use crate::store::{ApplicationDetail, ApplicationInput, ApplicationSummary};
use crate::templates::Template;
use crate::{ai, export, extract, fetch_offer, offers, parser, store};

#[tauri::command]
pub fn extract_cv(path: String) -> Result<ExtractionResult, CvError> {
    extract::extract_file(Path::new(&path))
}

#[tauri::command]
pub fn parse_cv_text(text: String) -> CvProfile {
    parser::parse(&text).0
}

/// Resultado de una exportación, incluida la comprobación de lectura.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub path: String,
    pub file_type: String,
    pub checks: Vec<String>,
    pub warnings: Vec<String>,
    pub ok: bool,
}

#[tauri::command]
pub fn export_cv(
    profile: CvProfile,
    path: String,
    format: String,
    template: String,
) -> Result<ExportReport, CvError> {
    let target = Path::new(&path);
    let kind = format.to_lowercase();
    let chosen = Template::from_id(&template);

    let warnings = match kind.as_str() {
        "docx" => export::export_docx(&profile, chosen, target)?,
        "pdf" => export::export_pdf(&profile, chosen, target)?,
        _ => {
            return Err(CvError::new(
                "EXPORT_FORMAT_ERROR",
                "Formato de exportación no soportado. Elige DOCX o PDF.",
            ))
        }
    };

    let (checks, ok) = export::verify(target, &profile);

    Ok(ExportReport {
        path,
        file_type: kind.to_uppercase(),
        checks,
        warnings,
        ok,
    })
}

// ---------------------------------------------------------------------------
// Fase 3: análisis local y sugerencias con Gemini
// ---------------------------------------------------------------------------

/// Ejecuta el motor local (nota, semáforo ATS y sugerencias) sin usar internet.
#[tauri::command]
pub fn analyze_cv(profile: CvProfile, signals: SourceSignals) -> AnalysisReport {
    analysis::analyze(&profile, &signals)
}

/// Estado de la integración con IA. Nunca expone la clave.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStatus {
    pub provider: String,
    pub model: String,
    pub has_key: bool,
}

fn ai_status_value() -> AiStatus {
    AiStatus {
        provider: ai::PROVIDER.to_string(),
        model: ai::MODEL.to_string(),
        has_key: ai::has_key(),
    }
}

#[tauri::command]
pub fn ai_status() -> AiStatus {
    ai_status_value()
}

/// Guarda la clave de Gemini en el Administrador de credenciales de Windows.
#[tauri::command]
pub fn save_ai_key(key: String) -> Result<AiStatus, CvError> {
    ai::save_key(&key)?;
    Ok(ai_status_value())
}

/// Borra la clave de Gemini guardada en Windows.
#[tauri::command]
pub fn delete_ai_key() -> Result<AiStatus, CvError> {
    ai::delete_key()?;
    Ok(ai_status_value())
}

/// Pide sugerencias a Gemini. La llamada HTTP se ejecuta fuera del hilo de la interfaz.
#[tauri::command]
pub async fn ai_suggestions(profile: CvProfile) -> Result<Vec<Suggestion>, CvError> {
    tauri::async_runtime::spawn_blocking(move || ai::improve(&profile))
        .await
        .map_err(|error| {
            CvError::new(
                "AI_NETWORK_ERROR",
                format!("No se pudo completar la petición a Gemini: {error}"),
            )
        })?
}

// ---------------------------------------------------------------------------
// Fase 4: adaptación a una oferta e historial local
// ---------------------------------------------------------------------------

/// Extrae los datos básicos de una oferta a partir de su texto (sin internet).
#[tauri::command]
pub fn parse_offer_local(text: String) -> JobOffer {
    offers::parse_offer(&text)
}

/// Compara el CV con la oferta: requisitos, palabras clave y plan local.
#[tauri::command]
pub fn match_offer(profile: CvProfile, offer: JobOffer, offer_text: String) -> MatchReport {
    offers::match_offer(&profile, &offer, &offer_text)
}

/// Descarga una oferta desde su enlace (JSON-LD o HTML). Bloqueante fuera del hilo de la interfaz.
#[tauri::command]
pub async fn fetch_offer_url(url: String) -> Result<FetchedOffer, CvError> {
    tauri::async_runtime::spawn_blocking(move || fetch_offer::fetch(&url))
        .await
        .map_err(|error| {
            CvError::new(
                "OFFER_FETCH_NETWORK",
                format!("No se pudo completar la lectura del enlace: {error}"),
            )
        })?
}

/// Pide a Gemini una lectura refinada de la oferta y un plan de adaptación.
#[tauri::command]
pub async fn ai_offer(
    profile: CvProfile,
    offer: JobOffer,
    offer_text: String,
    report: MatchReport,
) -> Result<AiOffer, CvError> {
    tauri::async_runtime::spawn_blocking(move || {
        ai::improve_offer(&profile, &offer, &offer_text, &report)
    })
    .await
    .map_err(|error| {
        CvError::new(
            "AI_NETWORK_ERROR",
            format!("No se pudo completar la petición a Gemini: {error}"),
        )
    })?
}

fn db_path(app: &tauri::AppHandle) -> Result<PathBuf, CvError> {
    let dir = app.path().app_data_dir().map_err(|error| {
        CvError::new(
            "DB_ERROR",
            format!("No se pudo localizar la carpeta de datos de la app: {error}"),
        )
    })?;
    Ok(dir.join("cv-ats-studio.db"))
}

/// Guarda una versión adaptada del CV para una oferta.
#[tauri::command]
pub fn save_application(
    app: tauri::AppHandle,
    application: ApplicationInput,
) -> Result<ApplicationDetail, CvError> {
    store::save(&db_path(&app)?, &application)
}

/// Lista las versiones guardadas, de la más reciente a la más antigua.
#[tauri::command]
pub fn list_applications(app: tauri::AppHandle) -> Result<Vec<ApplicationSummary>, CvError> {
    store::list(&db_path(&app)?)
}

/// Recupera una versión guardada completa.
#[tauri::command]
pub fn get_application(
    app: tauri::AppHandle,
    id: i64,
) -> Result<ApplicationDetail, CvError> {
    store::get(&db_path(&app)?, id)
}

/// Borra una versión guardada del historial.
#[tauri::command]
pub fn delete_application(app: tauri::AppHandle, id: i64) -> Result<(), CvError> {
    store::delete(&db_path(&app)?, id)
}
