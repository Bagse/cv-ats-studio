import type { CvProfile, Patch, Severity, Suggestion } from "../types";

export const SEVERITY_LABELS: Record<Severity, string> = {
  high: "Prioridad alta",
  medium: "Prioridad media",
  low: "Prioridad baja",
};

const CATEGORY_LABELS: Record<string, string> = {
  summary: "Perfil",
  experience: "Experiencia",
  clarity: "Claridad",
  keywords: "Palabras clave",
  skills: "Habilidades",
  contact: "Contacto",
  format: "Formato",
  structure: "Estructura",
  education: "Formación",
  headline: "Titular",
};

/** Lista de habilidades escrita a mano (separada por comas, punto y coma o líneas). */
export function parseSkillList(value: string): string[] {
  return value
    .split(/[,;\n]/)
    .map((part) => part.trim())
    .filter(Boolean);
}

export function categoryLabel(id: string): string {
  return CATEGORY_LABELS[id] ?? "Mejora";
}

/** Devuelve una copia del perfil con el parche aplicado (sin mutar el original). */
export function applyPatch(profile: CvProfile, patch: Patch): CvProfile {
  switch (patch.type) {
    case "headline":
      return {
        ...profile,
        contact: { ...profile.contact, headline: patch.value },
      };
    case "summary":
      return { ...profile, summary: patch.value };
    case "experienceBullet":
      return {
        ...profile,
        experience: profile.experience.map((item) =>
          item.id === patch.id
            ? {
                ...item,
                bullets: item.bullets.map((bullet, index) =>
                  index === patch.index ? patch.value : bullet,
                ),
              }
            : item,
        ),
      };
    case "otherLine":
      return {
        ...profile,
        other: profile.other.map((section) =>
          section.id === patch.id
            ? {
                ...section,
                lines: section.lines.map((line, index) =>
                  index === patch.index ? patch.value : line,
                ),
              }
            : section,
        ),
      };
    case "skillsOrder": {
      // Solo reordena habilidades existentes; las que no aparezcan en la
      // propuesta se quedan al final en su orden original.
      const next: string[] = [];
      const used = new Set<number>();
      for (const item of patch.items) {
        const wanted = item.trim().toLowerCase();
        if (!wanted) continue;
        const index = profile.skills.findIndex(
          (skill, position) => !used.has(position) && skill.trim().toLowerCase() === wanted,
        );
        if (index >= 0) {
          used.add(index);
          next.push(profile.skills[index]);
        }
      }
      profile.skills.forEach((skill, position) => {
        if (!used.has(position)) next.push(skill);
      });
      return { ...profile, skills: next };
    }
  }
}

/** Copia del parche con el texto propuesto editado por la persona usuaria. */
export function patchWithValue(patch: Patch, value: string): Patch {
  switch (patch.type) {
    case "headline":
      return { type: "headline", value };
    case "summary":
      return { type: "summary", value };
    case "experienceBullet":
      return { type: "experienceBullet", id: patch.id, index: patch.index, value };
    case "otherLine":
      return { type: "otherLine", id: patch.id, index: patch.index, value };
    case "skillsOrder":
      return { type: "skillsOrder", items: parseSkillList(value) };
  }
}

/** Comprueba que el destino del parche siga existiendo en el perfil actual. */
export function isPatchApplicable(profile: CvProfile, patch: Patch): boolean {
  if (patch.type === "skillsOrder") {
    const items = patch.items.map((item) => item.trim()).filter(Boolean);
    if (items.length === 0) return false;
    const seen = new Set<string>();
    for (const item of items) {
      const key = item.toLowerCase();
      if (seen.has(key)) return false;
      seen.add(key);
      if (!profile.skills.some((skill) => skill.trim().toLowerCase() === key)) return false;
    }
    return true;
  }

  if (patch.value.trim().length === 0) return false;

  switch (patch.type) {
    case "headline":
    case "summary":
      return true;
    case "experienceBullet": {
      const item = profile.experience.find((entry) => entry.id === patch.id);
      return Boolean(item && patch.index >= 0 && patch.index < item.bullets.length);
    }
    case "otherLine": {
      const section = profile.other.find((entry) => entry.id === patch.id);
      return Boolean(section && patch.index >= 0 && patch.index < section.lines.length);
    }
  }
}

/** Texto que se aplicará finalmente (propuesta editada o la original). */
export function effectiveValue(suggestion: Suggestion, edits: Record<string, string>): string {
  return edits[suggestion.id] ?? suggestion.after;
}

/** Indica si una sugerencia se puede aplicar ahora mismo y con qué texto. */
export function applicableValue(
  profile: CvProfile,
  suggestion: Suggestion,
  edits: Record<string, string>,
): { patch: Patch; value: string } | null {
  if (!suggestion.patch) return null;
  const value = effectiveValue(suggestion, edits).trim();
  if (!value) return null;
  const patch = patchWithValue(suggestion.patch, value);
  if (!isPatchApplicable(profile, patch)) return null;
  return { patch, value };
}

/** Aplica varios parches en orden sobre una copia del perfil. */
export function applyPatches(profile: CvProfile, patches: Patch[]): CvProfile {
  return patches.reduce((current, patch) => applyPatch(current, patch), profile);
}

const SEVERITY_ORDER: Record<Severity, number> = { high: 0, medium: 1, low: 2 };

/** Ordena sugerencias por prioridad y, a igualdad, primero las de IA. */
export function sortSuggestions(suggestions: Suggestion[]): Suggestion[] {
  return [...suggestions].sort((a, b) => {
    const severity = SEVERITY_ORDER[a.severity] - SEVERITY_ORDER[b.severity];
    if (severity !== 0) return severity;
    if (a.source !== b.source) return a.source === "ai" ? -1 : 1;
    return 0;
  });
}
