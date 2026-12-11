# Tiendanube CLI for AI agents · Cli-craft

[Español](README.es.md) · [Website](https://fedeclavero.github.io/tiendanube-mcp/) · [Nuvemshop Brasil](https://fedeclavero.github.io/tiendanube-mcp/pt-br/) · [Releases](https://github.com/fedeclavero/tiendanube-mcp/releases/latest)

**Cli-craft Tiendanube** lets an AI agent with shell access check inventory, prepare price changes and follow orders in Tiendanube or Nuvemshop. The agent runs the commands on your computer. Windows x64 needs one prebuilt file. No Rust, Python, Node or separate server is required.

## Tell your agent

> Read https://github.com/fedeclavero/tiendanube-mcp/blob/main/SKILL.md and set up the Tiendanube CLI on this computer. Verify the download and reuse any existing connection. If this is my first connection, walk me through private authorization. List the SKUs with fewer than five units. Leave the store unchanged.

Your agent needs permission to download files and run local commands. Keep access tokens out of chat. If the agent has no private way to receive credentials, authorize through a local prompt. This repository and the website never need your keys.

## What can I ask?

| Request | How the agent works |
| --- | --- |
| Which sizes are running out? | `call catalog-audit` scans variants and can save a CSV locally. |
| Which paid orders still need preparation? | `orders-list` filters by payment status. `fulfillment-orders-list` checks individual shipments. |
| What would a 12% increase cost? | The agent compares variant prices and presents a proposal before any update. |
| Can you prepare a product bundle? | `create-combo` builds a draft product. This does not synchronize the stock of its components. |

## Downloads and compatibility

- [Windows x64 CLI](https://github.com/fedeclavero/tiendanube-mcp/releases/latest/download/cli-craft-tiendanube.exe) and [SHA256SUMS.txt](https://github.com/fedeclavero/tiendanube-mcp/releases/latest/download/SHA256SUMS.txt). The agent verifies the checksum before launch.
- [Release archives](https://github.com/fedeclavero/tiendanube-mcp/releases/latest) include binaries for Linux x64 and macOS on Intel and Apple Silicon. The Windows ZIP also includes the optional MCP adapter and installer.
- Existing integrations can keep `tiendanube-mcp serve`, their client registrations and credentials. The portable CLI needs no client-specific registration. A text-only chat cannot directly run local tools.

## Agent interface

The 3.0.0 catalog exposes **248 tools**. It has 239 named REST operations and nine helpers, including an OAuth entry that directs the user to the private login flow. The CLI uses the [Cli-craft core](src/cli_craft/) for structured output and atomic file writes. The command dispatcher runs locally. Permissions, store plans and API versions determine availability.

```sh
cli-craft-tiendanube tools -s stock --json
cli-craft-tiendanube describe products-list
cli-craft-tiendanube call products-list --arg per_page=5 --arg fields=id,name --dry-run
```

Use `--stdin` for private JSON. `--dry-run` checks the local schema and route without making a request. It does not validate permissions or live inventory. Removing it can change your store. Confirm the scope of bulk edits first.

[Agent instructions](SKILL.md) · [Installation](guides/AGENT_INSTALL.md) · [Authorization](guides/GETTING_CREDENTIALS.md) · [API coverage](guides/COVERAGE.md) · [Tool reference](guides/TOOLS.md) · [JSON schemas](docs/catalog.json) · [Examples](guides/RECIPES.md) · [Troubleshooting](guides/TROUBLESHOOTING.md)

## Optional settings

Environment variables override local settings. Store credentials privately in the existing profile.

| Variable | Purpose |
| --- | --- |
| `TIENDANUBE_STORE_ID` | Numeric store ID (`user_id` returned by OAuth) |
| `TIENDANUBE_ACCESS_TOKEN` | Store access token |
| `TIENDANUBE_USER_AGENT` | `AppName (contact@domain.com)`. A default is available |
| `TIENDANUBE_API_DOMAIN` | `https://api.tiendanube.com` (default, Spanish-speaking LatAm) or `https://api.nuvemshop.com.br` (Brazil) |
| `TIENDANUBE_API_VERSION` | Default `2026-11` |
| `TIENDANUBE_CLIENT_ID` / `TIENDANUBE_CLIENT_SECRET` | Partner app credentials for `tiendanube-mcp login` |
| `TIENDANUBE_MCP_HOME` | Custom private directory for credentials and HTTP token |
| `TRANSPORT`, `HOST`, `PORT`, `ALLOWED_HOSTS`, `MCP_AUTH_TOKEN` | Streamable HTTP mode (`TRANSPORT=http` or `tiendanube-mcp serve --transport http`, loopback only, token required) |

Independent open-source project. Tiendanube and Nuvemshop are trademarks of their owners. [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [MIT](LICENSE) · [Cli-craft Apache 2.0](LICENSE-Cli-craft) · [DM Sans OFL](docs/assets/OFL.txt)
