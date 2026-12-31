import {
  FileUp,
  Loader2,
  PenLine,
  ScanText,
  ShieldCheck,
  Sparkles,
  UploadCloud,
} from "lucide-react";

import type { CvError } from "../types";
import { Banner, Button, cn } from "./ui";

export function UploadView({
  isDragging,
  isLoading,
  error,
  onPickFile,
  onLoadDemo,
  onLoadDemoEn,
}: {
  isDragging: boolean;
  isLoading: boolean;
  error: CvError | null;
  onPickFile: () => void;
  onLoadDemo: () => void;
  onLoadDemoEn: () => void;
}) {
  return (
    <div className="flex min-h-0 flex-1 overflow-y-auto px-5 py-8 sm:px-8">
      <div className="m-auto w-full max-w-4xl">
        <div className="mb-8 text-center">
          <span className="inline-flex items-center gap-2 rounded-full border border-indigo-100 bg-indigo-50 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.14em] text-indigo-700">
            <Sparkles size={13} />
            Importación y edición
          </span>
          <h1 className="mt-4 text-balance text-3xl font-bold tracking-tight text-slate-900 sm:text-4xl">
            Mejora tu CV para los filtros ATS
          </h1>
          <p className="mx-auto mt-3 max-w-2xl text-pretty text-sm leading-6 text-slate-600 sm:text-base">
            Sube tu currículum y conviértelo en un perfil editable. Revisa cada sección,
            corrige lo que haga falta y previsualiza el resultado en formato A4.
          </p>
        </div>

        <div
          role="button"
          tabIndex={0}
          aria-label="Seleccionar archivo de CV"
          onClick={onPickFile}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === " ") {
              event.preventDefault();
              onPickFile();
            }
          }}
          className={cn(
            "relative overflow-hidden rounded-3xl border-2 border-dashed bg-white px-6 py-10 text-center shadow-sm outline-none transition sm:px-10",
            isDragging
              ? "border-indigo-400 bg-indigo-50/60 ring-8 ring-indigo-100"
              : "border-slate-200 hover:border-indigo-300 hover:bg-slate-50/60",
            isLoading && "pointer-events-none",
          )}
        >
          <div className="mx-auto grid h-16 w-16 place-items-center rounded-2xl bg-indigo-600 text-white shadow-lg shadow-indigo-200">
            {isLoading ? (
              <Loader2 size={30} className="animate-spin" />
            ) : (
              <UploadCloud size={30} />
            )}
          </div>
          <h2 className="mt-5 text-lg font-semibold text-slate-900">
            {isLoading ? "Extrayendo el contenido…" : isDragging ? "Suelta tu CV aquí" : "Arrastra tu CV aquí"}
          </h2>
          <p className="mt-1.5 text-sm text-slate-500">
            o selecciona un archivo desde tu equipo
          </p>

          <div className="mt-6 flex flex-col items-center justify-center gap-2 sm:flex-row">
            <Button
              icon={FileUp}
              disabled={isLoading}
              onClick={(event) => {
                event.stopPropagation();
                onPickFile();
              }}
            >
              Seleccionar CV
            </Button>
            <Button
              variant="secondary"
              icon={Sparkles}
              disabled={isLoading}
              onClick={(event) => {
                event.stopPropagation();
                onLoadDemo();
              }}
            >
              Ejemplo en español
            </Button>
            <Button
              variant="secondary"
              icon={Sparkles}
              disabled={isLoading}
              onClick={(event) => {
                event.stopPropagation();
                onLoadDemoEn();
              }}
            >
              Ejemplo en inglés
            </Button>
          </div>

          <p className="mt-5 text-xs text-slate-400">
            PDF con texto, DOCX o TXT · Máximo 20 MB
          </p>
        </div>

        {error ? (
          <div className="mt-4">
            <Banner tone="error" title="No se pudo leer el CV" message={error.message} />
          </div>
        ) : null}

        <div className="mt-6 grid gap-3 sm:grid-cols-3">
          <Feature
            icon={ScanText}
            title="Extracción automática"
            text="Detecta datos de contacto, secciones, puestos y fechas."
          />
          <Feature
            icon={PenLine}
            title="Edición en vivo"
            text="Corrige cualquier dato y mira el resultado al instante."
          />
          <Feature
            icon={ShieldCheck}
            title="Privado por diseño"
            text="El archivo se procesa en tu equipo y no se sube a ningún servidor."
          />
        </div>
      </div>
    </div>
  );
}

function Feature({
  icon: Icon,
  title,
  text,
}: {
  icon: typeof ScanText;
  title: string;
  text: string;
}) {
  return (
    <div className="rounded-2xl border border-slate-200 bg-white/80 px-4 py-4 shadow-sm">
      <div className="flex items-center gap-2 text-slate-900">
        <Icon size={16} className="text-indigo-600" />
        <p className="text-sm font-semibold">{title}</p>
      </div>
      <p className="mt-1.5 text-xs leading-5 text-slate-500">{text}</p>
    </div>
  );
}
