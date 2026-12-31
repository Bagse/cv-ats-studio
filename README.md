# CV ATS Studio

Aplicación de escritorio para Windows que analiza tu CV, propone mejoras, lo adapta a ofertas concretas y lo exporta a DOCX o PDF con formato compatible con los filtros ATS.

Todo el procesamiento del CV y de las ofertas ocurre en tu equipo. La única función que usa internet es la IA opcional (Google Gemini), y solo se envía cuando tú lo pides y con tu propia clave.

## Requisitos

- Windows 10 u 11 (64 bits).
- WebView2 (ya viene instalado en Windows 11 y en Windows 10 actualizado; si falta, el instalador lo descarga).
- Para usar la IA opcional: una clave gratuita de Google Gemini y conexión a internet.
- No hace falta instalar Node, Bun ni Rust para usar la aplicación.

## Instalación

Descarga uno de los instaladores generados en `src-tauri/target/release/bundle/`:

- `nsis/CV ATS Studio_0.1.0_x64-setup.exe`: instalador recomendado (instala solo para tu usuario, sin permisos de administrador).
- `msi/CV ATS Studio_0.1.0_x64_es-ES.msi`: instalador MSI en español.

Sigue los pasos del asistente. Al terminar tendrás accesos directos en el menú Inicio y en el escritorio.

Los instaladores no están firmados con un certificado de pago, así que Windows SmartScreen puede mostrar un aviso («Más información» → «Ejecutar de todas formas»).

## Primeros pasos

1. **Sube tu CV** en PDF con texto, DOCX o TXT (máximo 20 MB), o pulsa «Ejemplo en español» / «Ejemplo en inglés» para probar la app con un CV de demostración.
2. **Revisa y edita** los datos extraídos en la pestaña «Editor»: contacto, perfil, experiencia, formación, habilidades, idiomas, certificaciones y proyectos. La vista previa se actualiza al instante y puedes elegir entre cinco plantillas (Clásico, Compacto, Ejecutivo, Moderno y Minimal).
3. **Analiza y mejora** en la pestaña «Análisis y mejora»: nota orientativa de 0 a 100, desglose en siete categorías y sugerencias aplicables sin inventar datos.
4. **Adapta a una oferta** en la pestaña «Oferta»: pega el enlace o el texto de la oferta, revisa el encaje requisito por requisito (con ofertas de ejemplo ES/EN) y aplica el plan sobre una copia adaptada. Tu CV base no se modifica.
5. **Exporta** a DOCX o PDF desde la cabecera. La app vuelve a leer el archivo generado para comprobar que el texto y las secciones se reconocen.

## Clave de IA opcional (Gemini)

- En «Ajustes de IA» puedes abrir Google AI Studio, crear una clave gratuita y pegarla.
- La clave se guarda cifrada en el Administrador de credenciales de Windows (`cv-ats-studio` / `gemini-api-key`); nunca se guarda en el proyecto, en el borrador ni en `localStorage`.
- Solo se envía a Google cuando pulsas «Analizar con IA» o «Adaptar con IA».
- El análisis local funciona sin clave y sin conexión.

## Privacidad y datos

- **Borrador actual**: se guarda solo en este equipo (almacenamiento local de la ventana de la app). El botón «Nuevo» lo borra.
- **Historial de versiones adaptadas**: base de datos SQLite local en `%APPDATA%\com.arong.cvatsstudio\cv-ats-studio.db`.
- **Clave de API**: Administrador de credenciales de Windows.
- Las ofertas se leen en tu equipo; la app solo descarga la página pública si pulsas «Leer enlace».

## Desinstalación

Desde «Configuración» → «Aplicaciones» → «CV ATS Studio» → «Desinstalar», o con el desinstalador que deja el instalador en la carpeta de instalación. El borrador y la base de datos local no se borran automáticamente; si quieres eliminarlos, borra la carpeta `%APPDATA%\com.arong.cvatsstudio` y, si usaste IA, elimina la clave desde «Ajustes de IA» antes de desinstalar.

## Límites conocidos

- No edita el PDF original conservando su diseño: reconstruye un CV nuevo y limpio desde el contenido.
- Los PDF escaneados como imagen necesitarían OCR (no incluido).
- La nota del CV y el porcentaje de encaje son métricas propias y explicables de CV ATS Studio; ningún ATS oficial las emite y no garantizan pasar un filtro ni conseguir una entrevista.
- Algunos portales de empleo bloquean la lectura automática del enlace; en ese caso pega el texto de la oferta.

## Desarrollo

```powershell
pnpm install
pnpm app          # modo desarrollo (Tauri + Vite)
pnpm typecheck    # comprobación de TypeScript
cd src-tauri; cargo test --lib   # pruebas de Rust
pnpm tauri build  # instaladores MSI y NSIS en src-tauri/target/release/bundle
```
