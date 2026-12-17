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
fn v03_introspection_ndjson_truncation_and_format_disambiguation() {
    let ver = success(&["--version", "--json"]);
    assert_eq!(ver["name"], "tiendanube");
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
