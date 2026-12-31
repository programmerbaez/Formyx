# Arquitectura

```text
<raíz del repositorio>/
├── .github/workflows/       # Verificación y release multiplataforma por etiqueta
├── src/
│   ├── app/                 # Shell, rutas, inicialización y contexto global
│   ├── components/ui/       # Componentes reutilizables compatibles con shadcn
│   ├── features/product/    # Vistas, formularios, modelos, Markdown, GitHub, ajustes
│   ├── lib/                 # IPC de diagnóstico y utilidades
│   ├── styles/              # Estilos y temas
│   └── main.tsx
├── src-tauri/
│   ├── migrations/          # 001 (base), 002 (productividad), 003 (tableros y GitHub)
│   ├── src/
│   │   ├── database/        # Conexión mutex, WAL, migraciones y recuperación
│   │   ├── domain/          # Modelos y validaciones de dominio
│   │   ├── repositories/    # Operaciones del núcleo inicial
│   │   ├── services/        # Servicios del núcleo inicial y diagnóstico
│   │   ├── commands/        # Comandos IPC permitidos
│   │   ├── product/         # Operaciones de producto en submódulos
│   │   │   ├── mod.rs       # API pública y utilidades compartidas
│   │   │   ├── crud.rs      # CRUD transaccional, reglas, ciclos, tareas e importación
│   │   │   ├── checklist.rs # Ítems de trabajo y criterios de aceptación
│   │   │   ├── backup.rs    # Respaldos, restauración y carpeta de datos
│   │   │   └── exchange.rs  # Exportación e importación de espacios
│   │   ├── github.rs        # REST / GraphQL, sesión en memoria y caché
│   │   ├── team_sync.rs     # Colaboración privada por repositorio de sincronización
│   │   ├── guests.rs        # Invitados del repositorio GitHub original, permisos e historial
│   │   ├── updates.rs       # Releases de GitHub, descarga y verificación SHA-256
│   │   ├── wiki.rs          # Generaciones Wiki estáticas
│   │   ├── architecture.rs  # Grafo estructural static-tree-v2 desde Wiki cacheada
│   │   └── errors.rs        # Errores estructurados
│   ├── tests/               # Pruebas de integración Rust (producto, ciclos y almacenamiento)
│   ├── capabilities/        # Permisos limitados de ventana
│   └── tauri.conf.json
├── scripts/                 # Diagnóstico, compilación y recopilación de artefactos con SHA-256
├── tests/                   # Pruebas SQL independientes de Rust
└── docs/                    # Decisiones, verificación y operación
```

La UI invoca comandos Tauri por `features/product/model.ts`. `Context` comparte instantáneas acotadas, métricas agregadas y selección; `App.tsx` coordina navegación y mutaciones, y Tareas y Actividad consultan comandos paginados (`paging.rs`). Las vistas de producto se cargan por ruta con `React.lazy`/`Suspense` y Vite separa vendors estables de React, Markdown e iconos; `Views.tsx` mantiene las reexportaciones públicas usadas por las pruebas. El workspace contextual usa rutas de proyecto, valida el proyecto contra el espacio de trabajo activo y recuerda la última ruta. `architecture.rs` consume únicamente la generación Wiki activa y cachea por proyecto/revisión/id de generación Wiki/engine (`static-tree-v2`); `architecture_get` consulta la caché y `architecture_generate` fuerza regeneración. El grafo estructural deduplica nodos y aristas mediante identificadores/claves deterministas y guarda evidencia/confianza en relaciones de estructura. No consulta proveedores externos ni infiere relaciones semánticas de imports, llamadas u otros flujos.

SQLite es fuente de verdad. La migración 003 respalda la base de datos antes de aplicar el cambio y conserva tareas al asignarlas a columnas por proyecto. `product/` contiene las operaciones de la candidata divididas en `crud.rs`, `checklist.rs`, `backup.rs` y `exchange.rs`; `mod.rs` mantiene la API pública que consumen los comandos y las pruebas. Las operaciones críticas son transaccionales. GitHub utiliza un cliente HTTP con destino fijo y sin redirecciones. La app no contiene servidor remoto.

Las actualizaciones viven en `updates.rs` y `UpdatePanel.tsx` (Configuración → Actualizaciones): consultan manualmente el último release público de `programmerbaez/Formyx`, descargan solo artefactos conocidos con destinos HTTPS de GitHub permitidos y verifican la suma SHA-256 publicada antes de guardar en la carpeta `updates`; no usan tokens ni ejecutan instaladores. `.github/workflows/release.yml` valida la etiqueta contra la versión 1.1.0, compila macOS Intel/ARM64, Windows x64 y Ubuntu x64, y `scripts/collect-release.mjs` genera `SHA256SUMS.txt` y archivos `.sha256` para la release.

La identidad visible es Formyx; los nombres internos de almacenamiento y el identificador Tauri heredados de DevFlow permanecen por compatibilidad. Los recursos de marca están en `public/` y `src-tauri/icons/`.


## Integración MCP

- `src-tauri/src/mcp.rs`: servidor STDIO, herramientas acotadas, permisos y auditoría.
- `src-tauri/migrations/012_mcp.sql`: acceso, propuestas y trazabilidad.
- `src/features/product/McpPanel.tsx`: configuración y revisión por proyecto.
- `scripts/mcp-https.mjs`: adaptador HTTPS opcional independiente, sin dependencias npm nuevas.
- `docs/MCP.md`: configuración de clientes y límites.
- `tests/test_mcp.py`, `tests/test_mcp_https.py`: comprobaciones independientes de migración y transporte con servidor simulado.

## Invitados del repositorio original

- `src-tauri/src/guests.rs`: consulta de solo lectura de colaboradores GitHub, migración de permiso a rol local, materialización en `members` del espacio, historial y comandos Tauri.
- `src-tauri/migrations/014_project_guests.sql`: `members.github_login`, `project_guests` y `project_guest_history`.
- `src/features/product/ProjectGuests.tsx`: sección «Invitados del repositorio» en Configuración del proyecto.
- `tests/test_guests_schema.py`: restricciones de ámbito, unicidad, triggers y cascadas de la migración 014.
