# Formyx 1.1.0 — candidata de código fuente

<img src="src-tauri/icons/icon.png" width="144" alt="Logo de Formyx: hormiga en grabado sobre violeta" />

**Organiza tu código. Construye en equipo.**

Centro de gestión de proyectos de software local-first, gratuito y de código abierto. Desarrollador: **Andrés Báez**. Licencia MIT. Aplicación de escritorio Rust + Tauri + React + SQLite.

> Esta entrega incorpora módulos de las doce etapas iniciales y las principales áreas del roadmap. No es un instalador ni una release nativa certificada. La compilación y las pruebas completas corresponden al entorno de destino. Consulta `docs/VERIFICACION.md` y las limitaciones de este README.

## Identidad y actualización desde DevFlow

Formyx es el nuevo nombre de DevFlow. El logo original suministrado se conserva en `public/formyx.webp`. La adaptación cuadrada con esquinas redondeadas y margen transparente se guarda en `src-tauri/icons/source.png` (1024 × 1024); de ella se generan los iconos PNG, ICO e ICNS y el favicon.

Para conservar la instalación lógica y los datos existentes, se mantienen el identificador Tauri `com.andresbaez.devflow`, los directorios y nombres de SQLite, las claves del almacén seguro, el formato de intercambio y el Client ID de GitHub. Los acentos personalizados se mantienen; si no se guardó uno, el tema utiliza los nuevos violetas. No se requiere reimportar repositorios por el cambio de nombre. Cierra DevFlow antes de instalar Formyx y conserva un respaldo. La coexistencia o sustitución del instalador anterior debe verificarse nativamente; el nombre de aplicación cambia pero la identidad técnica permanece.

## Características implementadas en el código

- Asistente inicial sin cuenta ni conexión obligatoria. Espacios de trabajo aislados, proyectos, archivo/restauración y responsables locales.
- Gestión de incidencias: secuencias por proyecto, tipos, prioridades, estimaciones, fechas, etiquetas, responsables, ciclos y hitos. Cada tarea admite ítems de trabajo y criterios de aceptación marcables, con progreso visible en lista y tablero.
- Tablero Kanban con arrastrar y soltar, orden persistente, alternativa mediante selectores de estado y filtros.
- Accesibilidad y teclado: diálogos con trampa de foco, cierre con Escape y retorno al origen; anuncios `aria-live` para errores, estados y notificaciones; navegación con flechas en la paleta rápida y las pestañas del editor Markdown; contraste y foco visible revisados en temas claro y oscuro. Sin certificación de accesibilidad; detalles y límites en `docs/VERIFICACION.md`.
- Tableros por proyecto con columnas personalizables, categorías semánticas y migración de datos no destructiva con respaldo previo.
- Espacio contextual por proyecto (resumen, tablero, commits, ciclos, roadmap, documentos, Wiki estática y configuración); el panel de commits del tablero permite buscar, filtrar, sincronizar, redimensionar y vincular commits desde la caché local. La Wiki analiza carpetas elegidas o repositorios GitHub vinculados con SHA fijado, guarda generaciones por proyecto y exporta Markdown; su análisis es heurístico y sus limitaciones se informan en `docs/VERIFICACION.md`.
- Dashboard, resumen del proyecto, búsqueda global, bandeja de vencimientos y actividad, estadísticas de progreso, velocidad y burndown retrospectivo.
- Catálogo de proyectos con búsqueda por nombre, prefijo, descripción o lenguaje, filtros, orden, progreso, tareas, actividad, estado de sincronización y vista de cuadrícula/lista persistente.
- Planificación de ciclos y sprints, hitos y versiones, asignación de tareas existentes y nuevas, cierre de ciclos con traslado de tareas incompletas al siguiente ciclo o al backlog y validación de ciclos activos sin solapamiento por proyecto.
- Documentos jerárquicos con editor Markdown, bloques reordenables, tablas, listas de verificación y vista previa. Sin HTML remoto ni carga de imágenes remotas.
- GitHub REST: consulta de repositorios públicos o privados, vinculación, caché local de issues, PR, commits, ramas, releases, milestones y ejecuciones de Actions; historial de commits cacheado, vínculos muchos-a-muchos con tareas y sugerencias locales explícitas. Sincronización por proyecto con estado local, ETag para metadatos y páginas de recursos, actualización manual o automática al abrir y periódica, y cancelación. GitHub Projects v2 mediante GraphQL (lectura).
- Actualizaciones manuales desde GitHub: Configuración → Actualizaciones consulta el último release público, muestra la versión instalada y publicada, notas y artefactos por plataforma con su SHA-256, y guarda el instalador en la carpeta `updates` solo tras verificar la suma publicada. No envía tokens, no consulta GitHub al iniciar y no instala automáticamente.
- Selección e importación de repositorios GitHub de forma múltiple: los repositorios seleccionados crean proyectos locales independientes en el espacio de trabajo activo; los ya importados se identifican y no se duplican.
- Integración MCP por proyecto para asistentes de IA: lectura de tareas/criterios y commits cacheados, propuestas revisables y escritura directa con permisos explícitos por conexión. Configuración local STDIO, adaptador HTTPS autenticado opcional y uso de túnel seguro para ChatGPT web. Consulta [guía MCP](docs/MCP.md).
- Automatizaciones locales: al entrar una tarea a un estado, asignar una prioridad; reglas activables por proyecto.
- Preferencias persistentes (tema, acento, idioma, selección, barra lateral, última vista), respaldo/restauración de SQLite y exportación/importación de espacios como copias independientes.
- Architecture genera desde la Wiki activa un grafo estructural `static-tree-v2` de proyecto, directorios, archivos, lenguajes y símbolos. Deduplica nodos/aristas con claves deterministas y adjunta evidencia/confianza a relaciones estructurales; cachea por proyecto, revisión, generación Wiki activa y motor, con consulta cacheada y regeneración explícita. La UI ofrece disposición jerárquica acotada, búsqueda, filtro por tipo de nodo, selección, zoom/desplazamiento, pantalla completa y exportaciones Mermaid/SVG/PNG. No infiere relaciones semánticas (imports, llamadas, rutas, comandos, datos u otras) ni ofrece tipos de diagramas semánticos. Véase `docs/VERIFICACION.md`.
- Proveedores de arquitectura: el análisis local sigue siendo predeterminado y funciona offline. GitDiagram utiliza su interfaz MCP pública para consultar diagramas ya existentes de repositorios públicos, solo después de consentimiento explícito para enviar el nombre `owner/repo`; no se envían código ni tokens. Los resultados se guardan por proyecto e identidad permanente del repositorio, después de comprobar públicamente su identidad en GitHub; se muestran offline y no se atribuyen a una revisión comprobada. DeepWiki se identifica como no disponible: no se encontró una API pública de consumo soportada. Véase `docs/VERIFICACION.md` para licencias, límites, privacidad y fuentes oficiales.
- Flujo técnico: selecciona un proyecto y abre **Wiki** desde su barra lateral o sus pestañas. Elige una carpeta local o el repositorio GitHub vinculado, pulsa **Generar Wiki** y consulta el índice, las referencias archivo/línea y los símbolos detectados. Después abre **Arquitectura** para explorar el grafo estructural de esa generación; si todavía no existe, la vista indica cómo crearla. Los enlaces antiguos `/wiki` y `/architecture` se resuelven al proyecto seleccionado. No se confunden con Inicio.

## Requisitos de desarrollo

Objetivo prioritario: **MacBook Pro A1707, macOS Monterey 12.7.6, Intel x86_64**. Otros objetivos: macOS 12+ Apple Silicon y Windows 10+ x64; ARM64 como objetivo adicional. No se ha compilado ni probado nativamente en esta entrega.

- Node.js ^22.12 o >=24 (versión mantenida compatible con Monterey), npm.
- Rust/Cargo y toolchain compatible con el SDK y dependencias resueltas. `rust-version` declara el mínimo de la base, no garantiza el MSRV de las dependencias transitivas.
- macOS: Xcode Command Line Tools y SDK compatible. MacPorts opcional para herramientas de compilación cruzada.
- Windows nativo: herramientas de compilación MSVC y Windows SDK; WebView2. NSIS se utiliza para el instalador.
- Windows desde macOS: `cargo-xwin`, LLVM/clang y `makensis` configurados. No se instalan herramientas globales automáticamente.

No requiere Homebrew, Docker, Electron, un servidor de base de datos, cuenta o variables de entorno para las funciones locales. Python solo sirve para las pruebas SQL opcionales.

## Iniciar

Descomprime el ZIP en una carpeta nueva. Si ya utilizaste una versión anterior, cierra todas sus instancias y crea una copia de tus datos antes de migrar.

```bash
cd /ruta/al/proyecto
bash scripts/check-env.sh
npm install
npm run dev
```

`npm run dev` abre la aplicación nativa de Tauri; espera el tiempo de la primera compilación. Si tienes un `package-lock.json` validado, prefiere `npm ci`. La versión web (`npm run dev:web`) no tiene acceso al backend SQLite; no es una aplicación alternativa funcional en el navegador.

La primera ejecución genera la base de datos en `~/Library/Application Support/DevFlow/` (macOS) o `%LOCALAPPDATA%\DevFlow\` (Windows). No borres ni reemplaces esa base de datos si falla la compilación. Si se detecta una base anterior, se copia y verifica antes de abrirla; el original se conserva y una copia preventiva queda en la carpeta backups de DevFlow. Si existe una base independiente en ambas ubicaciones, la aplicación informa el conflicto sin sobrescribirlas; las copias con migración ya registrada no causan conflicto.

## Comprobaciones

```bash
npm run check
npm run test
npm run build:web
cd src-tauri
cargo test
cargo fmt --all -- --check
```

Desde la raíz, opcionalmente:

```bash
python3 -m unittest discover -s tests -v
```

La primera resolución de dependencias genera `package-lock.json` y `src-tauri/Cargo.lock`. Consérvalos en Git después de validar la compilación. Esta entrega fija dependencias directas, pero no contiene lockfiles inventados o no resueltos.

## Compilar para distribución

macOS (arquitectura nativa):

```bash
bash scripts/build-macos.sh
```

macOS Intel explícito (requiere target Rust instalado):

```bash
npm run build -- --target x86_64-apple-darwin --bundles app,dmg
```

Windows x64 desde macOS (mismo mecanismo utilizado en el proyecto POS):

```bash
npm run build -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
```

O `bash scripts/build-windows.sh`. En Windows nativo: `powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1`. Esta opción no cambia la política global del sistema. Para ARM64, utiliza el target correspondiente únicamente si tu toolchain y dependencias lo soportan. Los scripts muestran rutas de artefactos. Los instaladores macOS y Windows se generan por separado; no son un único ejecutable universal.

Los paquetes no están firmados/notarizados en esta entrega. Para una distribución pública profesional configura firma y notarización según los requisitos de Apple y firma de código de Windows. El instalador Windows usa el bootstrapper de WebView2, que puede necesitar conexión si el runtime no está presente.

### Releases automáticos con GitHub Actions

El workflow `.github/workflows/release.yml` se activa al publicar una etiqueta `v*` (la versión de trabajo es `v1.1.0`) o manualmente con `workflow_dispatch`. Valida que la etiqueta coincida con `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`; compila macOS 12+ Intel (`macos-15-intel`) y Apple Silicon (`macos-15`, `.dmg`), Windows x64 (NSIS `.exe`) y Ubuntu 22.04+ x64 (`.deb` y `.AppImage`); genera `SHA256SUMS.txt` y `<archivo>.sha256` con `scripts/collect-release.mjs`; verifica las sumas y publica la release con esos archivos. La etiqueta y la release `v1.1.0` se publicaron con los cinco artefactos y sus sumas verificadas; los artefactos no están firmados/notarizados y la instalación en Windows, Linux y macOS ARM64 no se probó en este equipo.

## GitHub

1. Crea o selecciona un proyecto local.
2. En Integraciones, introduce `owner/repository`, una URL HTTPS de GitHub o una URL SSH válida.
3. Pulsa **Continuar con GitHub** y autoriza en el navegador predeterminado. No necesitas crear un token personal. Si eliges recordar la sesión, se guarda en Keychain/Credential Manager y se valida al iniciar en segundo plano; la comprobación requiere conexión, pero no bloquea los datos locales.
4. La autorización de cuenta no instala la GitHub App ni concede acceso automáticamente a repositorios privados; la instalación y selección de repositorios son independientes.
5. Sincroniza manualmente. La aplicación conserva la caché en SQLite. Importa una incidencia; si ya existe la tarea vinculada, puedes actualizarla explícitamente desde la caché.
   También puedes consultar tu lista paginada de repositorios, filtrarla y seleccionar varios para crear proyectos locales. La importación sincroniza rama y commits iniciales; incidencias y otros recursos se sincronizan por separado.
6. Para GitHub Projects v2, selecciona propietario, tipo (usuario/organización) y número del tablero. La cuenta/token debe tener los permisos de Projects pertinentes.

La integración no modifica repositorios, no hace push y no publica cambios remotos. El modo de sincronización se configura en Ajustes: manual, al abrir o periódico (15, 30, 60, 180 o 360 minutos). La sincronización global procesa un proyecto a la vez; usa ETag por página de las categorías y hasta 10 000 elementos por categoría por ciclo. Reintenta fallos transitorios y límites de API con espera acotada y cancelable. Las páginas confirmadas se guardan incrementalmente y la caché existente no se elimina si GitHub devuelve errores o ya no expone elementos; al cambiar explícitamente el repositorio vinculado se limpia la caché anterior. Los datos cacheados continúan disponibles offline. Consulta `docs/GITHUB_INTEGRATION.md`.

## Datos, respaldo e intercambio

La base SQLite está en `~/Library/Application Support/DevFlow/devflow.sqlite3` (macOS) o `%LOCALAPPDATA%\DevFlow\devflow.sqlite3` (Windows). La ubicación exacta se muestra en Configuración. SQLite usa WAL. La importación desde el directorio anterior crea respaldo preventivo, comprueba integridad y conserva intactos los archivos de origen. No muevas solo el archivo principal mientras la aplicación esté abierta; crea una copia mediante Configuración.

La restauración de una copia requiere que el esquema coincida con la versión actual y crea antes un respaldo preventivo. Los respaldos están en la subcarpeta `backups`. En `exports` se guardan paquetes JSON de espacios de trabajo: la importación crea un espacio independiente, remapea las referencias y no modifica los espacios existentes. No incluye caché GitHub ni token. El límite es 10 MB por paquete. Los datos no están cifrados; comparte únicamente información autorizada.

## Limitaciones y decisiones explícitas

- La build macOS Intel se completó en este entorno; la compatibilidad de ejecución en cada versión de Monterey, Apple Silicon y Windows/WebView2 debe verificarse en sus plataformas. No se han probado APIs reales de GitHub; las pruebas automáticas de sincronización usan fixtures JSON locales sin red ni tokens (véase `docs/VERIFICACION.md`).
- OAuth Device Flow usa por defecto el Client ID público oficial de la GitHub App y queda habilitado en compilaciones macOS y Windows; desarrolladores externos pueden sobrescribirlo con `DEVFLOW_GITHUB_CLIENT_ID`. No requiere `.env` ni Client Secret. La conexión real sigue requiriendo verificar Device Flow habilitado en GitHub. Véase `docs/GITHUB_OAUTH_SETUP.md`. La sincronización periódica depende de que Formyx siga abierta; no hay webhooks. La colaboración optativa permite escritura exclusivamente a un destino privado verificado y fusión de tres vías por registro y campo con resolución explícita de incompatibilidades, invitaciones privadas, historial de cambios y publicación optativa de Wiki/Arquitectura. Configuración del proyecto → Invitados del repositorio consulta en solo lectura los colaboradores del repositorio GitHub original, migra sus permisos a responsables locales asignables a tareas y guarda su historial de modificaciones. Véase [Colaboración privada](docs/TEAM_SYNC.md). La validación automatizada no acredita interacción real con GitHub ni aceptación end-to-end.
- La colaboración es intercambio manual de copias y responsables locales; no hay cuentas compartidas, fusión automática, servidor de colaboración ni edición simultánea.
- El editor es un editor Markdown por bloques, no un clon completo de Notion (sin bloques de bases de datos, multimedia remota o colaboración en vivo).
- Las automatizaciones tienen un disparador por estado y una acción de prioridad. No existe un motor general de workflows, temporizadores o scripts.
- El roadmap presenta hitos ordenados por fecha; no tiene dependencias entre tareas ni Gantt. Las métricas usan alcance y fechas de finalización actuales, no un historial íntegro de cambios/reaperturas. El gráfico de burndown cubre hasta 366 días.
- La interfaz combina una instantánea local acotada (hasta 500 tareas, 500 actividades de tareas, 500 registros de actividad y 1000 commits) con comandos paginados para tareas y actividad y consultas agregadas para métricas y progreso; Tareas y Actividad cargan más elementos bajo demanda. Las mediciones locales de referencia y sus límites están en `docs/VERIFICACION.md`. No existen mediciones en todos los equipos de destino ni certificación de accesibilidad. La localización inglesa es funcional en la interfaz principal; algunos errores de Rust y etiquetas técnicas están en español.
- No hay telemetría propia ni actualización automática: la comprobación y descarga de actualizaciones es manual y la instalación queda a cargo del usuario. Las auditorías de dependencias y firma deben realizarse antes de producción.

## Documentación

`AGENTS.md` · `STRUCTURE.md` · `ROADMAP.md` · `CHANGELOG.md` · `SECURITY.md` · `PRIVACIDAD.md` · `CONTRIBUTING.md` · `docs/ARQUITECTURA.md` · `docs/VERIFICACION.md` · `docs/SQLITE.md` · `docs/GITHUB_INTEGRATION.md` · `docs/GITHUB_OAUTH_SETUP.md`.

La revisión de estabilización local se documenta en [docs/ESTABILIZACION.md](docs/ESTABILIZACION.md). La verificación automática se puede ejecutar por pull request o manualmente; no reemplaza las pruebas en equipos con macOS 12 y Windows 10.
