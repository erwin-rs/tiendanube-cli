#![forbid(unsafe_code)]
//! Derived from Cli-craft 0.2 (Apache-2.0, see LICENSE-Cli-craft).
//! The reviewed flag map is generated at development time. Dispatch shares
//! the native implementation with MCP and never starts a transport.
use crate::server::Server;
use serde_json::{Value, json};
use std::process::ExitCode;
use std::{collections::BTreeMap, env, io::Read};

const NAME: &str = "tiendanube";
type Error = (i32, String);
type Result<T> = std::result::Result<T, Error>;
fn invalid(s: &str) -> Error {
    (3, s.into())
}
fn failure(s: &str) -> Error {
    (1, s.into())
}
fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn text(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        s.to_owned()
    } else {
        v.to_string()
    }
}
fn catalog() -> Result<Vec<Value>> {
    let mut data: Value = serde_json::from_str(include_str!("data/mcp_contract.json"))
        .map_err(|_| failure("invalid embedded catalog"))?;
    let mut flags: Value = serde_json::from_str(include_str!("data/flags.json"))
        .map_err(|_| failure("invalid embedded flags"))?;
    let tools = data["tools"]
        .as_array_mut()
        .ok_or_else(|| failure("missing tools"))?;
    Ok(tools
        .iter_mut()
        .map(|tool| {
            let id = string(&tool["name"]);
            let mut schema = tool["inputSchema"].clone();
            schema["additionalProperties"] = json!(false);
            json!({"command":crate::cli_exec::slugify(id),"id":id,"summary":tool["title"],
            "input_schema":schema, "flags":flags[id].take(),
            "destructive":tool["annotations"]["destructiveHint"]==true})
        })
        .collect())
}
fn redact(v: &mut Value) {
    match v {
        Value::Object(obj) => {
            for (k, x) in obj {
                let key = k.to_ascii_lowercase();
                if [
                    "secret",
                    "token",
                    "password",
                    "authorization",
                    "api_key",
                    "api-key",
                    "apikey",
                    "credential",
                    "cookie",
                ]
                .iter()
                .any(|s| key.contains(s))
                    || key == "key"
                {
                    *x = json!("[REDACTED]");
                } else {
                    redact(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(redact),
        _ => {}
    }
}

#[derive(Default)]
struct Options {
    flags: BTreeMap<String, String>,
    dry: bool,
    yes: bool,
    help: bool,
    describe: bool,
    fields: Option<String>,
    bytes: Option<usize>,
    page: Option<usize>,
    offset: usize,
    params: Option<String>,
    stdin: bool,
}

fn parse(args: Vec<String>) -> Result<(String, Options)> {
    let mut opts = Options::default();
    let mut cmd = vec![];
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(String::from)
                .or_else(|| iter.next().filter(|v| !v.starts_with("--")))
                .ok_or_else(|| {
                    (
                        2,
                        format!("missing value for {key} (use = for values starting with --)"),
                    )
                })
        };
        if inline.is_some()
            && matches!(
                key,
                "--json"
                    | "--dry-run"
                    | "--yes"
                    | "--describe"
                    | "--stdin"
                    | "--no-input"
                    | "--help"
                    | "--version"
            )
        {
            return Err((2, format!("unexpected value for {key}")));
        }
        match key {
            "--" => return Err(invalid("unexpected trailing arguments")),
            "--json" | "--no-input" => {}
            "--dry-run" => opts.dry = true,
            "--yes" => opts.yes = true,
            "--help" | "-h" => opts.help = true,
            "--describe" => opts.describe = true,
            "--version" | "-V" => cmd.push("version".into()),
            "--fields" => opts.fields = Some(value()?),
            "--max-bytes" => {
                opts.bytes = Some(
                    value()?
                        .parse()
                        .map_err(|_| invalid("invalid byte limit"))?,
                )
            }
            "--page-size" => {
                opts.page = Some(value()?.parse().map_err(|_| invalid("invalid page size"))?)
            }
            "--offset" => opts.offset = value()?.parse().map_err(|_| invalid("invalid offset"))?,
            "--params" => opts.params = Some(value()?),
            "--stdin" => opts.stdin = true,
            _ if key.starts_with("--") => {
                if opts.flags.insert(key[2..].to_string(), value()?).is_some() {
                    return Err(invalid("duplicate option"));
                }
            }
            _ if key.starts_with('-') => return Err((2, "unknown option".into())),
            _ => cmd.push(arg),
        }
    }
    Ok((cmd.join(" "), opts))
}

fn input(op: &Value, opts: &Options) -> Result<Value> {
    if (opts.stdin as usize + opts.params.is_some() as usize + (!opts.flags.is_empty()) as usize)
        > 1
    {
        return Err(invalid("choose flags, --params or --stdin"));
    }
    let mut params = if opts.stdin {
        let mut data = Vec::new();
        std::io::stdin()
            .take(16777217)
            .read_to_end(&mut data)
            .map_err(|_| failure("stdin read failed"))?;
        if data.len() > 16777216 {
            return Err(invalid("stdin exceeds 16 MiB"));
        }
        serde_json::from_slice(&data).map_err(|_| invalid("expected JSON on stdin"))?
    } else if let Some(s) = &opts.params {
        serde_json::from_str(s).map_err(|_| invalid("expected JSON parameters"))?
    } else {
        json!({})
    };
    if !params.is_object() {
        return Err(invalid("expected a JSON object"));
    }
    for (flag, raw) in &opts.flags {
        let key = op["flags"]
            .get(flag)
            .and_then(Value::as_str)
            .ok_or_else(|| (2, format!("unknown option --{flag}")))?;
        let ty = &op["input_schema"]["properties"][key]["type"];
        params[key] =
            if ty == "string" || ty.as_array().is_some_and(|a| a.contains(&json!("string"))) {
                json!(raw)
            } else if ty.is_null() {
                serde_json::from_str(raw).unwrap_or_else(|_| json!(raw))
            } else {
                serde_json::from_str(raw).map_err(|_| invalid(&format!("--{flag} expects {ty}")))?
            };
    }
    let validator = jsonschema::validator_for(&op["input_schema"])
        .map_err(|_| failure("invalid embedded parameter schema"))?;
    if let Err(e) = validator.validate(&params) {
        return Err(invalid(&format!(
            "invalid input at '{}' ({}) — run {NAME} schema {}",
            e.instance_path(),
            e.schema_path(),
            string(&op["command"])
        )));
    }
    Ok(params)
}
async fn execute(cmd: &str, opts: &Options) -> Result<Option<Value>> {
    let schema = cmd == "schema" || cmd.starts_with("schema ") || opts.describe;
    let path = cmd
        .strip_prefix("schema ")
        .unwrap_or(if cmd == "schema" { "" } else { cmd });
    let alias = path.replace([' ', '_'], "-");
    let path = alias.strip_prefix("tiendanube-").unwrap_or(&alias);
    if path == "version" {
        return Ok(Some(
            json!({"name":NAME,"version":env!("CARGO_PKG_VERSION"),"schema_version":"1"}),
        ));
    }
    let ops = catalog()?;
    if schema && path.is_empty() {
        let items:Vec<_>=ops.iter().map(|op|json!({"command":op["command"],"summary":op["summary"],"destructive":op["destructive"]})).collect();
        return Ok(Some(json!(items)));
    }
    if path.is_empty() || opts.help {
        let prefix = format!("{path}-");
        let mut found = false;
        if path.is_empty() {
            println!(
                "Tiendanube / Nuvemshop\n  tiendanube products list --per-page 5 --dry-run\n  tiendanube schema [COMMAND]\n  tiendanube tools -s stock --json\n  tiendanube login | configure | doctor --offline --json\n  tiendanube serve             Optional MCP transport\n  tiendanube help              Administration and compatibility\n"
            );
        }
        for op in &ops {
            let name = string(&op["command"]);
            if !path.is_empty() && name != path && !name.starts_with(&prefix) {
                continue;
            }
            found = true;
            println!(
                "  {:38} {}{}",
                name,
                string(&op["summary"]),
                if op["destructive"] == true {
                    " [--yes]"
                } else {
                    ""
                }
            );
            if name == path
                && let Some(flags) = op["flags"].as_object()
            {
                for (f, key) in flags {
                    let property = &op["input_schema"]["properties"][string(key)];
                    let required = op["input_schema"]["required"]
                        .as_array()
                        .is_some_and(|r| r.contains(key));
                    println!(
                        "    --{f} <{}> {}{}",
                        text(&property["type"]),
                        if required { "required " } else { "" },
                        string(&property["description"])
                    );
                }
            }
        }
        if !found {
            return Err((2, format!("unknown command, run {NAME} schema")));
        }
        println!(
            "Options: --json --describe --params JSON --stdin --dry-run --yes --fields a,b --page-size N --offset N --max-bytes N"
        );
        return Ok(None);
    }
    let op = ops
        .iter()
        .find(|o| o["command"] == path)
        .ok_or_else(|| (2, format!("unknown command, run {NAME} schema")))?;
    if schema {
        return Ok(Some(op.clone()));
    }
    let params = input(op, opts)?;
    if op["destructive"] == true && !opts.dry && !opts.yes {
        return Err(invalid("destructive command requires --yes"));
    }
    let server = Server::new(true).map_err(|_| failure("cannot initialize native backend"))?;
    let id = string(&op["id"]);
    let Value::Object(args) = params else {
        return Err(invalid("expected object"));
    };
    if opts.dry {
        let mut plan = server.plan(id, args).map_err(|e| invalid(&e.to_string()))?;
        plan["command"] = json!(path);
        plan["backend"] = json!("native");
        plan["destructive"] = op["destructive"].clone();
        return Ok(Some(plan));
    }
    let result = server
        .invoke_tool(id, Some(args))
        .await
        .map_err(|e| failure(&e.to_string()))?;
    if result.is_error == Some(true) {
        return Err(failure(
            "operation failed. Check the command schema and permissions.",
        ));
    }
    let mut value = result
        .structured_content
        .unwrap_or_else(|| json!(result.content));
    redact(&mut value);
    Ok(Some(value))
}
fn output(mut v: Value, opts: &Options) -> Result<String> {
    if let Some(a) = v.as_array_mut() {
        let size = opts.page.unwrap_or(a.len());
        *a = std::mem::take(a)
            .into_iter()
            .skip(opts.offset)
            .take(size)
            .collect();
    }
    if !opts.dry
        && let Some(fields) = &opts.fields
    {
        let project = |item: &mut Value| -> Result<()> {
            let obj = item
                .as_object_mut()
                .ok_or_else(|| invalid("field selection needs an object"))?;
            if fields.split(',').any(|f| !obj.contains_key(f)) {
                return Err(invalid("unknown field"));
            }
            obj.retain(|k, _| fields.split(',').any(|f| f == k));
            Ok(())
        };
        if let Some(a) = v.as_array_mut() {
            for x in a {
                project(x)?
            }
        } else {
            project(&mut v)?
        }
    }
    let out = v.to_string();
    if opts.bytes.is_some_and(|n| out.len() > n) {
        return Ok(json!({"truncated":true,"bytes":out.len(),"hint":"narrow --fields or increase --max-bytes"}).to_string());
    }
    Ok(out)
}
async fn start() -> Result<()> {
    let (cmd, opts) = parse(env::args().skip(1).collect())?;
    if let Some(v) = execute(&cmd, &opts).await? {
        use std::io::Write;
        let _ = writeln!(std::io::stdout().lock(), "{}", output(v, &opts)?);
    }
    Ok(())
}
pub async fn run() -> ExitCode {
    if let Err((code, message)) = start().await {
        eprintln!(
            "{}",
            json!({"ok":false,"error":{"code":code,"message":message,"retryable":code==5,"recovery_hint":format!("{NAME} schema")}})
        );
        return ExitCode::from(code as u8);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_command_has_a_valid_contract() {
        let ops = catalog().unwrap();
        assert_eq!(ops.len(), 248);
        for op in &ops {
            jsonschema::validator_for(&op["input_schema"]).unwrap();
            let mut keys: Vec<_> = op["flags"]
                .as_object()
                .unwrap()
                .values()
                .map(string)
                .collect();
            let mut properties: Vec<_> = op["input_schema"]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort();
            properties.sort();
            assert_eq!(keys, properties, "{}", op["id"]);
            let mut opts = Options::default();
            opts.flags.insert("unknown!flag".into(), "x".into());
            assert!(input(op, &opts).is_err());
        }
    }
    #[test]
    fn fields_and_secrets() {
        let mut v = json!([{"token":"secret","id":1}]);
        redact(&mut v);
        assert_eq!(v[0]["token"], "[REDACTED]");
        assert_eq!(
            output(
                v,
                &Options {
                    fields: Some("id".into()),
                    ..Default::default()
                }
            )
            .unwrap(),
            r#"[{"id":1}]"#
        );
    }
}
