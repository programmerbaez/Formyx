# Formyx — cambio de identidad

Base verificada: `a438a3e` (main). Esta revisión no cambia la versión 1.0.0 ni la URL del repositorio.

- Logo: WebP original de 1024 × 1024, conservado byte por byte en public/formyx.webp. PNG e iconos ICO e ICNS generados con Tauri CLI a partir del original; favicon PNG de 32 px.
- Marca visible: Formyx en la ventana, carga inicial, navegación, onboarding, Wiki, Acerca de, README y metadatos del bundle. Tema claro violeta #694185 y oscuro #A78BCA por defecto; se mantienen los colores elegidos por el usuario.
- Identidad técnica estable: identificador com.andresbaez.devflow, crate y ejecutable Rust, carpetas DevFlow, archivo devflow.sqlite3, formato y extensión de exportación y servicio del almacén seguro. No hay cambios de esquema ni en las credenciales de GitHub.

## Adaptación del icono con esquinas redondeadas

- Se conserva el WebP original. La adaptación de la hormiga grabada sobre violeta utiliza una silueta cuadrada centrada con esquinas ampliamente redondeadas sobre un lienzo de 1024 px, con transparencia exterior y bordes suavizados. El original no se sustituye.
- Fuente de empaquetado: `src-tauri/icons/source.png`. Todos los iconos de escritorio y el favicon derivan de esta fuente. Para regenerarlos se puede ejecutar `npm exec -- tauri icon src-tauri/icons/source.png --output <directorio-temporal>` y copiar los seis archivos de escritorio ya versionados; copiar también `32x32.png` a `public/formyx-32.png`.
- La interfaz utiliza el PNG de 128 px empaquetado, sin fondo adicional ni sombra cuadrada. El README utiliza el PNG de 512 px.
- Se verificaron dimensiones, transparencia y centrado de cada tamaño PNG, ICNS (10 representaciones) e ICO (6 tamaños), y que el favicon coincide con el PNG de 32 px. Sin cambios de configuración Tauri ni identificador de aplicación.

## Validación histórica de la identidad

- TypeScript y ESLint: correctos.
- Vitest: 12/12; SQLite: 32/32.
- Build web: correcta; el paquete principal aún supera el umbral de advertencia de 500 kB.
- Se verificaron dimensiones PNG, encabezados ICO/ICNS, copia exacta del recurso web y conservación de la configuración de seguridad/compatibilidad.
- El entorno no dispone de Cargo; la compilación y pruebas Rust completas y sustitución del instalador anterior en macOS/Windows siguen pendientes. El cambio de marca no equivale a una certificación de compatibilidad.
