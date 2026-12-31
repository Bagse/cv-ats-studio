export interface Contact {
  fullName: string;
  headline: string;
  email: string;
  phone: string;
  location: string;
  linkedin: string;
  website: string;
}

export interface Experience {
  id: string;
  role: string;
  company: string;
  location: string;
  start: string;
  end: string;
  current: boolean;
  bullets: string[];
}

export interface Education {
  id: string;
  degree: string;
  institution: string;
  location: string;
  start: string;
  end: string;
  current: boolean;
  details: string;
}

export interface LanguageItem {
  id: string;
  name: string;
  level: string;
}

export interface Certification {
  id: string;
  name: string;
  issuer: string;
  date: string;
}

export interface Project {
  id: string;
  name: string;
  url: string;
  description: string;
}

export interface ExtraSection {
  id: string;
  title: string;
  lines: string[];
}

export interface CvProfile {
  language: string;
  contact: Contact;
  summary: string;
  experience: Experience[];
  education: Education[];
  skills: string[];
  languages: LanguageItem[];
  certifications: Certification[];
  projects: Project[];
  other: ExtraSection[];
}

/** Señales del archivo original para el semáforo ATS. */
export interface SourceSignals {
  known: boolean;
  twoColumns: boolean;
  hasTables: boolean;
  hasImages: boolean;
}

export const UNKNOWN_SIGNALS: SourceSignals = {
  known: false,
  twoColumns: false,
  hasTables: false,
  hasImages: false,
};

export interface ExtractionResult {
  fileName: string;
  fileType: string;
  profile: CvProfile;
  rawText: string;
  warnings: string[];
  signals: SourceSignals;
}

export interface CvError {
  code: string;
  message: string;
}

export interface ExportReport {
  path: string;
  fileType: string;
  checks: string[];
  warnings: string[];
  ok: boolean;
}

export type TemplateId = "classic" | "compact" | "executive" | "modern" | "minimal";

export interface Draft {
  fileName: string;
  fileType: string;
  profile: CvProfile;
  rawText: string;
  warnings: string[];
  signals: SourceSignals;
  template: TemplateId;
  savedAt: string;
}

// ---------------------------------------------------------------------------
// Fase 3: análisis y mejora
// ---------------------------------------------------------------------------

export interface CategoryScore {
  id: string;
  label: string;
  score: number;
  weight: number;
  summary: string;
}

export type AtsStatus = "ok" | "warn" | "unknown";

export interface AtsCheck {
  id: string;
  label: string;
  status: AtsStatus;
  detail: string;
}

export type Severity = "high" | "medium" | "low";

export type Patch =
  | { type: "headline"; value: string }
  | { type: "summary"; value: string }
  | { type: "experienceBullet"; id: string; index: number; value: string }
  | { type: "otherLine"; id: string; index: number; value: string }
  | { type: "skillsOrder"; items: string[] };

export interface Suggestion {
  id: string;
  title: string;
  reason: string;
  before: string;
  after: string;
  severity: Severity;
  source: "local" | "ai";
  category: string;
  patch?: Patch | null;
}

export interface CvStats {
  words: number;
  estimatedPages: number;
  experienceRoles: number;
  bullets: number;
  quantifiedBullets: number;
  skills: number;
  sections: number;
}

export interface AnalysisReport {
  score: number;
  verdict: string;
  categories: CategoryScore[];
  ats: AtsCheck[];
  suggestions: Suggestion[];
  stats: CvStats;
}

export interface AiStatus {
  provider: string;
  model: string;
  hasKey: boolean;
}

// ---------------------------------------------------------------------------
// Fase 4: adaptación a una oferta e historial local
// ---------------------------------------------------------------------------

export interface JobOffer {
  title: string;
  company: string;
  location: string;
  seniority: string;
  /** Idioma detectado en la oferta: `es` o `en`. */
  language: string;
  summary: string;
  mustHave: string[];
  niceToHave: string[];
  keywords: string[];
  sourceUrl: string;
}

export type MatchStatus = "cumple" | "parcial" | "no_cumple";

export interface MatchRow {
  requirement: string;
  status: MatchStatus;
  /** 3 para los requisitos imprescindibles y 1 para los deseables. */
  weight: number;
  evidence: string;
  /** `Imprescindible` o `Deseable`. */
  note: string;
}

export interface MatchReport {
  score: number;
  verdict: string;
  rows: MatchRow[];
  keywordsPresent: string[];
  keywordsMissing: string[];
  suggestions: Suggestion[];
}

export interface FetchedOffer {
  url: string;
  text: string;
  title: string;
  company: string;
  location: string;
  /** `json-ld` si se leyó el bloque estructurado o `html` si es texto de la página. */
  source: string;
}

export interface AiOffer {
  offer: JobOffer;
  suggestions: Suggestion[];
}

export interface ApplicationSummary {
  id: number;
  createdAt: string;
  company: string;
  title: string;
  matchScore: number;
  template: string;
}

export interface ApplicationDetail extends ApplicationSummary {
  profile: CvProfile;
  offer: JobOffer;
  offerText: string;
  report: MatchReport;
}

export interface ApplicationInput {
  company: string;
  title: string;
  matchScore: number;
  template: string;
  profile: CvProfile;
  offer: JobOffer;
  offerText: string;
  report: MatchReport;
}
