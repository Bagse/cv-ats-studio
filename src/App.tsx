import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  AlertTriangle,
  Briefcase,
  CheckCircle2,
  ExternalLink,
  FileDown,
  FileText,
  FileUp,
  Loader2,
  Pencil,
  RotateCcw,
  Settings,
  Sparkles,
  X,
} from "lucide-react";

import type {
  AiStatus,
  CvError,
  CvProfile,
  Draft,
  ExportReport,
  SourceSignals,
  TemplateId,
} from "./types";
import { UNKNOWN_SIGNALS } from "./types";
import {
  aiStatus as fetchAiStatus,
  exportCv,
  extractCv,
  openExportedFile,
  pickCvFile,
  pickExportPath,
  toCvError,
  type ExportFormat,
} from "./lib/api";
import { demoProfile } from "./lib/demo";
import { fileNameFor } from "./lib/files";
import { DEFAULT_TEMPLATE, isTemplateId } from "./lib/templates";
import { AiSettingsModal } from "./components/AiSettingsModal";
import { AnalysisView } from "./components/AnalysisView";
import { EditorView } from "./components/EditorView";
import { OfferView } from "./components/OfferView";
import { UploadView } from "./components/UploadView";
import { Button, cn } from "./components/ui";

const DRAFT_KEY = "cv-ats-studio:draft:v2";
const SUPPORTED_EXTENSIONS = [".pdf", ".docx", ".txt", ".md", ".text"];

function loadDraft(): Draft | null {
  try {
    const raw = localStorage.getItem(DRAFT_KEY);
    if (!raw) return null;

    const parsed = JSON.parse(raw) as Partial<Draft>;
    if (!parsed || typeof parsed !== "object" || !parsed.profile) return null;

    const profile = parsed.profile as CvProfile;
    if (!profile.contact || !Array.isArray(profile.experience)) return null;

    const rawSignals = (parsed.signals ?? {}) as Partial<SourceSignals>;
    const signals: SourceSignals = {
      known: rawSignals.known === true,
      twoColumns: rawSignals.twoColumns === true,
      hasTables: rawSignals.hasTables === true,
      hasImages: rawSignals.hasImages === true,
    };

    return {
      fileName: typeof parsed.fileName === "string" ? parsed.fileName : "CV",
      fileType: typeof parsed.fileType === "string" ? parsed.fileType : "CV",
      profile,
      rawText: typeof parsed.rawText === "string" ? parsed.rawText : "",
      warnings: Array.isArray(parsed.warnings)
        ? parsed.warnings.filter((warning): warning is string => typeof warning === "string")
        : [],
      signals,
      template: isTemplateId(parsed.template) ? parsed.template : DEFAULT_TEMPLATE,
      savedAt: typeof parsed.savedAt === "string" ? parsed.savedAt : new Date().toISOString(),
    };
  } catch {
    return null;
  }
}

function saveDraft(draft: Draft) {
  try {
    localStorage.setItem(DRAFT_KEY, JSON.stringify(draft));
  } catch {
    // El borrador local es una comodidad: si falla, la app sigue funcionando.
  }
}

export default function App() {
  const [draft, setDraft] = useState<Draft | null>(() => loadDraft());
  const [isLoading, setIsLoading] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [error, setError] = useState<CvError | null>(null);
  const [saved, setSaved] = useState(false);
  const [editorKey, setEditorKey] = useState(0);
  const [confirmReset, setConfirmReset] = useState(false);
  const [exporting, setExporting] = useState<ExportFormat | null>(null);
  const [exportReport, setExportReport] = useState<ExportReport | null>(null);
  const [exportError, setExportError] = useState<CvError | null>(null);
  const [tab, setTab] = useState<"editor" | "analysis" | "offer">("editor");
  const [aiSettingsOpen, setAiSettingsOpen] = useState(false);
  const [aiStatus, setAiStatus] = useState<AiStatus | null>(null);
  const draftRef = useRef(draft);
  draftRef.current = draft;

  useEffect(() => {
    let cancelled = false;

    fetchAiStatus()
      .then((status) => {
        if (!cancelled) setAiStatus(status);
      })
      .catch(() => {
        if (!cancelled) {
          setAiStatus({ provider: "gemini", model: "gemini-3.5-flash-lite", hasKey: false });
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  const handlePath = useCallback(async (path: string) => {
    setError(null);
    setIsLoading(true);

    try {
      const result = await extractCv(path);
      const next: Draft = {
        fileName: result.fileName,
        fileType: result.fileType,
        profile: result.profile,
        rawText: result.rawText,
        warnings: result.warnings,
        signals: {
          known: result.signals?.known === true,
          twoColumns: result.signals?.twoColumns === true,
          hasTables: result.signals?.hasTables === true,
          hasImages: result.signals?.hasImages === true,
        },
        template: draftRef.current?.template ?? DEFAULT_TEMPLATE,
        savedAt: new Date().toISOString(),
      };
      setDraft(next);
      saveDraft(next);
      setEditorKey((value) => value + 1);
      setTab("editor");
    } catch (caught) {
      setError(toCvError(caught));
    } finally {
      setIsLoading(false);
      setIsDragging(false);
    }
  }, []);

  const handlePathRef = useRef(handlePath);
  handlePathRef.current = handlePath;

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    getCurrentWebview()
      .onDragDropEvent((event) => {
        const payload = event.payload;

        if (payload.type === "enter") {
          setIsDragging(true);
          return;
        }

        if (payload.type === "leave") {
          setIsDragging(false);
          return;
        }

        if (payload.type !== "drop") {
          return;
        }

        setIsDragging(false);
        const path = payload.paths?.[0];
        if (!path) return;

        const lower = path.toLowerCase();
        if (SUPPORTED_EXTENSIONS.some((extension) => lower.endsWith(extension))) {
          void handlePathRef.current(path);
        } else {
          setError({
            code: "UNSUPPORTED_FILE",
            message:
              "Formato no compatible. Arrastra un PDF con texto, un DOCX o un TXT.",
          });
        }
      })
      .then((dispose) => {
        if (cancelled) {
          dispose();
        } else {
          unlisten = dispose;
        }
      })
      .catch(() => {
        // El arrastre nativo no está disponible: queda el botón de selección.
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!draft) {
      setSaved(false);
      return;
    }

    setSaved(false);
    const timeout = window.setTimeout(() => {
      saveDraft({ ...draft, savedAt: new Date().toISOString() });
      setSaved(true);
    }, 450);

    return () => window.clearTimeout(timeout);
  }, [draft]);

  const handlePickFile = async () => {
    setError(null);

    try {
      const path = await pickCvFile();
      if (path) {
        await handlePath(path);
      }
    } catch (caught) {
      setError(toCvError(caught));
    }
  };

  const handleExport = async (format: ExportFormat) => {
    if (!draft) return;

    setExportError(null);
    setExportReport(null);

    try {
      const path = await pickExportPath(fileNameFor(draft.profile, format), format);
      if (!path) return;

      setExporting(format);
      const report = await exportCv(draft.profile, path, format, draft.template);
      setExportReport(report);
    } catch (caught) {
      setExportError(toCvError(caught));
    } finally {
      setExporting(null);
    }
  };

  const handleLoadDemo = (language: "es" | "en" = "es") => {
    const isEnglish = language === "en";
    const next: Draft = {
      fileName: isEnglish ? "cv-ejemplo-en.pdf" : "cv-ejemplo-es.pdf",
      fileType: "EJEMPLO",
      profile: demoProfile(language),
      rawText: isEnglish
        ? "This is a sample resume to try the editor and preview. Upload your own file to analyze it for real."
        : "Este es un CV de ejemplo para probar el editor y la vista previa. Sube tu propio archivo para analizarlo de verdad.",
      warnings: [],
      signals: UNKNOWN_SIGNALS,
      template: DEFAULT_TEMPLATE,
      savedAt: new Date().toISOString(),
    };

    setError(null);
    setDraft(next);
    saveDraft(next);
    setEditorKey((value) => value + 1);
    setTab("editor");
  };

  const handleProfileChange = (profile: CvProfile) => {
    setDraft((current) => (current ? { ...current, profile } : current));
  };

  const handleTemplateChange = (template: TemplateId) => {
    setDraft((current) => (current ? { ...current, template } : current));
  };

  const handleReset = () => {
    localStorage.removeItem(DRAFT_KEY);
    setDraft(null);
    setError(null);
    setSaved(false);
    setConfirmReset(false);
    setTab("editor");
  };

  return (
    <div className="flex h-full min-h-0 flex-col bg-slate-100">
      <header className="flex h-16 shrink-0 items-center gap-3 border-b border-slate-200 bg-white px-4 sm:px-5">
        <div className="flex items-center gap-2.5">
          <span className="grid h-9 w-9 place-items-center rounded-xl bg-indigo-600 text-white shadow-sm">
            <FileText size={18} />
          </span>
          <div className="hidden sm:block">
            <p className="text-sm font-semibold leading-tight text-slate-900">
              CV ATS Studio
            </p>
            <p className="text-[11px] leading-tight text-slate-500">
              Analiza, mejora y adapta tu CV
            </p>
          </div>
        </div>

        {draft ? (
          <div className="ml-1 flex min-w-0 items-center gap-2 rounded-full border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-600">
            <FileText size={13} className="shrink-0 text-slate-400" />
            <span className="max-w-[260px] truncate">{draft.fileName}</span>
            <span className="rounded-full bg-white px-1.5 py-0.5 text-[10px] font-semibold text-slate-500">
              {draft.fileType}
            </span>
          </div>
        ) : (
          <span className="ml-2 rounded-full border border-indigo-100 bg-indigo-50 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-indigo-700">
            Análisis ATS con IA
          </span>
        )}

        <div className="ml-auto flex items-center gap-2">
          {draft ? (
            <span
              className={
                saved
                  ? "hidden text-xs font-medium text-emerald-600 sm:inline"
                  : "hidden text-xs font-medium text-slate-400 sm:inline"
              }
            >
              {saved ? "Guardado" : "Guardando…"}
            </span>
          ) : null}

          {draft ? (
            <>
              <Button
                variant="secondary"
                icon={exporting === "docx" ? undefined : FileDown}
                disabled={exporting !== null}
                onClick={() => handleExport("docx")}
              >
                {exporting === "docx" ? (
                  <Loader2 size={16} className="animate-spin" />
                ) : null}
                DOCX
              </Button>
              <Button
                variant="secondary"
                icon={exporting === "pdf" ? undefined : FileDown}
                disabled={exporting !== null}
                onClick={() => handleExport("pdf")}
              >
                {exporting === "pdf" ? (
                  <Loader2 size={16} className="animate-spin" />
                ) : null}
                PDF
              </Button>
              <Button variant="ghost" icon={FileUp} onClick={handlePickFile}>
                Cambiar CV
              </Button>
              <Button variant="ghost" icon={RotateCcw} onClick={() => setConfirmReset(true)}>
                Nuevo
              </Button>
            </>
          ) : null}
        </div>
      </header>

      {draft ? (
        <nav className="flex h-11 shrink-0 items-center gap-1 border-b border-slate-200 bg-white px-3 sm:px-4">
          <div role="tablist" aria-label="Secciones de la app" className="flex h-full items-center gap-1">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "editor"}
              onClick={() => setTab("editor")}
              className={cn(
                "inline-flex h-full items-center gap-1.5 border-b-2 px-3 text-sm font-semibold transition",
                tab === "editor"
                  ? "border-indigo-600 text-indigo-700"
                  : "border-transparent text-slate-500 hover:text-slate-800",
              )}
            >
              <Pencil size={14} />
              Editor
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "analysis"}
              onClick={() => setTab("analysis")}
              className={cn(
                "inline-flex h-full items-center gap-1.5 border-b-2 px-3 text-sm font-semibold transition",
                tab === "analysis"
                  ? "border-indigo-600 text-indigo-700"
                  : "border-transparent text-slate-500 hover:text-slate-800",
              )}
            >
              <Sparkles size={14} />
              Análisis y mejora
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "offer"}
              onClick={() => setTab("offer")}
              className={cn(
                "inline-flex h-full items-center gap-1.5 border-b-2 px-3 text-sm font-semibold transition",
                tab === "offer"
                  ? "border-indigo-600 text-indigo-700"
                  : "border-transparent text-slate-500 hover:text-slate-800",
              )}
            >
              <Briefcase size={14} />
              Oferta
            </button>
          </div>

          <button
            type="button"
            onClick={() => setAiSettingsOpen(true)}
            className="ml-auto inline-flex items-center gap-2 rounded-lg px-2.5 py-1.5 text-xs font-medium text-slate-600 transition hover:bg-slate-100 hover:text-slate-900"
          >
            <Settings size={14} />
            Ajustes de IA
            <span
              className={cn(
                "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]",
                aiStatus?.hasKey
                  ? "border-emerald-200 bg-emerald-50 text-emerald-700"
                  : "border-slate-200 bg-slate-50 text-slate-500",
              )}
            >
              <span
                className={cn(
                  "h-1.5 w-1.5 rounded-full",
                  aiStatus?.hasKey ? "bg-emerald-500" : "bg-slate-400",
                )}
              />
              {aiStatus?.hasKey ? "Gemini activo" : "Sin clave"}
            </span>
          </button>
        </nav>
      ) : null}

      <main className="flex min-h-0 flex-1 flex-col overflow-hidden">
        {draft ? (
          <>
            <div
              className={cn(
                "min-h-0 flex-1 flex-col",
                tab === "editor" ? "flex" : "hidden",
              )}
            >
              <EditorView
                key={`editor-${editorKey}`}
                profile={draft.profile}
                fileName={draft.fileName}
                fileType={draft.fileType}
                warnings={draft.warnings}
                rawText={draft.rawText}
                template={draft.template}
                onChange={handleProfileChange}
                onTemplateChange={handleTemplateChange}
              />
            </div>
            <div
              className={cn(
                "min-h-0 flex-1 flex-col",
                tab === "analysis" ? "flex" : "hidden",
              )}
            >
              <AnalysisView
                key={`analysis-${editorKey}`}
                profile={draft.profile}
                signals={draft.signals}
                template={draft.template}
                aiStatus={aiStatus}
                onChange={handleProfileChange}
                onTemplateChange={handleTemplateChange}
                onOpenAiSettings={() => setAiSettingsOpen(true)}
              />
            </div>
            <div
              className={cn(
                "min-h-0 flex-1 flex-col",
                tab === "offer" ? "flex" : "hidden",
              )}
            >
              <OfferView
                key={`offer-${editorKey}`}
                profile={draft.profile}
                template={draft.template}
                aiStatus={aiStatus}
                onTemplateChange={handleTemplateChange}
                onOpenAiSettings={() => setAiSettingsOpen(true)}
              />
            </div>
          </>
        ) : (
          <UploadView
            isDragging={isDragging}
            isLoading={isLoading}
            error={error}
            onPickFile={handlePickFile}
            onLoadDemo={handleLoadDemo}
            onLoadDemoEn={() => handleLoadDemo("en")}
          />
        )}
      </main>

      <footer className="flex h-8 shrink-0 items-center justify-between border-t border-slate-200 bg-white px-4 text-[11px] text-slate-400">
        <span>
          Importación, edición, plantillas, análisis, IA, adaptación a ofertas y exportación
          ATS
        </span>
        <span>Los datos se guardan en tu equipo · El análisis local no usa internet</span>
      </footer>

      <AiSettingsModal
        open={aiSettingsOpen}
        status={aiStatus}
        onClose={() => setAiSettingsOpen(false)}
        onStatusChange={setAiStatus}
      />

      {exportReport || exportError ? (
        <div className="fixed bottom-12 right-4 z-40 w-[24rem] max-w-[calc(100vw-2rem)] overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-2xl">
          <div
            className={cn(
              "flex items-start gap-3 border-b px-4 py-3",
              exportError
                ? "border-rose-100 bg-rose-50 text-rose-900"
                : exportReport?.ok
                  ? "border-emerald-100 bg-emerald-50 text-emerald-900"
                  : "border-amber-100 bg-amber-50 text-amber-900",
            )}
          >
            {exportError || !exportReport?.ok ? (
              <AlertTriangle size={18} className="mt-0.5 shrink-0" />
            ) : (
              <CheckCircle2 size={18} className="mt-0.5 shrink-0" />
            )}
            <div className="min-w-0 flex-1">
              <p className="text-sm font-semibold">
                {exportError
                  ? "No se pudo exportar"
                  : `CV guardado en ${exportReport?.fileType ?? ""}`}
              </p>
              <p className="mt-0.5 text-xs leading-5 opacity-90">
                {exportError
                  ? exportError.message
                  : exportReport?.ok
                    ? "El archivo se ha vuelto a leer y se interpreta correctamente."
                    : "El archivo se ha guardado, pero conviene revisar estas comprobaciones."}
              </p>
            </div>
            <button
              type="button"
              onClick={() => {
                setExportReport(null);
                setExportError(null);
              }}
              aria-label="Cerrar aviso"
              className="rounded-md p-1 opacity-60 transition hover:bg-black/5 hover:opacity-100"
            >
              <X size={14} />
            </button>
          </div>

          {exportReport ? (
            <div className="max-h-64 overflow-y-auto px-4 py-3">
              <ul className="space-y-1.5">
                {exportReport.checks.map((check) => (
                  <li
                    key={check}
                    className="flex items-start gap-2 text-xs leading-5 text-slate-600"
                  >
                    <CheckCircle2
                      size={13}
                      className="mt-1 shrink-0 text-emerald-500"
                    />
                    <span>{check}</span>
                  </li>
                ))}
                {exportReport.warnings.map((warning) => (
                  <li
                    key={warning}
                    className="flex items-start gap-2 text-xs leading-5 text-amber-700"
                  >
                    <AlertTriangle size={13} className="mt-1 shrink-0" />
                    <span>{warning}</span>
                  </li>
                ))}
              </ul>

              <div className="mt-3 flex items-center justify-end gap-2">
                <Button
                  variant="secondary"
                  icon={ExternalLink}
                  onClick={() => {
                    void openExportedFile(exportReport.path).catch(() => {
                      setExportError({
                        code: "OPEN_ERROR",
                        message: "No se pudo abrir el archivo con la aplicación predeterminada.",
                      });
                    });
                  }}
                >
                  Abrir archivo
                </Button>
              </div>
            </div>
          ) : null}
        </div>
      ) : null}

      {confirmReset ? (
        <div
          className="fixed inset-0 z-50 grid place-items-center bg-slate-900/40 px-4 backdrop-blur-sm"
          role="dialog"
          aria-modal="true"
          aria-labelledby="reset-title"
          onClick={() => setConfirmReset(false)}
        >
          <div
            className="w-full max-w-sm rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl"
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="reset-title" className="text-base font-semibold text-slate-900">
              ¿Empezar con otro CV?
            </h2>
            <p className="mt-2 text-sm leading-6 text-slate-600">
              Se borrará el borrador actual de este equipo. Esta acción no se puede deshacer.
            </p>
            <div className="mt-5 flex justify-end gap-2">
              <Button variant="secondary" onClick={() => setConfirmReset(false)}>
                Cancelar
              </Button>
              <Button variant="danger" icon={RotateCcw} onClick={handleReset}>
                Borrar y empezar
              </Button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
