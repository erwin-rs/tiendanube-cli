# Changelog

## Sin publicar

- La CLI nativa adopta Cli-craft 0.6.0. Conserva los 248 comandos. El índice muestra 50 por página y `schema --full` los devuelve todos.
- Toda escritura en la tienda requiere `--yes`, incluso con `call` y `exec`. La simulación informa `requires_confirmation`. La opción `--out` exige `--overwrite` para reemplazar un archivo.
- Las consultas admiten búsquedas de varias palabras, listas con opciones repetidas y `--params @archivo`. Las etiquetas aceptan `--arg-format pdf` y conservan `--format pdf`.
- Las respuestas protegen credenciales sin perder claves ni cursores. Los errores distinguen la causa y conservan la espera recomendada para lecturas. Las escrituras completadas incluyen referencias si falla la salida.

## 3.1.4

- Upgraded the standalone `tiendanube` CLI (`src/direct.rs`) and vendored Cli-craft core modules (`src/cli_craft/`) to **Cli-craft 0.5.0** (`generator_version: "0.5.0"`, passing `cli-craft audit run` at **Gold 8/8 gates**):
  - `tiendanube version` / `--version --json` now reports `"generator_version": "0.5.0"`.
  - Added `--items-path /pointer` for nested array pagination and field projection (automatically targeting `/items` when slicing an object with an `items` list).
  - Added private `0600` `--result-file FILE` output (`OUTPUT_PATH_EXISTS` exit 3 if the path already exists, requiring at least 64 bytes when combined with `--max-bytes`, with automatic cleanup on failure and `OUTPUT_AFTER_SUCCESS` receipt preservation).
  - Transient transport or rate-limit errors (`exit 5`) on mutating operations now set `retryable: false` with an uncertain-outcome hint instead of recommending blind retries.
  - Updated `src/cli_craft/` (`error.rs`, `output.rs`, `storage.rs`) with Cli-craft 0.5.0 cross-platform Windows/macOS/Linux paths and strict output-budget handling.
- Updated `README.md`, `README.es.md`, `SKILL.md`, `CONTRIBUTING.md`, `guides/`, `llms.txt`, and the multilingual GitHub Pages website (`docs/` and `og.png`) for v3.1.4 and Cli-craft 0.5.0.

## 3.1.3

- The standalone CLI now reports `OUTPUT_AFTER_SUCCESS` (exit 1) if it cannot filter or print a completed write. Check the result with a read using the returned ID when available. Do not repeat the write.
- With Cli-craft 0.4.1 output handling, a truncated write response keeps `backend_succeeded: true` and `retryable: false`. The CLI rejects write budgets below 64 bytes before execution.
- CI runs macOS tests on Intel, cross-compiles the Apple Silicon executable and tests, and checks the ARM64 binary architecture. Both Mac archives keep their existing names.

## 3.1.2

- Upgraded output budget handling in the standalone `tiendanube` CLI (`src/direct.rs`) to **Cli-craft 0.4**:
  - For JSON and NDJSON, `--max-bytes` strictly counts truncation metadata and the trailing newline.
  - Budgets too small for the truncation marker and required continuation details fail loudly with exit code `3` and `OUTPUT_BUDGET_TOO_SMALL` on `stderr`.
  - Regenerated and verified the multilingual static website (`docs/`), `llms.txt`, and `sitemap.xml`.

## 3.1.1

- Upgraded the standalone `tiendanube` CLI parser (`src/direct.rs`) to **Cli-craft 0.3** (`agent-first-cli-2026`, passing `cli-craft audit run` at **Gold 8/8 gates**):
  - RFC 9457 JSON error envelopes on `stderr` with semantic exit codes (`0` ok, `1` operational, `2` usage, `3` validation/confirmation, `4` auth, `5` transient, `6` not found).
  - Full command descriptors (`$schema`, `output_schema`, `exit_codes`, `annotations`, `input_examples`, `next_actions`), `schema --search` / `--limit`, `--format json|ndjson` (preserving `--format pdf|zpl` for `fulfillment-labels-download`), progressive `--max-bytes` truncation with `size_hint`/`recovery_hint`, and `planned_actions` in `--dry-run`.
  - Switched `reqwest` TLS backend from `aws-lc-sys` to `ring` (`rustls-no-provider` + `rustls` `ring`), eliminating CMake/NASM build dependencies across Linux, macOS, and Windows.
  - Updated `LICENSE-Cli-craft` to the canonical verbatim SPDX Apache-2.0 text.

## 3.1.0

- Run `tiendanube products list --per-page 5 --dry-run` with a single executable. The Cli-craft 0.2 command parser and typed options connect to the native Rust backend. No generator, MCP process or profile is needed for command discovery.
- Inspect any of the 248 entries with `tiendanube schema COMMAND`. Direct destructive commands require `--yes`. The agent can validate inputs without making a request.
- Upgrade from `tiendanube-mcp`, `cli-craft-tiendanube` or `tiendanube-tools` without rotating tokens. Existing MCP registrations and legacy command forms remain supported. See [the upgrade steps](guides/AGENT_INSTALL.md).

## 3.0.0

- Native Cli-craft commands for agents, including tool discovery, JSON Schema, stdin, dry runs, field selection and private file output. Existing MCP transports remain available.
- Admin API 2026-11 as the default, 49 new operations and 248 total entries. See [coverage](guides/COVERAGE.md) for version exceptions.
- Windows x64 standalone CLI, Unix archives, agent instructions and multilingual web guides.

## 2.0.2

- Added `tiendanube_catalog_audit` and native `catalog-audit`. Fetches projected fields across pages and reports variant-level stock with an optional local CSV.
- JSON tool responses use compact formatting. When a paginated result is truncated, it asks the caller to narrow or restart the query instead of offering a next page that skips omitted rows.

## 2.0.1

Native Antigravity support (Desktop IDE & `agy` CLI) and explicit zero-rotation upgrade guides.

- **Native Antigravity support**: `tiendanube-mcp install`, `uninstall`, `clients`, `doctor`, and `onboard` (including Windows `Instalar.cmd`) now natively detect and configure **Antigravity Desktop** (`~/.gemini/antigravity/mcp_config.json` / `%USERPROFILE%\.gemini\antigravity\mcp_config.json`) and **Antigravity CLI (`agy`)** (`~/.gemini/config/mcp_config.json` / `%USERPROFILE%\.gemini\config\mcp_config.json`), alongside **Claude Code** and **Codex (ChatGPT desktop app / CLI)**.
- **Windows 11 CI smoke test**: verifies clean Windows 11 installation across all 3 clients (Claude Code, Codex, and Antigravity) with zero Python, Node.js, Git, Rust, or VC++ Redistributable installed.
- **Explicit zero-rotation upgrade & what-changed guides**: `README.md`, `README.es.md`, `guides/AGENT_INSTALL.md`, `AGENTS.md`, and `llms.txt` make upgrading from earlier versions (Node/TS `npx` or older binaries) crystal clear — existing credentials are reused automatically with **no token rotation, no new app, and no re-authorization**.

## 2.0.0

Native Rust rewrite verified against the TypeScript baseline with `rust-anything`, standalone Windows 11 distribution, and full-access onboarding for Claude Code and Codex.

- **Native Rust binaries (zero runtime dependencies)**: rewritten in Rust (`rmcp`, `axum`, `reqwest`/`rustls`, `rust_decimal`, `jsonschema`). Prebuilt binaries for Linux x86-64, macOS Apple Silicon, macOS Intel, and standalone Windows 11 x86-64 (static CRT — no Node.js, Python, Git, Rust, or Visual C++ Redistributable required).
- **Windows 11 guided installer (`Instalar.cmd`)**: extracts and installs into `%LOCALAPPDATA%\Programs\tiendanube-mcp` (no admin rights needed), runs `tiendanube-mcp onboard` to guide full-permission setup, and registers **Claude Code** and/or **Codex (ChatGPT desktop app)**.
- **Full access by default (removed read-only mode)**: all **198 tools** are always available with full read and write access; onboarding and diagnostics guide merchants to enable all available permissions from day one and flag missing write scopes when reported by OAuth.
- **Security & reliability fixes**:
  - Kept OAuth token exchange strictly in the local terminal (`tiendanube-mcp login`) so `access_token` and `client_secret` never pass through the chat; `tiendanube_oauth_exchange_code` redirects agents to the terminal flow.
  - Restricted local image file uploads (`tiendanube_product_image_add_from_file` and `image_files` in `tiendanube_create_combo`) to local `stdio` transport; blocked over HTTP.
  - Hardened Streamable HTTP transport: loopback-only binding, `Host` and `Origin` DNS-rebinding checks, `http-token` management with live rotation revocation, and `DELETE` session compatibility (`200 OK`).
  - Atomic locked credential storage (`0600` on Unix) that clears stale tokens/scopes when switching stores or regions while preserving existing credentials on upgrade.
  - Exact `Decimal` arithmetic for combo prices and weights, stricter image decode dimension/memory limits, and encoded path-traversal blocking (`%2e`, `%2f`, `/vN`, `/YYYY-MM`).
  - Safe config patching for Claude Code (`~/.claude.json` JSONC-preserving) and Codex (`~/.codex/config.toml` comment/table-preserving), automatic migration of legacy `npx` registrations, timestamped backups, and real MCP `stdio` handshake verification before writing.
- **Link-only AI install docs**: updated `README.md`, `README.es.md`, `llms.txt`, and `guides/AGENT_INSTALL.md` so pasting the GitHub link into Claude Code or Codex gives unambiguous download, SHA-256 verification, registration, and verification steps.

## 1.1.0

Install-from-scratch by an AI agent, and agents that actually use the tools.

- **Self-install tooling**: `configure`, `login`, `install`, `doctor`, `clients`, `uninstall`.
- **Credentials**: `~/.config/tiendanube-mcp/credentials.json` (Windows `%APPDATA%\tiendanube-mcp`).
- **Agents use the MCP, not a browser**: `tiendanube_start_here`, `tiendanube_find_tool`, `tiendanube_get_recipe`, `tiendanube_doctor`, `tiendanube_api_request`, `tiendanube_create_combo`, `tiendanube_product_image_add_from_file`.
- **HTTP transport** with required token (`MCP_AUTH_TOKEN`).
- 198 tools (190 API + 8 helpers).

## 1.0.0

- Initial TypeScript release with 191 tools across 9 domains covering 39 Tiendanube / Nuvemshop API resources.
