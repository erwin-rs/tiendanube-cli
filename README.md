# Tiendanube CLI for AI agents

[Español](README.es.md) · [Website](https://erwin-rs.github.io/tiendanube-cli/) · [Nuvemshop Brasil](https://erwin-rs.github.io/tiendanube-cli/pt-br/) · [Releases](https://github.com/erwin-rs/tiendanube-cli/releases/latest)

**Tiendanube CLI** lets an AI agent with shell access check inventory, prepare price changes and follow orders in Tiendanube or Nuvemshop. The agent runs prebuilt native binaries directly on Windows x64, macOS (Apple Silicon and Intel), or Linux x86_64—no Rust, C compiler, Python, Node, Git, or separate server is required.

**Upgrading from MCP or 3.0?** Ask your agent to check `tiendanube version` and install the [current release](https://github.com/erwin-rs/tiendanube-cli/releases/latest) if needed. Keep the existing profile. The archives retain `tiendanube-mcp`, `tiendanube-tools` and `cli-craft-tiendanube` for existing scripts.

## Tell your agent

> Read https://github.com/erwin-rs/tiendanube-cli/blob/main/SKILL.md and set up the Tiendanube CLI on this computer. Verify the download and reuse any existing connection. If this is my first connection, walk me through private authorization. List the SKUs with fewer than five units. Leave the store unchanged.

Your agent needs permission to download files and run local commands. Keep access tokens out of chat. If the agent has no private way to receive credentials, authorize through a local prompt. This repository and the website never need your keys.

## What can I ask?

| Request | How the agent works |
| --- | --- |
| Which sizes are running out? | `tiendanube catalog-audit` scans variants and can save a CSV locally. |
| Which paid orders still need preparation? | `orders-list` filters by payment status. `fulfillment-orders-list` checks individual shipments. |
| What would a 12% increase cost? | The agent compares variant prices and presents a proposal before any update. |
| Can you prepare a product bundle? | `create-combo` builds a draft product. This does not synchronize the stock of its components. |

## Downloads and compatibility

- [Windows x64 CLI](https://github.com/erwin-rs/tiendanube-cli/releases/latest/download/tiendanube.exe) and [SHA256SUMS.txt](https://github.com/erwin-rs/tiendanube-cli/releases/latest/download/SHA256SUMS.txt). The agent verifies the checksum before launch.
- [Release archives](https://github.com/erwin-rs/tiendanube-cli/releases/latest) include binaries for Linux x64 and macOS on Intel and Apple Silicon. The Windows ZIP also includes the optional MCP adapter and installer.
- Existing integrations can keep `tiendanube-mcp serve`, their client registrations and credentials. The portable CLI needs no client-specific registration. A text-only chat cannot directly run local tools.

## Agent interface

The [4.0.0 release](https://github.com/erwin-rs/tiendanube-cli/releases/tag/v4.0.0) includes **248 tools** with 239 named REST operations and nine helpers. Availability depends on permissions, store plans and API versions. The development build of the [standalone CLI](src/direct.rs) implements **Cli-craft 0.6.0** (`generator_version: "0.6.0"`, Gold 8/8 gates) without requiring Cli-craft at runtime.

For JSON and NDJSON, `--max-bytes` counts metadata and the final newline. Use `--items-path /pointer` to paginate nested arrays and `--result-file FILE` to write full results privately (`0600`, failing with `OUTPUT_PATH_EXISTS` if the file exists). A write with a limit below 64 bytes fails before execution with `OUTPUT_BUDGET_TOO_SMALL` (exit 3). A truncated write response includes `backend_succeeded: true` and `retryable: false`.

**Do not repeat a completed or uncertain write.** If filtering or printing fails after success, the CLI reports `OUTPUT_AFTER_SUCCESS` on stderr (exit 1). If a write encounters a transient transport or rate-limit error (exit 5), `retryable` is `false` with an uncertain-outcome hint. Check the result with a read, using `error.details.id` when available.

```sh
tiendanube tools -s stock --json
tiendanube schema products list
tiendanube products list --per-page 5 --arg-fields id,name --dry-run
```

`--arg-fields` selects API fields. `--fields` filters the top level of the local JSON response. Use `tiendanube schema --full` for all 248 commands or follow `next_offset` to page through the index. All store writes require `--yes`, including `call` and `exec`. Use `--stdin` for private JSON. `--dry-run` checks the local schema and route without making a request. It does not validate permissions or live inventory. Removing it can change your store. Confirm the scope of bulk edits first.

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
