import {
  Check,
  Lightbulb,
  Pencil,
  Sparkles,
  X,
} from "lucide-react";

import type { CvProfile, Severity, Suggestion } from "../types";
import {
  categoryLabel,
  isPatchApplicable,
  patchWithValue,
  SEVERITY_LABELS,
} from "../lib/analysis";
import { Button, cn } from "./ui";

const SEVERITY_STYLES: Record<Severity, string> = {
  high: "border-rose-200 bg-rose-50 text-rose-700",
  medium: "border-amber-200 bg-amber-50 text-amber-700",
  low: "border-slate-200 bg-slate-50 text-slate-600",
};

export function SuggestionCard({
  suggestion,
  profile,
  value,
  editing,
  onToggleEdit,
  onValueChange,
  onApply,
  onDiscard,
}: {
  suggestion: Suggestion;
  profile: CvProfile;
  value: string;
  editing: boolean;
  onToggleEdit: () => void;
  onValueChange: (value: string) => void;
  onApply: () => void;
  onDiscard: () => void;
}) {
  const hasPatch = Boolean(suggestion.patch);
  const canApply = hasPatch
    ? Boolean(
        suggestion.patch &&
          value.trim().length > 0 &&
          isPatchApplicable(profile, patchWithValue(suggestion.patch, value.trim())),
      )
    : false;
  const stalePatch = hasPatch && !canApply && !editing;
  const isAi = suggestion.source === "ai";
  const isSkillsOrder = suggestion.patch?.type === "skillsOrder";

  return (
    <article
      className={cn(
        "rounded-2xl border bg-white p-4 shadow-sm",
        isAi ? "border-violet-200" : "border-slate-200",
      )}
    >
      <div className="flex flex-wrap items-center gap-1.5">
        <span
          className={cn(
            "rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]",
            SEVERITY_STYLES[suggestion.severity],
          )}
        >
          {SEVERITY_LABELS[suggestion.severity]}
        </span>
        <span className="rounded-full border border-slate-200 bg-white px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em] text-slate-500">
          {categoryLabel(suggestion.category)}
        </span>
        <span
          className={cn(
            "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]",
            isAi
              ? "border-violet-200 bg-violet-50 text-violet-700"
              : "border-slate-200 bg-slate-50 text-slate-500",
          )}
        >
          {isAi ? <Sparkles size={10} /> : null}
          {isAi ? "Gemini" : "Local"}
        </span>
        <button
          type="button"
          onClick={onDiscard}
          title="Descartar esta sugerencia"
          aria-label={`Descartar sugerencia: ${suggestion.title}`}
          className="ml-auto inline-flex items-center gap-1 rounded-lg px-2 py-1 text-[11px] font-medium text-slate-400 transition hover:bg-slate-100 hover:text-slate-700"
        >
          <X size={13} />
          Descartar
        </button>
      </div>

      <h3 className="mt-2.5 text-sm font-semibold text-slate-900">{suggestion.title}</h3>
      {suggestion.reason ? (
        <p className="mt-1 text-xs leading-5 text-slate-600">{suggestion.reason}</p>
      ) : null}

      {suggestion.before || value || editing ? (
        <div className="mt-3 space-y-2">
          {suggestion.before ? (
            <div className="rounded-xl border border-rose-100 bg-rose-50/50 px-3 py-2">
              <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-rose-500">
                {isSkillsOrder ? "Orden actual" : "Antes"}
              </p>
              <p className="mt-1 whitespace-pre-wrap break-words text-xs leading-5 text-slate-600">
                {suggestion.before}
              </p>
            </div>
          ) : null}

          {editing ? (
            <label className="block rounded-xl border border-emerald-200 bg-emerald-50/40 px-3 py-2">
              <span className="text-[10px] font-semibold uppercase tracking-[0.08em] text-emerald-600">
                {isSkillsOrder ? "Orden propuesto (editable)" : "Después (editable)"}
              </span>
              <textarea
                value={value}
                autoFocus
                rows={Math.min(7, Math.max(2, Math.ceil(value.length / 80)))}
                onChange={(event) => onValueChange(event.target.value)}
                className="mt-1.5 w-full resize-y rounded-lg border border-emerald-200 bg-white px-2.5 py-2 text-xs leading-5 text-slate-800 outline-none transition focus:border-emerald-400 focus:ring-4 focus:ring-emerald-100"
              />
            </label>
          ) : value ? (
            <div className="rounded-xl border border-emerald-100 bg-emerald-50/50 px-3 py-2">
              <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-emerald-600">
                {isSkillsOrder ? "Orden propuesto" : "Después"}
              </p>
              <p className="mt-1 whitespace-pre-wrap break-words text-xs leading-5 text-slate-700">
                {value}
              </p>
            </div>
          ) : null}
        </div>
      ) : null}

      {!hasPatch ? (
        <p className="mt-3 flex items-start gap-1.5 rounded-lg bg-slate-50 px-2.5 py-2 text-[11px] leading-4 text-slate-500">
          <Lightbulb size={13} className="mt-0.5 shrink-0 text-amber-500" />
          Consejo: complétalo tú en el editor. No se aplica solo para no inventar datos.
        </p>
      ) : stalePatch ? (
        <p className="mt-3 text-[11px] leading-4 text-amber-700">
          Esta propuesta ya no encaja con el texto actual del CV. Descártala o vuelve a
          analizar.
        </p>
      ) : null}

      {hasPatch ? (
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <Button
            icon={Check}
            className="h-8 px-3 text-xs"
            disabled={!canApply}
            title={
              canApply
                ? "Aplicar este cambio al CV"
                : "Escribe un texto válido para poder aplicarlo"
            }
            onClick={onApply}
          >
            Aplicar
          </Button>
          <Button
            variant="secondary"
            icon={editing ? Check : Pencil}
            className="h-8 px-3 text-xs"
            onClick={onToggleEdit}
          >
            {editing ? "Listo" : "Editar texto"}
          </Button>
        </div>
      ) : null}
    </article>
  );
}
