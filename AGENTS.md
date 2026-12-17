# Working with Tiendanube CLI

## Agent setup

Follow [SKILL.md](SKILL.md) and [guides/AGENT_INSTALL.md](guides/AGENT_INSTALL.md). Handle downloads, checksums and commands on the user's behalf. Never ask for access tokens or secrets in chat. Reuse an authorized profile. Request only necessary permissions and explain any missing scope first. The CLI works directly. Preserve existing MCP profiles and register a client only when requested.

When upgrading from MCP or an older CLI, let the user know that 3.1.0 adds the standalone `tiendanube` command. Preserve valid credentials and client registrations. For store work use `tiendanube tools -s QUERY --json`, `tiendanube schema NAME` and typed commands such as `tiendanube products list --per-page 5`. The original tool names below also work with `call`. Keep actual writes separate from schema checks with `--dry-run`.

## 2. If this MCP is already connected and you must work on the user's store

**Use the `tiendanube_*` tools. Do not open a browser, `agent-browser`, Playwright, or the admin panel for store tasks.**

| The user asks for... | Call |
| --- | --- |
| anything, not sure which tool | `tiendanube_start_here`, then `tiendanube_find_tool {"query":"..."}` |
| a multi-step job | `tiendanube_get_recipe {"id":"..."}` (`combo`, `bulk-price`, `stock`, `create-product`, `images`, `seo`, `coupon`, `orders-to-ship`, ...) |
| combos / packs / kits from existing products (with images) | `tiendanube_create_combo` (generate the picture with your image tool, pass the local path in `image_files`) |
| upload an image file | `tiendanube_product_image_add_from_file` |
| products, stock, prices, orders, customers, coupons, pages, webhooks | the matching `tiendanube_*` tool |
| something no tool covers | `tiendanube_api_request` |
| any error / 401 / 403 | read `Next step:` in the error; setup problems: `tiendanube_doctor` |

Rules: i18n text fields are language objects (`{"es": "..."}`); price, SKU, weight, and stock live on **variants**; new products and combos are created as drafts (`published: false`), ask before publishing; before deleting or changing many records explain what will change and how many items are affected, then proceed once the owner agrees.

## 3. If you are working on this repository

- Stack: Rust (edition 2024, MSRV 1.89), `rmcp` 3.11, `axum` 0.8, `reqwest` 0.13 (`rustls-no-provider` + `ring`, zero `aws-lc-sys`/CMake), `jsonschema` 0.46, `rust_decimal`, `image`, `clap` 4.
- Quality checks:
  - `cargo fmt --all -- --check`
  - `cargo clippy --locked --all-targets -- -D warnings`
  - `cargo test --locked --all-targets`
  - `cargo package --locked --no-verify`
- Layout:
  - `src/tiendanube.rs`, `src/main.rs`, `src/lib.rs`, `src/direct.rs` — binary entry points, shared dispatch and direct CLI with typed flags from `src/data/flags.json`. `src/cli_exec.rs` and `src/cli_craft/` maintain the compatibility interface (`serve`, `onboard`, `configure`, `login`, `install`, `uninstall`, `clients`, `doctor`, `http-token`, `tools-doc`) and default stdio/HTTP dispatch.
  - `src/server.rs` — MCP server (`rmcp`), JSON Schema input validation + defaults, 248 tool dispatch, 4 Markdown resources.
  - `src/http.rs` — Streamable HTTP transport (loopback-only, `Host`/`Origin` validation, Bearer + `/mcp/{token}` + `/t/{token}/mcp`, token rotation, local files disabled).
  - `src/client.rs` — Tiendanube/Nuvemshop HTTPS client (dual auth headers, leaky-bucket rate-limit pacing, safe GET-only 429 retries, secret stripping, route validation).
  - `src/catalog.rs` — Declarative catalog runner backed by `src/data/endpoints.json` and `src/data/mcp_contract.json`.
  - `src/guidance.rs` — `tiendanube_start_here`, `tiendanube_find_tool`, `tiendanube_get_recipe`, resources, and `tools-doc` generator backed by `src/data/guidance.json`.
  - `src/workflows.rs` — `tiendanube_create_combo` (exact `Decimal` math, HTML escaping, draft by default) and `tiendanube_product_image_add_from_file` (magic-byte + decode limits, stdio-only).
  - `src/state.rs`, `src/auth.rs`, `src/onboarding.rs`, `src/doctor.rs`, `src/installer.rs` — Private credential storage (`0600`, atomic lock), OAuth flow, guided onboarding, diagnostics, and Claude Code / Codex / Antigravity (`agy`) registration (preserving comments/settings/env with backups and stdio verification).
  - `packaging/windows/` — Standalone Windows 11 `Instalar.cmd` and `smoke-test.ps1`.
- Rules: no secrets in code, logs, or chat; stdio server writes logs to stderr only; keep `README.md` and `README.es.md` in sync; keep full read-write mode (no read-only mode); error messages must end with an actionable next step.
