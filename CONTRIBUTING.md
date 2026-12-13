# Contributing

Thanks for helping Tiendanube merchants and developers! Bug reports, endpoint corrections, and new recipes are welcome.

1. Fork and clone the repository (requires Rust 1.89+).
2. Make your change. API endpoints live in `src/data/endpoints.json` and `src/data/mcp_contract.json`; server and CLI modules live in `src/*.rs` (see [AGENTS.md](AGENTS.md)).
3. Run the full verification suite:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked --all-targets
   ```
   Tests run offline against local mock servers and temp directories and never touch real credentials.
4. Run `cargo run --locked -- tools-doc > guides/TOOLS.md` if you added or changed tools, and keep `README.md` and `README.es.md` in sync.
5. Open a pull request describing what changed and which official API page it follows.

**Reporting endpoint mismatches:** include the tool name, the request you expected (link to the official reference), and the API response. Redact tokens before posting.

## Website and command index

Run `python3 website/build.py` and `python3 website/check.py` from the repository root. The generated static pages in `docs/` ship through GitHub Pages. The social preview is a 1200 × 630 browser capture of `website/social.html`. It uses the same local artwork and typeface as the landing pages.

The standalone CLI uses the [Cli-craft 0.2 parser](https://github.com/fedeclavero/Cli-craft/tree/9dcef6009eb6aa88b6801406a062ff63aab7d670/templates/native) with native dispatch in `src/direct.rs`. To refresh the flag map, build the MCP binary, create a temporary stdio profile with the absolute executable path and `["serve"]`, and generate a fresh project with `cli-craft generate --mcp profile.json --name tiendanube --output generated`. Review changes and extract only `{op["id"]: op["flags"] for op in catalog["commands"]}` from its `commands.json` into `src/data/flags.json`. Never ship the temporary profile. Schemas and destructive hints are shared with the Rust backend. The CLI tests check mapping parity.

The compatibility interface includes the Cli-craft output, storage and error modules pinned to [d3f37c8](https://github.com/fedeclavero/Cli-craft/tree/d3f37c85df07a3ab3059339870495eb2b4c3df09/src/core). Retain the Apache license and document source changes in those files.

Run `python3 website/check.py /path/to/tiendanube` to exercise every documented alias against its local input schema. The synthetic data in `website/dry-run-inputs.json` are only for offline validation. Never submit them to an actual store.
