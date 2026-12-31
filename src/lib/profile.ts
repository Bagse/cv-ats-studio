import type {
  Certification,
  CvProfile,
  Education,
  Experience,
  ExtraSection,
  LanguageItem,
  Project,
} from "../types";

export function newId(prefix: string): string {
  const random =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID()
      : Math.random().toString(36).slice(2);
  return `${prefix}-${random}`;
}

export function emptyProfile(): CvProfile {
  return {
    language: "es",
    contact: {
      fullName: "",
      headline: "",
      email: "",
      phone: "",
      location: "",
      linkedin: "",
      website: "",
    },
    summary: "",
    experience: [],
    education: [],
    skills: [],
    languages: [],
    certifications: [],
    projects: [],
    other: [],
  };
}

export function newExperience(): Experience {
  return {
    id: newId("exp"),
    role: "",
    company: "",
    location: "",
    start: "",
    end: "",
    current: false,
    bullets: [],
  };
}

export function newEducation(): Education {
  return {
    id: newId("edu"),
    degree: "",
    institution: "",
    location: "",
    start: "",
    end: "",
    current: false,
    details: "",
  };
}

export function newLanguage(): LanguageItem {
  return { id: newId("lang"), name: "", level: "" };
}

export function newCertification(): Certification {
  return { id: newId("cert"), name: "", issuer: "", date: "" };
}

export function newProject(): Project {
  return { id: newId("proj"), name: "", url: "", description: "" };
}

export function newExtraSection(): ExtraSection {
  return { id: newId("other"), title: "", lines: [] };
}
