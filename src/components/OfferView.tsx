import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  BadgeCheck,
  Briefcase,
  Check,
  CheckCircle2,
  Clock,
  Database,
  ExternalLink,
  FileDown,
  FolderOpen,
  Globe,
  Info,
  KeyRound,
  Link,
  ListChecks,
  Loader2,
  MapPin,
  Pencil,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  Sparkles,
  Target,
  Trash2,
  X,
} from "lucide-react";

import type {
  AiStatus,
  ApplicationSummary,
  CvError,
  CvProfile,
  ExportReport,
  FetchedOffer,
  JobOffer,
  MatchReport,
  MatchStatus,
  Suggestion,
  TemplateId,
} from "../types";
import {
  aiOffer,
  deleteApplication,
  exportCv,
  fetchOfferUrl,
  getApplication,
  listApplications,
  matchOffer,
  openExportedFile,
  openExternalUrl,
  parseOfferLocal,
  pickExportPath,
  saveApplication,
  toCvError,
  type ExportFormat,
} from "../lib/api";
import {
  applicableValue,
  applyPatch,
  effectiveValue,
  sortSuggestions,
} from "../lib/analysis";
import { demoOfferText } from "../lib/demoOffer";
import { fileNameFor } from "../lib/files";
import { isTemplateId, templateName } from "../lib/templates";
import { PreviewPanel } from "./PreviewPanel";
import { SuggestionCard } from "./SuggestionCard";
import { Banner, Button, cn, EmptyHint, Field, TextArea } from "./ui";

function scoreTone(score: number): {
  hex: string;
  text: string;
  bar: string;
  badge: string;
} {
  if (score >= 85) {
    return {
      hex: "#059669",
      text: "text-emerald-600",
      bar: "bg-emerald-500",
      badge: "border-emerald-200 bg-emerald-50 text-emerald-700",
    };
  }
  if (score >= 70) {
    return {
      hex: "#d97706",
      text: "text-amber-600",
      bar: "bg-amber-500",
      badge: "border-amber-200 bg-amber-50 text-amber-700",
    };
  }
  return {
    hex: "#e11d48",
    text: "text-rose-600",
    bar: "bg-rose-500",
    badge: "border-rose-200 bg-rose-50 text-rose-700",
  };
}

const STATUS_STYLES: Record<
  MatchStatus,
  { label: string; badge: string; icon: typeof CheckCircle2; iconClass: string }
> = {
  cumple: {
    label: "Cumple",
    badge: "border-emerald-200 bg-emerald-50 text-emerald-700",
    icon: CheckCircle2,
    iconClass: "text-emerald-600",
  },
  parcial: {
    label: "Parcial",
    badge: "border-amber-200 bg-amber-50 text-amber-700",
    icon: AlertTriangle,
    iconClass: "text-amber-600",
  },
  no_cumple: {
    label: "No cumple",
    badge: "border-rose-200 bg-rose-50 text-rose-700",
    icon: X,
    iconClass: "text-rose-600",
  },
};

function aiErrorTitle(error: CvError): string {
  switch (error.code) {
    case "AI_KEY_INVALID":
      return "La clave de Gemini no es válida";
    case "AI_KEY_MISSING":
      return "Falta la clave de Gemini";
    case "AI_NETWORK_ERROR":
      return "Sin conexión con Gemini";
    case "AI_HTTP_ERROR":
      return "Gemini no pudo completar el análisis";
    case "AI_RESPONSE_ERROR":
      return "Respuesta inesperada de Gemini";
    default:
      return "No se pudo analizar con IA";
  }
}

function formatDate(iso: string): string {
  const normalized = /[zZ]|[+-]\d\d:\d\d$/.test(iso) ? iso : `${iso}Z`;
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString("es-ES", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Clave estable para detectar si el CV o la oferta cambiaron desde el último análisis con IA. */
function aiContextKey(profile: CvProfile, offer: JobOffer, offerText: string): string {
  return JSON.stringify({
    profile,
    offer: {
      title: offer.title,
      company: offer.company,
      location: offer.location,
      seniority: offer.seniority,
      language: offer.language,
      summary: offer.summary,
      mustHave: offer.mustHave,
      niceToHave: offer.niceToHave,
      keywords: offer.keywords,
      sourceUrl: offer.sourceUrl,
    },
    offerText,
  });
}

interface OfferDraft {
  title: string;
  company: string;
  location: string;
  seniority: string;
  language: string;
  summary: string;
  mustHave: string;
  niceToHave: string;
  keywords: string;
}

function draftFromOffer(offer: JobOffer): OfferDraft {
  return {
    title: offer.title,
    company: offer.company,
    location: offer.location,
    seniority: offer.seniority,
    language: offer.language === "en" ? "en" : "es",
    summary: offer.summary,
    mustHave: offer.mustHave.join("\n"),
    niceToHave: offer.niceToHave.join("\n"),
    keywords: offer.keywords.join("\n"),
  };
}

function splitLines(value: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of value.split(/\r?\n/)) {
    const cleaned = raw
      .replace(/^\s*[-•*·]\s*/, "")
      .replace(/\s+/g, " ")
      .trim();
    if (!cleaned) continue;
    const key = cleaned.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(cleaned);
  }
  return out;
}

function offerFromDraft(draft: OfferDraft, base: JobOffer): JobOffer {
  return {
    ...base,
    title: draft.title.trim(),
    company: draft.company.trim(),
    location: draft.location.trim(),
    seniority: draft.seniority.trim() || "No especificado",
    language: draft.language === "en" ? "en" : "es",
    summary: draft.summary.trim(),
    mustHave: splitLines(draft.mustHave),
    niceToHave: splitLines(draft.niceToHave),
    keywords: splitLines(draft.keywords),
    sourceUrl: base.sourceUrl,
  };
}

export function OfferView({
  profile,
  template,
  aiStatus,
  onTemplateChange,
  onOpenAiSettings,
}: {
  /** CV base del borrador: nunca se modifica desde esta vista. */
  profile: CvProfile;
  template: TemplateId;
  aiStatus: AiStatus | null;
  onTemplateChange: (template: TemplateId) => void;
  onOpenAiSettings: () => void;
}) {
  // --- Entrada de la oferta ---
  const [url, setUrl] = useState("");
  const [text, setText] = useState("");
  const [fetched, setFetched] = useState<FetchedOffer | null>(null);
  const [fetching, setFetching] = useState(false);
  const [fetchError, setFetchError] = useState<CvError | null>(null);
  const [parsing, setParsing] = useState(false);
  const [offerError, setOfferError] = useState<CvError | null>(null);

  // --- Oferta analizada ---
  const [offer, setOffer] = useState<JobOffer | null>(null);
  const [offerText, setOfferText] = useState("");
  const [offerSource, setOfferSource] = useState<"local" | "ai">("local");
  const [offerDraft, setOfferDraft] = useState<OfferDraft | null>(null);

  // --- Match y copia adaptada ---
  const [report, setReport] = useState<MatchReport | null>(null);
  const [matchError, setMatchError] = useState<CvError | null>(null);
  const matchId = useRef(0);
  const [adapted, setAdapted] = useState<CvProfile | null>(null);
  const adaptedProfile = adapted ?? profile;

  // --- Plan de adaptación ---
  const [dismissed, setDismissed] = useState<Set<string>>(new Set());
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [editing, setEditing] = useState<Set<string>>(new Set());
  const [lastApplied, setLastApplied] = useState<string | null>(null);

  // --- IA ---
  const [aiList, setAiList] = useState<Suggestion[]>([]);
  const [aiSnapshot, setAiSnapshot] = useState<string | null>(null);
  const [aiLoading, setAiLoading] = useState(false);
  const [aiError, setAiError] = useState<CvError | null>(null);
  const [aiNotice, setAiNotice] = useState<string | null>(null);

  // --- Guardar / exportar ---
  const [saving, setSaving] = useState(false);
  const [savedNotice, setSavedNotice] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<CvError | null>(null);
  const [exporting, setExporting] = useState<ExportFormat | null>(null);
  const [exportReport, setExportReport] = useState<ExportReport | null>(null);
  const [exportError, setExportError] = useState<CvError | null>(null);

  // --- Historial SQLite ---
  const [history, setHistory] = useState<ApplicationSummary[]>([]);
  const [historyLoading, setHistoryLoading] = useState(true);
  const [historyBusy, setHistoryBusy] = useState<number | null>(null);
  const [historyError, setHistoryError] = useState<CvError | null>(null);
  const [historyNotice, setHistoryNotice] = useState<string | null>(null);

  const refreshHistory = async (showSpinner = true) => {
    if (showSpinner) setHistoryLoading(true);
    try {
      const items = await listApplications();
      setHistory(items);
      setHistoryError(null);
    } catch (caught) {
      setHistoryError(toCvError(caught));
    } finally {
      if (showSpinner) setHistoryLoading(false);
    }
  };

  useEffect(() => {
    void refreshHistory();
    // Solo al montar la vista: el historial se actualiza al guardar o borrar.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // El match se recalcula cuando cambia la copia adaptada, la oferta o su texto.
  useEffect(() => {
    if (!offer) {
      setReport(null);
      setMatchError(null);
      return;
    }
    let cancelled = false;
    const id = ++matchId.current;
    matchOffer(adaptedProfile, offer, offerText)
      .then((next) => {
        if (!cancelled && id === matchId.current) {
          setReport(next);
          setMatchError(null);
        }
      })
      .catch((caught) => {
        if (!cancelled && id === matchId.current) {
          setMatchError(toCvError(caught));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [adaptedProfile, offer, offerText]);

  const localSuggestions = useMemo(
    () => (report ? report.suggestions.filter((item) => !dismissed.has(item.id)) : []),
    [report, dismissed],
  );
  const visibleAi = useMemo(
    () => aiList.filter((item) => !dismissed.has(item.id)),
    [aiList, dismissed],
  );
  const combined = useMemo(
    () => sortSuggestions([...visibleAi, ...localSuggestions]),
    [visibleAi, localSuggestions],
  );
  const applicableNow = useMemo(
    () =>
      combined.filter((item) => applicableValue(adaptedProfile, item, edits) !== null),
    [combined, adaptedProfile, edits],
  );

  const hasKey = Boolean(aiStatus?.hasKey);
  const dismissedCount = dismissed.size;
  const tone = scoreTone(report?.score ?? 0);
  const keyProblem = aiError?.code === "AI_KEY_MISSING" || aiError?.code === "AI_KEY_INVALID";
  const textDirty = Boolean(offer) && text.trim() !== offerText.trim();
  const currentAiKey = offer ? aiContextKey(adaptedProfile, offer, offerText) : null;
  const aiStale =
    aiList.length > 0 && aiSnapshot !== null && aiSnapshot !== currentAiKey;

  const resetForOffer = (nextOffer: JobOffer, sourceText: string, sourceUrl: string) => {
    setOffer({ ...nextOffer, sourceUrl });
    setOfferText(sourceText);
    setOfferSource("local");
    setOfferDraft(null);
    setReport(null);
    setMatchError(null);
    setAdapted(null);
    setDismissed(new Set());
    setEdits({});
    setEditing(new Set());
    setLastApplied(null);
    setAiList([]);
    setAiSnapshot(null);
    setAiError(null);
    setAiNotice(null);
    setSavedNotice(null);
    setSaveError(null);
    setExportReport(null);
    setExportError(null);
    setHistoryNotice(null);
  };

  const analyzeOffer = async (sourceText: string, sourceUrl: string) => {
    const trimmed = sourceText.trim();
    if (trimmed.length < 20) {
      setOfferError({
        code: "OFFER_EMPTY",
        message:
          "Pega el texto completo de la oferta (unas cuantas líneas) para poder analizarla. También puedes leerla desde su enlace.",
      });
      return;
    }
    setParsing(true);
    setOfferError(null);
    try {
      const parsed = await parseOfferLocal(sourceText);
      resetForOffer(parsed, sourceText, sourceUrl);
    } catch (caught) {
      setOfferError(toCvError(caught));
    } finally {
      setParsing(false);
    }
  };

  const handleFetch = async () => {
    if (fetching) return;
    const trimmed = url.trim();
    if (!trimmed) {
      setFetchError({
        code: "OFFER_FETCH_FORMAT",
        message: "Pega primero el enlace de la oferta o, si lo prefieres, pega su texto más abajo.",
      });
      return;
    }
    setFetching(true);
    setFetchError(null);
    try {
      const result = await fetchOfferUrl(trimmed);
      setFetched(result);
      setText(result.text);
      await analyzeOffer(result.text, result.url);
    } catch (caught) {
      setFetchError(toCvError(caught));
    } finally {
      setFetching(false);
    }
  };

  const handleAnalyzeClick = () => {
    const candidate = url.trim();
    const sourceUrl = /^https?:\/\//i.test(candidate) ? candidate : "";
    void analyzeOffer(text, sourceUrl);
  };

  const handleLoadDemo = (language: "es" | "en") => {
    const demo = demoOfferText(language);
    setUrl("");
    setFetched(null);
    setFetchError(null);
    setOfferError(null);
    setText(demo);
    void analyzeOffer(demo, "");
  };

  const handleClearOffer = () => {
    setUrl("");
    setText("");
    setFetched(null);
    setFetchError(null);
    setOfferError(null);
    setOffer(null);
    setOfferText("");
    setOfferSource("local");
    setOfferDraft(null);
    setReport(null);
    setMatchError(null);
    setAdapted(null);
    setDismissed(new Set());
    setEdits({});
    setEditing(new Set());
    setLastApplied(null);
    setAiList([]);
    setAiSnapshot(null);
    setAiError(null);
    setAiNotice(null);
    setSavedNotice(null);
    setSaveError(null);
    setExportReport(null);
    setExportError(null);
    setHistoryNotice(null);
  };

  // --- Edición manual de los datos extraídos de la oferta ---

  const commitOfferDraft = () => {
    if (!offerDraft || !offer) return;
    setOffer(offerFromDraft(offerDraft, offer));
    setOfferDraft(null);
    setSavedNotice(null);
  };

  // --- Plan de adaptación sobre la copia adaptada ---

  const setEdit = (id: string, value: string) => {
    setEdits((previous) => ({ ...previous, [id]: value }));
  };

  const toggleEdit = (suggestion: Suggestion) => {
    setEditing((previous) => {
      const next = new Set(previous);
      if (next.has(suggestion.id)) {
        next.delete(suggestion.id);
      } else {
        next.add(suggestion.id);
      }
      return next;
    });
    setEdits((previous) =>
      suggestion.id in previous
        ? previous
        : { ...previous, [suggestion.id]: suggestion.after },
    );
  };

  const applyOne = (suggestion: Suggestion) => {
    const applicable = applicableValue(adaptedProfile, suggestion, edits);
    if (!applicable) return;

    setAdapted(applyPatch(adaptedProfile, applicable.patch));
    setDismissed((previous) => new Set(previous).add(suggestion.id));
    if (suggestion.source === "ai") {
      setAiList((previous) => previous.filter((item) => item.id !== suggestion.id));
    }
    setLastApplied(`«${suggestion.title}» aplicada a la copia adaptada`);
    setSavedNotice(null);
  };

  const applyAll = () => {
    let working = adaptedProfile;
    const applied: string[] = [];

    for (const suggestion of combined) {
      const applicable = applicableValue(working, suggestion, edits);
      if (!applicable) continue;
      working = applyPatch(working, applicable.patch);
      applied.push(suggestion.id);
    }

    if (applied.length === 0) return;

    setAdapted(working);
    setDismissed((previous) => {
      const next = new Set(previous);
      applied.forEach((id) => next.add(id));
      return next;
    });
    setAiList((previous) => previous.filter((item) => !applied.includes(item.id)));
    setLastApplied(
      applied.length === 1
        ? "Se ha aplicado 1 sugerencia a la copia adaptada"
        : `Se han aplicado ${applied.length} sugerencias a la copia adaptada`,
    );
    setSavedNotice(null);
  };

  const discard = (id: string) => {
    setDismissed((previous) => new Set(previous).add(id));
  };

  const restoreDismissed = () => {
    setDismissed(new Set());
  };

  const resetAdaptation = () => {
    setAdapted(null);
    setDismissed(new Set());
    setEdits({});
    setEditing(new Set());
    setLastApplied("Se ha vuelto al CV base");
    setSavedNotice(null);
  };

  // --- Gemini ---

  const runAi = async () => {
    if (aiLoading || !offer || !report) return;

    setAiLoading(true);
    setAiError(null);
    setAiNotice(null);
    setLastApplied(null);

    try {
      const result = await aiOffer(adaptedProfile, offer, offerText, report);
      setOffer(result.offer);
      setOfferDraft(null);
      setOfferSource("ai");
      setAiList(result.suggestions);
      setAiSnapshot(aiContextKey(adaptedProfile, result.offer, offerText));
      setAiNotice(
        `Gemini ha revisado la lectura de la oferta y ha propuesto ${
          result.suggestions.length
        } ${result.suggestions.length === 1 ? "sugerencia" : "sugerencias"} para tu CV.`,
      );
      setDismissed((previous) => {
        const next = new Set(previous);
        [...next].forEach((id) => {
          if (id.startsWith("ai-oferta-")) next.delete(id);
        });
        return next;
      });
      setEdits((previous) =>
        Object.fromEntries(
          Object.entries(previous).filter(([id]) => !id.startsWith("ai-oferta-")),
        ),
      );
      setEditing((previous) => {
        const next = new Set(previous);
        [...next].forEach((id) => {
          if (id.startsWith("ai-oferta-")) next.delete(id);
        });
        return next;
      });
      setSavedNotice(null);
    } catch (caught) {
      setAiError(toCvError(caught));
    } finally {
      setAiLoading(false);
    }
  };

  // --- Guardar versión, exportar e historial ---

  const handleSaveVersion = async () => {
    if (!offer || !report || saving) return;
    setSaving(true);
    setSaveError(null);
    setSavedNotice(null);
    try {
      const saved = await saveApplication({
        company: offer.company.trim(),
        title: offer.title.trim(),
        matchScore: report.score,
        template,
        profile: adaptedProfile,
        offer,
        offerText,
        report,
      });
      const label = offer.company.trim() || offer.title.trim() || "esta oferta";
      setSavedNotice(
        `Versión guardada para ${label} con ${saved.matchScore} % de encaje (${formatDate(
          saved.createdAt,
        )}).`,
      );
      await refreshHistory(false);
    } catch (caught) {
      setSaveError(toCvError(caught));
    } finally {
      setSaving(false);
    }
  };

  const handleExport = async (format: ExportFormat) => {
    if (!offer || !report || exporting) return;
    setExportError(null);
    setExportReport(null);
    try {
      const suffix =
        [offer.company.trim(), offer.title.trim()].filter(Boolean).join(" - ") || "oferta";
      const path = await pickExportPath(fileNameFor(adaptedProfile, format, suffix), format);
      if (!path) return;
      setExporting(format);
      const result = await exportCv(adaptedProfile, path, format, template);
      setExportReport(result);
    } catch (caught) {
      setExportError(toCvError(caught));
    } finally {
      setExporting(null);
    }
  };

  const openExportReport = async () => {
    if (!exportReport) return;
    try {
      await openExportedFile(exportReport.path);
    } catch {
      setExportError({
        code: "OPEN_ERROR",
        message: "No se pudo abrir el archivo con la aplicación predeterminada.",
      });
    }
  };

  const handleLoadVersion = async (id: number) => {
    if (historyBusy !== null) return;
    setHistoryBusy(id);
    setHistoryError(null);
    setHistoryNotice(null);
    try {
      const detail = await getApplication(id);
      setOffer(detail.offer);
      setOfferText(detail.offerText);
      setText(detail.offerText);
      setUrl(detail.offer.sourceUrl ?? "");
      setFetched(null);
      setFetchError(null);
      setOfferError(null);
      setOfferSource("local");
      setOfferDraft(null);
      setAdapted(detail.profile);
      setReport(detail.report);
      setMatchError(null);
      setDismissed(new Set());
      setEdits({});
      setEditing(new Set());
      setLastApplied(null);
      setAiList([]);
      setAiSnapshot(null);
      setAiError(null);
      setAiNotice(null);
      setSavedNotice(null);
      setSaveError(null);
      setExportReport(null);
      setExportError(null);
      if (isTemplateId(detail.template) && detail.template !== template) {
        onTemplateChange(detail.template);
      }
      setHistoryNotice(
        `Versión cargada: ${
          detail.company || detail.title || "oferta"
        } · ${detail.matchScore} % de encaje · ${formatDate(detail.createdAt)}.`,
      );
    } catch (caught) {
      setHistoryError(toCvError(caught));
    } finally {
      setHistoryBusy(null);
    }
  };

  const handleDeleteVersion = async (summary: ApplicationSummary) => {
    if (historyBusy !== null) return;
    setHistoryBusy(summary.id);
    setHistoryError(null);
    try {
      await deleteApplication(summary.id);
      setHistory((previous) => previous.filter((item) => item.id !== summary.id));
      setHistoryNotice(null);
    } catch (caught) {
      setHistoryError(toCvError(caught));
    } finally {
      setHistoryBusy(null);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-5 sm:px-6 lg:px-8">
        <div className="mx-auto max-w-3xl space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <p className="text-xs font-semibold uppercase tracking-[0.12em] text-indigo-600">
                Adaptación a una oferta
              </p>
              <h1 className="mt-1 text-xl font-bold tracking-tight text-slate-900">
                Adapta tu CV a una oferta concreta
              </h1>
            </div>
            <span className="rounded-full border border-slate-200 bg-white px-3 py-1 text-[11px] font-medium text-slate-500">
              Tu CV base no se modifica
            </span>
          </div>

          {/* Entrada de la oferta */}
          <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
            <div className="flex items-start gap-3">
              <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                <Link size={18} />
              </span>
              <div className="min-w-0 flex-1">
                <h2 className="text-sm font-semibold text-slate-900">Oferta de empleo</h2>
                <p className="mt-0.5 text-xs leading-5 text-slate-500">
                  Pega el enlace de la oferta y pulsa «Leer enlace». Si el portal bloquea la
                  lectura automática, copia su texto y pégalo en el cuadro de abajo.
                </p>
              </div>
            </div>

            <div className="mt-4 flex flex-col gap-2 sm:flex-row">
              <div className="relative min-w-0 flex-1">
                <Link
                  size={15}
                  className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-400"
                />
                <input
                  type="url"
                  value={url}
                  aria-label="Enlace de la oferta"
                  placeholder="https://portal-de-empleo.com/oferta/…"
                  onChange={(event) => setUrl(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      void handleFetch();
                    }
                  }}
                  className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-9 pr-3 text-sm text-slate-900 outline-none transition placeholder:text-slate-400 focus:border-indigo-400 focus:ring-4 focus:ring-indigo-100"
                />
              </div>
              <Button
                variant="secondary"
                icon={fetching ? undefined : Link}
                disabled={fetching || parsing}
                onClick={() => void handleFetch()}
              >
                {fetching ? <Loader2 size={16} className="animate-spin" /> : null}
                {fetching ? "Leyendo enlace…" : "Leer enlace"}
              </Button>
            </div>
            <p className="mt-1.5 text-[11px] leading-4 text-slate-500">
              Solo se descarga la página pública de la oferta; tu CV no se envía al portal.
              Muchos portales usan datos estructurados y se leen bien; otros piden iniciar
              sesión o bloquean la descarga.
            </p>

            {fetchError ? (
              <div className="mt-3">
                <Banner
                  tone="error"
                  title="No se pudo leer el enlace"
                  message={fetchError.message}
                  onClose={() => setFetchError(null)}
                />
              </div>
            ) : null}

            <div className="mt-4 flex items-center gap-3">
              <span className="h-px flex-1 bg-slate-200" />
              <span className="text-[10px] font-semibold uppercase tracking-[0.1em] text-slate-400">
                o pega el texto de la oferta
              </span>
              <span className="h-px flex-1 bg-slate-200" />
            </div>

            <label className="mt-3 block">
              <span className="sr-only">Texto de la oferta</span>
              <textarea
                value={text}
                rows={9}
                onChange={(event) => setText(event.target.value)}
                placeholder={
                  "Pega aquí la oferta completa…\n\nEjemplo:\nPuesto: Desarrolladora Frontend Senior\nEmpresa: …\n\nRequisitos imprescindibles\n- …\n\nDeseable\n- …"
                }
                className="w-full resize-y rounded-xl border border-slate-200 bg-white px-3.5 py-3 text-sm leading-6 text-slate-900 outline-none transition placeholder:text-slate-400 focus:border-indigo-400 focus:ring-4 focus:ring-indigo-100"
              />
            </label>

            {fetched && fetched.text === text ? (
              <p className="mt-2 flex items-start gap-1.5 rounded-lg bg-emerald-50/70 px-2.5 py-2 text-[11px] leading-4 text-emerald-800">
                <BadgeCheck size={13} className="mt-0.5 shrink-0" />
                <span className="min-w-0 break-words">
                  Leído desde {fetched.url} (
                  {fetched.source === "json-ld"
                    ? "datos estructurados de la oferta"
                    : "texto de la página"}
                  ). Revisa los datos extraídos antes de adaptar.
                </span>
              </p>
            ) : null}

            {textDirty ? (
              <div className="mt-3">
                <Banner
                  tone="warning"
                  title="El texto de la oferta ha cambiado"
                  message="Pulsa «Analizar oferta» para actualizar los requisitos, las palabras clave y el match con el texto nuevo."
                />
              </div>
            ) : null}

            {offerError ? (
              <div className="mt-3">
                <Banner
                  tone="error"
                  title="No se pudo analizar la oferta"
                  message={offerError.message}
                  onClose={() => setOfferError(null)}
                />
              </div>
            ) : null}

            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                icon={Search}
                className="h-8 px-2.5 text-xs"
                disabled={parsing || fetching}
                onClick={() => handleLoadDemo("es")}
              >
                Cargar ejemplo (ES)
              </Button>
              <Button
                variant="secondary"
                icon={Search}
                className="h-8 px-2.5 text-xs"
                disabled={parsing || fetching}
                onClick={() => handleLoadDemo("en")}
              >
                Cargar ejemplo (EN)
              </Button>
              <span className="text-[11px] text-slate-400">
                {text.trim().length > 0 ? `${text.trim().length} caracteres` : "Sin texto"}
              </span>
              {text || offer || url ? (
                <Button
                  variant="ghost"
                  icon={RotateCcw}
                  className="ml-auto h-8 px-2.5 text-xs"
                  disabled={parsing || fetching}
                  onClick={handleClearOffer}
                >
                  Limpiar
                </Button>
              ) : null}
              <Button
                icon={parsing ? undefined : ListChecks}
                className="h-8 px-3 text-xs"
                disabled={parsing || fetching || text.trim().length < 20}
                title={
                  text.trim().length < 20
                    ? "Pega el texto de la oferta para poder analizarla"
                    : "Extraer puesto, requisitos, palabras clave y calcular el match"
                }
                onClick={handleAnalyzeClick}
              >
                {parsing ? <Loader2 size={15} className="animate-spin" /> : null}
                {parsing ? "Analizando oferta…" : offer ? "Volver a analizar" : "Analizar oferta"}
              </Button>
            </div>
          </section>

          {!offer ? (
            <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
              <div className="flex items-start gap-3">
                <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                  <Target size={18} />
                </span>
                <div>
                  <h2 className="text-sm font-semibold text-slate-900">Cómo adaptar tu CV</h2>
                  <p className="mt-0.5 text-xs leading-5 text-slate-500">
                    La oferta se analiza primero en tu equipo, sin internet. Después decides
                    qué cambios aplicar sobre una copia adaptada.
                  </p>
                </div>
              </div>

              <ol className="mt-4 space-y-2.5">
                {[
                  [
                    "1",
                    "Pega la oferta",
                    "Usa el enlace o el texto completo. Verás puesto, empresa, requisitos imprescindibles y deseables, y palabras clave.",
                  ],
                  [
                    "2",
                    "Revisa el encaje",
                    "El informe compara tu CV con cada requisito (cumple, parcial o no cumple) y te da una métrica propia y explicable, no una promesa de pasar el ATS.",
                  ],
                  [
                    "3",
                    "Aplica el plan",
                    "Reescribe titular y resumen, reordena habilidades y reformula viñetas solo con palabras de la oferta que sean ciertas. Nada se aplica a tu CV base.",
                  ],
                  [
                    "4",
                    "Guarda y descarga",
                    "Guarda una versión por oferta (empresa, puesto, fecha y encaje) en el historial local y expórtala a DOCX o PDF.",
                  ],
                ].map(([step, title, body]) => (
                  <li key={step} className="flex items-start gap-3">
                    <span className="mt-0.5 grid h-6 w-6 shrink-0 place-items-center rounded-full bg-indigo-50 text-[11px] font-bold text-indigo-700">
                      {step}
                    </span>
                    <div className="min-w-0">
                      <p className="text-sm font-semibold text-slate-800">{title}</p>
                      <p className="mt-0.5 text-xs leading-5 text-slate-500">{body}</p>
                    </div>
                  </li>
                ))}
              </ol>

              <p className="mt-4 flex items-start gap-2 rounded-xl border border-slate-200 bg-slate-50 px-3 py-2.5 text-[11px] leading-4 text-slate-600">
                <Info size={13} className="mt-0.5 shrink-0 text-slate-400" />
                <span>
                  ¿No tienes una oferta a mano? Prueba con «Cargar ejemplo (ES)» o «Cargar
                  ejemplo (EN)»: la oferta en español encaja con el CV de ejemplo en español y
                  la oferta en inglés con el CV de ejemplo en inglés.
                </span>
              </p>
            </section>
          ) : (
            <>
              {/* Datos extraídos de la oferta */}
              <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                <div className="flex flex-wrap items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                    <Briefcase size={18} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <h2 className="text-sm font-semibold text-slate-900">
                        {offer.title || "Oferta sin puesto detectado"}
                      </h2>
                      <span
                        className={cn(
                          "rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]",
                          offerSource === "ai"
                            ? "border-violet-200 bg-violet-50 text-violet-700"
                            : "border-slate-200 bg-slate-50 text-slate-600",
                        )}
                      >
                        {offerSource === "ai" ? "Revisada por IA" : "Lectura local"}
                      </span>
                    </div>
                    <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-slate-500">
                      {offer.company ? (
                        <span className="inline-flex items-center gap-1">
                          <Briefcase size={12} />
                          {offer.company}
                        </span>
                      ) : null}
                      {offer.location ? (
                        <span className="inline-flex items-center gap-1">
                          <MapPin size={12} />
                          {offer.location}
                        </span>
                      ) : null}
                      {offer.seniority && offer.seniority !== "No especificado" ? (
                        <span className="rounded-full border border-slate-200 bg-slate-50 px-2 py-0.5 text-[10px] font-semibold text-slate-600">
                          {offer.seniority}
                        </span>
                      ) : null}
                      <span className="inline-flex items-center gap-1">
                        <Globe size={12} />
                        {offer.language === "en" ? "Oferta en inglés" : "Oferta en español"}
                      </span>
                    </div>
                  </div>
                  <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">
                    {offer.sourceUrl ? (
                      <Button
                        variant="secondary"
                        icon={ExternalLink}
                        className="h-8 px-2.5 text-xs"
                        onClick={() => {
                          void openExternalUrl(offer.sourceUrl).catch(() => {
                            setFetchError({
                              code: "OPEN_ERROR",
                              message:
                                "No se pudo abrir el enlace en el navegador. Copia la URL desde el campo de arriba.",
                            });
                          });
                        }}
                      >
                        Abrir enlace
                      </Button>
                    ) : null}
                    {!offerDraft ? (
                      <Button
                        variant="secondary"
                        icon={Pencil}
                        className="h-8 px-2.5 text-xs"
                        onClick={() => setOfferDraft(draftFromOffer(offer))}
                      >
                        Editar datos
                      </Button>
                    ) : null}
                  </div>
                </div>

                {offerDraft ? (
                  <div className="mt-4 space-y-3 rounded-xl border border-indigo-100 bg-indigo-50/40 p-4">
                    <div className="grid gap-3 sm:grid-cols-2">
                      <Field
                        label="Puesto"
                        value={offerDraft.title}
                        placeholder="Desarrolladora Frontend Senior"
                        onChange={(value) =>
                          setOfferDraft({ ...offerDraft, title: value })
                        }
                      />
                      <Field
                        label="Empresa"
                        value={offerDraft.company}
                        placeholder="Nombre de la empresa"
                        onChange={(value) =>
                          setOfferDraft({ ...offerDraft, company: value })
                        }
                      />
                      <Field
                        label="Ubicación"
                        value={offerDraft.location}
                        placeholder="Madrid (híbrido)"
                        onChange={(value) =>
                          setOfferDraft({ ...offerDraft, location: value })
                        }
                      />
                      <div className="grid grid-cols-2 gap-3">
                        <Field
                          label="Seniority"
                          value={offerDraft.seniority}
                          placeholder="Senior"
                          onChange={(value) =>
                            setOfferDraft({ ...offerDraft, seniority: value })
                          }
                        />
                        <label className="flex min-w-0 flex-col gap-1.5">
                          <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-slate-500">
                            Idioma
                          </span>
                          <select
                            value={offerDraft.language}
                            onChange={(event) =>
                              setOfferDraft({ ...offerDraft, language: event.target.value })
                            }
                            className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 outline-none transition focus:border-indigo-400 focus:ring-4 focus:ring-indigo-100"
                          >
                            <option value="es">Español</option>
                            <option value="en">Inglés</option>
                          </select>
                        </label>
                      </div>
                    </div>
                    <TextArea
                      label="Resumen de la oferta"
                      rows={2}
                      value={offerDraft.summary}
                      placeholder="De qué trata el puesto"
                      onChange={(value) =>
                        setOfferDraft({ ...offerDraft, summary: value })
                      }
                    />
                    <div className="grid gap-3 lg:grid-cols-2">
                      <TextArea
                        label={`Imprescindibles (${splitLines(offerDraft.mustHave).length}) · uno por línea`}
                        rows={5}
                        value={offerDraft.mustHave}
                        placeholder={"React y TypeScript\nAccesibilidad web (WCAG)"}
                        onChange={(value) =>
                          setOfferDraft({ ...offerDraft, mustHave: value })
                        }
                      />
                      <TextArea
                        label={`Deseables (${splitLines(offerDraft.niceToHave).length}) · uno por línea`}
                        rows={5}
                        value={offerDraft.niceToHave}
                        placeholder={"Next.js\nDocker"}
                        onChange={(value) =>
                          setOfferDraft({ ...offerDraft, niceToHave: value })
                        }
                      />
                    </div>
                    <TextArea
                      label={`Palabras clave (${splitLines(offerDraft.keywords).length}) · una por línea`}
                      rows={4}
                      value={offerDraft.keywords}
                      placeholder={"React\nTypeScript\nTesting"}
                      onChange={(value) =>
                        setOfferDraft({ ...offerDraft, keywords: value })
                      }
                    />
                    <div className="flex flex-wrap items-center justify-end gap-2">
                      <span className="mr-auto text-[11px] text-slate-500">
                        Al guardar se recalcula el encaje y el plan de adaptación.
                      </span>
                      <Button
                        variant="secondary"
                        className="h-8 px-3 text-xs"
                        onClick={() => setOfferDraft(null)}
                      >
                        Cancelar
                      </Button>
                      <Button
                        icon={Check}
                        className="h-8 px-3 text-xs"
                        onClick={commitOfferDraft}
                      >
                        Guardar cambios
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="mt-4 space-y-4">
                    {offer.summary ? (
                      <p className="text-sm leading-6 text-slate-600">{offer.summary}</p>
                    ) : null}

                    <div className="grid gap-3 sm:grid-cols-2">
                      <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
                        <p className="flex items-center gap-1.5 text-xs font-semibold text-slate-800">
                          <Target size={13} className="text-indigo-600" />
                          Imprescindibles
                          <span className="rounded-full border border-slate-200 bg-white px-1.5 text-[10px] font-semibold text-slate-500">
                            {offer.mustHave.length}
                          </span>
                        </p>
                        {offer.mustHave.length > 0 ? (
                          <ul className="mt-2 space-y-1.5">
                            {offer.mustHave.map((item, index) => (
                              <li
                                key={`${index}-${item}`}
                                className="flex items-start gap-2 text-xs leading-5 text-slate-600"
                              >
                                <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-indigo-500" />
                                <span className="min-w-0 break-words">{item}</span>
                              </li>
                            ))}
                          </ul>
                        ) : (
                          <div className="mt-2">
                            <EmptyHint>
                              No se detectaron requisitos imprescindibles. Puedes
                              añadirlos con «Editar datos».
                            </EmptyHint>
                          </div>
                        )}
                      </div>

                      <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
                        <p className="flex items-center gap-1.5 text-xs font-semibold text-slate-800">
                          <ListChecks size={13} className="text-amber-600" />
                          Deseables
                          <span className="rounded-full border border-slate-200 bg-white px-1.5 text-[10px] font-semibold text-slate-500">
                            {offer.niceToHave.length}
                          </span>
                        </p>
                        {offer.niceToHave.length > 0 ? (
                          <ul className="mt-2 space-y-1.5">
                            {offer.niceToHave.map((item, index) => (
                              <li
                                key={`${index}-${item}`}
                                className="flex items-start gap-2 text-xs leading-5 text-slate-600"
                              >
                                <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-amber-500" />
                                <span className="min-w-0 break-words">{item}</span>
                              </li>
                            ))}
                          </ul>
                        ) : (
                          <div className="mt-2">
                            <EmptyHint>
                              No se detectaron requisitos deseables. Puedes añadirlos con
                              «Editar datos».
                            </EmptyHint>
                          </div>
                        )}
                      </div>
                    </div>

                    {offer.keywords.length > 0 ? (
                      <div>
                        <p className="text-xs font-semibold text-slate-800">
                          Palabras clave detectadas en la oferta
                        </p>
                        <div className="mt-2 flex flex-wrap gap-1.5">
                          {offer.keywords.map((keyword, index) => (
                            <span
                              key={`${index}-${keyword}`}
                              className="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-[11px] font-medium text-slate-600"
                            >
                              {keyword}
                            </span>
                          ))}
                        </div>
                      </div>
                    ) : null}
                  </div>
                )}
              </section>

              {/* Match */}
              {matchError ? (
                <Banner
                  tone="error"
                  title="No se pudo calcular el encaje"
                  message={matchError.message}
                  onClose={() => setMatchError(null)}
                />
              ) : !report ? (
                <div className="flex items-center gap-3 rounded-2xl border border-slate-200 bg-white px-5 py-6 text-sm text-slate-500 shadow-sm">
                  <Loader2 size={18} className="animate-spin text-indigo-500" />
                  Calculando el encaje…
                </div>
              ) : (
                <>
                  <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                    <div className="flex flex-col gap-5 sm:flex-row sm:items-center">
                      <div
                        className="relative grid h-36 w-36 shrink-0 place-items-center rounded-full"
                        style={{
                          background: `conic-gradient(${tone.hex} ${
                            Math.max(0, Math.min(100, report.score)) * 3.6
                          }deg, #e2e8f0 0deg)`,
                        }}
                        role="img"
                        aria-label={`Encaje ${report.score} por ciento`}
                      >
                        <div className="grid h-[7.25rem] w-[7.25rem] place-items-center content-center rounded-full bg-white text-center shadow-inner">
                          <span
                            className={cn(
                              "text-4xl font-bold leading-none tracking-tight",
                              tone.text,
                            )}
                          >
                            {report.score}
                          </span>
                          <span className="mt-1 text-[10px] font-semibold uppercase tracking-[0.1em] text-slate-400">
                            % de encaje
                          </span>
                        </div>
                      </div>

                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-xs font-semibold uppercase tracking-[0.12em] text-slate-500">
                            Encaje con la oferta
                          </span>
                          <span
                            className={cn(
                              "rounded-full border px-2.5 py-0.5 text-[11px] font-semibold",
                              tone.badge,
                            )}
                          >
                            {report.verdict}
                          </span>
                        </div>
                        <p className="mt-2 text-sm leading-6 text-slate-600">
                          Cada requisito pesa según su tipo: imprescindible 3 puntos y
                          deseable 1 punto. Se suma el 100 % de su peso si se cumple, el 50 %
                          si se cumple en parte y el 0 % si no se cumple; el porcentaje es lo
                          obtenido sobre el máximo posible.
                        </p>
                        <div className="mt-3 flex flex-wrap gap-1.5">
                          {(["cumple", "parcial", "no_cumple"] as MatchStatus[]).map(
                            (status) => {
                              const count = report.rows.filter(
                                (row) => row.status === status,
                              ).length;
                              return (
                                <span
                                  key={status}
                                  className={cn(
                                    "rounded-full border px-2.5 py-1 text-[11px] font-medium",
                                    STATUS_STYLES[status].badge,
                                  )}
                                >
                                  {STATUS_STYLES[status].label}: {count}
                                </span>
                              );
                            },
                          )}
                        </div>
                      </div>
                    </div>

                    <p className="mt-4 flex items-start gap-2 rounded-xl border border-sky-100 bg-sky-50/60 px-3 py-2.5 text-[11px] leading-4 text-sky-900">
                      <Info size={13} className="mt-0.5 shrink-0" />
                      Esta cifra es una métrica propia y explicable de CV ATS Studio: mide
                      el encaje del CV actual (incluida la copia adaptada) con los requisitos
                      detectados en la oferta. Ningún ATS oficial emite esta nota y no
                      garantiza pasar el filtro.
                    </p>
                  </section>

                  <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Requisito por requisito
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Qué pide la oferta, qué encontró el motor en tu CV y con qué evidencia.
                      Al aplicar cambios en la copia adaptada, esta tabla se recalcula sola.
                    </p>

                    {report.rows.length === 0 ? (
                      <div className="mt-4">
                        <EmptyHint>
                          No se detectaron requisitos en la oferta. Revisa el texto o añade
                          los requisitos con «Editar datos».
                        </EmptyHint>
                      </div>
                    ) : (
                      <div className="mt-4 space-y-2">
                        {report.rows.map((row, index) => {
                          const status = STATUS_STYLES[row.status];
                          const StatusIcon = status.icon;
                          return (
                            <div
                              key={`${index}-${row.requirement}`}
                              className="rounded-xl border border-slate-200 px-3.5 py-3"
                            >
                              <div className="flex flex-wrap items-start gap-2">
                                <span className={cn("mt-0.5 shrink-0", status.iconClass)}>
                                  <StatusIcon size={16} />
                                </span>
                                <div className="min-w-0 flex-1">
                                  <div className="flex flex-wrap items-center gap-1.5">
                                    <p className="text-sm font-medium text-slate-800">
                                      {row.requirement}
                                    </p>
                                    <span className="rounded-full border border-slate-200 bg-slate-50 px-2 py-0.5 text-[10px] font-medium text-slate-500">
                                      {row.note} · peso {row.weight}
                                    </span>
                                  </div>
                                  {row.evidence ? (
                                    <p className="mt-1 break-words text-xs leading-5 text-slate-500">
                                      {row.evidence}
                                    </p>
                                  ) : null}
                                  {row.status === "parcial" ? (
                                    <p className="mt-1.5 text-[11px] leading-4 text-amber-700">
                                      Cumplimiento parcial: se reconoce parte del requisito,
                                      pero no todo. Puedes reforzarlo en el plan de
                                      adaptación si es cierto.
                                    </p>
                                  ) : row.status === "no_cumple" ? (
                                    <p className="mt-1.5 text-[11px] leading-4 text-rose-700">
                                      No se encontró evidencia en el CV. No lo añadas salvo
                                      que de verdad forme parte de tu experiencia.
                                    </p>
                                  ) : null}
                                </div>
                                <span
                                  className={cn(
                                    "shrink-0 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold",
                                    status.badge,
                                  )}
                                >
                                  {status.label}
                                </span>
                              </div>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </section>

                  <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Palabras clave de la oferta
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Términos que el ATS o la persona reclutadora buscarán en tu CV.
                    </p>

                    <div className="mt-4 grid gap-3 sm:grid-cols-2">
                      <div>
                        <p className="flex items-center gap-1.5 text-xs font-semibold text-emerald-700">
                          <CheckCircle2 size={13} />
                          Presentes en tu CV ({report.keywordsPresent.length})
                        </p>
                        {report.keywordsPresent.length > 0 ? (
                          <div className="mt-2 flex flex-wrap gap-1.5">
                            {report.keywordsPresent.map((keyword, index) => (
                              <span
                                key={`${index}-${keyword}`}
                                className="rounded-full border border-emerald-200 bg-emerald-50 px-2.5 py-1 text-[11px] font-medium text-emerald-700"
                              >
                                {keyword}
                              </span>
                            ))}
                          </div>
                        ) : (
                          <div className="mt-2">
                            <EmptyHint>
                              Todavía no aparece ninguna palabra clave de la oferta.
                            </EmptyHint>
                          </div>
                        )}
                      </div>

                      <div>
                        <p className="flex items-center gap-1.5 text-xs font-semibold text-rose-700">
                          <AlertTriangle size={13} />
                          Faltantes ({report.keywordsMissing.length})
                        </p>
                        {report.keywordsMissing.length > 0 ? (
                          <div className="mt-2 flex flex-wrap gap-1.5">
                            {report.keywordsMissing.map((keyword, index) => (
                              <span
                                key={`${index}-${keyword}`}
                                className="rounded-full border border-rose-200 bg-rose-50 px-2.5 py-1 text-[11px] font-medium text-rose-700"
                              >
                                {keyword}
                              </span>
                            ))}
                          </div>
                        ) : (
                          <div className="mt-2">
                            <EmptyHint>
                              No falta ninguna palabra clave detectada en la oferta.
                            </EmptyHint>
                          </div>
                        )}
                      </div>
                    </div>

                    <p className="mt-3 text-[11px] leading-4 text-slate-500">
                      Las palabras clave faltantes son solo una pista: añádelas únicamente si
                      de verdad forman parte de tu experiencia. El plan de abajo no inventa
                      habilidades, experiencia ni cifras.
                    </p>
                  </section>
                </>
              )}

              {/* Adaptación con IA */}
              <section className="rounded-2xl border border-violet-200 bg-gradient-to-br from-violet-50/70 via-white to-white p-5 shadow-sm">
                <div className="flex items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-violet-100 text-violet-600">
                    <Sparkles size={18} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Adaptar con IA (Gemini)
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Opcional: Gemini afina la lectura de la oferta y propone reescrituras
                      con las palabras exactas de la oferta usando solo lo que ya hay en tu
                      CV. Nunca inventa experiencia, fechas ni cifras.
                    </p>
                  </div>
                </div>

                {aiStatus === null ? (
                  <p className="mt-4 text-xs text-slate-500">
                    Comprobando si hay una clave guardada…
                  </p>
                ) : !hasKey ? (
                  <div className="mt-4 rounded-xl border border-amber-200 bg-amber-50/70 px-4 py-3">
                    <p className="text-xs font-semibold text-amber-900">
                      Aún no has guardado tu clave de Gemini
                    </p>
                    <p className="mt-1 text-xs leading-5 text-amber-900/85">
                      El análisis de la oferta, el informe de encaje y el plan de arriba ya
                      funcionan sin conexión ni clave. Para añadir sugerencias de IA,
                      consigue una clave gratuita en Google AI Studio y guárdala en Ajustes
                      de IA (queda cifrada en Windows, no en el proyecto).
                    </p>
                    <div className="mt-3">
                      <Button variant="secondary" icon={KeyRound} onClick={onOpenAiSettings}>
                        Abrir Ajustes de IA
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="mt-4 space-y-3">
                    <div className="flex flex-wrap items-center gap-3">
                      <Button
                        icon={aiLoading ? undefined : Sparkles}
                        disabled={aiLoading || !report || !offer}
                        onClick={() => void runAi()}
                      >
                        {aiLoading ? (
                          <Loader2 size={16} className="animate-spin" />
                        ) : null}
                        {aiLoading
                          ? "Gemini está adaptando tu CV…"
                          : aiStale
                            ? "Volver a analizar con IA"
                            : aiList.length > 0
                              ? "Pedir otras sugerencias a Gemini"
                              : "Adaptar con IA (Gemini)"}
                      </Button>
                      <span className="text-[11px] leading-4 text-slate-500">
                        Modelo: {aiStatus.model}
                      </span>
                      <button
                        type="button"
                        onClick={onOpenAiSettings}
                        className="ml-auto inline-flex items-center gap-1 text-[11px] font-medium text-slate-500 underline-offset-2 transition hover:text-slate-800 hover:underline"
                      >
                        <KeyRound size={12} />
                        Gestionar clave
                      </button>
                    </div>
                    <p className="text-[11px] leading-4 text-slate-500">
                      Al pulsar el botón se envían tu CV, el texto de la oferta y el informe
                      de encaje a Google Gemini. La lectura local y el plan sin IA no envían
                      nada a internet.
                    </p>

                    {aiError ? (
                      <div className="space-y-2">
                        <Banner
                          tone="error"
                          title={aiErrorTitle(aiError)}
                          message={aiError.message}
                          onClose={() => setAiError(null)}
                        />
                        {keyProblem ? (
                          <Button
                            variant="secondary"
                            icon={KeyRound}
                            onClick={onOpenAiSettings}
                          >
                            Abrir Ajustes de IA
                          </Button>
                        ) : null}
                      </div>
                    ) : null}

                    {aiStale && !aiLoading ? (
                      <Banner
                        tone="warning"
                        title="El CV o la oferta han cambiado desde el último análisis con IA"
                        message="Las sugerencias de Gemini corresponden a una versión anterior. Revísalas con cuidado o vuelve a analizar para actualizarlas."
                      />
                    ) : null}

                    {aiNotice && !aiLoading && !aiError ? (
                      <Banner
                        tone="success"
                        title="Análisis con IA completado"
                        message={aiNotice}
                        onClose={() => setAiNotice(null)}
                      />
                    ) : null}

                    {!aiLoading &&
                    !aiError &&
                    aiSnapshot !== null &&
                    aiList.length === 0 ? (
                      <Banner
                        tone="success"
                        title="Sugerencias de Gemini aplicadas"
                        message="Has aplicado todas las propuestas de IA. El análisis local sigue revisando la copia adaptada."
                      />
                    ) : null}
                  </div>
                )}
              </section>

              {/* Plan de adaptación */}
              <section>
                <div className="mb-2.5 flex flex-wrap items-end justify-between gap-2">
                  <div>
                    <h2 className="text-base font-bold tracking-tight text-slate-900">
                      Plan de adaptación
                      <span className="ml-2 rounded-full border border-slate-200 bg-white px-2 py-0.5 text-[11px] font-semibold text-slate-600">
                        {combined.length}
                      </span>
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Los cambios se aplican sobre una copia adaptada: tu CV base no se toca.
                      Aplícalos uno a uno, edítalos antes de aplicar o aplica todos de golpe.
                      Los que llevarían a inventar datos son solo consejos.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    {adapted !== null ? (
                      <Button
                        variant="secondary"
                        icon={RotateCcw}
                        className="h-8 px-2.5 text-xs"
                        title="Descartar la copia adaptada y volver al CV base tal como está en el editor"
                        onClick={resetAdaptation}
                      >
                        Volver al CV base
                      </Button>
                    ) : null}
                    {dismissedCount > 0 ? (
                      <Button
                        variant="ghost"
                        icon={RefreshCw}
                        className="h-8 px-2.5 text-xs"
                        onClick={restoreDismissed}
                      >
                        Restablecer descartadas ({dismissedCount})
                      </Button>
                    ) : null}
                    <Button
                      icon={Check}
                      className="h-8 px-3 text-xs"
                      disabled={applicableNow.length === 0}
                      title={
                        applicableNow.length > 0
                          ? "Aplicar todas las sugerencias con cambio automático a la copia adaptada"
                          : "No hay sugerencias aplicables ahora mismo"
                      }
                      onClick={applyAll}
                    >
                      Aplicar todo ({applicableNow.length})
                    </Button>
                  </div>
                </div>

                {lastApplied ? (
                  <div className="mb-3">
                    <Banner
                      tone="success"
                      title="Copia adaptada actualizada"
                      message={`${lastApplied}. El encaje y las palabras clave se recalculan solos; el resultado se ve en la vista previa y en el CV base no cambia nada.`}
                      onClose={() => setLastApplied(null)}
                    />
                  </div>
                ) : null}

                {!report ? (
                  <div className="flex items-center gap-3 rounded-2xl border border-slate-200 bg-white px-5 py-6 text-sm text-slate-500 shadow-sm">
                    <Loader2 size={18} className="animate-spin text-indigo-500" />
                    Calculando el encaje…
                  </div>
                ) : combined.length === 0 ? (
                  <div className="rounded-2xl border border-dashed border-slate-300 bg-white/70 px-5 py-8 text-center">
                    <CheckCircle2 size={22} className="mx-auto text-emerald-500" />
                    <p className="mt-2 text-sm font-semibold text-slate-800">
                      No hay sugerencias pendientes
                    </p>
                    <p className="mx-auto mt-1 max-w-md text-xs leading-5 text-slate-500">
                      El plan local no propone más cambios para esta oferta. Si quieres una
                      revisión más profunda, prueba «Adaptar con IA (Gemini)» o pulsa
                      «Volver a analizar» tras ajustar la oferta.
                    </p>
                  </div>
                ) : (
                  <div className="space-y-3">
                    {combined.map((suggestion) => (
                      <SuggestionCard
                        key={`${suggestion.source}-${suggestion.id}`}
                        suggestion={suggestion}
                        profile={adaptedProfile}
                        value={effectiveValue(suggestion, edits)}
                        editing={editing.has(suggestion.id)}
                        onToggleEdit={() => toggleEdit(suggestion)}
                        onValueChange={(value) => setEdit(suggestion.id, value)}
                        onApply={() => applyOne(suggestion)}
                        onDiscard={() => discard(suggestion.id)}
                      />
                    ))}
                  </div>
                )}
              </section>

              {/* Guardar versión y exportar */}
              <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                <div className="flex items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                    <Save size={18} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Guardar versión y descargar
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      {adapted !== null
                        ? "Se guardará y exportará la copia adaptada que ves en la vista previa; tu CV base no cambia."
                        : "Aún no has aplicado cambios: se guardará una copia igual a tu CV base junto al informe de esta oferta."}
                    </p>
                  </div>
                </div>

                <div className="mt-4 flex flex-wrap items-center gap-2">
                  <Button
                    icon={saving ? undefined : Save}
                    disabled={!offer || !report || saving || exporting !== null}
                    onClick={() => void handleSaveVersion()}
                  >
                    {saving ? <Loader2 size={16} className="animate-spin" /> : null}
                    {saving ? "Guardando…" : "Guardar versión"}
                  </Button>
                  <Button
                    variant="secondary"
                    icon={exporting === "docx" ? undefined : FileDown}
                    disabled={!offer || !report || exporting !== null || saving}
                    onClick={() => void handleExport("docx")}
                  >
                    {exporting === "docx" ? (
                      <Loader2 size={16} className="animate-spin" />
                    ) : null}
                    Exportar DOCX
                  </Button>
                  <Button
                    variant="secondary"
                    icon={exporting === "pdf" ? undefined : FileDown}
                    disabled={!offer || !report || exporting !== null || saving}
                    onClick={() => void handleExport("pdf")}
                  >
                    {exporting === "pdf" ? (
                      <Loader2 size={16} className="animate-spin" />
                    ) : null}
                    Exportar PDF
                  </Button>
                </div>
                <p className="mt-2 text-[11px] leading-4 text-slate-500">
                  El historial se guarda en una base SQLite local en tu equipo. Los archivos
                  se exportan con la plantilla «{templateName(template)}» y las mismas
                  comprobaciones ATS que en el editor.
                </p>

                {saveError ? (
                  <div className="mt-3">
                    <Banner
                      tone="error"
                      title="No se pudo guardar la versión"
                      message={saveError.message}
                      onClose={() => setSaveError(null)}
                    />
                  </div>
                ) : null}

                {savedNotice && !saveError ? (
                  <div className="mt-3">
                    <Banner
                      tone="success"
                      title="Versión guardada en el historial"
                      message={savedNotice}
                      onClose={() => setSavedNotice(null)}
                    />
                  </div>
                ) : null}

                {exportError ? (
                  <div className="mt-3">
                    <Banner
                      tone="error"
                      title="No se pudo exportar"
                      message={exportError.message}
                      onClose={() => setExportError(null)}
                    />
                  </div>
                ) : null}

                {exportReport ? (
                  <div
                    className={cn(
                      "mt-3 rounded-xl border px-4 py-3",
                      exportReport.ok
                        ? "border-emerald-200 bg-emerald-50/60"
                        : "border-amber-200 bg-amber-50/60",
                    )}
                  >
                    <p className="flex items-start gap-2 text-xs font-semibold text-slate-800">
                      {exportReport.ok ? (
                        <CheckCircle2 size={15} className="mt-0.5 shrink-0 text-emerald-600" />
                      ) : (
                        <AlertTriangle size={15} className="mt-0.5 shrink-0 text-amber-600" />
                      )}
                      <span className="min-w-0">
                        {exportReport.ok
                          ? `CV adaptado guardado en ${exportReport.fileType}`
                          : `Archivo guardado en ${exportReport.fileType}, pero conviene revisar las comprobaciones`}
                      </span>
                    </p>
                    <p className="mt-1 break-all text-[11px] leading-4 text-slate-600">
                      {exportReport.path}
                    </p>
                    <ul className="mt-2 space-y-1">
                      {exportReport.checks.map((check) => (
                        <li
                          key={check}
                          className="flex items-start gap-2 text-[11px] leading-4 text-slate-600"
                        >
                          <CheckCircle2
                            size={12}
                            className="mt-0.5 shrink-0 text-emerald-500"
                          />
                          <span>{check}</span>
                        </li>
                      ))}
                      {exportReport.warnings.map((warning) => (
                        <li
                          key={warning}
                          className="flex items-start gap-2 text-[11px] leading-4 text-amber-700"
                        >
                          <AlertTriangle size={12} className="mt-0.5 shrink-0" />
                          <span>{warning}</span>
                        </li>
                      ))}
                    </ul>
                    <div className="mt-3 flex items-center justify-end">
                      <Button
                        variant="secondary"
                        icon={ExternalLink}
                        className="h-8 px-2.5 text-xs"
                        onClick={() => void openExportReport()}
                      >
                        Abrir archivo
                      </Button>
                    </div>
                  </div>
                ) : null}
              </section>

              {/* Historial local */}
              <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                <div className="flex items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                    <Database size={18} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Versiones guardadas
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Una versión por oferta con empresa, puesto, fecha y encaje. «Cargar» la
                      trae como copia adaptada sin modificar tu CV base.
                    </p>
                  </div>
                  <Button
                    variant="secondary"
                    icon={historyLoading ? undefined : RefreshCw}
                    className="h-8 shrink-0 px-2.5 text-xs"
                    disabled={historyLoading}
                    onClick={() => void refreshHistory()}
                  >
                    {historyLoading ? (
                      <Loader2 size={14} className="animate-spin" />
                    ) : null}
                    Actualizar
                  </Button>
                </div>

                {historyNotice ? (
                  <div className="mt-3">
                    <Banner
                      tone="info"
                      title="Historial"
                      message={historyNotice}
                      onClose={() => setHistoryNotice(null)}
                    />
                  </div>
                ) : null}

                {historyError ? (
                  <div className="mt-3">
                    <Banner
                      tone="error"
                      title="No se pudo leer el historial"
                      message={historyError.message}
                      onClose={() => setHistoryError(null)}
                    />
                  </div>
                ) : null}

                <div className="mt-4">
                  {historyLoading ? (
                    <div className="flex items-center gap-2 text-xs text-slate-500">
                      <Loader2 size={15} className="animate-spin text-indigo-500" />
                      Cargando historial…
                    </div>
                  ) : history.length === 0 ? (
                    <EmptyHint>
                      Todavía no has guardado ninguna versión. Cuando guardes una oferta
                      adaptada aparecerá aquí.
                    </EmptyHint>
                  ) : (
                    <ul className="space-y-2">
                      {history.map((item) => {
                        const itemTone = scoreTone(item.matchScore);
                        const busy = historyBusy === item.id;
                        return (
                          <li
                            key={item.id}
                            className="flex flex-wrap items-start gap-3 rounded-xl border border-slate-200 px-3.5 py-3"
                          >
                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-2">
                                <p className="text-sm font-semibold text-slate-800">
                                  {item.title || "Oferta sin puesto"}
                                </p>
                                <span
                                  className={cn(
                                    "rounded-full border px-2 py-0.5 text-[10px] font-semibold",
                                    itemTone.badge,
                                  )}
                                >
                                  {item.matchScore} % de encaje
                                </span>
                              </div>
                              <p className="mt-0.5 text-xs text-slate-600">
                                {item.company || "Empresa sin indicar"}
                              </p>
                              <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px] text-slate-500">
                                <span className="inline-flex items-center gap-1">
                                  <Clock size={12} />
                                  {formatDate(item.createdAt)}
                                </span>
                                <span>
                                  Plantilla:{" "}
                                  {isTemplateId(item.template)
                                    ? templateName(item.template)
                                    : item.template}
                                </span>
                              </p>
                            </div>
                            <div className="flex shrink-0 items-center gap-1.5">
                              <Button
                                variant="secondary"
                                icon={busy ? undefined : FolderOpen}
                                className="h-8 px-2.5 text-xs"
                                disabled={historyBusy !== null}
                                onClick={() => void handleLoadVersion(item.id)}
                              >
                                {busy ? (
                                  <Loader2 size={14} className="animate-spin" />
                                ) : null}
                                {busy ? "Cargando…" : "Cargar"}
                              </Button>
                              <Button
                                variant="danger"
                                icon={Trash2}
                                className="h-8 px-2.5 text-xs"
                                disabled={historyBusy !== null}
                                title="Borrar esta versión del historial"
                                aria-label={`Borrar la versión de ${
                                  item.title || "la oferta"
                                }`}
                                onClick={() => void handleDeleteVersion(item)}
                              >
                                Borrar
                              </Button>
                            </div>
                          </li>
                        );
                      })}
                    </ul>
                  )}
                </div>
              </section>
            </>
          )}
        </div>
      </div>

      <PreviewPanel
        profile={adaptedProfile}
        template={template}
        onTemplateChange={onTemplateChange}
        badge={adapted !== null ? "Copia adaptada" : "Igual que el CV base"}
      />
    </div>
  );
}
