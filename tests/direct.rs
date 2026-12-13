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
        }
    }
}
