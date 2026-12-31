import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl } from "@tauri-apps/plugin-opener";

import type {
  AiOffer,
  AiStatus,
  AnalysisReport,
  ApplicationDetail,
  ApplicationInput,
  ApplicationSummary,
  CvError,
  CvProfile,
  ExportReport,
  ExtractionResult,
  FetchedOffer,
  JobOffer,
  MatchReport,
  SourceSignals,
  Suggestion,
  TemplateId,
} from "../types";

export async function pickCvFile(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Selecciona tu CV",
    filters: [
      {
        name: "Currículum",
        extensions: ["pdf", "docx", "txt", "md"],
      },
    ],
  });

  return typeof selected === "string" ? selected : null;
}

export async function extractCv(path: string): Promise<ExtractionResult> {
  return invoke<ExtractionResult>("extract_cv", { path });
}

export type ExportFormat = "docx" | "pdf";

export async function pickExportPath(
  fileName: string,
  format: ExportFormat,
): Promise<string | null> {
  const selected = await save({
    title: format === "pdf" ? "Guardar CV en PDF" : "Guardar CV en Word",
    defaultPath: fileName,
    filters: [
      {
        name: format === "pdf" ? "Documento PDF" : "Documento de Word",
        extensions: [format],
      },
    ],
  });

  return selected ?? null;
}

export async function exportCv(
  profile: CvProfile,
  path: string,
  format: ExportFormat,
  template: TemplateId,
): Promise<ExportReport> {
  return invoke<ExportReport>("export_cv", { profile, path, format, template });
}

export async function openExportedFile(path: string): Promise<void> {
  await openPath(path);
}

export async function openExternalUrl(url: string): Promise<void> {
  await openUrl(url);
}

// ---------------------------------------------------------------------------
// Fase 3: análisis local y Gemini
// ---------------------------------------------------------------------------

export async function analyzeCv(
  profile: CvProfile,
  signals: SourceSignals,
): Promise<AnalysisReport> {
  return invoke<AnalysisReport>("analyze_cv", { profile, signals });
}

export async function aiStatus(): Promise<AiStatus> {
  return invoke<AiStatus>("ai_status");
}

export async function saveAiKey(key: string): Promise<AiStatus> {
  return invoke<AiStatus>("save_ai_key", { key });
}

export async function deleteAiKey(): Promise<AiStatus> {
  return invoke<AiStatus>("delete_ai_key");
}

export async function aiSuggestions(profile: CvProfile): Promise<Suggestion[]> {
  return invoke<Suggestion[]>("ai_suggestions", { profile });
}

// ---------------------------------------------------------------------------
// Fase 4: oferta, match e historial local
// ---------------------------------------------------------------------------

export async function parseOfferLocal(text: string): Promise<JobOffer> {
  return invoke<JobOffer>("parse_offer_local", { text });
}

export async function matchOffer(
  profile: CvProfile,
  offer: JobOffer,
  offerText: string,
): Promise<MatchReport> {
  return invoke<MatchReport>("match_offer", { profile, offer, offerText });
}

export async function fetchOfferUrl(url: string): Promise<FetchedOffer> {
  return invoke<FetchedOffer>("fetch_offer_url", { url });
}

export async function aiOffer(
  profile: CvProfile,
  offer: JobOffer,
  offerText: string,
  report: MatchReport,
): Promise<AiOffer> {
  return invoke<AiOffer>("ai_offer", { profile, offer, offerText, report });
}

export async function saveApplication(
  application: ApplicationInput,
): Promise<ApplicationDetail> {
  return invoke<ApplicationDetail>("save_application", { application });
}

export async function listApplications(): Promise<ApplicationSummary[]> {
  return invoke<ApplicationSummary[]>("list_applications");
}

export async function getApplication(id: number): Promise<ApplicationDetail> {
  return invoke<ApplicationDetail>("get_application", { id });
}

export async function deleteApplication(id: number): Promise<void> {
  return invoke<void>("delete_application", { id });
}

export function toCvError(error: unknown): CvError {
  if (typeof error === "string") {
    return { code: "UNKNOWN", message: error };
  }

  if (error && typeof error === "object") {
    const value = error as { code?: unknown; message?: unknown };
    return {
      code: typeof value.code === "string" ? value.code : "UNKNOWN",
      message:
        typeof value.message === "string"
          ? value.message
          : "Ha ocurrido un error inesperado al procesar el archivo.",
    };
  }

  return {
    code: "UNKNOWN",
    message: "Ha ocurrido un error inesperado al procesar el archivo.",
  };
}
