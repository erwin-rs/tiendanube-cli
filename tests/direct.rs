use serde_json::Value;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_tiendanube"))
        .args(args)
        .current_dir(home.path())
        .env("TIENDANUBE_MCP_HOME", home.path())
        .env_remove("TIENDANUBE_ACCESS_TOKEN")
        .env_remove("TIENDANUBE_STORE_ID")
        .env("PATH", home.path())
        .output()
        .unwrap()
}

fn success(args: &[&str]) -> Value {
    let result = run(args);
    assert!(result.status.success(), "{:?}", result.stderr);
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn direct_commands_need_no_server_or_generator() {
    let schema = success(&["schema", "products", "list"]);
    assert_eq!(schema["flags"]["arg-fields"], "fields");
    assert_eq!(schema["flags"]["per-page"], "per_page");
    assert_eq!(success(&["schema", "tiendanube-products-list"]), schema);
    assert_eq!(success(&["schema", "products-list"]), schema);
    assert_eq!(
        success(&["get-recipe", "--id", "stock", "--fields", "id"])["id"],
        "stock"
    );
    let plan = success(&[
        "products",
        "list",
        "--per-page",
        "2",
        "--arg-fields",
        "id,name",
        "--dry-run",
    ]);
    assert_eq!(plan["backend"], "native");
    assert_eq!(plan["method"], "GET");
    assert_eq!(plan["path_template"], "/products");
    assert!(
        plan["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "fields")
    );
    assert_eq!(
        success(&["orders", "cancel", "--id", "42", "--dry-run"])["destructive"],
        true
    );
}

#[test]
fn direct_validation_fails_before_accessing_store() {
    for args in [
        vec!["products", "delete", "--id", "42"],
        vec!["products-list", "--per-page", "201", "--dry-run"],
        vec![
            "products-list",
            "--per-page",
            "1",
            "--params",
            "{}",
            "--dry-run",
        ],
        vec![
            "products-list",
            "--params",
            r#"{"unexpected":"private"}"#,
            "--dry-run",
        ],
        vec![
            "products-list",
            "--q",
            "private",
            "--q",
            "other",
            "--dry-run",
        ],
        vec!["products-list", "--bad-flag", "private", "--dry-run"],
    ] {
        let result = run(&args);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        let error: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(error["ok"], false);
        assert!(!error.to_string().contains("private"));
        if args[1] == "delete" {
            assert!(error.to_string().contains("--yes"));
            assert_eq!(error["error"]["code"], "CONFIRMATION_REQUIRED");
        }
    }
}

#[test]
fn validate_output_before_writes_and_keep_read_errors_distinct() {
    for (args, code) in [
        (
            vec![
                "products-create",
                "--name",
                r#"{"es":"test"}"#,
                "--yes",
                "--max-bytes",
                "63",
            ],
            "OUTPUT_BUDGET_TOO_SMALL",
        ),
        (
            vec!["products-delete", "--id", "42", "--yes", "--fields", ", "],
            "INVALID_FIELD_MASK",
        ),
        (
            vec!["get-recipe", "--id", "stock", "--fields", "missing"],
            "INVALID_FIELD_MASK",
        ),
    ] {
        let result = run(&args);
        assert_eq!(result.status.code(), Some(3));
        let err: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(err["error"]["code"], code);
        assert_eq!(err["error"]["retryable"], false);
    }
    assert_eq!(
        success(&[
            "products-delete",
            "--id",
            "42",
            "--dry-run",
            "--max-bytes",
            "19"
        ]),
        serde_json::json!({"truncated":true})
    );
}

#[test]
fn introspection_ndjson_truncation_and_format_disambiguation() {
    let ver = success(&["--version", "--json"]);
    assert_eq!(ver["name"], "tiendanube");
    assert_eq!(ver["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(ver["generator_version"], "0.6.0");
    assert_eq!(ver["standard"], "agent-first-cli-2026");

    let one = success(&["schema", "--fields", "command", "--limit", "1", "--json"]);
    assert_eq!(one.as_array().unwrap().len(), 1);
    assert_eq!(one[0].as_object().unwrap().len(), 1);

    let empty = success(&["schema", "--search", "zzzz_no_match_999", "--json"]);
    assert_eq!(empty.as_array().unwrap().len(), 0);

    let trunc = success(&["schema", "--max-bytes", "140", "--json"]);
    assert_eq!(trunc["truncated"], true);
    assert!(trunc["size_hint"]["full_bytes"].is_u64());
    assert!(trunc["recovery_hint"].is_string());

    let nd = run(&["schema", "--format", "ndjson", "--limit", "2"]);
    assert!(nd.status.success());
    let lines: Vec<&str> = std::str::from_utf8(&nd.stdout)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .collect();
    assert_eq!(lines.len(), 2);
    for l in lines {
        let _: Value = serde_json::from_str(l).unwrap();
    }

    let desc = success(&["schema", "products", "list", "--json"]);
    assert!(desc["$schema"].is_string());
    assert!(desc["output_schema"].is_object());
    assert!(desc["exit_codes"].is_object());
    assert!(desc["annotations"].is_object());

    let plan = success(&[
        "fulfillment-labels-download",
        "--id",
        "1",
        "--label-id",
        "2",
        "--format",
        "pdf",
        "--dry-run",
    ]);
    assert_eq!(plan["dry_run"], true);
    assert!(plan["planned_actions"].is_array());
    let new_plan = success(&[
        "fulfillment-labels-download",
        "--id",
        "1",
        "--label-id",
        "2",
        "--arg-format",
        "pdf",
        "--format",
        "json",
        "--dry-run",
    ]);
    assert_eq!(new_plan, plan);

    let bad = run(&[
        "products-list",
        "--params",
        r#"{"__cli_craft_invalid_probe_999":"../../etc/passwd"}"#,
        "--dry-run",
        "--json",
    ]);
    assert_eq!(bad.status.code(), Some(3));
    assert!(bad.stdout.is_empty());
    let err: Value = serde_json::from_slice(&bad.stderr).unwrap();
    assert_eq!(err["error"]["code"], "INVALID_INPUT");
    assert_eq!(err["error"]["type"], "urn:tiendanube:error:validation");
}

#[test]
fn output_budget_includes_metadata_and_final_newline() {
    for format in ["json", "ndjson"] {
        let schema = |budget: &str| {
            run(&[
                "schema",
                "--fields",
                "command",
                "--offset",
                "7",
                "--format",
                format,
                "--max-bytes",
                budget,
            ])
        };
        let full = schema("1000000");
        assert!(full.status.success());
        let len = full.stdout.len();
        assert_eq!(schema(&len.to_string()).stdout, full.stdout);
        for limit in [512, len - 1] {
            let result = schema(&limit.to_string());
            assert!(result.status.success());
            assert!(result.stdout.len() <= limit && result.stdout.ends_with(b"\n"));
            let mut lines: Vec<Value> = std::str::from_utf8(&result.stdout)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            let meta = lines.pop().unwrap();
            let shown = if format == "json" {
                meta["items"].as_array().unwrap().len()
            } else {
                lines.len()
            };
            assert!(shown > 0);
            assert_eq!(meta["shown_items"], shown);
            assert_eq!(meta["next_offset"], 7 + shown);
            assert_eq!(meta["size_hint"]["full_bytes"], len);
            assert_eq!(meta["truncated"], true);
        }
        let tiny = schema("1");
        assert_eq!(tiny.status.code(), Some(3));
        assert!(tiny.stdout.is_empty());
        let err: Value = serde_json::from_slice(&tiny.stderr).unwrap();
        assert_eq!(err["error"]["code"], "OUTPUT_BUDGET_TOO_SMALL");
    }
}

#[test]
fn result_file_and_items_path_follow_cli_craft_contract() {
    let dir = tempfile::tempdir().unwrap();
    let out_path = dir.path().join("schema.json");
    let out_str = out_path.to_str().unwrap();

    let saved = success(&["schema", "--limit", "2", "--result-file", out_str]);
    assert_eq!(saved["saved"], true);
    let raw = std::fs::read_to_string(&out_path).unwrap();
    assert_eq!(saved["bytes"], raw.len());
    let parsed: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 2);

    let exists = run(&["schema", "--limit", "1", "--result-file", out_str]);
    assert_eq!(exists.status.code(), Some(3));
    assert!(exists.stdout.is_empty());
    let err: Value = serde_json::from_slice(&exists.stderr).unwrap();
    assert_eq!(err["error"]["code"], "OUTPUT_PATH_EXISTS");

    let small_budget = run(&[
        "schema",
        "--limit",
        "1",
        "--max-bytes",
        "63",
        "--result-file",
        dir.path().join("unused.json").to_str().unwrap(),
    ]);
    assert_eq!(small_budget.status.code(), Some(3));
    let err: Value = serde_json::from_slice(&small_budget.stderr).unwrap();
    assert_eq!(err["error"]["code"], "OUTPUT_BUDGET_TOO_SMALL");
    assert!(!dir.path().join("unused.json").exists());

    let bad_ptr = run(&["schema", "--items-path", "items"]);
    assert_eq!(bad_ptr.status.code(), Some(3));

    let paged = success(&[
        "start-here",
        "--items-path",
        "/recipes",
        "--page-size",
        "2",
        "--offset",
        "1",
        "--fields",
        "id",
    ]);
    assert_eq!(paged["recipes"].as_array().unwrap().len(), 2);
    assert!(paged["recipes"][0].as_object().unwrap().len() == 1);
    assert!(paged["recipes"][0].get("id").is_some());
}

#[test]
fn every_write_needs_yes_and_reads_do_not() {
    for args in [
        vec!["products-create", "--name", r#"{"es":"x"}"#],
        vec!["orders-close", "--id", "1"],
        vec!["api-request", "--method", "POST", "--path", "/pages"],
    ] {
        let result = run(&args);
        assert_eq!(result.status.code(), Some(3), "{args:?}");
        let err: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(err["error"]["code"], "CONFIRMATION_REQUIRED");
    }
    for (args, confirm) in [
        (
            vec!["products-create", "--name", r#"{"es":"x"}"#, "--dry-run"],
            true,
        ),
        (vec!["api-request", "--path", "/store", "--dry-run"], false),
        (vec!["products-list", "--dry-run"], false),
    ] {
        assert_eq!(success(&args)["requires_confirmation"], confirm, "{args:?}");
    }
    // A read gets past the confirmation and stops at the missing credentials.
    let read = run(&["store", "get"]);
    assert_eq!(read.status.code(), Some(4));
    let err: Value = serde_json::from_slice(&read.stderr).unwrap();
    assert_eq!(err["error"]["code"], "AUTH_ERROR");
}

#[test]
fn large_catalog_is_paged_and_unknown_names_suggest_commands() {
    let page = success(&["schema"]);
    assert_eq!(page["total"], 248);
    assert_eq!(page["truncated"], true);
    assert_eq!(page["next_offset"], 50);
    assert_eq!(page["items"].as_array().unwrap().len(), 50);
    let last = success(&["schema", "--offset", "200"]);
    assert_eq!(last["next_offset"], Value::Null);
    assert_eq!(last["items"].as_array().unwrap().len(), 48);
    assert_eq!(
        success(&["schema", "--full"]).as_array().unwrap().len(),
        248
    );
    assert!(
        !success(&["schema", "--search", "stock variants"])
            .as_array()
            .unwrap()
            .is_empty()
    );
    let bad = run(&["list-products"]);
    assert_eq!(bad.status.code(), Some(2));
    let err: Value = serde_json::from_slice(&bad.stderr).unwrap();
    assert!(
        err["error"]["details"]["similar"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == "products-list")
    );
    let secrets = run(&["store", "get", "--show-secrets"]);
    assert_eq!(secrets.status.code(), Some(3));
}

#[test]
fn legacy_exec_confirms_writes_and_keeps_existing_files() {
    for args in [
        vec!["call", "products-delete", "--arg", "id=1"],
        vec![
            "exec",
            "tiendanube_products_create",
            "--params",
            r#"{"name":{"es":"x"}}"#,
        ],
    ] {
        let result = run(&args);
        assert_eq!(result.status.code(), Some(3), "{args:?}");
        let body: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert!(body["error"].as_str().unwrap().contains("--yes"));
    }
    let plan = success(&["call", "products-delete", "--arg", "id=1", "--dry-run"]);
    assert_eq!(plan["requires_confirmation"], true);

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("mine.json");
    let out_str = out.to_str().unwrap();
    std::fs::write(&out, "keep").unwrap();
    let result = run(&["call", "start-here", "--out", out_str]);
    assert!(!result.status.success());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "keep");
    success(&["call", "start-here", "--out", out_str, "--overwrite"]);
    assert_ne!(std::fs::read_to_string(&out).unwrap(), "keep");

    // A call that fails leaves no empty reservation behind.
    let unused = dir.path().join("unused.json");
    let result = run(&["call", "store-get", "--out", unused.to_str().unwrap()]);
    assert_eq!(result.status.code(), Some(4));
    assert!(!unused.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
