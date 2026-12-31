import type { TemplateId } from "../types";

export interface TemplateOption {
  id: TemplateId;
  name: string;
  description: string;
}

export const TEMPLATES: TemplateOption[] = [
  {
    id: "classic",
    name: "Clásico",
    description: "Sans-serif sobria con títulos en mayúscula y filetes finos.",
  },
  {
    id: "compact",
    name: "Compacto",
    description: "Misma línea visual con letra y márgenes más ajustados para ganar espacio.",
  },
  {
    id: "executive",
    name: "Ejecutivo",
    description: "Tipografía serif y cabecera centrada; transmite experiencia y formalidad.",
  },
  {
    id: "modern",
    name: "Moderno",
    description: "Acentos en índigo y filetes de color manteniendo una sola columna.",
  },
  {
    id: "minimal",
    name: "Minimal",
    description: "Mucho aire, sin filetes y nombre en mayúsculas espaciadas.",
  },
];

export const DEFAULT_TEMPLATE: TemplateId = "classic";

export function isTemplateId(value: unknown): value is TemplateId {
  return TEMPLATES.some((template) => template.id === value);
}

export function templateName(id: TemplateId): string {
  return TEMPLATES.find((template) => template.id === id)?.name ?? "Clásico";
}
