import type { CvProfile } from "../types";
import { emptyProfile } from "./profile";

/** Perfil de ejemplo en español: encaja con la oferta de ejemplo ES. */
function demoProfileEs(): CvProfile {
  return {
    ...emptyProfile(),
    language: "es",
    contact: {
      fullName: "Lucía Fernández García",
      headline: "Desarrolladora Frontend · React y TypeScript",
      email: "lucia.fernandez@example.com",
      phone: "+34 612 345 678",
      location: "Madrid, España",
      linkedin: "https://www.linkedin.com/in/lucia-fernandez",
      website: "https://github.com/luciafernandez",
    },
    summary:
      "Desarrolladora frontend con 6 años de experiencia creando interfaces accesibles, rápidas y mantenibles. Especializada en React, TypeScript y diseño de sistemas de componentes. He liderado la migración de aplicaciones legacy y la mejora del rendimiento en equipos de producto.",
    experience: [
      {
        id: "exp-demo-1",
        role: "Desarrolladora Frontend Senior",
        company: "Acme Digital",
        location: "Madrid",
        start: "Ene 2022",
        end: "Actualidad",
        current: true,
        bullets: [
          "Lideré la migración de una aplicación legacy a React y TypeScript, reduciendo los errores en producción un 38%.",
          "Optimicé el tiempo de carga inicial un 42% mediante code splitting, lazy loading y caché de recursos.",
          "Diseñé un sistema de componentes accesible (WCAG 2.1 AA) reutilizado por cuatro equipos de producto.",
          "Mentoricé a tres desarrolladores junior y establecí guías de revisión de código.",
        ],
      },
      {
        id: "exp-demo-2",
        role: "Desarrolladora Frontend",
        company: "Startup XYZ",
        location: "Barcelona",
        start: "Jun 2019",
        end: "Dic 2021",
        current: false,
        bullets: [
          "Desarrollé el panel de analítica con React, TypeScript y D3.js para más de 15.000 usuarios.",
          "Implementé pruebas automatizadas con Vitest y Testing Library, elevando la cobertura al 85%.",
          "Colaboré con diseño y producto en la definición de la interfaz y el flujo de onboarding.",
        ],
      },
    ],
    education: [
      {
        id: "edu-demo-1",
        degree: "Grado en Ingeniería Informática",
        institution: "Universidad Politécnica de Madrid",
        location: "Madrid",
        start: "2015",
        end: "2019",
        current: false,
        details: "Especialidad en Ingeniería del Software. TFG sobre accesibilidad web.",
      },
    ],
    skills: [
      "React",
      "TypeScript",
      "JavaScript",
      "HTML5",
      "CSS3",
      "Tailwind CSS",
      "Vite",
      "Vitest",
      "Git",
      "Accesibilidad web",
    ],
    languages: [
      { id: "lang-demo-1", name: "Español", level: "Nativo" },
      { id: "lang-demo-2", name: "Inglés", level: "B2" },
    ],
    certifications: [
      {
        id: "cert-demo-1",
        name: "AWS Certified Cloud Practitioner",
        issuer: "Amazon Web Services",
        date: "2023",
      },
    ],
    projects: [
      {
        id: "proj-demo-1",
        name: "CV ATS Studio",
        url: "https://github.com/luciafernandez/cv-ats-studio",
        description:
          "Aplicación de escritorio para analizar y adaptar currículums a ofertas de empleo, construida con Rust, Tauri y React.",
      },
    ],
    other: [],
  };
}

/** Perfil de ejemplo en inglés: encaja con la oferta de ejemplo EN. */
function demoProfileEn(): CvProfile {
  return {
    ...emptyProfile(),
    language: "en",
    contact: {
      fullName: "Alex Morgan",
      headline: "Senior Frontend Engineer · React & TypeScript",
      email: "alex.morgan@example.com",
      phone: "+1 415 555 0134",
      location: "Austin, TX, USA",
      linkedin: "https://www.linkedin.com/in/alexmorgan",
      website: "https://github.com/alexmorgan",
    },
    summary:
      "Senior frontend engineer with 6 years of experience building accessible, fast and maintainable web applications. Specialized in React, TypeScript and component design systems. Led legacy application migrations and web performance improvements across product teams.",
    experience: [
      {
        id: "exp-demo-1",
        role: "Senior Frontend Engineer",
        company: "Acme Digital",
        location: "Austin, TX",
        start: "Jan 2022",
        end: "Present",
        current: true,
        bullets: [
          "Led the migration of a legacy application to React and TypeScript, reducing production errors by 38%.",
          "Improved initial load time by 42% through code splitting, lazy loading and resource caching.",
          "Built an accessible component system (WCAG 2.1 AA) reused by four product teams.",
          "Mentored three junior engineers and established code review guidelines.",
        ],
      },
      {
        id: "exp-demo-2",
        role: "Frontend Engineer",
        company: "Startup XYZ",
        location: "Denver, CO",
        start: "Jun 2019",
        end: "Dec 2021",
        current: false,
        bullets: [
          "Developed an analytics dashboard with React, TypeScript and D3.js for more than 15,000 users.",
          "Implemented automated testing with Vitest and Testing Library, raising coverage to 85%.",
          "Collaborated with design and product to define the interface and onboarding flow.",
        ],
      },
    ],
    education: [
      {
        id: "edu-demo-1",
        degree: "B.S. in Computer Science",
        institution: "University of Texas at Austin",
        location: "Austin, TX",
        start: "2015",
        end: "2019",
        current: false,
        details: "Focus on software engineering. Capstone project on web accessibility.",
      },
    ],
    skills: [
      "React",
      "TypeScript",
      "JavaScript",
      "Next.js",
      "HTML5",
      "CSS3",
      "Tailwind CSS",
      "Vite",
      "Vitest",
      "Docker",
      "AWS",
      "Accessibility (WCAG)",
    ],
    languages: [
      { id: "lang-demo-1", name: "English", level: "Native" },
      { id: "lang-demo-2", name: "Spanish", level: "B1" },
    ],
    certifications: [
      {
        id: "cert-demo-1",
        name: "AWS Certified Cloud Practitioner",
        issuer: "Amazon Web Services",
        date: "2023",
      },
    ],
    projects: [
      {
        id: "proj-demo-1",
        name: "CV ATS Studio",
        url: "https://github.com/alexmorgan/cv-ats-studio",
        description:
          "Desktop application to analyze and tailor resumes to job offers, built with Rust, Tauri and React.",
      },
    ],
    other: [],
  };
}

export function demoProfile(language: "es" | "en" = "es"): CvProfile {
  return language === "en" ? demoProfileEn() : demoProfileEs();
}
