# Conectar Tiendanube o Nuvemshop

[English](#en) · [Guía para el agente](AGENT_INSTALL.md) · [Permisos](#scopes)

Si tu tienda ya está conectada, el agente puede comprobar la identidad con `doctor --no-probe --json`. No hace falta crear otra aplicación por una actualización. El agente no debe pedirte que pegues claves en el chat.

## Aplicación a medida

En el panel de la tienda buscá Configuraciones y después Aplicaciones a medida. La opción depende del plan. Consultá la [guía de Tiendanube](https://ayuda.tiendanube.com/es_ES/aplicaciones-a-medida/como-crear-una-aplicacion-a-medida-y-acceder-al-token-en-mi-tiendanube). Creá la aplicación y revisá qué permisos vas a darle. Guardá el identificador de la tienda y el token en un lugar privado.

El agente puede abrir la entrada local oculta con `cli-craft-tiendanube configure --store-id ID` o usar `--token-stdin --json` desde un gestor de secretos. Para Brasil, sumá `--region nuvemshop`. La configuración se guarda en el perfil de usuario, sin cifrado propio. No publiques ese archivo.

## Aplicación de partner

En [Partners Tiendanube](https://partners.tiendanube.com/) o [Partners Nuvemshop](https://partners.nuvemshop.com.br/) revisá los permisos y la URL de redirección. Debe coincidir con la que use el agente. El flujo local propone `http://localhost:8765/callback`. Para una URL propia registrada, consultá `login --help` y las opciones de redirección.

El agente inicia `cli-craft-tiendanube login --client-id APP_ID` con entrada privada local o `--client-secret-stdin`. Autorizá la tienda en la página oficial. Ni el secreto ni la URL de retorno deben aparecer en el chat. Revisá la [documentación OAuth](https://tiendanube.dev/api/authentication).

<a id="scopes"></a>
## Permisos según la tarea

La CLI puede leer y escribir cuando el token lo permite. Para ver inventario se necesita `read_products`. Para modificarlo se necesita `write_products`. Revisá el permiso de cada [operación](TOOLS.md). Algunas funciones requieren un tipo particular de aplicación o un plan específico. Si falta un permiso, autorizá el cambio solo después de entender por qué hace falta.

<a id="en"></a>
## Connect a store privately

Reuse existing credentials. For a new store, check whether a custom app is available under store settings or use the [partner OAuth flow](https://nuvemshop.dev/en-US/api/authentication). Grant only the permissions needed for the job. Enter secrets locally through the hidden input prompt or a trusted secret manager. Use `configure --store-id ID --token-stdin --json` for a store token or `login --client-id APP_ID --client-secret-stdin` for OAuth. Select `--region nuvemshop` for Brazil. Keep tokens, client secrets and callback URLs out of chat, screenshots and Git.
