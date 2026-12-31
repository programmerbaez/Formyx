# Roadmap de Formyx — candidata 1.1.0

## Auditoría de seis etapas y propuesta 1.1.0

Las etapas Wiki y Architecture están presentes en código; no equivalen a aceptación. Wiki conserva límites heurísticos y requiere validación en WebView/red real. Architecture implementa `static-tree-v2`: grafo estructural de proyecto/directorios/archivos/lenguajes/símbolos, deduplicación determinista y evidencia/confianza por arista; cachea por proyecto, revisión, generación Wiki y motor, separando consulta y regeneración explícita. La UI dispone nodos en niveles jerárquicos con límite visible de 300, búsqueda/filtro por tipo, selección y exportaciones. No implementa diagramas o relaciones semánticas de imports, llamadas, componentes, Tauri, rutas/controladores, servicios/repositorios, bases de datos o externos; tampoco retención acotada de generaciones antiguas, agrupación plegable, minimapa, enfoque/resaltado de dependencias ni navegación completa por teclado. GitDiagram tiene integración MCP para consultar artefactos públicos previamente generados; DeepWiki-Open no ofrece una API pública de consumo documentada y permanece deshabilitado. Ver `docs/VERIFICACION.md`.

Propuesta no garantizada: **1.1.0** para consolidar la Wiki/Architecture local, sujeto a completar aceptación pendiente; no es release ni promesa de fecha.

| Área | Código incluido | Estado de validación |
|---|---|---|
| Fundamentos y entorno | Tauri, React, TypeScript, scripts | Sintaxis; compilación pendiente |
| Persistencia | SQLite integrado, 2 migraciones | 24 pruebas SQL independientes correctas |
| Interfaz y navegación | Shell, rutas, temas, onboarding | Sintaxis TS; ejecución nativa pendiente |
| Espacios y proyectos | CRUD, archivado, aislamiento, overview | Pruebas Rust incluidas; pendientes |
| Tareas y Kanban | CRUD, secuencia, drag/drop, orden, filtros | Pruebas Rust incluidas; pendientes |
| GitHub | REST, GraphQL Projects, caché, importación y actualización explícita | Conexión real pendiente |
| Sprints y ciclos | Planificación, asignación, progreso, burndown, cierre con traslado y validación de solapamiento | Pruebas Rust/Vitest; integración nativa pendiente |
| Roadmap y versiones | Hitos ordenados, versión prevista, tareas | SQL verificado; integración pendiente |
| Documentación | Páginas jerárquicas, Markdown por bloques | SQL y sintaxis; ejecución pendiente |
| Estadísticas | Dashboard, distribución, velocidad | Pruebas Vitest incluidas; pendientes |
| Automatizaciones | Cambio de estado → prioridad | Pruebas Rust incluidas; pendientes |
| Colaboración opcional | Miembros locales, intercambio de copias | Pruebas Rust incluidas; pendientes |
| Distribución | Scripts DMG, NSIS, cargo-xwin y workflow de release con SHA-256 | Workflow y release `v1.1.0` ejecutados en GitHub; sumas verificadas; firma e instalación en destino pendientes |

## Antes de publicar

1. Resolver dependencias y conservar lockfiles en el entorno de destino. Validar MSRV y compatibilidad Monterey.
2. Ejecutar pruebas Rust/Vitest y pruebas manuales del recorrido en macOS Intel. Corregir cualquier fallo.
3. Compilar y probar Windows x64, macOS Apple Silicon y otras arquitecturas objetivo. Verificar WebView2 y distribución sin herramientas de desarrollo.
4. Probar GitHub con un repositorio de prueba, tokens de mínimo privilegio y GraphQL Projects. Validar límites y errores.
5. Auditar dependencias, seguridad, accesibilidad, rendimiento, firma y notarización.

## Ampliaciones no incluidas

OAuth Device Flow y almacenamiento persistente seguro de credenciales; sincronización incremental y bidireccional con resolución de conflictos; colaboración remota en vivo o fusión de espacios; reglas avanzadas; editor de bloques ricos; Gantt y dependencias; historial de alcance y métricas históricas; distribución firmada y aplicación automática de actualizaciones. El listado de repositorios GitHub sí ofrece paginación progresiva; la comprobación manual de actualizaciones con SHA-256 está incluida. Estas funciones no deben anunciarse como disponibles en esta candidata.
