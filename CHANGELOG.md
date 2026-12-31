# Historial de cambios

## Sin publicar

- Actualizaciones y releases: Configuración → Actualizaciones consulta manualmente el último release público de GitHub, muestra versión instalada y publicada, notas, artefactos por plataforma y su SHA-256; descarga el archivo en la carpeta `updates` solo si la suma SHA-256 publicada coincide (sin tokens, sin comprobaciones al iniciar ni instalación automática) y abre la página del release. Versión de trabajo 1.1.0 en manifiestos y lockfiles; workflow `.github/workflows/release.yml` para etiquetas `v*` (`v1.1.0`) con validación de etiqueta, compilación macOS 12+ Intel/ARM64, Windows x64 y Ubuntu 22.04+ x64 (`.dmg`, NSIS `.exe`, `.deb`, `.AppImage`), generación de `SHA256SUMS.txt`/`.sha256` con `scripts/collect-release.mjs`, verificación de sumas y publicación del release. Etiqueta y release `v1.1.0` publicadas el 2026-12-31: los cinco artefactos y sus sumas SHA-256 se descargaron y verificaron; artefactos sin firma.
- Carga diferida y división de chunks: las vistas de producto y el editor se cargan por ruta con `React.lazy`/`Suspense`; `Views.tsx` conserva las reexportaciones para pruebas y se separan módulos por vista, GitHub, Automation y Settings. El chunk principal baja de 235,04 kB a 51,88 kB (16,76 kB gzip), los vendors React/Markdown/iconos quedan en chunks estables y `npm run build:web` termina sin aviso de tamaño; `Markdown` deja de precargarse en la entrada. Pruebas de carga de todos los módulos diferidos y mediciones en `docs/VERIFICACION.md`.
- Mantenimiento Rust: `src-tauri/src/product.rs` dividido en `src-tauri/src/product/{mod,crud,checklist,backup,exchange}.rs` conservando la API pública; pruebas de planificación de ciclos para fechas inválidas, cambios de estado y descripción, aislamiento por proyecto, asignación/desasignación de tareas y borrado del ciclo; formato normalizado con `cargo fmt --all`.
- Ciclos y sprints: acción «Cerrar ciclo» que permite elegir el ciclo destino o el backlog, traslada solo tareas no completadas ni canceladas, conserva las completadas y canceladas, registra la actividad del cambio de ciclo y del cierre y marca el ciclo como `completed`; el guardado rechaza dos ciclos activos solapados en el mismo proyecto. Pruebas Rust y Vitest con textos en español e inglés; alcance en `docs/VERIFICACION.md`.
- GitHub sin red: fixtures JSON locales para issues, pull requests, commits y ramas con paginación y cabecera `ETag`/`Link`; pruebas automáticas de parseo paginado, respuesta 304, errores/rate limit, límite de 100 páginas y conservación de caché sin red ni tokens. La paginación respeta `Link: rel="next"` con respaldo por longitud y el límite local también cubre respuestas 304. Alcance y límites en `docs/VERIFICACION.md`.
- Accesibilidad y navegación por teclado: diálogos y editores con trampa de foco, cierre con Escape y retorno al foco de origen; errores y notificaciones con `aria-live`; paleta rápida y pestañas del editor Markdown navegables con flechas, Inicio y Fin; etiquetas únicas en ítems y criterios; contraste corregido para avisos en tema claro y botones destructivos en tema oscuro, con foco visible en entradas y búsqueda global. Auditoría, mediciones y límites en `docs/VERIFICACION.md`.
- Bases de datos grandes: migración 015 con índices para lecturas paginadas y agregadas; la instantánea local limita tareas y actividad de tareas a 500 filas recientes; nuevos comandos `tasks_page_cmd`, `activity_page_cmd` y `metrics_cmd`; Tareas y Actividad cargan páginas de 50 y 20 elementos y las vistas de inicio, proyectos, ciclos, roadmap y analítica usan métricas agregadas. Medición local antes/después y límites de validación en `docs/VERIFICACION.md`.
- Invitados del repositorio: nueva sección en Configuración del proyecto para usuarios permitidos en el repositorio GitHub original; consulta en solo lectura los colaboradores, migra permisos (`admin`, `maintain`, `push`, `triage`, `pull`) a roles locales, los vincula al proyecto y los hace asignables a tareas; agrega, retira/restaura y guarda historial de modificaciones. La migración 014 añade `members.github_login`, `project_guests` y `project_guest_history`; no modifica permisos en GitHub ni comparte el historial en la colaboración privada.
- MCP: nuevas herramientas y propuestas para crear/editar ciclos o sprints y asignar o quitar tareas de un ciclo, con idempotencia, permisos y trazabilidad auditada; la migración 013 amplía las acciones permitidas en propuestas y traza, añade `updated_at` a ciclos con triggers y conserva los datos existentes; el panel MCP muestra las nuevas acciones.
- MCP: el vínculo de commits cacheados compara el nombre del repositorio sin distinguir mayúsculas, por lo que funciona aunque la tabla de repositorios conserve el nombre original y la caché de commits use minúsculas.
- MCP y procesos externos: la ventana detecta confirmaciones SQLite de otras conexiones mediante `PRAGMA data_version` además de la traza MCP, sondea cada segundo y refresca al recuperar foco o visibilidad; los cambios externos de tareas, estados y demás datos aparecen sin recargar.
- Wiki y Arquitectura: retención configurable (`analysis_retention_generations`, 10 por defecto, rango 1–100) que conserva siempre la generación activa y poda en la misma transacción las generaciones antiguas junto con su caché de Arquitectura; ajuste en Configuración → Almacenamiento y copias.
- Seguridad y dependencias: React Router migrado de 6.30.6 a 7.18.8 (`react-router-dom` y `react-router`) para eliminar las vulnerabilidades de redirección abierta, ReDoS e inyección en SSR; se conservan `HashRouter`, rutas contextuales y alias `/wiki` y `/architecture`. `npm audit --omit=dev` sin vulnerabilidades; también actualizados Vite 8.4, Vitest 5.1, React Markdown 10.1, ESLint 10.17 y plugins compatibles, con requisito de Node.js 22.12+ y división de chunks adaptada a Rolldown.
- Vista «Ver» de tarea rediseñada: cabecera con clave y estado, título destacado, tarjetas de responsable, estimación, vencimiento, ciclo, hito, commits y etiquetas, descripción en panel propio y avance con barras y listas de ítems y criterios; se conserva el mismo modal que «Editar» con Cerrar/Editar y cierre con X.
- Vista «Ver» de tarea: usa el mismo modal que «Editar» (cabecera, pie con Cerrar/Editar y cierre con X) y se monta sobre la ventana; `mdast-util-gfm-autolink-literal` fijado a 2.0.0 para evitar lookbehind incompatible con Safari/WKWebView de macOS 12, que dejaba la app en negro al mostrar descripciones Markdown.
- Kanban: menú desplegable por tarjeta junto al título con «Ver» en solo lectura y «Editar», sin desplazar la tarjeta y con cierre por Escape y atributos ARIA.
- Compilación web: dependencias de React, Markdown e iconos separadas en chunks propios; el paquete principal baja de ~576 kB a ~212 kB y desaparece el aviso de Vite por superar 500 kB.
- Tarjetas con tamaño adaptado al contenido e iconos del menú en blanco y negro, con opciones de color en Configuración.
- Inicio con dos diseños seleccionables (V1 y V2), adaptados a la paleta y los datos de Formyx. Sustituyen las tarjetas de métricas y la franja de distribución.
- Menú lateral flotante según el diseño elegido, con iconos en mosaicos de estilo Apple.

## Sin publicar — MCP y trazabilidad de asistentes

- Servidor MCP STDIO aislado por proyecto; propuestas, escritura directa opt-in e idempotencia de operaciones.
- Lectura de tareas, ítems, criterios y commits cacheados; alta/edición de mejoras, edición de elementos y vínculos por SHA completo.
- Migración SQLite 012 con permisos y auditoría transaccional; panel de configuración y traza por tarea.
- Adaptador HTTPS opcional con autenticación Bearer y sesiones, guía de túnel autenticado para ChatGPT web.
- Sincronización privada formato 4 con metadatos mínimos de trazabilidad, sin compartir permisos, evidencia privada ni credenciales. Lectura compatible de formatos 1–3.
- Pruebas web/SQL/transporte simulado verificadas; pruebas Rust y clientes reales pendientes.


## Cambios sin publicar

- Tareas: listas independientes de ítems de trabajo y criterios de aceptación, edición en creación o modificación de tarea, progreso combinado en editor, lista y Kanban. Guardado atómico, detección de cambios concurrentes, historial, copias y exportación. Migración 011 con respaldo, formato colaborativo 3 y paquete de espacio 2 (lectura de anteriores conservada). No mueve tarjetas automáticamente.

- Identidad visual: adaptación de la hormiga violeta en un cuadrado con esquinas redondeadas con margen transparente, regeneración de PNG, ICNS, ICO y favicon desde una fuente de 1024 px; marca interna sin fondo adicional y README actualizado. Original conservado.

- Encabezado de proyecto: icono vectorial con contraste según el color elegido y respaldo de carpeta, imagen Formyx PNG empaquetada sin recorte, identidad y metadatos adaptables, progreso visible por categorías del tablero y cantidad de tareas completadas. Distingue ausencia de tareas de 0 % y no redondea proyectos pendientes a 100 %. Resumen, ciclos y métricas usan las mismas categorías.

- Colaboración: invitaciones privadas desde Formyx, fusión tridireccional por registro y campo, numeración de tareas concurrentes, historial Git por autor y cambios compartidos, Wiki y grafo de Arquitectura portables con consentimiento. Migración 010 con respaldo, formato compartido 2; requiere actualizar los clientes y permisos de GitHub App.

- Wiki y Arquitectura: corregido el destino de la barra lateral, incluyendo las rutas antiguas y restauración de vistas. Una ruta desconocida ya no muestra el dashboard como si fuese otra sección.
- Wiki: origen local/GitHub identificado, índice y referencias archivo/línea navegables sin alterar el hash de Tauri, inspector de símbolos y acceso a Arquitectura. Arquitectura: vista local diferenciada con prerrequisito Wiki explícito, grafo con dimensiones calculadas y contenedores primero, detalle de relaciones/evidencia y GitDiagram separado como proveedor opcional. Sin cambios de esquema, permisos ni dependencias.

- Inicio: indicadores alineados y adaptables, tarjetas de proyectos con descripciones de hasta dos líneas y progreso por categorías semánticas, columnas de contenido que no igualan artificialmente su altura y vencimientos compactos.
- Actividad reciente e historial de la bandeja: nombres de entidades, proyecto y clave de tareas, detalles del historial de tarjetas, commits cacheados (mensaje, SHA corto, rama y autor), fechas agrupadas y filtros Local/GitHub. Agrupa actualizaciones consecutivas del mismo proyecto y evita registros genéricos redundantes cuando existe detalle. Navegación contextual a proyectos, tareas y commits; sin migraciones ni nuevas dependencias.

- Tablero Kanban: filtros compactos, encabezados alineados y menú de acciones por columna, selectores sin el acabado brillante nativo de Monterey, casillas planas y panel de commits que no ocupa espacio al cerrarse. Se conservan las acciones de columna, el arrastre y las alternativas de teclado.
- Preferencias locales de commits: Rust acepta las claves de apertura y ancho por UUID de proyecto existente, valida booleanos y anchos enteros de 260 a 560 px. El panel usa un solo control de apertura; la caché puede consultarse sin volver a sincronizar. Sin cambios de esquema ni dependencias.

- Corrección de empaquetado y comprobación TypeScript en macOS y Windows: el parser Mermaid usa un nombre distinto al componente visual, evitando colisiones de importación sin extensión en sistemas de archivos que ignoran mayúsculas. Prueba de regresión de rutas de módulos.

- Nueva identidad Formyx (antes DevFlow): logo original de hormiga, iconos nativos macOS/Windows, título de ventana, onboarding, barra lateral, Wiki, Acerca de y documentación. Paleta violeta por defecto en claro/oscuro; las preferencias guardadas conservan su valor.
- Se mantienen identificador Tauri, crate/binario Rust, rutas SQLite, Keychain/Credential Manager, Client ID de GitHub y formato de intercambio para proteger la continuidad de datos. Versión 1.0.0 sin cambios; empaquetado nativo pendiente.

- Estabilización: directorios de datos de macOS y Windows, detección de linaje de migración, bloqueo SQLite entre procesos y publicación recuperable de una copia verificada sin reemplazar bases independientes. Respaldo antes de actualizar esquemas existentes.
- OAuth: renovación serializada, persistencia de credenciales rotadas antes de nuevas peticiones, reintento de persistencia y desconexión con errores del almacén seguro visibles.
- Wiki: comprobación local de frescura sin escribir progreso; comprobación de SHA remoto por identidad GitHub cuando es posible, manteniendo caché offline.
- GitDiagram: verificación pública previa, aislamiento de resultados por identidad del repositorio, descarte de respuestas obsoletas y vista interactiva limitada a flowcharts seguros; código Mermaid original disponible. Exportación PNG local sin ampliar CSP.
- Carga diferida de Wiki/Architecture, alias Vite compatible con rutas Windows, actualizaciones dentro de versiones mayores existentes y CI de verificación. Resultados y límites en docs/ESTABILIZACION.md.

- Wiki: generación incremental por SHA-256 de contenido, reutilización de símbolos sin guardar texto fuente nuevo y estado local de obsolescencia; las fuentes GitHub se muestran como desconocidas si no se puede verificar su revisión remota. Parser Tree-sitter amplía declaraciones y firmas; las detecciones siguen siendo estáticas e incompletas.
- Architecture: grafo estructural local derivado de la Wiki cacheada y proveedores configurables. GitDiagram consulta mediante MCP diagramas públicos previamente generados, con consentimiento explícito y caché local; DeepWiki permanece no disponible porque no se encontró una API pública de consumo documentada.
- Proveedores de análisis: configuración global y por proyecto; resultados externos normalizados y consultables offline. La consulta GitDiagram solo transmite el identificador de un repositorio GitHub público vinculado, nunca código fuente ni credenciales; la revisión del artefacto externo no se verifica.
- DevFlow Wiki contextual por proyecto: análisis estático acotado de carpetas locales o repositorios GitHub vinculados en una revisión fijada, generaciones SQLite versionadas, progreso/cancelación, navegación, búsqueda, árbol y exportación Markdown offline. Detecciones de rutas, frameworks y arquitectura son heurísticas; no sustituye revisión manual ni ejecuta código analizado.
- Selectores más legibles en temas claro/oscuro, menú rápido con navegación de teclado y límites de viewport; catálogo de proyectos con vista persistente, lenguaje, actividad, tareas y estado de sincronización.
- Sincronización GitHub configurable (manual, al abrir o periódica), ETag por página para recursos, cola global serial, reintentos cancelables y estados persistentes; conserva caché/relaciones cuando recursos remotos dejan de estar disponibles. La validación real con GitHub y aceptación end-to-end siguen pendientes.
- Integración GitHub: consulta paginada de repositorios de la cuenta, filtros por texto/propietario/lenguaje/visibilidad e importación múltiple como proyectos locales con rama y commits iniciales; permite reintentar fallos y reconoce repositorios ya importados. Las incidencias y otros recursos siguen sincronizándose por separado.
- Almacenamiento persistente en carpetas DevFlow por plataforma, migración SQLite no destructiva con respaldo e integridad verificada, y restauración de sesión GitHub en segundo plano al iniciar.
- La migración de almacenamiento registra su finalización y permite inicios posteriores sin conflicto falso, conservando la base de origen.
- Sustitución del acceso principal por OAuth Device Flow de GitHub App, con almacenamiento seguro opcional y preservación de caché local. La validación real requiere App configurada y pruebas manuales.

## 1.0.0 — candidata de código fuente

- Conservación del esquema original y nueva migración de productividad.
- Operaciones CRUD reales, configuración persistente y asistente inicial.
- Kanban, filtros, etiquetas, responsables, dashboard y búsqueda global.
- Ciclos, hitos, roadmap, documentación Markdown por bloques y métricas.
- GitHub REST y GraphQL de lectura; caché, importación y actualización explícita de issues.
- Reglas locales por estado, copia/restauración y exportación/importación de espacios aislados.
- Interfaz principal en español e inglés, temas y acento configurables.
- Mejora integral de UI/UX: sistema visual claro/oscuro, tokens de estado y prioridad, barra lateral agrupada con badge de bandeja, modal de atajos de teclado, toast no intrusivo, editor Markdown en vista dividida, selector de colores, tablero Kanban con indicadores de arrastre y búsqueda global ampliada.
- Tableros dinámicos por proyecto con migración SQLite 003 respaldada, columnas personalizadas, movimientos persistentes y progreso por categoría semántica.
- Caché/sincronización manual de commits de GitHub, relaciones commit-tarea muchos-a-muchos, sugerencias locales y detalle de desarrollo vinculado.
- Workspace contextual por proyecto con rutas persistibles; panel lateral de commits con tamaño/visibilidad por proyecto, filtros, carga de páginas, cronología y vinculación por arrastre.
- DnD nativo reforzado con autodesplazamiento, cancelación Escape y alternativas accesibles para mover tarjetas/columnas; no se añadió biblioteca de arrastre.
- Pruebas SQL adicionales, pruebas de integración Rust y Vitest; documentación y scripts.
- Sin compilación nativa certificada, lockfiles resueltos ni instaladores.

## Propuesta 1.1.0 (no publicada)

- Candidato de alcance: Wiki y grafo Architecture local derivado de su generación cacheada. La versión no implica aceptación ni fecha de entrega.

## 0.1.0 — etapas 01 y 02

- Fundamentos Rust/Tauri/React, interfaz inicial, base SQLite, repositorios, migración 001 y pruebas SQL.
