# Verificación de la entrega 1.0.0

## Integración MCP (migración 013)

- Servidor STDIO por proyecto, permisos locales/remotos y escritura directa explícita; aprobación opcional, idempotencia de escritura, validación de proyecto y estado en la misma transacción de edición y auditoría. No accede al token GitHub ni ejecuta comandos de código.
- Migración 013: amplía las acciones MCP con `create_cycle`, `update_cycle` y `set_task_cycle`, conserva propuestas y trazas existentes, añade `updated_at` a `cycles` con triggers y permite `task_id` NULL en `mcp_trace` solo para `create_cycle`/`update_cycle`. La creación/edición de ciclos y la asignación o retirada de tareas es transaccional, con idempotencia, permisos y auditoría.
- Adaptador HTTPS con Bearer, sesiones y TLS; no se ha desplegado un servidor ni se han conectado cuentas de IA. Para ChatGPT web, se documenta el túnel oficial autenticado.
- Formato colaborativo 4 conserva versiones 1/2/3 y añade metadatos mínimos de trazabilidad; los vínculos nativos, caché GitHub, permisos, propuestas y evidencias permanecen locales. Todos los colaboradores deben actualizar antes de sincronizar.
- Verificación de esta entrega: `npm run check`, `npm run test` (40), `npm run build:web`, `cargo test --locked` (78 correctas, 1 ignorada), `python3 -m unittest discover -s tests -q` (48, incluidas 5 de migración y 1 de HTTPS con STDIO simulado) y `git diff --check` correctos. Sin advertencia de tamaño del bundle: React, Markdown e iconos se separan en chunks (máximo 217,17 kB). `npm audit` sin vulnerabilidades tras actualizar Vite 8.4, Vitest 5.1, React Router 7.18, React Markdown 10.1 y ESLint 10.17 (Node.js 22.12+). `npm run build -- --target x86_64-apple-darwin --bundles app,dmg` generó el binario y los paquetes `Formyx.app` y `Formyx_1.0.0_x64.dmg` tras limpiar cachés de `target` con rutas absolutas de la ubicación anterior. Vista «Ver» de tarea y Markdown GFM comprobados en WKWebView nativo de macOS 12.7.6 con `mdast-util-gfm-autolink-literal` 2.0.0 (sin lookbehind); la prueba nativa se repitió tras actualizar las dependencias.
- Pruebas nativas y SQL ejecutadas en este entorno; quedan pendientes las sesiones reales con clientes MCP, la sincronización GitHub real y la validación en Windows. No se ha publicado el código.
- Guía y límites: [MCP.md](MCP.md).


**Historial de verificaciones:** las cifras y limitaciones de este documento corresponden a revisiones anteriores. Para la evidencia de esta estabilización y los límites vigentes, consultar [ESTABILIZACION.md](ESTABILIZACION.md).

## Ítems de trabajo y criterios de aceptación

- La migración 011 añade únicamente la clasificación al checklist existente; los datos previos conservan ID, título, estado y posición, y se respaldan antes de migrar una base existente. El editor persiste la tarea, etiquetas e ítems en una transacción. Un cambio concurrente del checklist impide guardar el borrador obsoleto. Las tareas sin elementos no muestran un porcentaje ficticio.
- El porcentaje es elementos marcados / total de ambos grupos, con igual peso y 100 % solo si todos están marcados. No modifica la columna Kanban ni la métrica de tareas finalizadas de proyecto.
- Las copias de proyecto, exportación de espacios (formato 2, admite importar formato 1) y sincronización privada (formato 3, lectura compatible con 1/2) conservan la clasificación y los estados. El historial local registra altas, modificaciones y bajas; el historial compartido utiliza las diferencias de los registros. Todos los colaboradores deben actualizarse antes de sincronizar.
- Verificaciones: TypeScript/ESLint, 40 pruebas Vitest (incluido el control de colisiones de rutas entre mayúsculas y minúsculas) y 42 pruebas SQLite/Python; build web correcta. Se añaden pruebas Rust para guardar, rechazar ediciones obsoletas, conservar datos al copiar/exportar y normalizar formatos compartidos, pero Cargo no está disponible en este entorno. Pendientes compilación y ejecución nativas y prueba real de sincronización con GitHub.

## Icono de Formyx con esquinas redondeadas

- Se verificaron los tamaños PNG, las diez representaciones ICNS (16–1024 px), seis tamaños ICO (16–256 px), transparencia exterior, centrado e igualdad del favicon con el PNG de 32 px.
- `npm run check`, `npm run test` (35 pruebas), `npm run build:web` y `python3 -m unittest discover -s tests -q` (39 pruebas): correctos. El aviso previo de tamaño del bundle permanece.
- No se modificaron Rust, esquema, dependencias, configuración Tauri ni identificador; no hay toolchain Rust en este entorno. La apariencia en el Dock, Finder, Explorador y barra de tareas debe validarse tras empaquetar e instalar en las plataformas de destino.

## Encabezado y progreso de proyecto

- Encabezado compartido en vistas contextuales y rutas anteriores de proyecto. Iconos SVG con alternativa segura para valores no válidos; la marca utiliza el PNG existente de los iconos Tauri, empaquetado por Vite y conservando la relación de aspecto.
- Progreso: categorías semánticas de columnas no archivadas, estado guardado como respaldo, exclusión de tareas archivadas/canceladas, y distinción entre falta de tareas, 0 % y finalización. El cálculo de la interfaz no presenta 100 % si una tarea válida sigue pendiente.
- `npm run check`, `npm run test` (35 pruebas), `npm run build:web`, `python3 -m unittest discover -s tests -q` (39 pruebas): correctos. Las pruebas nuevas comprueban iconos, contraste, metadatos, aislamiento y casos de progreso.
- Sin cambios Rust, esquema SQLite, permisos ni dependencias. Toolchain Rust no disponible; pendiente verificar la geometría real y la actualización del progreso al mover tareas en WKWebView de Monterey y WebView2 de Windows.

## Corrección de navegación Wiki y Arquitectura

- La barra lateral apuntaba a `/wiki` y `/architecture` sin coincidencia de rutas: el comodín renderizaba Inicio. Se registran los alias, que redirigen al proyecto activo, y se conservan las rutas contextuales. Cambiar proyecto dentro de una vista contextual cambia también su ruta; sin proyecto se muestra una selección explícita.
- Wiki identifica correctamente la fuente, permite buscar y seleccionar referencias de archivos/símbolos, y usa desplazamiento interno para el índice sin reemplazar el hash. Arquitectura separa el grafo local del proveedor externo y guía a Wiki cuando falta la generación. El lienzo incluye todas las posiciones renderizadas (límite de 300 nodos); los detalles se basan solo en evidencia estructural registrada.
- `npm run check`, `npm run test` (27 pruebas, incluidas cuatro de rutas/renderizado y dos de dimensiones del grafo), `npm run build:web` y `python3 tests/test_product_schema.py -v` (24): correctos. Permanece el aviso de tamaño del bundle principal.
- No se ejecutó Rust (toolchain no disponible; no hubo cambios Rust), ni análisis real de un repositorio, ni exportación/visualización en WKWebView o WebView2. DeepWiki sigue no disponible y GitDiagram conserva su alcance y consentimiento documentados.

## Mejora del inicio e historial de actividad

- `npm run check`, `npm run test` (21 pruebas, incluidas 4 de normalización de actividad y una de renderizado del inicio), `npm run build:web` y `python3 tests/test_product_schema.py -v` (24 pruebas): correctos. Vite mantiene el aviso del tamaño del bundle principal.
- El historial combina las filas ya presentes en la instantánea de SQLite; se aísla por espacio de trabajo, no requiere red ni cambia el esquema. Las actualizaciones consecutivas se agrupan solo en la presentación y los eventos detallados sustituyen registros genéricos correlacionados por tarea, tipo y proximidad temporal. Los commits se ordenan por su fecha remota registrada, no por la fecha de sincronización.
- Los logs antiguos no conservan nombres históricos de entidades eliminadas ni los campos exactos cambiados; se indica que el registro no está disponible cuando no puede resolverse y no se inventan detalles. Las acciones de tareas que disponen de un resumen persistido muestran ese texto original.
- No se ejecutó Rust (toolchain no disponible; sin cambios a Rust en esta revisión), ni la validación visual nativa en Monterey/Windows; la prueba de React verifica el contenido renderizado, no la geometría en WebView. Comprobar manualmente tarjetas con textos largos, diferentes anchos de ventana, cambio de tema, filtros y navegación desde el historial.

## Corrección de tablero y panel de commits

- `npm run check`, `npm run test` (16 pruebas), `npm run build:web` y `python3 tests/test_product_schema.py -v` (24 pruebas): correctos en este entorno; permanece el aviso de tamaño del bundle.
- Se añadió una prueba Rust de persistencia, validación y separación por proyecto. No pudo ejecutarse `cargo test --locked` porque no hay toolchain Rust disponible.
- Pendiente validar visualmente en macOS Monterey/WKWebView y Windows/WebView2. Intento de prueba Chromium local bloqueado por ausencia del ejecutable del navegador. El selector conserva opciones nativas por accesibilidad; la apariencia del menú abierto depende del sistema.
- Prueba manual de destino: abrir/cerrar commits de dos proyectos, cambiar ancho con arrastre o flechas, reiniciar, comprobar que cada proyecto conserva su preferencia, los commits cacheados siguen visibles sin conexión y el tablero recupera su ancho cuando se cierra el panel. Comprobar filtros, menú de columna, arrastre y controles en ambos temas.

## Matriz de evidencia de seis etapas

| Etapa/área | Evidencia inspeccionada | Límite / aceptación pendiente |
|---|---|---|
| Fundamentos y persistencia | Documentación de entrega y resultados anteriores | No se repitieron aquí; no equivalen a instalación limpia |
| UI y dominio | Código/documentación de alcance | Sin aceptación visual, teclado ni recorrido nativo independiente |
| Integraciones GitHub | Descripción de código y documentación | No se probaron solicitudes reales, OAuth ni repos privados en esta auditoría |
| Wiki | Implementación descrita y resultados automatizados previos | Heurística; sin WebView, red real/cancelación de producción ni semántica completa |
| Architecture | `src-tauri/src/architecture.rs`, `src/features/product/Architecture.tsx` | `static-tree-v2`: grafo estructural determinista con evidencia/confianza y caché por generación Wiki. UI jerárquica acotada y protección contra respuestas de proyecto obsoletas. Sin validación visual/Tauri nativa |
| Distribución/plataformas | Requisitos y scripts documentados | No se afirma prueba nativa, Monterey, Windows, ARM, empaquetado ni firma |

### Resultados de la actualización anterior de Architecture

- `npm run check` — correcto, TypeScript y ESLint.
- `npm run test` — correcto: 9 pruebas Vitest.
- `npm run build:web` — correcto: 1846 módulos; bundle JavaScript 540,94 kB, aviso por superar 500 kB.
- `python3 tests/test_product_schema.py -v` — correcto: 24 pruebas.
- `cargo test --locked --lib architecture::tests` — correcto: 2 pruebas de grafo/exportación Mermaid.
- `cargo test --locked` — correcto: 39 pruebas en 5 suites.
- `rustfmt --edition 2021 --check src-tauri/src/architecture.rs` — correcto.
- `git diff --check` — correcto.

Architecture lee la generación Wiki activa; `architecture_get` consulta caché por proyecto/revisión/id de generación/engine y `architecture_generate` fuerza regeneración. `static-tree-v2` produce nodos estructurales de proyecto, directorio, archivo, lenguaje y símbolo; claves deterministas deduplican nodos y aristas y cada arista estructural incluye evidencia y confianza. La UI ignora respuestas antiguas al cambiar de proyecto, limita el dibujo a 300 nodos visibles, dispone nodos en niveles jerárquicos y ofrece búsqueda, filtro por tipo, selección, zoom/desplazamiento, pantalla completa y exportación Mermaid/SVG/PNG. La consulta externa GitDiagram se describe a continuación.

## Resultados ejecutados

En el entorno de desarrollo actual:

- `npm run check` — correcto (TypeScript y ESLint).
- `npm run test` — correcto: 9 pruebas Vitest.
- `npm run build:web` — correcto: Vite transformó 1845 módulos; aviso de chunk JavaScript de 529,52 kB.
- `python3 tests/test_product_schema.py -v` — correcto: 24 pruebas, incluidas migración/respaldo, identidad GitHub, aislamiento y relaciones commit-tarea.
- `cargo check --locked` — correcto desde `src-tauri`; queda un aviso por el campo `Run.files` sin uso.
- `cargo test --locked` — correcto: 30 pruebas en 5 suites.
- `cargo test --locked --lib wiki::tests` — correcto: 11 pruebas de Wiki, incluidas conservación de generación activa si falla la publicación, retención configurable y protección de la generación activa y su caché de Arquitectura.
- `git diff --check` — correcto.

## Architecture (alcance y límites)

El grafo usa únicamente la generación Wiki activa, sin volver a leer ni enviar el código fuente. Representa pertenencia estructural de directorios, archivos, lenguaje y símbolos según el índice Wiki; la evidencia/confianza se refiere a esas relaciones estructurales, no a resolución semántica. Imports, exports, llamadas, componentes, herencia/interfaces, comunicación frontend-backend, comandos Tauri, rutas/controladores, servicios/repositorios, relaciones de bases de datos y servicios externos no están implementados como relaciones o diagramas inferidos. Los flujos de datos tampoco se deducen. La caché se separa por proyecto, revisión, id de generación Wiki y versión del motor, y se poda junto con las generaciones Wiki antiguas según la política de retención descrita a continuación. Si no existe Wiki activa, se solicita generarla primero.

### Retención de generaciones Wiki y Arquitectura

La clave `analysis_retention_generations` de `app_settings` (editable en **Configuración → Almacenamiento y copias**; entero de 1 a 100, predeterminado 10) define cuántas generaciones Wiki se conservan por proyecto, incluida la generación activa. Al publicar una nueva generación —y al aplicar una Wiki compartida por colaboración— la poda se ejecuta dentro de la misma transacción: conserva siempre la generación activa (aunque no sea la más reciente) y las inactivas más recientes hasta completar el límite; elimina las demás generaciones Wiki y las filas de `architecture_generations` asociadas a ellas o que hayan quedado huérfanas. Si la publicación o la poda falla, la transacción se revierte y se conserva la generación activa anterior. La fila de caché de Arquitectura de la generación activa nunca se elimina. Un valor ausente, inválido o fuera de rango usa el límite predeterminado.

La UI dispone organización jerárquica sencilla (no Dagre/ELK), lista y límite de 300 nodos visibles, búsqueda, filtro de nodos, selección, zoom/desplazamiento, fullscreen y exportaciones Mermaid/SVG/PNG. PNG clona SVG, sustituye algunos colores variables y limita canvas a 4096 px/16 MP; las exportaciones no tienen validación automatizada integral ni prueba en WebView nativo. No se implementan agrupación plegable, minimapa, enfoque/resaltado de dependencias, filtro de aristas, diagramas alternativos ni navegación completa por teclado. Persisten pendientes pruebas específicas de aislamiento/cache y cambio rápido de proyecto, además de uso con WebView real y validación manual de accesibilidad/interacción.

## Proveedores de análisis externo

El proveedor local es el predeterminado, no envía datos y mantiene disponible el grafo estructural offline. Los ajustes permiten una selección global y una sustitución por proyecto. GitDiagram se consulta solo por acción explícita y consentimiento que nombra el repositorio público vinculado (`owner/repo`); DevFlow envía únicamente ese identificador al endpoint MCP fijo `https://gitdiagram.com/mcp`, no envía código fuente ni token de GitHub. La integración usa Streamable HTTP de MCP (inicialización, notificación `initialized`, JSON/SSE y sesión opcional), acepta solo la herramienta documentada `get_repository_diagram` y no raspa HTML. El artefacto aceptado se normaliza y conserva localmente (último por proyecto/proveedor) para consulta offline; la revisión remota no se verifica y se registra como desconocida. Un resultado ausente o HTTP 429 se comunica sin cambiar silenciosamente al proveedor local; los diagramas Mermaid remotos se muestran como texto, nunca se ejecutan.

GitDiagram publica su código bajo MIT: [repositorio](https://github.com/ahmedkhaleel2004/gitdiagram), [servidor MCP](https://github.com/ahmedkhaleel2004/gitdiagram/blob/main/src/server/mcp/server.ts) y [transporte MCP 2025-03-26](https://modelcontextprotocol.io/specification/2025-03-26/basic/transports). La interfaz consultada es de solo lectura y devuelve diagramas públicos previamente generados; no genera uno nuevo por MCP. El servicio tiene límites/rate limits sin cuota garantizada documentada. No se confirmó una garantía de privacidad o retención del servicio, por lo que la consulta solo se ofrece con consentimiento; no se envían repositorios privados ni credenciales.

DeepWiki-Open también declara MIT ([repositorio oficial](https://github.com/AsyncFuncAI/deepwiki-open)), pero su documentación describe una aplicación/autohospedaje y no una API de consumo pública/MCP estable soportada. Por eso aparece como no disponible y no se incluye un adaptador ficticio, campo de URL ni infraestructura autoinstalada. Ninguno de los dos proyectos ofrece en las fuentes revisadas una matriz oficial de compatibilidad nativa macOS 12/Windows 10; DevFlow no afirma esa compatibilidad sin pruebas de destino.

Prueba de integración reproducible contra el endpoint oficial (solo usa el repositorio público de muestra `fastapi/fastapi`; no usa datos de un proyecto DevFlow):

```sh
DEVFLOW_GITDIAGRAM_LIVE_TEST=1 cargo test --locked --lib live_gitdiagram_public_fastapi_sample_has_mermaid -- --ignored --nocapture
```

La prueba está ignorada por defecto para mantener la suite offline. Las limitaciones de cuota, privacidad/retención del servicio y compatibilidad nativa siguen sin verificación independiente.

### Verificación de proveedores

- `npm run check` — correcto, TypeScript y ESLint sin errores ni advertencias.
- `npm run test` — correcto: 9 pruebas Vitest.
- `npm run build:web` — correcto: 1846 módulos; chunk JavaScript 548,31 kB, aviso por superar 500 kB.
- `python3 tests/test_product_schema.py -v` — correcto: 24 pruebas.
- `cargo test --locked --lib analysis_providers` — correcto: 15 pruebas; 1 prueba live ignorada por defecto.
- `cargo test --locked` — correcto: 54 pruebas; 1 ignorada.
- `DEVFLOW_GITDIAGRAM_LIVE_TEST=1 cargo test --locked --lib live_gitdiagram_public_fastapi_sample_has_mermaid -- --ignored --nocapture` — correcto: 1 prueba live contra el repositorio público de muestra `fastapi/fastapi`, con normalización por el cliente de producción.
- `rustfmt --edition 2021 --check src-tauri/src/analysis_providers.rs` y `git diff --check` — correctos.

## Wiki (validación limitada)

La implementación incluye migraciones de esquema 005/006, selector nativo local, lectura autenticada de repositorios vinculados a una revisión GitHub fijada, análisis Tree-sitter acotado, estado/progreso por proyecto, cancelación y publicación transaccional de generaciones. La vista contextual permite elegir fuente local o GitHub vinculado, buscar, navegar archivos/símbolos, consultar Markdown guardado offline y exportarlo.

El análisis de manifiestos, frameworks, rutas, entradas, comandos Tauri y SQL es parcial/heurístico; los hallazgos se presentan como detecciones o inferencias con limitaciones. No se ha verificado la compatibilidad MSRV/ABI de todas las gramáticas Tree-sitter con Rust 1.77.2 ni ejecutado la integración Wiki dentro de un WebView Tauri. La validación anterior no prueba llamadas GitHub reales, cancelación de red en producción ni fidelidad semántica completa. No se debe tratar esta implementación como aceptación completa.

### Incrementalidad y frescura en desarrollo

Las generaciones nuevas guardan SHA-256 por contenido y revisión local determinista; se reutilizan símbolos por ruta y hash si coincide la versión del analizador. El árbol activo se reemplaza en transacción y el texto fuente no se incluye en generaciones nuevas. La frescura local vuelve a recorrer la carpeta seleccionada; GitHub se informa como desconocido porque no se consulta el SHA actual de la rama. Cambiar de carpeta local marca desactualizada. El parser enumera declaraciones/signaturas disponibles para las gramáticas instaladas, no resuelve llamadas/imports dinámicos ni equivale a un compilador. No hay aún reporte explícito de altas/modificaciones/bajas/renombres, límites configurables, navegador de contenido fuente on-demand ni fixture de respuestas GitHub para la API de contenidos que usa Wiki (los fixtures REST de sincronización de FORMY 008 no cubren Wiki).

## Cambios de almacenamiento (pendientes de repetir en esta revisión)

- La ruta de producción ahora se elige explícitamente por plataforma; probar en macOS `~/Library/Application Support/DevFlow/` y Windows `%LOCALAPPDATA%\DevFlow\`.
- La primera migración desde el directorio anterior conserva origen y respaldo, verifica integridad y rechaza conflicto si ya existe la base nueva.
- `cargo test --locked --lib storage_tests` — correcto (1 prueba de copia, verificación, conservación del origen y conflicto).
- `cargo test --locked --test storage` — correcto (3 pruebas).
- `cargo check --locked` — correcto. Aún falta validación nativa en Windows/Monterey y cobertura de selección de rutas por plataforma.

### Auditoría de seguimiento

Se añadió un registro persistente JSON al finalizar la copia de legado, con fecha, origen, destino, resultados de integridad y recuento de proyectos. Si el registro identifica el mismo origen, los siguientes arranques aceptan ambas bases sin sobrescribir ni eliminar el origen; la rutina de copia, por sí sola, mantiene el rechazo a un destino previo. Se registra una intención para reintentar si el proceso se interrumpe y sólo se aparta un destino si está dañado, sin borrarlo. Validación: `cargo test --locked --lib database::storage_tests` (1 prueba) y `cargo test --locked` (31 pruebas). El mecanismo no ofrece coordinación entre procesos durante copia inicial; comprobar también inicio simultáneo en plataforma nativa antes de distribuir.

No se ejecutó la app en un WebView nativo. Por ello las rutas visuales, interacción real de puntero/teclado, arrastre entre panel y tarjetas, persistencia al reiniciar y operación offline deben validarse manualmente en Tauri con una base de prueba. Tampoco se probaron credenciales ni solicitudes reales a GitHub, compilación nativa Monterey Intel/Apple Silicon, cargo-xwin, Windows, firma o empaquetado.

## Lista de aceptación para el equipo de destino

La implementación incluye estado por proyecto/recurso, ETag por página, paginación con cabecera `Link` (respaldo de 100 elementos) hasta 100 páginas por categoría, reintentos limitados con espera cancelable, modos manual/al abrir/periódico, cola global serial y preservación aditiva de caché. La cobertura sintética de FORMY 008 valida paginación, ETag/304, errores/rate limit y conservación de caché sin red; esto describe el código y los fixtures, no una aceptación: falta probar con GitHub real la sincronización incremental, modos automáticos, reintentos, cancelación durante solicitudes y conservación offline ante fallos.

1. Repetir las comprobaciones anteriores en el equipo destino y ejecutar `cargo fmt --all -- --check` desde `src-tauri`.
2. Ejecutar `npm run dev` con una base de prueba. Verificar onboarding, preferencias tras reinicio, dos espacios aislados, proyecto activo y acceso a IDs archivados/ajenos, Kanban (arrastre, cancelación Escape, autodesplazamiento y alternativas de teclado), panel de commits (ancho/visibilidad por proyecto), vínculo/desvínculo y cache offline. Revisar selectores de proyecto/espacio, filtros y edición en temas claro/oscuro; probar teclado y menús contextuales cerca de los bordes y con ventanas estrechas. Confirmar que la vista de proyectos conserva cuadrícula/lista y muestra actividad, tareas, lenguaje y estado de sincronización.
3. Verificar respaldo, restauración preventiva, importación de paquete como copia, rollback ante paquete inválido y migración desde etapa 02. Usar datos de prueba y cerrar otras instancias.
4. Probar GitHub público sin token y privado con token de solo lectura: errores, rate limits, 304/ETag por página, paginación de cada categoría, repositorio renombrado/transferido, force-push, eliminación remota y conservación de caché/tareas/documentos. Verificar listado paginado de repositorios, filtros/selección múltiple, importación de varios y reintento de errores; comprobar que repositorios ya importados no se duplican y que los proyectos nuevos pertenecen al espacio de trabajo activo sin alterar tableros o tareas existentes. Probar modos manual, al abrir y periódico mientras la app permanece abierta; cancelar sincronizaciones durante la red y comprobar caché offline ante fallos. Comprobar desconexión y no persistencia del token.
5. Compilar y probar app/DMG en Monterey Intel, Apple Silicon y NSIS/WebView2 en Windows 10/11. Probar arranque desde una instalación limpia sin Node/Rust. Ejecutar auditorías de dependencias y revisar firma/notarización antes de producción.

La etiqueta de versión 1.0.0 corresponde al alcance de la candidata, no a una certificación de estabilidad. Véanse las limitaciones detalladas en README y ROADMAP.

## Invitados del repositorio original (migración 014)

Configuración del proyecto → Invitados del repositorio consulta en solo lectura los colaboradores del repositorio GitHub vinculado, migra sus permisos a roles locales y materiales como miembros del espacio para asignar tareas, con historial local. Ver `docs/TEAM_SYNC.md`.

Comprobaciones ejecutadas en este entorno:

- `cargo test --locked` (desde `src-tauri`) — correcto: 70 pruebas de librería, 9 de integración `product` y 3 de `storage`; 1 prueba ignorada por defecto (82 correctas en total), incluidas las pruebas de `guests.rs` sobre sincronización, historial, adopción de miembros, asignación de tareas y ámbito.
- `python3 -m unittest discover -s tests -q` — correcto: 53 pruebas, incluida `tests/test_guests_schema.py` (migración 014, conservación de miembros/tareas, unicidad, ámbito, triggers y cascadas).
- `npm run check` — correcto, TypeScript y ESLint sin errores.
- `npm run test` — correcto: 41 pruebas Vitest en 11 archivos, incluida la renderización de `ProjectGuests`.
- `npm run build:web` — correcto: 1852 módulos transformados; paquete principal de 224,20 kB.
- `git diff --check` — correcto.

No se ejecutaron llamadas reales a la API de GitHub para invitados ni pruebas en un WebView Tauri nativo. La migración 014 se aplicará con respaldo automático al abrir la aplicación sobre una base en esquema 13.

## FORMY 013: paginación y consultas agregadas para bases grandes (migración 015)

La migración 015 añade únicamente índices aditivos para tareas, actividad, historial y commits; no transforma datos. La instantánea `snapshot` queda acotada a las 500 tareas actualizadas más recientemente (devueltas en orden de tablero), 500 actividades de tareas, 500 registros de actividad y 1000 commits. Los comandos nuevos son `tasks_page_cmd` (página predeterminada de 50), `activity_page_cmd` (20) y `metrics_cmd` (agregados por proyecto, estado, prioridad, asignación, serie diaria, vencimientos, semana, ciclos e hitos). Tareas y Actividad cargan más páginas bajo demanda; inicio, proyectos, ciclos, roadmap y analítica consumen las métricas agregadas. `tests/test_large_dataset_schema.py` aplica 001–014, inserta datos, aplica 015 y comprueba los ocho índices y la conservación de filas.

Medición local reproducible con `cargo test --locked --lib paging::tests::bench_snapshot_before -- --ignored --nocapture` y `...::bench_snapshot_after...` (tres ejecuciones consecutivas por variante, mediana; compilación debug en macOS Monterey Intel). El fixture temporal contiene 3000 tareas, 3000 actividades de tareas, 2000 registros de actividad y 1000 commits. La variante «antes» elimina los índices 015 y lee tablas completas con las consultas anteriores; «después» aplica 015 y usa la instantánea acotada. El tiempo mide la llamada a `snapshot`/consulta, los bytes son el JSON serializado y la RSS es el proceso de prueba después de serializar (`ps -o rss=`), sin WebView ni interfaz.

| Medición | Antes (mediana) | Después (mediana) | Cambio |
| --- | ---: | ---: | ---: |
| Instantánea JSON | 2 557 531 bytes | 883 545 bytes | -65,45 % |
| Tiempo de instantánea | 111,89 ms | 81,83 ms | -26,87 % |
| RSS del proceso | 30 824 KB | 21 344 KB | -30,76 % |
| `tasks_page` (50 de 3000) | — | 4,57 ms | — |
| `activity_page` (20 de 6000 eventos) | — | 44,69 ms | — |
| `metrics` (1 proyecto) | — | 38,74 ms | — |

Comprobaciones ejecutadas en este entorno:

- `npm run check` — correcto (TypeScript y ESLint sin errores ni advertencias).
- `npm run test` — correcto: 41 pruebas Vitest en 11 archivos.
- `npm run build:web` — correcto: 1852 módulos transformados.
- `cargo test --locked` — correcto: 85 pruebas superadas y 3 ignoradas (incluidas las dos mediciones ignoradas por defecto) en 5 suites.
- `python3 -m unittest discover -s tests -q` — correcto: 55 pruebas, incluida `tests/test_large_dataset_schema.py`.
- `git diff --check` — correcto.

Limitaciones: las mediciones son sintéticas y locales; no se probó el WebView/Tauri nativo, Windows, otros equipos de destino ni una base real con años de historial. La instantánea acotada prioriza las tareas actualizadas recientemente; las vistas que necesiten el conjunto completo deben usar métricas agregadas o paginación. Permanecen pendientes la validación visual/teclado de listas largas y la medición en destino.

## FORMY 012: auditoría de accesibilidad y navegación por teclado

Revisión estática de las vistas principales, el editor de tareas y entidades, la vista de tarea, la paleta rápida, los diálogos de confirmación y atajos, el panel MCP, el editor Markdown, las listas y los tokens de los temas claro y oscuro.

### Problemas encontrados y correcciones

- **Foco en diálogos:** los modales de confirmar borrado y atajos no atrapaban `Tab` ni devolvían el foco al control que los abrió; el editor de entidad solo atrapaba botones, entradas, áreas de texto y selectores; el alta de proyecto y la vista de tarea no atrapaban `Tab`. Se añadió `useDialogFocus` en `src/features/product/focus.ts`: captura el elemento activo previo y el foco inicial (`data-autofocus`, selector del primer campo o primer control visible), encierra `Tab` y `Mayús+Tab` en los elementos enfocables visibles, cierra con Escape usando el callback más reciente (respeta `saving`/`busy`) y restaura el foco al origen si sigue conectado. Se aplicó a confirmación, atajos, alta de proyecto, editor de entidad y vista de tarea.
- **Paleta rápida y menús:** al abrirla con teclado desde el botón, las flechas, Inicio/Fin y Escape navegan los `menuitem`; si ya estaba abierta con ratón, pulsar flecha enfoca el primer/último elemento en lugar de quedar en el disparador. El menú usa `aria-label` y oculta la etiqueta visual decorativa; al elegir una acción o abrir «Ver»/«Editar» desde el menú de tarjeta se enfoca el disparador superviviente para que el modal restaure allí el foco.
- **Roles y etiquetas:** las pestañas del editor Markdown usan `role="tab"`, `aria-controls`/`aria-selected`, `tabIndex` móvil (solo la activa es tabulable) y navegación con flechas/Inicio/Fin, con `role="tabpanel"` asociado. Los ítems y criterios de tarea tienen etiquetas numeradas únicas por grupo y botones iconográficos con `aria-hidden` en el icono. La confirmación destructiva referencia su descripción con `aria-describedby`. El historial de propuestas MCP expone `aria-expanded`/`aria-controls`.
- **Anuncios dinámicos:** todos los elementos con `role="alert"` o `role="status"` en `src` llevan ahora `aria-live` explícito; las alertas usan `assertive` y `aria-atomic="true"`, los estados usan `polite`. El toast, los errores iniciales y de onboarding, la línea de proceso y el aviso de copiado del panel MCP se anuncian sin depender de que el lector infiera el rol.
- **Contraste y foco visible:** en tema claro el aviso `--warning` sobre fondo suave daba 4,39:1; se oscureció a `#a34b08` (5,09:1 sobre el fondo suave y 5,89:1 sobre panel). En oscuro, el botón destructivo sólido usaba texto blanco sobre `#f87171` (2,77:1); se añadió `--danger-foreground` oscuro `#18151e`, que sube a 6,52:1. El `input:focus` posterior anulaba el `outline` de la regla genérica `:focus-visible`; se restauró un contorno de 2 px del acento con desplazamiento de 2 px. La búsqueda global y el panel del editor Markdown tienen foco visible propio, y los elementos del menú rápido muestran cambio de fondo con `:focus-visible`.

### Contraste medido (WCAG 2.x, luminancia relativa)

Los valores se calcularon sobre los tokens CSS declarados y, en fondos suaves, mezclando el color con el panel del tema. Los colores personalizados de proyecto y los fondos de imágenes no se incluyen.

| Comprobación | Tema claro | Tema oscuro |
| --- | ---: | ---: |
| Texto principal / panel | 17,41:1 | 14,96:1 |
| Texto atenuado mínimo (panel, fondo, sutil, barra lateral, hover) | 5,15:1 | 5,14:1 |
| Foco `--accent` mínimo (panel, fondo, sutil, barra lateral, hover) | 6,34:1 | 4,85:1 |
| Acento / texto sobre acento | 7,79:1 | 6,17:1 |
| Aviso sobre panel / fondo suave | 5,89:1 / 5,09:1 | 10,32:1 / 7,64:1 |
| Peligro sobre panel / fondo suave | 6,06:1 / 5,18:1 | 6,23:1 / 5,09:1 |
| Éxito sobre panel / fondo suave | 5,43:1 / 4,75:1 | 9,89:1 / 7,60:1 |
| Texto de botón destructivo sólido | 6,06:1 | 6,52:1 |
| Peor estado/prioridad codificado (testing / high) | 4,86:1 / 4,54:1 | 6,99:1 / 5,96:1 |

El anillo de foco de 2 px supera 3:1 en todos los fondos medidos (mínimo 6,34:1 claro y 4,85:1 oscuro); los textos de estado y prioridad superan 4,5:1. El token `--border` es decorativo y no se usa como único indicador de estado.

### Comprobaciones ejecutadas

- `npm run check` — correcto: TypeScript y ESLint sin errores ni advertencias.
- `npm run test` — correcto: 45 pruebas Vitest en 12 archivos, incluidas las pruebas nuevas de navegación cíclica del foco (`src/features/product/focus.test.ts`) y las pruebas de renderizado estático existentes.
- `npm run build:web` — correcto: 1853 módulos transformados; paquete principal de 231,70 kB (63,73 kB gzip).
- `cargo test --locked` (desde `src-tauri`) — correcto: 85 pruebas superadas y 3 ignoradas en 5 suites; sin cambios de Rust en esta tarea.
- `python3 -m unittest discover -s tests -q` — correcto: 55 pruebas.
- `git diff --check` — correcto.

### Límites

No hubo ejecución en un WebView/Tauri nativo, lector de pantalla, Windows ni otro equipo de destino; no se realizó prueba manual de recorrido completo con teclado. Las pruebas automatizadas cubren la lógica pura de índices de foco y el marcado renderizado estático, pero no existe un entorno DOM/navegador en Vitest para simular eventos de foco reales ni capturar el orden de tabulación. La revisión de contraste cubre los pares de tokens y estados enumerados, no combinaciones arbitrarias de color de proyecto, opacidades ni imágenes. No se auditaron animaciones/reducción de movimiento, zoom del sistema ni todos los flujos de todos los módulos secundarios. Este informe no constituye certificación WCAG.

## FORMY 008: fixtures locales de respuestas GitHub

Se añadieron cuatro fixtures JSON sintéticos en `src-tauri/tests/fixtures/github/`: `issues.json`, `pull-requests.json`, `commits.json` y `branches.json`. Cada archivo describe dos páginas con `status`, `headers.etag`, `headers.link` (`rel="next"` en la primera y `rel="prev"` en la segunda) y `body`; el fixture de issues incluye un elemento con `pull_request` en `/issues` para comprobar que no se cachea como issue. Son respuestas mínimas construidas a mano, no grabaciones de red, y no contienen tokens ni credenciales. No cubren releases, milestones, runs, repositorios/perfil, colaboradores, Projects v2 ni Wiki.

Pruebas añadidas en `src-tauri/src/github.rs`:

- `github_fixtures_parse_paginated_resources_and_keep_cache_on_304`: recorre las dos páginas de cada fixture con los helpers de producción, comprueba que `Link` determine el fin de página, guarda ítems y ETag en `github_sync_state`, valida el commit con `parse_commit_value`, y aplica un 304 verificando que `last_status` pasa a `not_modified`, se conserva el ETag y ninguna fila de `github_cache` cambia.
- `github_fixture_errors_and_rate_limits_preserve_cached_data`: simula 403 con límite agotado, 429 con `Retry-After` y 500; comprueba los códigos `rate_limit`/`github`, que el estado conserva el ETag previo y `last_synced_at`, y que las filas cacheadas permanecen intactas. También verifica los mapeos 401/403/404.
- `github_category_limit_stops_items_and_not_modified_pages`: valida el corte en 100 páginas para páginas con más datos y para 304, y que el estado parcial conserve el ETag.
- Las pruebas no llaman a `reqwest` ni requieren sesión, token o conexión; solo leen los fixtures y usan SQLite temporal.

Para que la paginación sea comprobable sin red, el cliente ahora interpreta `Link` con `rel="next"` y conserva el respaldo anterior de 100 elementos si la cabecera falta; el límite de 100 páginas también se aplica a respuestas 304. Los errores HTTP comparten el mapeo de `response_error`.

Comprobaciones ejecutadas:

- `cargo test --locked --lib github::tests::github_` — correcto: 3 pruebas nuevas.
- `cargo test --locked` (desde `src-tauri`) — correcto: 88 pruebas superadas y 3 ignoradas en 5 suites.
- `npm run check` — correcto: TypeScript y ESLint sin errores ni advertencias.
- `npm run test` — correcto: 45 pruebas Vitest en 12 archivos.
- `npm run build:web` — correcto: 1853 módulos transformados.
- `python3 -m unittest discover -s tests -q` — correcto: 55 pruebas.
- `git diff --check` — correcto.

Límites: los fixtures son sintéticos y no sustituyen la validación con GitHub real; no cubren solicitudes HTTP reales, reintentos con espera, cabeceras de rate limit durante reintentos, GraphQL, repositorios/colaboradores, Wiki ni todas las categorías (`releases`, `milestones`, `runs`). Tampoco se probó en Windows ni en un WebView Tauri nativo; la verificación de peticiones reales y de aceptación end-to-end sigue pendiente.

## Cierre de ciclos y validación de solapamiento

Se añadió el comando Tauri `close_cycle` y la acción «Cerrar ciclo» en la vista de ciclos y sprints. El diálogo permite elegir un ciclo destino del mismo proyecto o el backlog (sin ciclo), muestra el recuento de tareas que se trasladarán y las que se conservarán, y ofrece textos en español e inglés. El cierre:

- Traslada únicamente tareas con estado distinto de `completed` y `cancelled` al ciclo destino o deja su `cycle_id` en `NULL` para el backlog.
- Conserva las tareas completadas y canceladas en el ciclo original.
- Marca el ciclo como `completed`, registra en `task_activity` un evento `cycle_changed` por tarea trasladada y añade el cierre del ciclo y los movimientos en `activity_logs`.
- Rechaza origen ya completado, destino igual al origen, destino de otro proyecto, destino completado, ciclo inexistente o identificadores inválidos antes de aplicar cambios, dentro de una transacción inmediata.

El guardado de ciclos en `save_with_checklist_tx` valida que no exista otro ciclo `active` del mismo proyecto con rango de fechas solapado (extremos inclusive, excluyendo el propio ciclo). La comprobación se aplica tanto al guardado local como a las propuestas MCP que pasan por esa ruta; los ciclos `planned` o `completed` pueden solaparse y no se modificó el esquema ni se añadió migración.

Pruebas añadidas:

- Rust (`src-tauri/tests/product.rs`): `active_cycles_cannot_overlap_within_project`, `close_cycle_moves_unfinished_tasks_to_target_or_backlog_and_logs_activity` y `close_cycle_rejects_invalid_source_and_destinations_atomically`. Cubren alta y edición de ciclos solapados, límites de fecha, aislamiento entre proyectos, estados permitidos, traslado al destino y al backlog, conservación de completadas/canceladas, actividad registrada y rechazo sin mutaciones parciales.
- Rust (`src-tauri/src/paging.rs`): `activity_page_deduplicates_cycle_close_events` verifica que la actividad paginada conserve el detalle `cycle_changed` y deduplique el registro genérico `moved`.
- Vitest (`src/features/product/model.test.ts`): orden y filtrado de destinos de cierre y recuento de tareas que se mueven o conservan.
- Vitest (`src/features/product/CycleClose.test.tsx`): renderizado estático del diálogo en español e inglés, opciones de destino sin ciclos completados, recuentos y visibilidad de la acción solo en ciclos no completados.
- Vitest (`src/features/product/activity.test.ts`): deduplicación del registro genérico `moved` frente al detalle `cycle_changed`.

Comprobaciones ejecutadas:

- `npm run check` — correcto: TypeScript y ESLint sin errores.
- `npm run test` — correcto: 51 pruebas Vitest en 13 archivos.
- `npm run build:web` — correcto: 1853 módulos transformados.
- `cargo test --locked` (desde `src-tauri`) — correcto: 94 pruebas superadas y 3 ignoradas (77 de biblioteca, 14 de integración de producto y 3 de almacenamiento).
- `python3 -m unittest discover -s tests -q` — correcto: 55 pruebas.
- `python3 tests/test_product_schema.py -v` — correcto: 24 pruebas.
- `git diff --check` — correcto.

Límites: no se ejecutó la aplicación nativa Tauri/WebView ni una prueba manual de recorrido; las pruebas de interfaz son de renderizado estático y no simulan envíos de formulario ni eventos de foco reales. No se probó en Windows. La validación de solapamiento es de aplicación en Rust al guardar y no un trigger SQL, por lo que bases existentes con ciclos activos solapados deberán corregirse antes de volver a guardar esos ciclos. El cierre no se expone como herramienta MCP adicional; se usa el comando Tauri y la interfaz de ciclos.

## Submódulos de producto y pruebas de planificación de ciclos

`src-tauri/src/product.rs` se dividió en `src-tauri/src/product/{mod,crud,checklist,backup,exchange}.rs`. `mod.rs` conserva la API pública que consumen `commands/mod.rs` y las pruebas; `crud.rs` reúne el CRUD transaccional, reglas de dominio y operaciones de ciclos y tareas, `checklist.rs` los ítems y criterios, `backup.rs` respaldos/restauración y `exchange.rs` la exportación e importación de espacios. No se añadieron dependencias ni cambió el esquema.

Las pruebas de integración `cycle_validation_status_description_and_project_isolation` y `cycle_task_assignment_unassignment_and_cycle_deletion` en `src-tauri/tests/product.rs` cubren fechas inválidas, estado inválido, cambio de estado y descripción, aislamiento por proyecto, asignación y desasignación de tareas y borrado del ciclo conservando las tareas sin ciclo.

Comprobaciones ejecutadas tras el cambio:

- `cargo fmt --all -- --check` (desde `src-tauri`) — correcto; se normalizó el formato de 26 archivos Rust existentes con `cargo fmt --all`.
- `cargo test --locked` (desde `src-tauri`) — correcto: 94 pruebas superadas y 3 ignoradas (77 de biblioteca, 14 de integración de producto y 3 de almacenamiento).
- `npm run check` — correcto.
- `git diff --check` — correcto.

Límites: la normalización de formato modificó archivos Rust ajenos al módulo de producto sin cambios funcionales; no se ejecutó la aplicación nativa ni pruebas en Windows.

## Carga diferida, división de chunks y tamaño de entrada

Medición inicial de `npm run build:web` antes de separar las vistas por ruta: `index` de 235,04 kB (64,71 kB gzip), con `react-vendor` (170,92 kB), `markdown` (161,59 kB), `icons` (26,50 kB) y solo `Wiki`/`Architecture` como chunks diferidos. `dist/index.html` precargaba `markdown` y el chunk de entrada concentraba `Views`, `Dashboard`, `Settings`/GitHub, `MCP` y el editor Markdown.

Cambios aplicados:

- `App.tsx` usa `React.lazy`/`Suspense` para `Dashboard`, `Projects`, `ProjectOverview`, `Tasks`, `ProjectCommits`, `Stages`, `Documents`, `ProjectSettings`, `GitHub`, `Analytics`, `Automation`, `Settings`, `Inbox`, `SearchView` y `EntityEditor`; las rutas muestran un estado de carga accesible y el editor se carga al abrirlo.
- Las vistas se separaron en módulos por ruta (`Dashboard.tsx`, `Projects.tsx`, `ProjectOverview.tsx`, `Tasks.tsx`, `ProjectCommits.tsx`, `Stages.tsx`, `Documents.tsx`, `ProjectSettings.tsx`, `Analytics.tsx`, `SearchView.tsx`, `Inbox.tsx`, `ActivityView.tsx`) y `viewShared.tsx`; `Settings.tsx` conserva `Settings`, `Automation.tsx` y `GitHub.tsx` quedan en módulos propios. `Views.tsx` se mantiene como punto de reexportación compatible con las pruebas y consumidores existentes.
- `vite.config.ts` mantiene los grupos vendor estables de React, Markdown e iconos mediante `rolldownOptions.output.codeSplitting.groups` (equivalente a `manualChunks` en Vite 8/Rolldown).

Medición tras el cambio (`npm run build:web`, 1867 módulos, sin aviso de chunk superior a 500 kB):

- `index` — 51,88 kB (16,76 kB gzip).
- Vendors — `react-vendor` 170,92 kB, `markdown` 161,59 kB, `icons` 26,50 kB.
- Rutas pesadas — `Tasks` 25,96 kB, `ProjectSettings` 26,10 kB, `GitHub` 28,78 kB, `Editor` 16,76 kB, `Settings` 15,26 kB, `Dashboard` 12,51 kB; el resto de rutas quedan entre 2,43 y 9,91 kB.
- `dist/index.html` ya no precarga `markdown`; solo carga `rolldown-runtime`, `icons` y `react-vendor`, y los chunks de ruta se solicitan al navegar.

Pruebas añadidas (`src/app/lazyRoutes.test.ts`): importación dinámica de los 15 módulos diferidos y comprobación de que cada uno exporta su componente.

Comprobaciones ejecutadas:

- `npm run check` — correcto: TypeScript y ESLint sin errores.
- `npm run test` — correcto: 66 pruebas Vitest en 14 archivos.
- `npm run build:web` — correcto: 1867 módulos transformados, sin aviso de tamaño.
- `git diff --check` — correcto.

Límites: no se ejecutó la aplicación nativa Tauri/WebView ni una navegación manual en navegador real; la comprobación de rutas es de importación de módulos y del grafo de chunks generado por Vite. `npm run dev:web` no tiene backend SQLite/Tauri, por lo que la carga funcional completa de cada ruta sigue pendiente de validación nativa.

## Migración de React Router 7 y auditoría de seguridad

`react-router-dom` y `react-router` están fijados en `7.18.8` en `package.json` y `package-lock.json`, sustituyendo la rama 6.30.6 afectada por redirección abierta, ReDoS en `matchPath`/`matchRoutes` e inyección de constructor en hidratación SSR. La aplicación mantiene `HashRouter`, `Routes`/`Route`, `Link`/`NavLink`, `Navigate`, `useNavigate` y `useLocation`; las pruebas de rutas usan `StaticRouter` y `matchRoutes` de la versión 7. No fue necesario cambiar componentes ni alias: `/wiki`, `/architecture` y las rutas contextuales `/projects/:projectId/wiki` y `/projects/:projectId/architecture` conservan su resolución y redirección heredada.

Comprobaciones ejecutadas:

- `npm ls react-router-dom react-router --depth=1` — `react-router-dom@7.18.8` y `react-router@7.18.8`.
- `npm audit --omit=dev` — 0 vulnerabilidades (`info`, `low`, `moderate`, `high`, `critical`: 0).
- `npm run check` — correcto: TypeScript y ESLint sin errores.
- `npm run test` — correcto: 66 pruebas Vitest en 14 archivos, incluidas las pruebas de alias y rutas de `src/app/analysisRoutes.test.tsx`.
- `npm run build:web` — correcto: 1867 módulos transformados; chunk principal de 51,88 kB y sin avisos de tamaño.
- `git diff --check` — correcto.

Límites: no se realizó una navegación manual en la aplicación Tauri/WebView ni en un navegador real; la verificación cubre compilación, auditoría y pruebas automatizadas de rutas y alias. La instalación limpia con `npm ci` en otro entorno y la validación nativa siguen pendientes.

## Actualizaciones con SHA-256 y compilación multiplataforma

- `src-tauri/src/updates.rs` añade `updates_current`, `updates_check`, `updates_download` y `updates_open_release`: consultan `GET https://api.github.com/repos/programmerbaez/Formyx/releases/latest` sin token, limitan tamaño y tiempo de respuesta, permiten redirecciones solo HTTPS hacia dominios de GitHub y descargan únicamente artefactos del último release público. La suma esperada se toma del campo `digest` o de `SHA256SUMS.txt`/`<archivo>.sha256` del release; si no hay suma publicada la descarga se bloquea y si no coincide se elimina el archivo `.part`. El archivo verificado se guarda en la carpeta `updates` del directorio de datos; no se ejecuta ningún instalador. `open_data_folder` acepta `kind: "updates"`.
- `src/features/product/UpdatePanel.tsx` se muestra en Configuración → Actualizaciones con la versión instalada, plataforma, comprobación manual, notas, artefactos por plataforma con SHA-256 y acciones de descarga, abrir carpeta y abrir release. No se consulta la red al iniciar ni periódicamente. La versión de trabajo pasa a `1.1.0` en `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json` y textos de versión.
- `.github/workflows/release.yml` se activa con etiquetas `v*` o `workflow_dispatch`: valida que la etiqueta coincida con la versión (`v1.1.0`), ejecuta `npm ci`, `npm run check` y `npm run test`, compila macOS 12+ Intel (`macos-15-intel`, `x86_64-apple-darwin`) y Apple Silicon (`macos-15`, `aarch64-apple-darwin`) con `.dmg`, Windows x64 (NSIS `.exe`) y Ubuntu 22.04 x64 (`.deb` y `.AppImage`), genera sumas con `scripts/collect-release.mjs`, las verifica con `sha256sum -c` y publica la release con `gh`. Los permisos de escritura quedan limitados al job de publicación.
- Pruebas Rust añadidas (`updates::tests`): comparación de versiones, restricción de nombres, hosts y URLs, parseo de `SHA256SUMS`, clasificación y recomendación de artefactos por plataforma, y cálculo SHA-256 de archivo local con un vector conocido. El script de recopilación se probó con un directorio de artefactos simulado y `shasum -a 256 -c` local; el YAML se cargó con el parser de Ruby y se comprobó el fragmento de validación de etiqueta con `v1.1.0`.

Comprobaciones ejecutadas:

- `cargo fmt --all -- --check` (desde `src-tauri`) — correcto.
- `cargo test --locked` (desde `src-tauri`) — correcto: 99 pruebas superadas y 3 ignoradas (82 de biblioteca, 14 de integración de producto y 3 de almacenamiento).
- `npm run check` — correcto: TypeScript y ESLint sin errores.
- `npm run test` — correcto: 69 pruebas Vitest en 15 archivos, incluidas 3 de `UpdatePanel.test.tsx`.
- `npm run build:web` — correcto: 1868 módulos transformados, chunk principal de 51,88 kB y sin avisos de tamaño.
- `python3 -m unittest discover -s tests -q` — correcto: 55 pruebas; `python3 tests/test_product_schema.py -v` — correcto: 24 pruebas.
- `git diff --check` — correcto.

Ejecución del release: la etiqueta `v1.1.0` se publicó sobre `ba58268` y el workflow terminó correctamente: `validate` (etiqueta, `npm ci`, `npm run check`, `npm run test`), `build` para macOS x64 (`macos-15-intel`), macOS ARM64 (`macos-15`), Windows x64 y Ubuntu 22.04 x64, y `release` con permisos de escritura. El primer intento con `macos-14` fue cancelado porque esa configuración de runner ya no está soportada y se corrigió a `macos-15`. La release `v1.1.0` quedó publicada con `Formyx_1.1.0_x64.dmg`, `Formyx_1.1.0_aarch64.dmg`, `Formyx_1.1.0_x64-setup.exe`, `Formyx_1.1.0_amd64.deb`, `Formyx_1.1.0_amd64.AppImage`, sus archivos `.sha256` y `SHA256SUMS.txt`; los cinco artefactos se descargaron desde GitHub y `shasum -a 256 -c SHA256SUMS.txt` pasó en todos.

Límites: los artefactos publicados no están firmados ni notarizados, y la instalación/ejecución de los binarios de Windows, Linux y macOS ARM64 no se probó en este equipo (solo macOS Intel). La comprobación y descarga de la app contra el release `v1.1.0` publicado no se probaron desde la interfaz Tauri en este entorno; las pruebas de `updates.rs` usan fixtures locales y el flujo de sumas se validó descargando los archivos reales con `curl`/`shasum`. La API pública sin token está sujeta al límite de peticiones de GitHub y el repositorio debe ser público para consultar releases. En Linux, `keyring` mantiene su respaldo en memoria al no habilitarse un almacén del sistema, por lo que la sesión GitHub recordada no persiste tras reiniciar. `updates_open_release` abre el navegador mediante `open`; la instalación del archivo descargado es manual.
