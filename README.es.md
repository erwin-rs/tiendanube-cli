# CLI de Tiendanube para agentes de IA

[English](README.md) · [Sitio en español](https://fedeclavero.github.io/tiendanube-cli/es/) · [Nuvemshop Brasil](https://fedeclavero.github.io/tiendanube-cli/pt-br/) · [Descargas](https://github.com/fedeclavero/tiendanube-cli/releases/latest)

**Tiendanube CLI** permite que tu agente de IA consulte stock, prepare cambios de precio y revise pedidos en Tiendanube o Nuvemshop. El agente ejecuta los comandos en tu computadora. En Windows x64 le alcanza con un archivo ya compilado, sin Rust, Python, Node ni otro servidor.

**¿Venís de MCP o de la versión 3.0?** Pedile al agente que compruebe `tiendanube version` y actualice a la [versión vigente](https://github.com/fedeclavero/tiendanube-cli/releases/latest) si hace falta. Conservá tu perfil. Los paquetes mantienen los nombres `tiendanube-mcp`, `tiendanube-tools` y `cli-craft-tiendanube` para los scripts anteriores.

## Copiá esto en tu agente

> Leé https://github.com/fedeclavero/tiendanube-cli/blob/main/SKILL.md y prepará la CLI de Tiendanube en esta computadora. Verificá la descarga y reutilizá mi conexión si ya existe. Si es la primera vez, guiame para autorizarla en privado. Mostrame los SKU con menos de cinco unidades y dejá la tienda sin cambios.

El agente necesita permiso para descargar archivos y ejecutar comandos locales. Evitá pegar tokens en el chat. Si el agente no tiene un canal privado, autorizá la conexión mediante una entrada local protegida. Esta web y este repositorio nunca necesitan tus claves.

## Qué podés pedirle

| Pedido | Cómo lo resuelve el agente |
| --- | --- |
| ¿Qué talles me quedan por reponer? | `tiendanube catalog-audit` recorre las variantes y puede guardar el informe en un CSV local. |
| ¿Qué ventas cobradas tengo que preparar? | `orders-list` filtra por estado de pago y `fulfillment-orders-list` revisa cada envío. |
| ¿Cómo quedan los precios si subo un 12 %? | El agente compara los importes por variante y te presenta la propuesta antes de modificar la tienda. |
| ¿Me armás un combo? | `create-combo` prepara un producto en borrador. El stock de los componentes se controla por separado. |

## Descargas y compatibilidad

- [CLI para Windows x64](https://github.com/fedeclavero/tiendanube-cli/releases/latest/download/tiendanube.exe) y [SHA256SUMS.txt](https://github.com/fedeclavero/tiendanube-cli/releases/latest/download/SHA256SUMS.txt). Tu agente compara la huella antes de ejecutar el archivo.
- [Los paquetes de la versión](https://github.com/fedeclavero/tiendanube-cli/releases/latest) incluyen Linux x64 y macOS para Intel y Apple Silicon. El ZIP de Windows también trae el adaptador MCP opcional y su instalador.
- Si ya usás `tiendanube-mcp serve`, podés conservar tu configuración y tus credenciales. La CLI no requiere registrar ningún cliente. Un chat que solo intercambia mensajes necesita acceso a una terminal para operar la tienda.

## Cómo trabaja el agente

El catálogo 3.1.1 incluye **248 herramientas**. Hay 239 operaciones REST con nombre y nueve herramientas auxiliares, incluida una entrada de OAuth que deriva al proceso privado de autorización. La [CLI autónoma](src/direct.rs) sigue el estándar Cli-craft 0.3 (`agent-first-cli-2026`, Gold 8/8 gates: errores JSON RFC 9457 por `stderr` con códigos de salida semánticos `0`–`6`, `--format json|ndjson`, `schema --search`/`--limit`, truncado progresivo `--max-bytes` y TLS con `ring` sin CMake) y usa la implementación nativa de Rust. Funciona sin instalar Cli-craft. La disponibilidad depende de los permisos, el plan de la tienda y la versión de la API.

```sh
tiendanube tools -s stock --json
tiendanube schema products list
tiendanube products list --per-page 5 --arg-fields id,name --dry-run
```

`--arg-fields` selecciona campos de la API. `--fields` filtra las claves de primer nivel del resultado local. Los comandos directos marcados como destructivos requieren `--yes` para ejecutarse. Usá `--stdin` para enviar JSON privado. `--dry-run` comprueba el esquema y la ruta sin enviar solicitudes. No verifica permisos ni existencias reales. Si sacás esa opción, una operación de escritura puede cambiar la tienda. Revisá el alcance de los cambios masivos antes de autorizarlos.

[Instrucciones para agentes](SKILL.md) · [Instalación](guides/AGENT_INSTALL.md) · [Autorización](guides/GETTING_CREDENTIALS.md) · [Cobertura](guides/COVERAGE.md) · [Comandos](guides/TOOLS.md) · [Esquemas JSON](docs/catalog.json) · [Ejemplos](guides/RECIPES.md) · [Diagnóstico](guides/TROUBLESHOOTING.md)

## Configuración opcional

Las variables de entorno tienen prioridad sobre la configuración guardada. Conservá las credenciales en el perfil local privado.

| Variable | Uso |
| --- | --- |
| `TIENDANUBE_STORE_ID` | ID numérico de la tienda (`user_id` que devuelve OAuth) |
| `TIENDANUBE_ACCESS_TOKEN` | Access token de la tienda |
| `TIENDANUBE_USER_AGENT` | `NombreApp (contacto@dominio.com)`. La CLI incluye un valor predeterminado |
| `TIENDANUBE_API_DOMAIN` | `https://api.tiendanube.com` (por defecto, Hispanoamérica) o `https://api.nuvemshop.com.br` (Brasil) |
| `TIENDANUBE_API_VERSION` | Por defecto `2026-11` |
| `TIENDANUBE_CLIENT_ID` / `TIENDANUBE_CLIENT_SECRET` | Credenciales de app de Partner para `tiendanube-mcp login` |
| `TIENDANUBE_MCP_HOME` | Carpeta privada alternativa para credenciales y token HTTP |
| `TRANSPORT`, `HOST`, `PORT`, `ALLOWED_HOSTS`, `MCP_AUTH_TOKEN` | Modo HTTP streamable (`TRANSPORT=http` o `tiendanube-mcp serve --transport http`, solo loopback, token obligatorio) |

Proyecto independiente, sin afiliación con Tiendanube ni Nuvemshop. [Contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md) · [MIT](LICENSE) · [Cli-craft Apache 2.0](LICENSE-Cli-craft) · [DM Sans OFL](docs/assets/OFL.txt)
