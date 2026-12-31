import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  CircleQuestionMark,
  Info,
  KeyRound,
  Loader2,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";

import type {
  AiStatus,
  AnalysisReport,
  AtsStatus,
  CvError,
  CvProfile,
  SourceSignals,
  Suggestion,
  TemplateId,
} from "../types";
import { aiSuggestions, analyzeCv, toCvError } from "../lib/api";
import {
  applicableValue,
  applyPatch,
  effectiveValue,
  sortSuggestions,
} from "../lib/analysis";
import { PreviewPanel } from "./PreviewPanel";
import { SuggestionCard } from "./SuggestionCard";
import { Banner, Button, cn } from "./ui";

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

const ATS_STATUS_STYLES: Record<
  AtsStatus,
  { box: string; icon: string; label: string; text: string }
> = {
  ok: {
    box: "border-emerald-100 bg-emerald-50/50",
    icon: "text-emerald-600",
    label: "text-emerald-700",
    text: "Correcto",
  },
  warn: {
    box: "border-amber-200 bg-amber-50/60",
    icon: "text-amber-600",
    label: "text-amber-700",
    text: "Atención",
  },
  unknown: {
    box: "border-slate-200 bg-slate-50",
    icon: "text-slate-400",
    label: "text-slate-500",
    text: "Sin datos",
  },
};

function AtsIcon({ status }: { status: AtsStatus }) {
  if (status === "ok") return <CheckCircle2 size={16} className="mt-0.5 shrink-0" />;
  if (status === "warn") return <AlertTriangle size={16} className="mt-0.5 shrink-0" />;
  return <CircleQuestionMark size={16} className="mt-0.5 shrink-0" />;
}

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

export function AnalysisView({
  profile,
  signals,
  template,
  aiStatus,
  onChange,
  onTemplateChange,
  onOpenAiSettings,
}: {
  profile: CvProfile;
  signals: SourceSignals;
  template: TemplateId;
  aiStatus: AiStatus | null;
  onChange: (profile: CvProfile) => void;
  onTemplateChange: (template: TemplateId) => void;
  onOpenAiSettings: () => void;
}) {
  const [report, setReport] = useState<AnalysisReport | null>(null);
  const [analyzeError, setAnalyzeError] = useState<CvError | null>(null);
  const [dismissed, setDismissed] = useState<Set<string>>(new Set());
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [editing, setEditing] = useState<Set<string>>(new Set());
  const [aiList, setAiList] = useState<Suggestion[]>([]);
  const [aiSnapshot, setAiSnapshot] = useState<string | null>(null);
  const [aiLoading, setAiLoading] = useState(false);
  const [aiError, setAiError] = useState<CvError | null>(null);
  const [lastApplied, setLastApplied] = useState<string | null>(null);
  const requestId = useRef(0);

  const profileJson = useMemo(() => JSON.stringify(profile), [profile]);

  // Análisis local: se recalcula en cuanto cambia el perfil o el archivo.
  useEffect(() => {
    let cancelled = false;
    const id = ++requestId.current;

    analyzeCv(profile, signals)
      .then((next) => {
        if (!cancelled && id === requestId.current) {
          setReport(next);
          setAnalyzeError(null);
        }
      })
      .catch((caught) => {
        if (!cancelled && id === requestId.current) {
          setAnalyzeError(toCvError(caught));
        }
      });

    return () => {
      cancelled = true;
    };
  }, [profile, signals]);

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
      combined.filter((item) => applicableValue(profile, item, edits) !== null),
    [combined, profile, edits],
  );
  const aiStale =
    aiList.length > 0 && aiSnapshot !== null && aiSnapshot !== profileJson;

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
    const applicable = applicableValue(profile, suggestion, edits);
    if (!applicable) return;

    onChange(applyPatch(profile, applicable.patch));
    setDismissed((previous) => new Set(previous).add(suggestion.id));
    if (suggestion.source === "ai") {
      setAiList((previous) => previous.filter((item) => item.id !== suggestion.id));
    }
    setLastApplied(`«${suggestion.title}» aplicada`);
  };

  const applyAll = () => {
    let working = profile;
    const applied: string[] = [];

    for (const suggestion of combined) {
      const applicable = applicableValue(working, suggestion, edits);
      if (!applicable) continue;

      working = applyPatch(working, applicable.patch);
      applied.push(suggestion.id);
    }

    if (applied.length === 0) return;

    onChange(working);
    setDismissed((previous) => {
      const next = new Set(previous);
      applied.forEach((id) => next.add(id));
      return next;
    });
    setAiList((previous) =>
      previous.filter((item) => !applied.includes(item.id)),
    );
    setLastApplied(
      applied.length === 1
        ? "Se ha aplicado 1 sugerencia"
        : `Se han aplicado ${applied.length} sugerencias`,
    );
  };

  const discard = (id: string) => {
    setDismissed((previous) => new Set(previous).add(id));
  };

  const restoreDismissed = () => {
    setDismissed(new Set());
  };

  const runAi = async () => {
    if (aiLoading) return;

    const snapshot = profileJson;
    setAiLoading(true);
    setAiError(null);
    setLastApplied(null);

    try {
      const suggestions = await aiSuggestions(profile);
      setAiList(suggestions);
      setAiSnapshot(snapshot);
      setDismissed((previous) => {
        const next = new Set(previous);
        [...next].forEach((id) => {
          if (id.startsWith("ai-")) next.delete(id);
        });
        return next;
      });
      setEdits((previous) =>
        Object.fromEntries(
          Object.entries(previous).filter(([id]) => !id.startsWith("ai-")),
        ),
      );
      setEditing((previous) => {
        const next = new Set(previous);
        [...next].forEach((id) => {
          if (id.startsWith("ai-")) next.delete(id);
        });
        return next;
      });
    } catch (caught) {
      setAiError(toCvError(caught));
    } finally {
      setAiLoading(false);
    }
  };

  const hasKey = Boolean(aiStatus?.hasKey);
  const tone = scoreTone(report?.score ?? 0);
  const dismissedCount = dismissed.size;
  const keyProblem =
    aiError?.code === "AI_KEY_MISSING" || aiError?.code === "AI_KEY_INVALID";

  return (
    <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-5 sm:px-6 lg:px-8">
        <div className="mx-auto max-w-3xl space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <p className="text-xs font-semibold uppercase tracking-[0.12em] text-indigo-600">
                Análisis y mejora
              </p>
              <h1 className="mt-1 text-xl font-bold tracking-tight text-slate-900">
                Diagnóstico y sugerencias para tu CV
              </h1>
            </div>
            <span className="rounded-full border border-slate-200 bg-white px-3 py-1 text-[11px] font-medium text-slate-500">
              Se actualiza en tiempo real
            </span>
          </div>

          {analyzeError ? (
            <Banner
              tone="error"
              title="No se pudo analizar el CV"
              message={analyzeError.message}
              onClose={() => setAnalyzeError(null)}
            />
          ) : null}

          {!report ? (
            <div className="flex items-center gap-3 rounded-2xl border border-slate-200 bg-white px-5 py-6 text-sm text-slate-500 shadow-sm">
              <Loader2 size={18} className="animate-spin text-indigo-500" />
              Analizando tu CV…
            </div>
          ) : (
            <>
              {/* Nota global */}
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
                    aria-label={`Nota ${report.score} sobre 100`}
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
                        de 100
                      </span>
                    </div>
                  </div>

                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-semibold uppercase tracking-[0.12em] text-slate-500">
                        Nota del CV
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
                      La nota combina siete categorías con pesos distintos: compatibilidad ATS
                      (20 %), impacto y logros (20 %), estructura (15 %), claridad (15 %),
                      palabras clave (10 %), extensión (10 %) y datos de contacto (10 %).
                    </p>
                    <div className="mt-3 flex flex-wrap gap-1.5">
                      {[
                        `${report.stats.words} palabras`,
                        `~${report.stats.estimatedPages} página(s)`,
                        `${report.stats.experienceRoles} puesto(s)`,
                        `${report.stats.bullets} viñeta(s), ${report.stats.quantifiedBullets} con cifras`,
                        `${report.stats.skills} habilidad(es)`,
                        `${report.stats.sections} sección(es)`,
                      ].map((item) => (
                        <span
                          key={item}
                          className="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-[11px] font-medium text-slate-600"
                        >
                          {item}
                        </span>
                      ))}
                    </div>
                  </div>
                </div>

                <p className="mt-4 flex items-start gap-2 rounded-xl border border-sky-100 bg-sky-50/60 px-3 py-2.5 text-[11px] leading-4 text-sky-900">
                  <Info size={13} className="mt-0.5 shrink-0" />
                  Esta nota es una métrica propia y explicable de CV ATS Studio: ningún ATS
                  oficial la emite y no garantiza pasar un filtro. Sirve para comparar
                  versiones de tu CV y detectar puntos débiles.
                </p>
              </section>

              {/* Desglose por categoría */}
              <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 className="text-sm font-semibold text-slate-900">
                  Desglose de la nota
                </h2>
                <p className="mt-0.5 text-xs text-slate-500">
                  Peso de cada categoría y qué la compone.
                </p>
                <div className="mt-4 space-y-4">
                  {report.categories.map((category) => {
                    const categoryTone = scoreTone(category.score);
                    return (
                      <div key={category.id}>
                        <div className="flex items-baseline justify-between gap-3">
                          <p className="text-sm font-medium text-slate-800">
                            {category.label}
                            <span className="ml-1.5 text-[11px] font-normal text-slate-400">
                              · peso {category.weight} %
                            </span>
                          </p>
                          <span
                            className={cn(
                              "shrink-0 text-sm font-bold tabular-nums",
                              categoryTone.text,
                            )}
                          >
                            {category.score}
                            <span className="text-[11px] font-medium text-slate-400">
                              /100
                            </span>
                          </span>
                        </div>
                        <div className="mt-1.5 h-2 overflow-hidden rounded-full bg-slate-100">
                          <div
                            className={cn("h-full rounded-full transition-all", categoryTone.bar)}
                            style={{ width: `${Math.max(2, Math.min(100, category.score))}%` }}
                          />
                        </div>
                        <p className="mt-1 text-xs leading-5 text-slate-500">
                          {category.summary}
                        </p>
                      </div>
                    );
                  })}
                </div>
              </section>

              {/* Semáforo ATS */}
              <section className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
                <div className="flex items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                    <ShieldCheck size={18} />
                  </span>
                  <div>
                    <h2 className="text-sm font-semibold text-slate-900">Semáforo ATS</h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Sobre el archivo original que subiste y el CV que exporta la app. Los ATS
                      reales pueden variar; esto es una comprobación orientativa.
                    </p>
                  </div>
                </div>

                <div className="mt-4 grid gap-2.5 sm:grid-cols-2">
                  {report.ats.map((check) => {
                    const style = ATS_STATUS_STYLES[check.status];
                    return (
                      <div
                        key={check.id}
                        className={cn(
                          "flex items-start gap-2.5 rounded-xl border px-3 py-2.5",
                          style.box,
                        )}
                      >
                        <span className={style.icon}>
                          <AtsIcon status={check.status} />
                        </span>
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <p className="text-xs font-semibold text-slate-800">
                              {check.label}
                            </p>
                            <span
                              className={cn(
                                "inline-flex items-center gap-1 text-[10px] font-semibold uppercase tracking-[0.06em]",
                                style.label,
                              )}
                            >
                              {style.text}
                            </span>
                          </div>
                          <p className="mt-0.5 text-[11px] leading-4 text-slate-600">
                            {check.detail}
                          </p>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>

              {/* Mejora con IA */}
              <section className="rounded-2xl border border-violet-200 bg-gradient-to-br from-violet-50/70 via-white to-white p-5 shadow-sm">
                <div className="flex items-start gap-3">
                  <span className="mt-0.5 grid h-9 w-9 shrink-0 place-items-center rounded-xl bg-violet-100 text-violet-600">
                    <Sparkles size={18} />
                  </span>
                  <div className="min-w-0 flex-1">
                    <h2 className="text-sm font-semibold text-slate-900">
                      Mejora con IA (Gemini)
                    </h2>
                    <p className="mt-0.5 text-xs leading-5 text-slate-500">
                      Opcional: Gemini reescribe y prioriza sugerencias usando solo lo que ya
                      hay en tu CV. Nunca inventa experiencia, fechas ni cifras.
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
                      El análisis local de arriba ya funciona sin conexión ni clave. Para
                      añadir sugerencias de IA, consigue una clave gratuita en Google AI Studio
                      y guárdala en Ajustes de IA (queda cifrada en Windows, no en el
                      proyecto).
                    </p>
                    <div className="mt-3">
                      <Button
                        variant="secondary"
                        icon={KeyRound}
                        onClick={onOpenAiSettings}
                      >
                        Abrir Ajustes de IA
                      </Button>
                    </div>
                  </div>
                ) : (
                  <div className="mt-4 space-y-3">
                    <div className="flex flex-wrap items-center gap-3">
                      <Button
                        icon={aiLoading ? undefined : Sparkles}
                        disabled={aiLoading}
                        onClick={() => void runAi()}
                      >
                        {aiLoading ? (
                          <Loader2 size={16} className="animate-spin" />
                        ) : null}
                        {aiLoading
                          ? "Gemini está revisando tu CV…"
                          : aiStale
                            ? "Volver a analizar con IA"
                            : "Analizar con IA (Gemini)"}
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
                      Al pulsar el botón, el contenido de tu CV se envía a Google Gemini para
                      obtener sugerencias. El análisis local no envía nada a internet.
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
                        title="El CV ha cambiado desde el último análisis con IA"
                        message="Las sugerencias de Gemini corresponden a una versión anterior. Revísalas con cuidado o vuelve a analizar para actualizarlas."
                      />
                    ) : null}

                    {!aiLoading &&
                    !aiError &&
                    aiSnapshot !== null &&
                    aiList.length === 0 ? (
                      <Banner
                        tone="success"
                        title="Sugerencias de Gemini aplicadas"
                        message="Has aplicado todas las propuestas de IA. El análisis local sigue revisando el CV actualizado."
                      />
                    ) : null}
                  </div>
                )}
              </section>

              {/* Sugerencias */}
              <section>
                <div className="mb-2.5 flex flex-wrap items-end justify-between gap-2">
                  <div>
                    <h2 className="text-base font-bold tracking-tight text-slate-900">
                      Sugerencias
                      <span className="ml-2 rounded-full border border-slate-200 bg-white px-2 py-0.5 text-[11px] font-semibold text-slate-600">
                        {combined.length}
                      </span>
                    </h2>
                    <p className="mt-0.5 text-xs text-slate-500">
                      Aplícalas una a una, edítalas antes de aplicar o aplica todas de golpe.
                      Las que llevarían a inventar datos son solo consejos.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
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
                          ? "Aplicar todas las sugerencias con cambio automático"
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
                      title="Cambios aplicados"
                      message={`${lastApplied}. La nota y el semáforo se actualizan en tiempo real; puedes ver el resultado en la vista previa.`}
                      onClose={() => setLastApplied(null)}
                    />
                  </div>
                ) : null}

                {combined.length === 0 ? (
                  <div className="rounded-2xl border border-dashed border-slate-300 bg-white/70 px-5 py-8 text-center">
                    <CheckCircle2 size={22} className="mx-auto text-emerald-500" />
                    <p className="mt-2 text-sm font-semibold text-slate-800">
                      No hay sugerencias pendientes
                    </p>
                    <p className="mx-auto mt-1 max-w-md text-xs leading-5 text-slate-500">
                      Tu CV cubre los puntos que revisa el motor local. Si quieres una
                      revisión más profunda, prueba «Analizar con IA (Gemini)» o vuelve al
                      editor para pulir el contenido.
                    </p>
                  </div>
                ) : (
                  <div className="space-y-3">
                    {combined.map((suggestion) => (
                      <SuggestionCard
                        key={`${suggestion.source}-${suggestion.id}`}
                        suggestion={suggestion}
                        profile={profile}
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
            </>
          )}
        </div>
      </div>

      <PreviewPanel
        profile={profile}
        template={template}
        onTemplateChange={onTemplateChange}
      />
    </div>
  );
}
