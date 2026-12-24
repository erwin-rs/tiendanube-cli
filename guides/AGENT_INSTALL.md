# Instalación de la CLI para agentes

Ejecutá vos el proceso en el equipo del usuario. Si tu entorno solo permite conversar, explicá que necesitás un agente con acceso local a archivos y comandos. No solicites secretos por chat.

## Identificá la versión y la tienda

Consultá `tiendanube version`. Si solo encontrás `tiendanube-mcp`, `cli-craft-tiendanube` o `tiendanube-tools`, o la versión es anterior a 3.1.0, avisale al usuario que hay una CLI autónoma disponible. Ofrecele la actualización y compará con el último lanzamiento estable antes de instalar. Evitá bajar de versión. Los binarios viejos no consultan esta guía automáticamente.

Respetá el directorio de credenciales de una conexión previa. La ruta habitual es `%APPDATA%\tiendanube-mcp\credentials.json` en Windows o `~/.config/tiendanube-mcp/credentials.json` en Linux y macOS. Comprobá la existencia sin imprimir el archivo.

## Descargá un archivo verificado

Elegí los activos del mismo tag en [Releases](https://github.com/erwin-rs/tiendanube-cli/releases/latest). Descargá también `SHA256SUMS.txt`. Compará el resumen SHA-256 exacto antes de ejecutar o descomprimir. Si falta un valor o no coincide, detené la instalación.

| Plataforma | Activo |
| --- | --- |
| Windows x64 | `tiendanube.exe` |
| Linux x64 | `tiendanube-mcp-linux-x86_64.tar.gz` |
| macOS Apple Silicon | `tiendanube-mcp-macos-arm64.tar.gz` |
| macOS Intel | `tiendanube-mcp-macos-x86_64.tar.gz` |

Guardá el archivo verificado con su nombre original en un directorio del usuario (sin instalar Rust, compilador C, Python, Node ni Git). Usá la ruta absoluta si no está en PATH: por ejemplo, `%LOCALAPPDATA%\Programs\Tiendanube\tiendanube.exe` en Windows o `~/.local/bin/tiendanube` en macOS y Linux. El binario nativo funciona directamente. El ZIP con `Instalar.cmd` es para clientes de Windows que necesitan el adaptador MCP.

## Comprobá la instalación

1. Consultá `tiendanube version` y `tiendanube tools --json`. La versión en desarrollo (`generator_version: "0.6.0"`, Cli-craft 0.6.0) incluye 248 entradas.
2. Ejecutá `doctor --offline --json`. Si hay credenciales, conservá las claves y verificá la conexión con `doctor --no-probe --json`. Un permiso faltante para otra tarea no obliga a reemplazar el token. Si falta la conexión, seguí [la guía de autorización](GETTING_CREDENTIALS.md).
3. Verificá una lectura mínima con `tiendanube store get --arg-fields id,languages`. Confirmá la tienda y resumí el resultado sin datos privados.
4. Consultá [SKILL.md](../SKILL.md) para elegir la operación. Si es una escritura, mostrá qué se va a modificar. Validá los parámetros con `tiendanube NOMBRE --stdin --dry-run`. Agregá `--yes` solo al ejecutar una escritura autorizada. Usá `tiendanube schema --full` para obtener todo el índice. Usá `--items-path /ruta` para paginar listas anidadas y `--result-file RUTA_NUEVA` para guardar respuestas completas en privado (`0600`).

Si recibís `OUTPUT_AFTER_SUCCESS` (código 1), `backend_succeeded: true`, o un error transitorio en escritura (`retryable: false`, código 5), no repitas la escritura. Consultá el resultado con una lectura y usá el ID devuelto si está disponible.

## Actualizaciones y MCP opcional

Actualizá el binario conservando el perfil. Si un cliente ya estaba conectado por MCP, mantené su ruta y reinicialo después de actualizar el ejecutable. El adaptador usa `tiendanube-mcp serve` o `tiendanube serve`. Solo si el usuario pidió conectar un cliente MCP, ejecutá `install --client NOMBRE --json` con `codex`, `claude-code`, `antigravity` o `agy` y comprobá `ok` y `launch_check.ok`. La CLI funciona con cualquier agente que permita comandos locales, aunque no aparezca en esa lista.
