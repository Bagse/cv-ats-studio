import type { ReactNode } from "react";

import type { CvProfile, TemplateId } from "../types";

const LABELS = {
  es: {
    summary: "Perfil profesional",
    experience: "Experiencia profesional",
    education: "Formación académica",
    skills: "Habilidades",
    languages: "Idiomas",
    certifications: "Certificaciones",
    projects: "Proyectos",
    other: "Información adicional",
    present: "Actualidad",
  },
  en: {
    summary: "Professional Summary",
    experience: "Work Experience",
    education: "Education",
    skills: "Skills",
    languages: "Languages",
    certifications: "Certifications",
    projects: "Projects",
    other: "Additional Information",
    present: "Present",
  },
};

function prettyUrl(value: string): string {
  return value
    .replace(/^https?:\/\//i, "")
    .replace(/^www\./i, "")
    .replace(/\/$/, "");
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="cv-section">
      <h2 className="cv-section-title">{title}</h2>
      {children}
    </section>
  );
}

export function Preview({
  profile,
  template = "classic",
}: {
  profile: CvProfile;
  template?: TemplateId;
}) {
  const labels = profile.language === "en" ? LABELS.en : LABELS.es;
  const contactItems = [
    profile.contact.email,
    profile.contact.phone,
    profile.contact.location,
    prettyUrl(profile.contact.linkedin),
    prettyUrl(profile.contact.website),
  ].filter(Boolean);

  return (
    <div className="cv-page-shell">
      <article className="cv-page" data-template={template}>
        <header className="cv-header">
          <h1 className="cv-name">{profile.contact.fullName || "Tu nombre"}</h1>
          {profile.contact.headline ? (
            <p className="cv-headline">{profile.contact.headline}</p>
          ) : null}
          {contactItems.length > 0 ? (
            <p className="cv-contact">{contactItems.join("  •  ")}</p>
          ) : null}
        </header>

        {profile.summary ? (
          <Section title={labels.summary}>
            <p className="cv-paragraph">{profile.summary}</p>
          </Section>
        ) : null}

        {profile.experience.length > 0 ? (
          <Section title={labels.experience}>
            {profile.experience.map((item) => {
              const bullets = item.bullets.filter((bullet) => bullet.trim().length > 0);
              const dates = [item.start, item.current ? labels.present : item.end]
                .filter(Boolean)
                .join(" — ");

              return (
                <div className="cv-item" key={item.id}>
                  <div className="cv-item-head">
                    <div className="min-w-0">
                      <p className="cv-role">{item.role || "Puesto"}</p>
                      {item.company || item.location ? (
                        <p className="cv-company">
                          {[item.company, item.location].filter(Boolean).join(" · ")}
                        </p>
                      ) : null}
                    </div>
                    {dates ? <p className="cv-dates">{dates}</p> : null}
                  </div>
                  {bullets.length > 0 ? (
                    <ul className="cv-bullets">
                      {bullets.map((bullet, index) => (
                        <li key={`${item.id}-bullet-${index}`}>{bullet}</li>
                      ))}
                    </ul>
                  ) : null}
                </div>
              );
            })}
          </Section>
        ) : null}

        {profile.education.length > 0 ? (
          <Section title={labels.education}>
            {profile.education.map((item) => {
              const dates = [item.start, item.current ? labels.present : item.end]
                .filter(Boolean)
                .join(" — ");

              return (
                <div className="cv-item" key={item.id}>
                  <div className="cv-item-head">
                    <div className="min-w-0">
                      <p className="cv-role">{item.degree || "Formación"}</p>
                      {item.institution || item.location ? (
                        <p className="cv-company">
                          {[item.institution, item.location].filter(Boolean).join(" · ")}
                        </p>
                      ) : null}
                    </div>
                    {dates ? <p className="cv-dates">{dates}</p> : null}
                  </div>
                  {item.details ? <p className="cv-paragraph cv-details">{item.details}</p> : null}
                </div>
              );
            })}
          </Section>
        ) : null}

        {profile.skills.length > 0 ? (
          <Section title={labels.skills}>
            <p className="cv-skill-list">{profile.skills.join(" · ")}</p>
          </Section>
        ) : null}

        {profile.languages.length > 0 ? (
          <Section title={labels.languages}>
            <div className="cv-inline-list">
              {profile.languages.map((item) => (
                <p className="cv-inline" key={item.id}>
                  <span className="cv-strong">{item.name}</span>
                  {item.level ? <span className="cv-muted">{item.level}</span> : null}
                </p>
              ))}
            </div>
          </Section>
        ) : null}

        {profile.certifications.length > 0 ? (
          <Section title={labels.certifications}>
            {profile.certifications.map((item) => (
              <div className="cv-inline cv-certification" key={item.id}>
                <span className="cv-strong">{item.name}</span>
                {item.issuer ? <span className="cv-muted">{item.issuer}</span> : null}
                {item.date ? <span className="cv-dates-inline">{item.date}</span> : null}
              </div>
            ))}
          </Section>
        ) : null}

        {profile.projects.length > 0 ? (
          <Section title={labels.projects}>
            {profile.projects.map((item) => (
              <div className="cv-item" key={item.id}>
                <div className="cv-item-head">
                  <p className="cv-role">{item.name || "Proyecto"}</p>
                  {item.url ? <p className="cv-dates">{prettyUrl(item.url)}</p> : null}
                </div>
                {item.description ? <p className="cv-paragraph">{item.description}</p> : null}
              </div>
            ))}
          </Section>
        ) : null}

        {profile.other.map((section) =>
          section.lines.length > 0 ? (
            <Section title={section.title || labels.other} key={section.id}>
              <ul className="cv-bullets">
                {section.lines.map((line, index) => (
                  <li key={`${section.id}-line-${index}`}>{line}</li>
                ))}
              </ul>
            </Section>
          ) : null,
        )}
      </article>
    </div>
  );
}
