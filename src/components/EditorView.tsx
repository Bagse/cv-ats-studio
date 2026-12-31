import { useState } from "react";
import {
  AlertTriangle,
  Award,
  Briefcase,
  FileText,
  FolderGit2,
  GraduationCap,
  Languages,
  Plus,
  Trash2,
  User,
  Wrench,
} from "lucide-react";

import type {
  Certification,
  CvProfile,
  Education,
  Experience,
  ExtraSection,
  LanguageItem,
  Project,
  TemplateId,
} from "../types";
import {
  newCertification,
  newEducation,
  newExperience,
  newExtraSection,
  newLanguage,
  newProject,
} from "../lib/profile";
import { PreviewPanel } from "./PreviewPanel";
import { Button, EmptyHint, Field, SectionCard, TextArea } from "./ui";

export function EditorView({
  profile,
  fileName,
  fileType,
  warnings,
  rawText,
  template,
  onChange,
  onTemplateChange,
}: {
  profile: CvProfile;
  fileName: string;
  fileType: string;
  warnings: string[];
  rawText: string;
  template: TemplateId;
  onChange: (profile: CvProfile) => void;
  onTemplateChange: (template: TemplateId) => void;
}) {
  const updateContact = (patch: Partial<CvProfile["contact"]>) => {
    onChange({ ...profile, contact: { ...profile.contact, ...patch } });
  };

  const updateExperience = (id: string, patch: Partial<Experience>) => {
    onChange({
      ...profile,
      experience: profile.experience.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  const updateEducation = (id: string, patch: Partial<Education>) => {
    onChange({
      ...profile,
      education: profile.education.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  const updateLanguage = (id: string, patch: Partial<LanguageItem>) => {
    onChange({
      ...profile,
      languages: profile.languages.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  const updateCertification = (id: string, patch: Partial<Certification>) => {
    onChange({
      ...profile,
      certifications: profile.certifications.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  const updateProject = (id: string, patch: Partial<Project>) => {
    onChange({
      ...profile,
      projects: profile.projects.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  const updateOther = (id: string, patch: Partial<ExtraSection>) => {
    onChange({
      ...profile,
      other: profile.other.map((item) =>
        item.id === id ? { ...item, ...patch } : item,
      ),
    });
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col lg:flex-row">
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-5 sm:px-6 lg:px-8">
        <div className="mx-auto max-w-3xl space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <p className="text-xs font-semibold uppercase tracking-[0.12em] text-indigo-600">
                Edición del CV
              </p>
              <h1 className="mt-1 text-xl font-bold tracking-tight text-slate-900">
                Revisa y completa tu perfil
              </h1>
            </div>
            <span className="rounded-full border border-slate-200 bg-white px-3 py-1 text-[11px] font-medium text-slate-500">
              {fileName} · {fileType}
            </span>
          </div>

          {warnings.length > 0 ? (
            <div className="rounded-xl border border-amber-200 bg-amber-50 px-4 py-3 text-amber-900">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <AlertTriangle size={16} />
                Revisa estos puntos
              </div>
              <ul className="mt-2 list-disc space-y-1 pl-5 text-xs leading-5">
                {warnings.map((warning, index) => (
                  <li key={`${warning}-${index}`}>{warning}</li>
                ))}
              </ul>
            </div>
          ) : null}

          <SectionCard
            icon={User}
            title="Datos personales"
            description="El nombre, el email y el teléfono son lo primero que leen los ATS."
          >
            <div className="grid gap-3 sm:grid-cols-2">
              <Field
                label="Nombre completo"
                value={profile.contact.fullName}
                onChange={(value) => updateContact({ fullName: value })}
                placeholder="Ana Pérez García"
              />
              <Field
                label="Titular profesional"
                value={profile.contact.headline}
                onChange={(value) => updateContact({ headline: value })}
                placeholder="Desarrolladora Frontend · React"
              />
              <Field
                label="Email"
                type="email"
                value={profile.contact.email}
                onChange={(value) => updateContact({ email: value })}
                placeholder="ana@example.com"
              />
              <Field
                label="Teléfono"
                value={profile.contact.phone}
                onChange={(value) => updateContact({ phone: value })}
                placeholder="+34 600 000 000"
              />
              <Field
                label="Ubicación"
                value={profile.contact.location}
                onChange={(value) => updateContact({ location: value })}
                placeholder="Madrid, España"
              />
              <Field
                label="LinkedIn"
                value={profile.contact.linkedin}
                onChange={(value) => updateContact({ linkedin: value })}
                placeholder="linkedin.com/in/tu-perfil"
              />
              <Field
                label="Web o GitHub"
                value={profile.contact.website}
                onChange={(value) => updateContact({ website: value })}
                placeholder="github.com/tu-usuario"
                className="sm:col-span-2"
              />
            </div>
          </SectionCard>

          <SectionCard
            icon={FileText}
            title="Perfil profesional"
            description="Un resumen de 2 a 4 líneas con tu especialidad y tu impacto."
          >
            <TextArea
              label="Resumen"
              value={profile.summary}
              rows={4}
              onChange={(value) => onChange({ ...profile, summary: value })}
              placeholder="Desarrolladora frontend con 6 años de experiencia..."
            />
          </SectionCard>

          <SectionCard
            icon={Briefcase}
            title="Experiencia profesional"
            description="Un puesto por bloque. Escribe cada logro en una línea."
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({ ...profile, experience: [...profile.experience, newExperience()] })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.experience.length === 0 ? (
              <EmptyHint>
                No se detectaron puestos. Añade tu experiencia con el botón «Añadir».
              </EmptyHint>
            ) : (
              <div className="space-y-4">
                {profile.experience.map((item, index) => (
                  <div
                    key={item.id}
                    className="rounded-xl border border-slate-200 bg-slate-50/60 p-4"
                  >
                    <div className="mb-3 flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold uppercase tracking-[0.08em] text-slate-500">
                        Puesto {index + 1}
                      </span>
                      <Button
                        variant="ghost"
                        icon={Trash2}
                        className="h-8 px-2 text-xs"
                        onClick={() =>
                          onChange({
                            ...profile,
                            experience: profile.experience.filter(
                              (entry) => entry.id !== item.id,
                            ),
                          })
                        }
                      >
                        Eliminar
                      </Button>
                    </div>

                    <div className="grid gap-3 sm:grid-cols-2">
                      <Field
                        label="Puesto"
                        value={item.role}
                        onChange={(value) => updateExperience(item.id, { role: value })}
                        placeholder="Desarrolladora Frontend"
                      />
                      <Field
                        label="Empresa"
                        value={item.company}
                        onChange={(value) => updateExperience(item.id, { company: value })}
                        placeholder="Acme Digital"
                      />
                      <Field
                        label="Ubicación"
                        value={item.location}
                        onChange={(value) => updateExperience(item.id, { location: value })}
                        placeholder="Madrid"
                      />
                      <div className="grid grid-cols-2 gap-3">
                        <Field
                          label="Inicio"
                          value={item.start}
                          onChange={(value) => updateExperience(item.id, { start: value })}
                          placeholder="Ene 2022"
                        />
                        <Field
                          label="Fin"
                          value={item.current ? "Actualidad" : item.end}
                          disabled={item.current}
                          onChange={(value) => updateExperience(item.id, { end: value })}
                          placeholder="Dic 2024"
                        />
                      </div>
                    </div>

                    <label className="mt-3 flex w-fit cursor-pointer items-center gap-2 text-sm text-slate-600">
                      <input
                        type="checkbox"
                        checked={item.current}
                        onChange={(event) =>
                          updateExperience(item.id, {
                            current: event.target.checked,
                            end: event.target.checked ? "Actualidad" : item.end,
                          })
                        }
                        className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                      />
                      Trabajo actual
                    </label>

                    <div className="mt-3">
                      <TextArea
                        label="Logros y responsabilidades (uno por línea)"
                        value={item.bullets.join("\n")}
                        rows={4}
                        onChange={(value) =>
                          updateExperience(item.id, { bullets: value.split("\n") })
                        }
                        placeholder={
                          "- Desarrollé una plataforma usada por 20.000 personas.\n- Reduje el tiempo de carga un 35%."
                        }
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <SectionCard
            icon={GraduationCap}
            title="Formación académica"
            description="Titulaciones, cursos oficiales y formación reglada."
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({ ...profile, education: [...profile.education, newEducation()] })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.education.length === 0 ? (
              <EmptyHint>No se detectó formación. Añádela con el botón «Añadir».</EmptyHint>
            ) : (
              <div className="space-y-4">
                {profile.education.map((item, index) => (
                  <div
                    key={item.id}
                    className="rounded-xl border border-slate-200 bg-slate-50/60 p-4"
                  >
                    <div className="mb-3 flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold uppercase tracking-[0.08em] text-slate-500">
                        Formación {index + 1}
                      </span>
                      <Button
                        variant="ghost"
                        icon={Trash2}
                        className="h-8 px-2 text-xs"
                        onClick={() =>
                          onChange({
                            ...profile,
                            education: profile.education.filter(
                              (entry) => entry.id !== item.id,
                            ),
                          })
                        }
                      >
                        Eliminar
                      </Button>
                    </div>

                    <div className="grid gap-3 sm:grid-cols-2">
                      <Field
                        label="Titulación"
                        value={item.degree}
                        onChange={(value) => updateEducation(item.id, { degree: value })}
                        placeholder="Grado en Ingeniería Informática"
                      />
                      <Field
                        label="Institución"
                        value={item.institution}
                        onChange={(value) => updateEducation(item.id, { institution: value })}
                        placeholder="Universidad Politécnica de Madrid"
                      />
                      <Field
                        label="Ubicación"
                        value={item.location}
                        onChange={(value) => updateEducation(item.id, { location: value })}
                        placeholder="Madrid"
                      />
                      <div className="grid grid-cols-2 gap-3">
                        <Field
                          label="Inicio"
                          value={item.start}
                          onChange={(value) => updateEducation(item.id, { start: value })}
                          placeholder="2015"
                        />
                        <Field
                          label="Fin"
                          value={item.current ? "Actualidad" : item.end}
                          disabled={item.current}
                          onChange={(value) => updateEducation(item.id, { end: value })}
                          placeholder="2019"
                        />
                      </div>
                    </div>

                    <label className="mt-3 flex w-fit cursor-pointer items-center gap-2 text-sm text-slate-600">
                      <input
                        type="checkbox"
                        checked={item.current}
                        onChange={(event) =>
                          updateEducation(item.id, {
                            current: event.target.checked,
                            end: event.target.checked ? "Actualidad" : item.end,
                          })
                        }
                        className="h-4 w-4 rounded border-slate-300 text-indigo-600 focus:ring-indigo-500"
                      />
                      En curso
                    </label>

                    <div className="mt-3">
                      <TextArea
                        label="Detalles"
                        value={item.details}
                        rows={2}
                        onChange={(value) => updateEducation(item.id, { details: value })}
                        placeholder="Especialidad, TFG, notas relevantes..."
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <SectionCard
            icon={Wrench}
            title="Habilidades"
            description="Sepáralas con comas. Mezcla herramientas y competencias relevantes."
          >
            <SkillsInput
              skills={profile.skills}
              onChange={(skills) => onChange({ ...profile, skills })}
            />
          </SectionCard>

          <SectionCard
            icon={Languages}
            title="Idiomas"
            description="Incluye el nivel real: nativo, C1, B2…"
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({ ...profile, languages: [...profile.languages, newLanguage()] })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.languages.length === 0 ? (
              <EmptyHint>No se detectaron idiomas. Añádelos con el botón «Añadir».</EmptyHint>
            ) : (
              <div className="space-y-3">
                {profile.languages.map((item) => (
                  <div
                    key={item.id}
                    className="grid items-end gap-3 sm:grid-cols-[1fr_1fr_auto]"
                  >
                    <Field
                      label="Idioma"
                      value={item.name}
                      onChange={(value) => updateLanguage(item.id, { name: value })}
                      placeholder="Inglés"
                    />
                    <Field
                      label="Nivel"
                      value={item.level}
                      onChange={(value) => updateLanguage(item.id, { level: value })}
                      placeholder="B2"
                    />
                    <Button
                      variant="ghost"
                      icon={Trash2}
                      aria-label="Eliminar idioma"
                      className="h-10 w-10 px-0"
                      onClick={() =>
                        onChange({
                          ...profile,
                          languages: profile.languages.filter(
                            (entry) => entry.id !== item.id,
                          ),
                        })
                      }
                    />
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <SectionCard
            icon={Award}
            title="Certificaciones"
            description="Certificados, cursos y acreditaciones con fecha."
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({
                    ...profile,
                    certifications: [...profile.certifications, newCertification()],
                  })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.certifications.length === 0 ? (
              <EmptyHint>No se detectaron certificaciones.</EmptyHint>
            ) : (
              <div className="space-y-3">
                {profile.certifications.map((item) => (
                  <div
                    key={item.id}
                    className="grid items-end gap-3 sm:grid-cols-[1.3fr_1fr_0.6fr_auto]"
                  >
                    <Field
                      label="Certificación"
                      value={item.name}
                      onChange={(value) => updateCertification(item.id, { name: value })}
                      placeholder="AWS Cloud Practitioner"
                    />
                    <Field
                      label="Entidad"
                      value={item.issuer}
                      onChange={(value) => updateCertification(item.id, { issuer: value })}
                      placeholder="Amazon Web Services"
                    />
                    <Field
                      label="Fecha"
                      value={item.date}
                      onChange={(value) => updateCertification(item.id, { date: value })}
                      placeholder="2023"
                    />
                    <Button
                      variant="ghost"
                      icon={Trash2}
                      aria-label="Eliminar certificación"
                      className="h-10 w-10 px-0"
                      onClick={() =>
                        onChange({
                          ...profile,
                          certifications: profile.certifications.filter(
                            (entry) => entry.id !== item.id,
                          ),
                        })
                      }
                    />
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <SectionCard
            icon={FolderGit2}
            title="Proyectos"
            description="Proyectos personales o profesionales que refuercen tu perfil."
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({ ...profile, projects: [...profile.projects, newProject()] })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.projects.length === 0 ? (
              <EmptyHint>No se detectaron proyectos.</EmptyHint>
            ) : (
              <div className="space-y-4">
                {profile.projects.map((item, index) => (
                  <div
                    key={item.id}
                    className="rounded-xl border border-slate-200 bg-slate-50/60 p-4"
                  >
                    <div className="mb-3 flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold uppercase tracking-[0.08em] text-slate-500">
                        Proyecto {index + 1}
                      </span>
                      <Button
                        variant="ghost"
                        icon={Trash2}
                        className="h-8 px-2 text-xs"
                        onClick={() =>
                          onChange({
                            ...profile,
                            projects: profile.projects.filter(
                              (entry) => entry.id !== item.id,
                            ),
                          })
                        }
                      >
                        Eliminar
                      </Button>
                    </div>
                    <div className="grid gap-3 sm:grid-cols-2">
                      <Field
                        label="Nombre"
                        value={item.name}
                        onChange={(value) => updateProject(item.id, { name: value })}
                        placeholder="CV ATS Studio"
                      />
                      <Field
                        label="Enlace"
                        value={item.url}
                        onChange={(value) => updateProject(item.id, { url: value })}
                        placeholder="github.com/usuario/proyecto"
                      />
                    </div>
                    <div className="mt-3">
                      <TextArea
                        label="Descripción"
                        value={item.description}
                        rows={2}
                        onChange={(value) => updateProject(item.id, { description: value })}
                        placeholder="Qué construiste, con qué tecnología y qué resultado tuvo."
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <SectionCard
            icon={FileText}
            title="Otras secciones"
            description="Contenido adicional detectado: logros, voluntariado, publicaciones…"
            action={
              <Button
                variant="secondary"
                icon={Plus}
                onClick={() =>
                  onChange({ ...profile, other: [...profile.other, newExtraSection()] })
                }
              >
                Añadir
              </Button>
            }
          >
            {profile.other.length === 0 ? (
              <EmptyHint>
                Sin secciones adicionales. Puedes añadir logros, voluntariado o publicaciones.
              </EmptyHint>
            ) : (
              <div className="space-y-4">
                {profile.other.map((item) => (
                  <div
                    key={item.id}
                    className="rounded-xl border border-slate-200 bg-slate-50/60 p-4"
                  >
                    <div className="mb-3 flex items-end gap-3">
                      <Field
                        label="Título de la sección"
                        value={item.title}
                        onChange={(value) => updateOther(item.id, { title: value })}
                        placeholder="Logros"
                        className="flex-1"
                      />
                      <Button
                        variant="ghost"
                        icon={Trash2}
                        aria-label="Eliminar sección"
                        className="h-10 w-10 px-0"
                        onClick={() =>
                          onChange({
                            ...profile,
                            other: profile.other.filter((entry) => entry.id !== item.id),
                          })
                        }
                      />
                    </div>
                    <TextArea
                      label="Contenido (una línea por elemento)"
                      value={item.lines.join("\n")}
                      rows={3}
                      onChange={(value) =>
                        updateOther(item.id, { lines: value.split("\n") })
                      }
                    />
                  </div>
                ))}
              </div>
            )}
          </SectionCard>

          <details className="overflow-hidden rounded-2xl border border-slate-200 bg-white shadow-sm">
            <summary className="cursor-pointer px-5 py-4 text-sm font-semibold text-slate-700">
              Texto extraído del archivo
            </summary>
            <pre className="max-h-80 overflow-auto whitespace-pre-wrap border-t border-slate-100 bg-slate-50/60 px-5 py-4 text-xs leading-5 text-slate-500">
              {rawText}
            </pre>
          </details>
        </div>
      </div>

      <PreviewPanel
        profile={profile}
        template={template}
        onTemplateChange={onTemplateChange}
      />
    </div>
  );
}

function SkillsInput({
  skills,
  onChange,
}: {
  skills: string[];
  onChange: (skills: string[]) => void;
}) {
  const [text, setText] = useState(skills.join(", "));

  return (
    <>
      <TextArea
        label="Habilidades (separadas por comas)"
        value={text}
        rows={3}
        onChange={(value) => {
          setText(value);
          onChange(
            value
              .split(",")
              .map((skill) => skill.trim())
              .filter(Boolean),
          );
        }}
        placeholder="React, TypeScript, SQL, Git, accesibilidad web..."
      />
      {skills.length > 0 ? (
        <div className="mt-3 flex flex-wrap gap-2">
          {skills.map((skill) => (
            <span
              key={skill}
              className="rounded-full border border-indigo-100 bg-indigo-50 px-2.5 py-1 text-xs font-medium text-indigo-700"
            >
              {skill}
            </span>
          ))}
        </div>
      ) : null}
    </>
  );
}
