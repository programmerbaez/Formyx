# Architecture

## Navegación y uso

1. Seleccionar un proyecto activo del espacio de trabajo. Los enlaces de la barra lateral Wiki/Arquitectura llevan a sus rutas contextuales; las rutas antiguas redirigen al proyecto seleccionado y, sin proyecto, solicitan crearlo o seleccionarlo.
2. **Wiki** es documentación técnica: elegir una carpeta local o el repositorio GitHub vinculado, generar, buscar archivos/símbolos y revisar referencias de línea. El índice desplaza la documentación dentro de la vista sin cambiar la ruta HashRouter. La generación puede exportarse en Markdown.
3. **Arquitectura** es visual: carga el grafo estructural de la Wiki activa. Si no existe, muestra el requisito y un enlace a la Wiki; no muestra Inicio. Permite filtrar, seleccionar nodos, consultar relaciones y evidencia, ampliar/desplazar y exportar el grafo. La consulta GitDiagram está separada y es opcional, con consentimiento y repositorio público.

## Comportamiento implementado

El comando de Architecture carga la generación Wiki activa del proyecto; si no existe, solicita generarla primero. Construye y cachea un grafo estático identificado por proyecto, revisión y engine `static-tree-v2`. Los nodos son proyecto, directorios, archivos y símbolos; las aristas sólo representan pertenencia estructural. La salida Mermaid se deriva de ese grafo. El grafo local no vuelve a analizar fuentes; la consulta externa es opcional y separada.

Imports y llamadas no se determinan y se enumeran como relaciones no disponibles. Símbolos/rutas provienen del análisis limitado de Wiki y no deben presentarse como grafo semántico completo.

## Proveedores, privacidad y licencia

| Proveedor | Situación documentada | Estado en Formyx |
|---|---|---|
| Analizador local | Usa árbol Wiki persistido; funciona sobre la generación ya creada | Disponible sin petición de red |
| DeepWiki-Open | MIT; documentación de despliegue self-host Docker/Helm; no se identificó API pública/MCP estable documentada | No configurado/no disponible |
| GitDiagram | MIT; documenta MCP público hospedado y ruta `/owner/repo.md` | Disponible por MCP para diagramas públicos previamente generados, con consentimiento explícito; repositorios privados no admitidos |

La licencia MIT no garantiza un servicio gratuito sin cuotas. Formyx no envía fuentes ni credenciales a los proveedores externos. GitDiagram recibe únicamente el identificador público después de verificar el nombre y el ID en GitHub; resultados antiguos sin identidad verificada se ocultan hasta volver a consultar. La vista interactiva acepta un subconjunto seguro de flowcharts, nunca ejecuta HTML o Mermaid de terceros. Otros formatos conservan el código original. Véase ESTABILIZACION.md.
