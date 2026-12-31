import { useEffect, useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  Eye,
  EyeOff,
  KeyRound,
  Loader2,
  Lock,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";

import type { AiStatus, CvError } from "../types";
import { deleteAiKey, openExternalUrl, saveAiKey, toCvError } from "../lib/api";
import { Banner, Button, cn } from "./ui";

const AI_STUDIO_URL = "https://aistudio.google.com/apikey";

export function AiSettingsModal({
  open,
  status,
  onClose,
  onStatusChange,
}: {
  open: boolean;
  status: AiStatus | null;
  onClose: () => void;
  onStatusChange: (status: AiStatus) => void;
}) {
  const [key, setKey] = useState("");
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState<"save" | "delete" | null>(null);
  const [error, setError] = useState<CvError | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;

    setKey("");
    setVisible(false);
    setError(null);
    setNotice(null);
    setBusy(null);

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const hasKey = Boolean(status?.hasKey);

  const handleSave = async () => {
    if (!key.trim()) {
      setError({ code: "AI_KEY_EMPTY", message: "Pega una clave de API antes de guardar." });
      return;
    }

    setBusy("save");
    setError(null);
    setNotice(null);

    try {
      const next = await saveAiKey(key);
      onStatusChange(next);
      setKey("");
      setVisible(false);
      setNotice("Clave guardada en el Administrador de credenciales de Windows.");
    } catch (caught) {
      setError(toCvError(caught));
    } finally {
      setBusy(null);
    }
  };

  const handleDelete = async () => {
    setBusy("delete");
    setError(null);
    setNotice(null);

    try {
      const next = await deleteAiKey();
      onStatusChange(next);
      setNotice("Clave eliminada del Administrador de credenciales de Windows.");
    } catch (caught) {
      setError(toCvError(caught));
    } finally {
      setBusy(null);
    }
  };

  const handleOpenStudio = () => {
    void openExternalUrl(AI_STUDIO_URL).catch(() => {
      setError({
        code: "OPEN_URL_ERROR",
        message:
          "No se pudo abrir el navegador. Visita https://aistudio.google.com/apikey manualmente.",
      });
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 grid place-items-center bg-slate-900/45 px-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-labelledby="ai-settings-title"
      onClick={onClose}
    >
      <div
        className="max-h-[calc(100vh-2rem)] w-full max-w-xl overflow-y-auto rounded-2xl border border-slate-200 bg-white shadow-2xl"
        onClick={(event) => event.stopPropagation()}
      >
        <header className="flex items-start gap-3 border-b border-slate-100 px-5 py-4">
          <span className="mt-0.5 grid h-10 w-10 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
            <KeyRound size={19} />
          </span>
          <div className="min-w-0 flex-1">
            <h2 id="ai-settings-title" className="text-base font-semibold text-slate-900">
              Ajustes de IA
            </h2>
            <p className="mt-0.5 text-xs text-slate-500">
              Proveedor: Google Gemini · Modelo: {status?.model ?? "gemini-3.5-flash-lite"}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Cerrar ajustes de IA"
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-slate-100 hover:text-slate-700"
          >
            <X size={18} />
          </button>
        </header>

        <div className="space-y-4 px-5 py-5">
          <div className="flex items-center justify-between gap-3 rounded-xl border border-slate-200 bg-slate-50/70 px-4 py-3">
            <div className="min-w-0">
              <p className="text-sm font-semibold text-slate-800">
                {hasKey ? "Clave configurada" : "Sin clave guardada"}
              </p>
              <p className="mt-0.5 text-xs leading-5 text-slate-500">
                El análisis local funciona sin clave. Con clave puedes pedir a Gemini que
                reescriba y priorice las mejoras de tu CV y que te ayude a adaptarlo a una
                oferta concreta.
              </p>
            </div>
            <span
              className={cn(
                "shrink-0 rounded-full border px-2.5 py-1 text-[10px] font-semibold uppercase tracking-[0.08em]",
                hasKey
                  ? "border-emerald-200 bg-emerald-50 text-emerald-700"
                  : "border-amber-200 bg-amber-50 text-amber-700",
              )}
            >
              {hasKey ? "Activa" : "Pendiente"}
            </span>
          </div>

          {error ? (
            <Banner
              tone="error"
              title="No se pudo completar la acción"
              message={error.message}
              onClose={() => setError(null)}
            />
          ) : null}

          {notice ? (
            <div className="flex items-start gap-3 rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-900">
              <CheckCircle2 size={18} className="mt-0.5 shrink-0" />
              <p className="text-xs leading-5">{notice}</p>
            </div>
          ) : null}

          <div>
            <label className="flex min-w-0 flex-col gap-1.5">
              <span className="text-[11px] font-semibold uppercase tracking-[0.08em] text-slate-500">
                Clave de API de Gemini
              </span>
              <div className="relative">
                <input
                  type={visible ? "text" : "password"}
                  value={key}
                  autoFocus
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="Pega tu clave de API"
                  onChange={(event) => setKey(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && busy === null) {
                      void handleSave();
                    }
                  }}
                  className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-3 pr-11 font-mono text-sm text-slate-900 outline-none transition placeholder:font-sans placeholder:text-slate-400 focus:border-indigo-400 focus:ring-4 focus:ring-indigo-100"
                />
                <button
                  type="button"
                  onClick={() => setVisible((value) => !value)}
                  aria-label={visible ? "Ocultar clave" : "Mostrar clave"}
                  title={visible ? "Ocultar clave" : "Mostrar clave"}
                  className="absolute right-1.5 top-1/2 grid h-7 w-7 -translate-y-1/2 place-items-center rounded-md text-slate-400 transition hover:bg-slate-100 hover:text-slate-700"
                >
                  {visible ? <EyeOff size={15} /> : <Eye size={15} />}
                </button>
              </div>
            </label>

            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button
                icon={busy === "save" ? undefined : KeyRound}
                disabled={busy !== null || key.trim().length === 0}
                onClick={() => void handleSave()}
              >
                {busy === "save" ? <Loader2 size={16} className="animate-spin" /> : null}
                Guardar clave
              </Button>
              {hasKey ? (
                <Button
                  variant="danger"
                  icon={busy === "delete" ? undefined : Trash2}
                  disabled={busy !== null}
                  onClick={() => void handleDelete()}
                >
                  {busy === "delete" ? <Loader2 size={16} className="animate-spin" /> : null}
                  Eliminar clave guardada
                </Button>
              ) : null}
            </div>
            <p className="mt-2 flex items-start gap-1.5 text-[11px] leading-4 text-slate-500">
              <Lock size={12} className="mt-0.5 shrink-0" />
              La clave no se muestra de nuevo cuando se guarda: si la pierdes, elimínala y
              guarda otra nueva.
            </p>
          </div>

          <div className="rounded-xl border border-sky-200 bg-sky-50/70 px-4 py-3 text-xs leading-5 text-sky-900">
            <p className="flex items-center gap-2 font-semibold">
              <ShieldCheck size={15} className="shrink-0" />
              Cómo se protege tu clave
            </p>
            <p className="mt-1.5 text-sky-900/85">
              Se guarda cifrada por Windows en el Administrador de credenciales (servicio{" "}
              <code className="rounded bg-white/70 px-1 py-0.5 font-mono text-[11px]">
                cv-ats-studio
              </code>
              , cuenta{" "}
              <code className="rounded bg-white/70 px-1 py-0.5 font-mono text-[11px]">
                gemini-api-key
              </code>
              ). No se guarda en el proyecto, ni en el borrador, ni en localStorage. Solo se
              envía a Google cuando pulsas «Analizar con IA» o «Adaptar con IA».
            </p>
          </div>

          <div className="rounded-xl border border-slate-200 bg-white px-4 py-3">
            <p className="text-xs font-semibold text-slate-800">
              ¿Cómo consigo una clave gratuita de Gemini?
            </p>
            <ol className="mt-2 list-decimal space-y-1.5 pl-5 text-xs leading-5 text-slate-600">
              <li>
                Entra en Google AI Studio con tu cuenta de Google y abre la sección de claves
                de API.
              </li>
              <li>Pulsa «Create API key» (o «Crear clave de API») y elige o crea un proyecto.</li>
              <li>Copia la clave completa que te muestre Google AI Studio.</li>
              <li>Pégala en el campo de arriba y pulsa «Guardar clave».</li>
            </ol>
            <p className="mt-2 text-[11px] leading-4 text-slate-500">
              El plan gratuito de Gemini tiene límites de uso. Si se agotan, la app te lo
              avisará y podrás volver a intentarlo más tarde. El análisis local siempre está
              disponible sin conexión.
            </p>
            <div className="mt-3">
              <Button variant="secondary" icon={ExternalLink} onClick={handleOpenStudio}>
                Abrir Google AI Studio
              </Button>
            </div>
          </div>
        </div>

        <footer className="flex justify-end border-t border-slate-100 px-5 py-3.5">
          <Button variant="secondary" onClick={onClose}>
            Cerrar
          </Button>
        </footer>
      </div>
    </div>
  );
}
