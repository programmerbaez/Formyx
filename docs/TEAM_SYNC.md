# Colaboración privada de Formyx

La importación múltiple crea proyectos locales primero. La descarga del historial de código es opcional y puede reintentarse por separado.

## Configurar equipo e invitaciones
1. Crea un repositorio **privado** inicializado con un README. Si el repositorio de código es público, usa un destino independiente (por ejemplo, AegisLab-formyx). Un destino corresponde a un proyecto.
2. Instala la GitHub App sobre los repositorios necesarios. Para sincronización se necesita **Contents: Read and write**. Para enviar, listar y responder invitaciones desde Formyx, habilita **Administration: Read and write** y acepta los nuevos permisos de instalación. La cuenta que invita debe administrar el destino. GitHub puede restringir operaciones según políticas de la organización o instalación. No se solicitan tokens personales ni se guardan credenciales en SQLite.
3. Importa el código, abre Configuración del proyecto → Colaboración, indica el destino privado y autoriza enviar los datos.
4. Introduce el usuario de GitHub y confirma **Enviar invitación**. El acceso de escritura se concede cuando el destinatario acepta; la lista de equipo no representa por sí sola los permisos efectivos. Quitar un nombre de la lista no revoca su acceso.
5. El destinatario inicia sesión con su cuenta y usa GitHub → Invitaciones de colaboración → Consultar invitaciones. Acepta/rechaza las invitaciones privadas. Luego importa el mismo repositorio de código y configura el mismo destino. Si ya existe contenido compartido y no hay base común, selecciona Conservar versión remota para adoptar dicho contenido.
6. Formyx sincroniza al abrirse con sesión válida y cada dos minutos mientras está abierta; también de forma manual.

Referencias: [colaboradores](https://docs.github.com/en/rest/collaborators/collaborators), [invitaciones](https://docs.github.com/en/rest/collaborators/invitations).

## Fusión de tres vías y privacidad
La migración 010 conserva la última instantánea común y su huella en SQLite. Los cambios independientes por UUID y campo se combinan (incluidas listas y etiquetas). Si dos tareas nuevas comparten número, se asigna uno libre. Si ambos editan el mismo campo de forma distinta, se elimina frente a edición, o se incumple una restricción relacional, se detiene la publicación y se indican los conflictos. Se puede corregir el campo y reintentar, resolver solo los campos incompatibles priorizando la versión local o remota (conserva cambios independientes), o elegir una versión completa con confirmación; esta última opción conserva el Git anterior y realiza un respaldo SQLite si se reemplaza la copia local. No se fuerza la rama. Una edición local durante la descarga se conserva y se reintenta.

Los archivos `formyx/` usan formato 2 con bloques JSON en Markdown. Los clientes v1 no deben escribir el nuevo formato: actualiza todos los equipos. Si aún falta el estado común de v1, se reconstruye solo cuando una huella coincide, o se solicita elegir una versión. Máximo 5 MB de datos compartidos; no incluye credenciales, preferencias, directorios locales, caché GitHub ni vínculos commit–tarea. GitHub no admite privacidad por carpeta; mantener el destino privado es responsabilidad del propietario.

## Wiki y Arquitectura
Activa expresamente **Compartir mis informes Wiki y Arquitectura de GitHub** para publicar la generación activa de Wiki analizada desde el ID permanente del repositorio de código y su grafo estructural cacheado. Se escribe `wiki.md` y `architecture.md`. El receptor restaura el informe y adapta los identificadores internos del grafo a su propia base; si no existe grafo, puede generarlo desde la Wiki recibida. No se envían fuentes de una carpeta local, rutas locales, tokens, ni resultados externos GitDiagram/DeepWiki. La opción empieza desactivada; se pueden recibir informes compartidos sin activar el envío de los propios. Al desactivar la opción, no se borra lo ya publicado. Si hay informes divergentes, se trata Wiki/Arquitectura como un único artefacto para no mezclar revisiones. Una generación local anterior se conserva como histórico; la recibida se activa cuando cambia la documentación compartida.

## Historial de cambios
Configuración del proyecto → Historial compartido. Consulta hasta 300 commits que afectan a `formyx/`, con usuario atribuido por GitHub (o no identificado), fecha, SHA y resumen de cambios (entidad, título y campos modificados; no se incluyen los valores completos en el mensaje). Los cambios se agrupan por publicación, no por cada edición offline individual; se guardan localmente para consultar sin conexión. Se puede filtrar por autor o texto. Los commits antiguos pueden no contener detalle. La actualización de historial no impide la sincronización de datos.

La compilación nativa y las llamadas reales de administración/sincronización requieren validación con la GitHub App configurada y dos cuentas de prueba.
