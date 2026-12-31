/** Oferta de ejemplo en español: coincide con el perfil de ejemplo en español. */
export const DEMO_OFFER_ES = [
  "Puesto: Desarrolladora Frontend Senior",
  "Empresa: Nova Salud",
  "Ubicación: Madrid (híbrido)",
  "",
  "En Nova Salud buscamos una persona para liderar la evolución de nuestra plataforma de salud digital.",
  "",
  "Requisitos imprescindibles",
  "- Experiencia de al menos 4 años como desarrolladora frontend con React y TypeScript.",
  "- Accesibilidad web (WCAG) aplicada a componentes reutilizables.",
  "- Testing automatizado con Vitest o Jest.",
  "- Inglés B2 para trabajar con equipos internacionales.",
  "",
  "Deseable",
  "- Experiencia con Next.js y rendimiento web.",
  "- Conocimientos de Docker y AWS.",
  "- Diseño de sistemas de componentes.",
  "",
  "Ofrecemos",
  "- Salario competitivo y trabajo remoto.",
  "- Seguro médico privado.",
].join("\n");

/** Oferta de ejemplo en inglés: coincide con el perfil de ejemplo en inglés. */
export const DEMO_OFFER_EN = [
  "Senior Frontend Engineer at Acme",
  "",
  "Requirements",
  "- 3+ years of experience with React and TypeScript.",
  "- Knowledge of accessibility (WCAG) and testing.",
  "- English B2.",
  "",
  "Nice to have",
  "- Experience with Next.js.",
  "- Docker and AWS.",
  "",
  "Benefits",
  "- Remote friendly.",
].join("\n");

export function demoOfferText(language: string): string {
  return language.trim().toLowerCase().startsWith("en") ? DEMO_OFFER_EN : DEMO_OFFER_ES;
}
