import type { CvProfile, TemplateId } from "../types";
import { TEMPLATES } from "../lib/templates";
import { Preview } from "./Preview";
import { cn } from "./ui";

/** Panel derecho con el selector de plantilla y la vista previa en vivo. */
export function PreviewPanel({
  profile,
  template,
  onTemplateChange,
  badge = "Se guarda solo",
}: {
  profile: CvProfile;
  template: TemplateId;
  onTemplateChange: (template: TemplateId) => void;
  badge?: string;
}) {
  return (
    <aside className="flex min-h-0 flex-col border-t border-slate-200 bg-slate-200/70 lg:w-[540px] lg:border-l lg:border-t-0 xl:w-[600px]">
      <div className="border-b border-slate-200 bg-white/80 px-5 py-3 backdrop-blur">
        <div className="flex items-center justify-between gap-3">
          <div>
            <p className="text-sm font-semibold text-slate-900">Vista previa</p>
            <p className="text-[11px] text-slate-500">
              A4 · una columna · formato compatible con ATS
            </p>
          </div>
          <span className="rounded-full border border-emerald-200 bg-emerald-50 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-emerald-700">
            {badge}
          </span>
        </div>

        <div
          className="mt-3 flex flex-wrap gap-1.5"
          role="radiogroup"
          aria-label="Plantilla del CV"
        >
          {TEMPLATES.map((option) => {
            const active = option.id === template;
            return (
              <button
                key={option.id}
                type="button"
                role="radio"
                aria-checked={active}
                title={option.description}
                onClick={() => onTemplateChange(option.id)}
                className={cn(
                  "rounded-lg border px-2.5 py-1 text-xs font-medium transition",
                  active
                    ? "border-indigo-500 bg-indigo-50 text-indigo-700 shadow-sm"
                    : "border-slate-200 bg-white text-slate-600 hover:border-slate-300 hover:text-slate-900",
                )}
              >
                {option.name}
              </button>
            );
          })}
        </div>
        <p className="mt-1.5 text-[11px] leading-4 text-slate-500">
          {TEMPLATES.find((option) => option.id === template)?.description}
        </p>
      </div>
      <div className="min-h-0 flex-1 overflow-auto px-4 py-6">
        <Preview profile={profile} template={template} />
      </div>
    </aside>
  );
}
