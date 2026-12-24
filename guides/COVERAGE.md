# Cobertura de la Admin API de Tiendanube y Nuvemshop

Revisión del 17 de diciembre de 2026 para la versión 3.1.1. La versión en desarrollo (Cli-craft 0.6.0) conserva el mismo catálogo. La CLI y el adaptador MCP comparten 248 entradas. El [catálogo de operaciones](../src/data/endpoints.json) define 239 operaciones REST con nombre. Las otras nueve entradas agrupan flujos, ayuda, diagnóstico, una solicitud genérica y el aviso que deriva OAuth a la autorización privada local.

## Qué se relevó

Tomamos como base la [referencia oficial completa para agentes](https://nuvemshop.dev/en-US/llms-full/api.txt), la [política de versiones](https://tiendanube.dev/api/versioning) y los [cambios de la Admin API](https://tiendanube.dev/api/resources/2026-11/CHANGELOG). Comparamos métodos y rutas con el catálogo existente, normalizando los identificadores variables. Revisamos por separado las secciones que presentan sus rutas en tablas, subtítulos o ejemplos, como blogs y promociones. En las disputas, el encabezado abreviado necesita el prefijo completo de pedido y transacción.

Las 49 operaciones añadidas cubren los siguientes casos.

| Recurso | Altas | Ejemplos y condiciones |
| --- | ---: | --- |
| [Store Media](https://tiendanube.dev/api/resources/2026-11/store-media) | 6 | Solicitar una URL privada, confirmar el archivo, listar, consultar, editar el texto alternativo y borrar. La carga de bytes al almacenamiento se hace por separado. Nunca se envía el token de tienda a esa URL. |
| [Blog](https://tiendanube.dev/api/resources/2026-11/blog) | 8 | Consultar, crear y editar entradas, publicar, despublicar, borrar y subir imágenes o miniaturas. Los archivos locales requieren CLI o stdio. |
| [Logística](https://tiendanube.dev/api/resources/2026-11/fulfillment-order) y [reglas](https://tiendanube.dev/api/resources/2026-11/business-rules) | 9 | Eventos de seguimiento, división de envíos, creación y actualización de etiquetas, enlaces temporales y reglas. Algunas rutas son para operadores logísticos. |
| [Pedidos](https://tiendanube.dev/api/resources/2026-11/order) y [facturas](https://tiendanube.dev/api/resources/unstable/invoice) | 2 | Editar productos o descuentos y consultar una factura por clave. La lectura de facturas internas y externas sigue en la rama experimental. |
| [Cupones](https://tiendanube.dev/api/resources/2026-11/coupon) y [promociones](https://tiendanube.dev/api/resources/2026-11/discounts) | 3 | Eliminar una restricción, modificar una promoción o quitar todas las promociones de la aplicación. Esta última exige `confirm=true`. |
| [Suscripciones](https://tiendanube.dev/api/resources/2026-11/billing) | 2 | Consultar y actualizar una suscripción por código de concepto y servicio. Requiere una aplicación habilitada. |
| [Listas de precios](https://tiendanube.dev/api/resources/2026-11/products/price-tables/price-tables) | 10 | Excepciones por categoría o variante y asociaciones con clientes. Un conflicto de clientes puede rechazar el lote completo. |
| [Campos](https://tiendanube.dev/api/resources/2026-11/custom-fields/custom-fields-values) y [objetos](https://tiendanube.dev/api/resources/2026-11/custom-fields/custom-objects) | 9 | Definiciones, valores, propietarios y capacidades por espacio de nombres. Los permisos dependen de la entidad. |

## Cómo se elige la versión

De las 239 operaciones REST, 151 usan la configuración general, 48 especifican `2026-11`, 15 conservan rutas anteriores con `2025-03` y 25 especifican `unstable`. El valor general es `2026-11`. El perfil admite además `v1`. Dos operaciones pueden usar la rama experimental al pedir agregados de listas de precios. Si el esquema admite `api_version`, el argumento tiene prioridad. Para rutas anteriores, comprobá la disponibilidad con la versión y el plan de la tienda.

## Qué comprueba cada prueba

- Las [pruebas de rutas](../tests/fixtures/requests.json) comparan método, ruta, versión explícita, parámetros y cuerpo antes de serializar. Usan datos sintéticos. Un ejemplo de transporte no es necesariamente un pedido comercial válido.
- `tiendanube NOMBRE --dry-run` valida la entrada local y prepara la ruta. No comprueba permisos, existencia de recursos, restricciones de un proveedor ni aceptación de la carga por Tiendanube.
- La prueba de Windows consulta el catálogo y simula una lectura con el PATH reducido a componentes del sistema. También prueba el adaptador opcional con credenciales ficticias.
- Para una ruta aún sin alias, `tiendanube api-request` acepta rutas relativas de la tienda y cuerpos JSON. No ejecuta el SDK del checkout, Storefront API, callbacks de proveedores ni navegaciones en el panel. Las URL privadas de archivos requieren tratamiento separado.

Consultá el [buscador de comandos](https://erwin-rs.github.io/tiendanube-cli/es/comandos/), la [referencia completa](TOOLS.md) y los [esquemas JSON](../docs/catalog.json). Los nombres indican lo que la CLI puede preparar. No implican acceso a todas las funciones en una tienda concreta.
