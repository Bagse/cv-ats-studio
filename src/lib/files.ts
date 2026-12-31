import type { CvProfile } from "../types";

function cleanFilePart(value: string): string {
  return value
    .replace(/[\\/:*?"<>|]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** Nombre de archivo seguro para exportar el CV, con sufijo opcional (empresa, puesto…). */
export function fileNameFor(profile: CvProfile, extension: string, suffix = ""): string {
  const name = cleanFilePart(profile.contact.fullName.trim() || "CV");
  const extra = cleanFilePart(suffix).slice(0, 60);
  return extra ? `CV - ${name} - ${extra}.${extension}` : `CV - ${name}.${extension}`;
}
