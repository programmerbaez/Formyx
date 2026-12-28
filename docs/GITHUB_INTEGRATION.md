# Integración con GitHub

## Autorización y acceso

La aplicación implementa OAuth Device Flow para una GitHub App. **Continuar con GitHub** solicita un código y abre `https://github.com/login/device`; el usuario completa la autorización en GitHub mientras Formyx consulta el resultado. El flujo requiere Device Flow habilitado en la App y `DEVFLOW_GITHUB_CLIENT_ID` en la compilación. También existe conexión mediante token introducido por el usuario.

Autorizar la cuenta no instala la GitHub App ni concede acceso por sí solo a todos los repositorios privados. La instalación en una cuenta u organización y la selección de repositorios son pasos distintos; los permisos de instalación determinan qué recursos puede consultar la App. Repositorios públicos pueden consultarse sin autenticar. Para privados se necesita acceso autorizado a esos repositorios. Projects v2 puede requerir permisos de Projects y aprobación de la organización. Mantén permisos mínimos y de solo lectura.

El Device Flow solicita `offline_access` para credenciales renovables. La sesión no se devuelve al frontend ni se guarda en SQLite o logs. Al elegir recordar sesión, Rust guarda las credenciales en el almacén del sistema (Keychain en macOS, Credential Manager en Windows); si no se recuerda, quedan en memoria. Los tokens se envían como autorización únicamente a endpoints HTTPS de GitHub. La renovación usa el refresh token y el Client ID compilado. Desconectar elimina credenciales locales; no revoca la autorización en GitHub.

## Datos, sincronización y caché

La integración es de lectura remota. Para los invitados del proyecto se consultan los colaboradores y sus permisos con `GET /repos/{owner}/{repo}/collaborators` (paginado, solo lectura); Formyx no modifica permisos en GitHub. REST consulta perfil, repositorios y recursos; Projects v2 usa GraphQL. El selector de repositorios pagina progresivamente de 100 en 100; cada categoría de sincronización también pagina de 100 en 100, hasta 100 páginas (10 000 elementos) por ciclo. Metadatos, ramas y páginas de commits conservan ETags por proyecto. Issues, PR, commits de caché general, ramas, releases, milestones y ejecuciones de Actions conservan ETag por categoría y página; una respuesta 304 no reemplaza el contenido local.

Issues, pull requests, commits, ramas, releases, milestones, ejecuciones de Actions y datos de Projects se mantienen en caché SQLite según las funciones disponibles. Los issues importados se convierten en tareas locales; una actualización explícita puede actualizar título, descripción y estado, preservando otros campos locales. Los commits pueden vincularse o desvincularse localmente. No hay push ni escrituras remotas.

En Ajustes se puede elegir modo manual, al abrir o periódico, con intervalos de 15, 30, 60, 180 o 360 minutos. Se puede sincronizar un proyecto, todos los proyectos vinculados o cancelar una operación individual/el lote completo; cancelar todo detiene también el avance a los siguientes proyectos. El trabajo es globalmente serial para limitar CPU y peticiones. Cada solicitud transitoria (red, 5xx o rate-limit reconocido) tiene hasta dos reintentos después del intento inicial; respeta `Retry-After`/`X-RateLimit-Reset` hasta una hora y la espera se puede cancelar. La cancelación se comprueba entre solicitudes; una solicitud HTTP en curso puede tardar hasta el timeout configurado. Cada página exitosa se guarda en su propia transacción. Las páginas posteriores fallidas, recursos ya no visibles, force-push o ramas eliminadas no borran automáticamente caché ni asociaciones locales; los datos antiguos pueden permanecer como historial. El límite de 100 páginas por categoría puede producir resultado parcial y estado visible. Un cambio explícito de repositorio vinculado sí limpia la caché y el estado asociados al vínculo anterior. Los datos cacheados siguen disponibles offline; la sesión no se invalida solo por fallo de red. El modo automático requiere que la aplicación permanezca abierta.

## Seguridad y verificación

Rust valida valores del repositorio, usa TLS y deshabilita redirecciones. No hay webhooks, escrituras remotas ni resolución bidireccional de conflictos. La autorización de cuenta y el acceso de una instalación son conceptos independientes. La configuración y los estados visibles no certifican la aceptación end-to-end: falta validar con GitHub real los modos automático, cancelación, reintentos y conservación offline.

Referencias: https://docs.github.com/en/rest · https://docs.github.com/en/graphql/reference/projects · https://docs.github.com/en/apps/creating-github-apps

La conexión real con una GitHub App registrada y el almacén nativo de credenciales no se han verificado en cada plataforma destino. Véase `docs/GITHUB_OAUTH_SETUP.md`.
