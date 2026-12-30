# Persistencia SQLite

`rusqlite` con `bundled` y `backup`, sin dependencia de SQLite instalado en el equipo final. Una conexión protegida por mutex, claves foráneas activadas, `trusted_schema=OFF`, WAL y `synchronous=FULL`. Timeout de 5 segundos para bloqueo.

Migración 001: workspaces, projects, project_sequences, tasks, labels, task_labels, activity_logs, app_settings. Migración 002: cycles, milestones, documents, members, rules, github_cache; añade referencias a tasks, índices, restricciones de ámbito y triggers de jerarquía. `schema_migrations` controla las versiones. Ambas se aplican en una transacción, sin borrar datos anteriores. Un esquema desconocido o archivo no perteneciente a DevFlow no debe modificarse.

La ventana puede mostrar el error y reintentar la apertura del almacenamiento. Las copias consistentes se generan mediante `VACUUM INTO` en una carpeta controlada por la aplicación. La restauración usa SQLite Backup API después de comprobar integridad, estructura y referencias, y crea primero una copia preventiva. Cierra otras instancias antes de restaurar. Las copias de versiones antiguas deben migrarse primero en una instancia compatible; la restauración directa exige el esquema actual.

La exportación portable no usa una base SQL externa: serializa un espacio a JSON con formato/version y límite de 10 MB. La importación reconstruye todas las referencias con IDs nuevos, restablece secuencias y verifica las restricciones mediante transacción. No conserva la caché GitHub ni el historial completo de actividad, ni fusiona espacios. Los datos originales permanecen intactos.

El esquema incluye índices para tableros, fechas, asignaciones, documentos, actividad y, desde la migración 015, lecturas paginadas y agregadas. La candidata combina instantáneas acotadas con comandos paginados para tareas y actividad y consultas agregadas para métricas y progreso; las mediciones locales están en `docs/VERIFICACION.md`. Nunca abrir simultáneamente el archivo principal SQLite desde una carpeta sincronizada por servicios de nube.
