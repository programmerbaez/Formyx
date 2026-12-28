# Formyx MCP

Formyx puede actuar como servidor MCP local o como backend de una conexión remota autorizada. No necesita un servicio de pago propio ni Homebrew. El modo local está compilado en el ejecutable principal (Rust/Tauri), sin nuevas dependencias de Cargo. El adaptador remoto HTTPS opcional usa Node.js, que ya se utiliza en el desarrollo.

## Permisos
En **Proyecto → Configuración → MCP · Asistentes de IA**:
1. Permitir conexión local: lectura y propuestas revisables.
2. Permitir escritura directa local: añade las herramientas `apply_*`, con cambios inmediatos y auditados.
3. Permitir acceso remoto autenticado: autoriza el proceso iniciado con `--mcp-remote` (no publica una URL).
4. Permitir escritura directa remota: autoriza herramientas `apply_*` por esa conexión.

Todos están desactivados por defecto, y los permisos se comprueban en cada llamada, incluso con una sesión existente. Deshabilitar el acceso revoca también sus permisos de escritura. Los clientes locales ejecutados por el mismo usuario del sistema operativo son de confianza; MCP no funciona como aislamiento de procesos frente a software malicioso instalado bajo esa cuenta.

## Clientes locales
Abre el panel de configuración, activa el acceso local y copia el JSON. El objeto `mcpServers.formyx` contiene la ubicación real del ejecutable y argumentos con la base de datos y el identificador del proyecto. Añádelo al archivo de configuración compatible del cliente. No reemplaces otros servidores ya configurados.

El ejemplo general es:
```json
{
  "mcpServers": {
    "formyx": {
      "command": "/ruta/al/ejecutable/Formyx",
      "args": ["--mcp", "--database", "/ruta/devflow.sqlite3", "--project", "UUID-del-proyecto"]
    }
  }
}
```

Claude Desktop y Gemini CLI usan configuraciones JSON de servidores MCP; Codex usa su configuración MCP (TOML), con el mismo comando y argumentos. En Codex puedes utilizar `codex mcp add formyx -- <ejecutable> --mcp --database <base> --project <id>`. Los nombres exactos del ejecutable y las rutas deben copiarse del panel, no suponerse. Reinicia o recarga el cliente después de configurar. Para añadir varios proyectos crea entradas con nombres distintos. En Windows usa el ejecutable compilado y las rutas JSON escapadas automáticamente. Formyx no requiere abrir la ventana para STDIO, pero debes haber iniciado la versión actual por lo menos una vez para migrar y autorizar la base.

## ChatGPT web mediante HTTPS autenticado
ChatGPT web no ejecuta un comando STDIO en tu Mac directamente. Utiliza [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels), si está disponible en tu cuenta:
- Habilita acceso remoto en el proyecto. Copia la configuración remota (usa `--mcp-remote`).
- Crea un túnel en OpenAI Platform, asócialo al espacio de trabajo ChatGPT correspondiente y configura permisos de uso y clave de ejecución restringida.
- Descarga el [cliente de túnel oficial](https://github.com/openai/tunnel-client) para tu plataforma. Sigue su ayuda `tunnel-client help quickstart`, seleccionando STDIO y el comando/argumentos remotos de Formyx. Carga la clave únicamente mediante un mecanismo seguro local. No la pegues en una tarea ni la guardes en GitHub.
- Ejecuta su comprobación `doctor` y mantenlo conectado. En ChatGPT, crea un servidor MCP personalizado con conexión Tunnel y el identificador del túnel (si el espacio/plan lo permite), configura la autenticación y revisa las herramientas.

La disponibilidad, permisos y costes eventuales del proveedor son independientes de Formyx. No se creó ningún túnel, clave, conexión de cuenta ni servicio alojado como parte de este cambio. El cliente oficial debe estar disponible para la versión de tu sistema.

## HTTPS directo para clientes compatibles con Bearer
Alternativa autogestionada: `scripts/mcp-https.mjs` ofrece Streamable HTTP JSON-RPC por HTTPS y autenticación mediante un secreto Bearer de alta entropía. Mantiene sesiones limitadas, rechaza orígenes web no autorizados, no ejecuta shell ni acepta comandos/rutas desde la red. No implementa un proveedor OAuth ni registro dinámico de clientes; para clientes que requieran OAuth utiliza un túnel/integración compatible. El endpoint no se expone por defecto.

Guarda la configuración remota copiada del panel como un archivo JSON local fuera del repositorio, con permisos de usuario. Configura un certificado y clave TLS válidos para el nombre que utilizará el cliente. En macOS/Linux:
```bash
export FORMYX_MCP_CONFIG="/ruta/privada/formyx-mcp.json"
export FORMYX_MCP_CERT="/ruta/privada/fullchain.pem"
export FORMYX_MCP_KEY="/ruta/privada/privkey.pem"
export FORMYX_MCP_TOKEN="$(openssl rand -hex 32)"
node scripts/mcp-https.mjs
```
En PowerShell, configura las mismas variables con `$env:FORMYX_MCP_CONFIG`, etc., antes de ejecutar Node; genera el secreto con un generador criptográfico del sistema. Transfiere el secreto al cliente mediante su gestor de secretos (cabecera Authorization: Bearer). No lo registres ni lo almacenes en SQLite, documentación o repositorios. Para rotarlo, reinicia el adaptador con un nuevo secreto.

Por defecto escucha solo en `https://127.0.0.1:8443/mcp`. Configura `FORMYX_MCP_HOST` y `FORMYX_MCP_PORT` únicamente si administras una red privada, certificados válidos y firewall; no se recomienda publicar el adaptador directamente en Internet. Los navegadores que envíen Origin necesitan una coincidencia explícita en `FORMYX_MCP_ORIGINS` (lista separada por comas); no uses comodines. Para acceso remoto desde Internet utiliza un túnel seguro autorizado. El computador y el adaptador/túnel deben permanecer encendidos. El token de este adaptador es por instancia, no identidad verificable de cada persona: el nombre del cliente en el historial es declarado por el cliente, no una autenticación personal.

## Herramientas y trazabilidad

| Herramienta | Función |
|---|---|
| list_tasks | Lista de 50 tareas, paginada por offset. |
| get_task | Tarea, título, descripción, checklist, criterios, commits, actividad y trazabilidad compartida. |
| list_commits | 50 commits cacheados, con SHA completo, repo, autor, fecha y URL. |
| list_proposals | Estado de propuestas, 50 por página. |
| list_cycles | Lista de 50 ciclos/sprints, paginada por offset; primero los activos y por fecha de inicio descendente. |
| propose_create_task / apply_create_task | Crear mejora con ítems y criterios independientes. |
| propose_update_task / apply_update_task | Editar título y descripción; requiere updated_at esperado. |
| propose_add_checklist / apply_add_checklist | Agregar ítem o criterio pendiente. |
| propose_update_checklist / apply_update_checklist | Cambiar estado o título con su estado anterior y evidencia. |
| propose_link_commit / apply_link_commit | Vincular SHA completo existente del repositorio actualmente vinculado. |
| propose_create_cycle / apply_create_cycle | Crear ciclo o sprint con name, description, start_date, end_date, status (planned/active/completed) y evidence. |
| propose_update_cycle / apply_update_cycle | Editar ciclo o sprint con cycle_id, expected_updated_at, name, description, start_date, end_date, status y evidence. |
| propose_set_task_cycle / apply_set_task_cycle | Asignar task_id a cycle_id del mismo proyecto; cycle_id null quita la asignación. |

Las herramientas directas requieren `request_id` único por operación. Reutiliza el mismo identificador y argumentos si se pierde la respuesta; se devuelve el resultado previo sin duplicar el cambio. Las propuestas necesitan aprobación desde Formyx; la validación vuelve a comprobar el estado actual. No se permiten borrados, comandos Git, acceso al shell, lectura arbitraria de archivos ni envío de código o credenciales. No se realiza commit/push del código mediante MCP. Si un SHA no está en la caché, sincroniza GitHub desde Formyx y vuelve a consultarlo. El autor y fecha del commit proceden de GitHub, no de una afirmación del asistente. La evidencia del asistente es declarativa y no prueba por sí sola que las pruebas hayan pasado.

La base local guarda la propuesta, el resultado, la acción, la fecha, el cliente declarado y la evidencia cuando procede. El registro de tarea y la aplicación de cambios se confirman en una sola transacción. No incluyas contraseñas ni secretos en los textos de tarea/evidencia. El progreso utiliza los ítems y criterios existentes de Formyx; cambiar un elemento no marca automáticamente toda la tarea como completada.

Las acciones de ciclo `create_cycle` y `update_cycle` no modifican una tarea: su resultado se devuelve como `cycle_id` y la propuesta lo guarda en `result_id`; en `mcp_trace` se registran con `task_id` vacío. `set_task_cycle` sí queda en la actividad y trazabilidad de la tarea. En `formyx/mcp-trace.md` las acciones de ciclo aparecen con la tarea vacía y siguen el formato colaborativo 4.

La ventana abierta de Formyx sondea cada segundo las confirmaciones de otras conexiones SQLite (`PRAGMA data_version`) y la traza MCP, y refresca inmediatamente al recuperar foco o visibilidad. Así los cambios aplicados por un asistente o por cualquier proceso externo sobre la base compartida aparecen sin recargar la ventana, aunque no generen una fila en `mcp_trace`.

Con colaboración privada activa, el formato 4 añade `formyx/mcp-trace.md` con el ID, tarea, acción, modalidad, SHA/repo (para vínculos), ID del ítem si existe y fecha. No comparte etiquetas declaradas de cliente, propuestas pendientes/rechazadas, permisos, rutas locales, evidencias libres ni tokens. Los colaboradores ven la traza y el SHA aunque todavía no tengan ese commit en su caché; los vínculos nativos y cachés permanecen locales. Actualiza todos los clientes antes de sincronizar. Formyx sigue usando su sincronización privada existente (periódica cuando está abierta y autenticada). Los archivos de trazabilidad no se publican en el repo de código público.

## Límites y verificación
Los ciclos solo pueden crearse, editarse y recibir o perder tareas asignadas; no se eliminan ciclos. La implementación negocia versiones MCP STDIO con initialize (2024-11-05, 2025-03-26, 2025-06-18 y 2025-11-25); no garantiza compatibilidad con todos los SDK futuros. El transporte HTTPS implementa POST/JSON, notificaciones, sesiones y DELETE; GET/SSE no está implementado. Se incluye prueba del transporte con un servidor STDIO simulado; no sustituye una prueba real con ChatGPT, Claude, Gemini o el ejecutable nativo. Verifica en macOS Intel 12+ y Windows 10+ con clientes reales antes de publicar. El bridge no necesita nuevas dependencias de Cargo ni cambios al lockfile; el modo remoto HTTPS sí necesita Node y certificados configurados.
