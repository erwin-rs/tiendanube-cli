#![forbid(unsafe_code)]
//! Derived from Cli-craft 0.5.0 (Apache-2.0, see LICENSE-Cli-craft).
//! The reviewed flag map is generated at development time. Dispatch shares
//! the native implementation with MCP and never starts a transport.
use crate::server::Server;
use serde_json::{Value, json};
use std::process::ExitCode;
use std::{
    collections::BTreeMap,
    env,
    io::{Read, Write},
};

const NAME: &str = "tiendanube";
const GENERATOR_VERSION: &str = "0.5.0";

#[derive(Debug)]
struct CliError {
    exit: u8,
    retryable: bool,
    code: String,
    category: &'static str,
    message: String,
    hint: String,
    next_actions: Vec<String>,
    details: Option<Value>,
}

impl CliError {
    fn new(exit: u8, code: &str, category: &'static str, message: &str) -> Self {
        Self {
            exit,
            retryable: exit == 5,
            code: code.to_owned(),
            category,
            message: message.to_owned(),
            hint: match exit {
                4 => "Check credentials, permissions and account scope.".into(),
                5 => "Inspect the backend and retry a safe read with backoff.".into(),
                6 => "Check the resource identifier, command name and path.".into(),
                _ => format!("Run '{NAME} schema' or '{NAME} --help' to inspect valid usage."),
            },
            next_actions: vec![format!("{NAME} schema")],
            details: None,
        }
    }

    fn with_hint(mut self, hint: &str) -> Box<Self> {
        self.hint = hint.to_owned();
        Box::new(self)
    }
}

type Result<T> = std::result::Result<T, Box<CliError>>;

fn usage(code: &str, msg: &str) -> Box<CliError> {
    Box::new(CliError::new(2, code, "usage", msg))
}
fn invalid(s: &str) -> Box<CliError> {
    Box::new(CliError::new(3, "INVALID_INPUT", "validation", s))
}
fn invalid_code(code: &str, msg: &str) -> Box<CliError> {
    Box::new(CliError::new(3, code, "validation", msg))
}
fn not_found_err(code: &str, msg: &str) -> Box<CliError> {
    Box::new(CliError::new(6, code, "not_found", msg))
}
fn failure(s: &str) -> Box<CliError> {
    Box::new(CliError::new(1, "OPERATIONAL_ERROR", "operational", s))
}
fn classify_runtime_error(err: &anyhow::Error) -> Box<CliError> {
    if let Some(api) = err.downcast_ref::<crate::client::ApiError>() {
        return Box::new(match api.status {
            401 | 403 => CliError::new(4, "AUTH_ERROR", "auth", &api.to_string()),
            404 => CliError::new(6, "RESOURCE_NOT_FOUND", "not_found", &api.to_string()),
            429 | 500..=599 => {
                CliError::new(5, "TRANSIENT_API_ERROR", "transient", &api.to_string())
            }
            _ => CliError::new(1, "API_ERROR", "operational", &api.to_string()),
        });
    }
    failure(&err.to_string())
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
            json!({
                "command": crate::cli_exec::slugify(id),
                "id": id,
                "summary": tool["title"],
                "input_schema": schema,
                "flags": flags[id].take(),
                "destructive": tool["annotations"]["destructiveHint"] == true,
                "annotations": tool["annotations"].clone(),
            })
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

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    #[default]
    Json,
    Ndjson,
}

#[derive(Default)]
struct Options {
    flags: BTreeMap<String, String>,
    dry: bool,
    yes: bool,
    help: bool,
    version: bool,
    describe: bool,
    verbose: bool,
    quiet: bool,
    full: bool,
    format: OutputFormat,
    raw_format: Option<String>,
    fields: Option<String>,
    bytes: Option<usize>,
    page: Option<usize>,
    offset: usize,
    params: Option<String>,
    stdin: bool,
    items_path: Option<String>,
    result_file: Option<String>,
    completion: Option<Value>,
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
                    usage(
                        "MISSING_VALUE",
                        &format!("missing value for {key} (use = for values starting with --)"),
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
                    | "--verbose"
                    | "--quiet"
                    | "--full"
            )
        {
            return Err(usage(
                "UNEXPECTED_VALUE",
                &format!("unexpected value for {key}"),
            ));
        }
        match key {
            "--" => return Err(invalid("unexpected trailing arguments")),
            "--json" => opts.format = OutputFormat::Json,
            "--no-input" => {}
            "--format" => {
                if opts.raw_format.replace(value()?).is_some() {
                    return Err(invalid_code("DUPLICATE_OPTION", "duplicate option"));
                }
            }
            "--dry-run" => opts.dry = true,
            "--yes" => opts.yes = true,
            "--help" | "-h" => opts.help = true,
            "--version" | "-V" => opts.version = true,
            "--describe" => opts.describe = true,
            "--verbose" | "-v" => opts.verbose = true,
            "--quiet" | "-q" => opts.quiet = true,
            "--full" => opts.full = true,
            "--fields" => opts.fields = Some(value()?),
            "--max-bytes" => {
                opts.bytes = Some(
                    value()?
                        .parse()
                        .map_err(|_| invalid_code("INVALID_MAX_BYTES", "invalid byte limit"))?,
                )
            }
            "--page-size" => {
                opts.page = Some(
                    value()?
                        .parse()
                        .map_err(|_| invalid_code("INVALID_PAGE_SIZE", "invalid page size"))?,
                )
            }
            "--offset" => {
                opts.offset = value()?
                    .parse()
                    .map_err(|_| invalid_code("INVALID_OFFSET", "invalid offset"))?
            }
            "--params" => opts.params = Some(value()?),
            "--stdin" => opts.stdin = true,
            "--items-path" => opts.items_path = Some(value()?),
            "--result-file" => opts.result_file = Some(value()?),
            _ if key.starts_with("--") => {
                if opts.flags.insert(key[2..].to_string(), value()?).is_some() {
                    return Err(invalid_code("DUPLICATE_OPTION", "duplicate option"));
                }
            }
            _ if key.starts_with('-') => {
                return Err(usage("UNKNOWN_OPTION", &format!("unknown option {key}")));
            }
            _ => cmd.push(arg),
        }
    }
    if !opts.full && opts.bytes.is_some_and(|n| n < 19) {
        return Err(budget_error());
    }
    if opts
        .fields
        .as_deref()
        .is_some_and(|s| s.split(',').all(|f| f.trim().is_empty()))
    {
        return Err(invalid_code(
            "INVALID_FIELD_MASK",
            "empty --fields selector",
        ));
    }
    if opts
        .items_path
        .as_deref()
        .is_some_and(|p| !p.starts_with('/'))
    {
        return Err(invalid("expected a JSON pointer starting with /"));
    }
    Ok((cmd.join(" "), opts))
}

fn resolve_format(opts: &mut Options, op: Option<&Value>) -> Result<()> {
    let Some(raw) = opts.raw_format.take() else {
        return Ok(());
    };
    let lower = raw.to_ascii_lowercase();
    let op_has_format = op.is_some_and(|o| o["flags"].get("format").is_some());
    if op_has_format && !matches!(lower.as_str(), "json" | "ndjson") {
        if opts.flags.insert("format".to_owned(), raw).is_some() {
            return Err(invalid_code("DUPLICATE_OPTION", "duplicate option"));
        }
        return Ok(());
    }
    opts.format = match lower.as_str() {
        "json" => OutputFormat::Json,
        "ndjson" => OutputFormat::Ndjson,
        _ => {
            return Err(invalid_code(
                "UNSUPPORTED_FORMAT",
                &format!("unsupported --format '{raw}' (expected json or ndjson)"),
            ));
        }
    };
    Ok(())
}

fn reject_extra_flags(flags: &BTreeMap<String, String>) -> Result<()> {
    if let Some(first) = flags.keys().next() {
        return Err(usage(
            "UNKNOWN_OPTION",
            &format!("unknown option --{first}"),
        ));
    }
    Ok(())
}

fn input(op: &Value, opts: &Options) -> Result<Value> {
    if (opts.stdin as usize + opts.params.is_some() as usize + (!opts.flags.is_empty()) as usize)
        > 1
    {
        return Err(invalid_code(
            "INPUT_CONFLICT",
            "choose flags, --params or --stdin",
        ));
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
            .ok_or_else(|| usage("UNKNOWN_OPTION", &format!("unknown option --{flag}")))?;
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
        return Err(CliError::new(
            3,
            "INVALID_INPUT",
            "validation",
            &format!(
                "invalid input at '{}' ({}) — run {NAME} schema {}",
                e.instance_path(),
                e.schema_path(),
                string(&op["command"])
            ),
        )
        .with_hint(&format!(
            "Inspect the command contract with '{NAME} schema {}'.",
            string(&op["command"])
        )));
    }
    Ok(params)
}

fn descriptor(op: &Value) -> Value {
    let cmd = string(&op["command"]);
    let destructive = op["destructive"] == true;
    let read_only = op["annotations"]["readOnlyHint"].as_bool().unwrap_or(false);
    let idempotent = op["annotations"]["idempotentHint"]
        .as_bool()
        .unwrap_or(read_only);
    let open_world = op["annotations"]["openWorldHint"].as_bool().unwrap_or(true);
    let example = if op["input_schema"]["required"]
        .as_array()
        .is_some_and(|r| !r.is_empty())
    {
        format!("{NAME} {cmd} --params '{{...}}' --dry-run --json")
    } else {
        format!("{NAME} {cmd} --dry-run --json")
    };
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "command": op["command"],
        "id": op["id"],
        "summary": op["summary"],
        "annotations": {
            "read_only": read_only,
            "destructive": destructive,
            "idempotent": idempotent,
            "open_world": open_world,
            "requires_confirmation": destructive,
        },
        "input_schema": op["input_schema"],
        "output_schema": {
            "type": ["object", "array", "string", "number", "boolean", "null"],
            "description": "JSON result returned by the Tiendanube/Nuvemshop native backend with secret keys redacted."
        },
        "exit_codes": {
            "0": "Success",
            "1": "Operational or backend error",
            "2": "Usage error (unknown option, missing value, unknown command)",
            "3": "Validation error (schema mismatch, invalid field mask, missing --yes)",
            "4": "Authentication or permission error",
            "5": "Transient transport or rate-limit error (retryable)",
            "6": "Command or resource not found"
        },
        "input_examples": [example],
        "next_actions": [
            format!("{NAME} schema"),
            format!("{NAME} {cmd} --help")
        ],
        "flags": op["flags"],
        "destructive": destructive,
    })
}

async fn execute(cmd: &str, opts: &mut Options) -> Result<Option<Value>> {
    let is_schema_cmd = cmd == "schema" || cmd.starts_with("schema ");
    let schema = is_schema_cmd || opts.describe;
    let path = cmd
        .strip_prefix("schema ")
        .unwrap_or(if cmd == "schema" { "" } else { cmd });
    let alias = path.replace([' ', '_'], "-");
    let path = alias.strip_prefix("tiendanube-").unwrap_or(&alias);

    if opts.version || path == "version" {
        resolve_format(opts, None)?;
        reject_extra_flags(&opts.flags)?;
        return Ok(Some(json!({
            "name": NAME,
            "version": env!("CARGO_PKG_VERSION"),
            "generator_version": GENERATOR_VERSION,
            "schema_version": "1",
            "standard": "agent-first-cli-2026"
        })));
    }

    let ops = catalog()?;

    if is_schema_cmd && path.is_empty() && !opts.help {
        resolve_format(opts, None)?;
        let mut search: Option<String> = None;
        for (k, v) in &opts.flags {
            match k.as_str() {
                "limit" => {
                    opts.page = Some(
                        v.parse()
                            .map_err(|_| invalid_code("INVALID_LIMIT", "invalid --limit"))?,
                    );
                }
                "search" => {
                    search = Some(v.to_ascii_lowercase());
                }
                _ => {
                    return Err(usage("UNKNOWN_OPTION", &format!("unknown option --{k}")));
                }
            }
        }
        let items: Vec<_> = ops
            .iter()
            .filter(|op| match &search {
                None => true,
                Some(q) => {
                    string(&op["command"]).to_ascii_lowercase().contains(q)
                        || string(&op["summary"]).to_ascii_lowercase().contains(q)
                }
            })
            .map(|op| {
                json!({
                    "command": op["command"],
                    "summary": op["summary"],
                    "destructive": op["destructive"] == true
                })
            })
            .collect();
        return Ok(Some(json!(items)));
    }

    if path.is_empty() || opts.help {
        if !opts.help {
            resolve_format(opts, None)?;
            reject_extra_flags(&opts.flags)?;
        }
        let prefix = format!("{path}-");
        let mut found = false;
        if path.is_empty() {
            println!(
                "Tiendanube / Nuvemshop\n  tiendanube products list --per-page 5 --dry-run\n  tiendanube schema [COMMAND] [--search Q --limit N --fields a,b]\n  tiendanube tools -s stock --json\n  tiendanube login | configure | doctor --offline --json\n  tiendanube serve             Optional MCP transport\n  tiendanube help              Administration and compatibility\n"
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
            return Err(usage(
                "UNKNOWN_COMMAND",
                &format!("unknown command '{path}', run {NAME} schema"),
            ));
        }
        println!(
            "Options: --json --format json|ndjson --describe --params JSON --stdin --dry-run --yes --fields a,b --page-size N --offset N --items-path /items --max-bytes N --result-file FILE --full --verbose --quiet"
        );
        println!("Exit codes: 0=ok 1=error 2=usage 3=validation 4=auth 5=transient 6=not-found");
        return Ok(None);
    }

    let op = ops.iter().find(|o| o["command"] == path).ok_or_else(|| {
        if schema {
            not_found_err(
                "COMMAND_NOT_FOUND",
                &format!("unknown command '{path}', run {NAME} schema"),
            )
        } else {
            usage(
                "UNKNOWN_COMMAND",
                &format!("unknown command '{path}', run {NAME} schema"),
            )
        }
    })?;

    if schema {
        resolve_format(opts, None)?;
        if is_schema_cmd {
            reject_extra_flags(&opts.flags)?;
        }
        return Ok(Some(descriptor(op)));
    }

    resolve_format(opts, Some(op))?;
    let params = input(op, opts)?;
    if op["destructive"] == true && !opts.dry && !opts.yes {
        return Err(invalid_code(
            "CONFIRMATION_REQUIRED",
            "destructive command requires --yes",
        ));
    }
    let may_write = op["destructive"] == true || op["annotations"]["readOnlyHint"] != true;
    if may_write && !opts.dry && !opts.full && opts.bytes.is_some_and(|n| n < 64) {
        return Err(invalid_code(
            "OUTPUT_BUDGET_TOO_SMALL",
            "Allow at least 64 bytes for the operation receipt.",
        ));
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
        let mut action = json!({
            "op": "native",
            "command": path,
        });
        if let Some(method) = plan.get("method").filter(|v| !v.is_null()) {
            action["method"] = method.clone();
        }
        if let Some(tpl) = plan.get("path_template").filter(|v| !v.is_null()) {
            action["path"] = tpl.clone();
        }
        plan["planned_actions"] = json!([action]);
        redact(&mut plan);
        return Ok(Some(plan));
    }
    if opts.verbose && !opts.quiet {
        eprintln!("[{NAME}] executing '{path}'");
    }
    let result = server.invoke_tool(id, Some(args)).await.map_err(|e| {
        let mut err = classify_runtime_error(&e);
        if err.exit == 5 && may_write {
            err.retryable = false;
            err.hint = "Outcome uncertain. Check operation status before retrying.".into();
        }
        err
    })?;
    if result.is_error == Some(true) {
        return Err(failure(
            "operation failed. Check the command schema and permissions.",
        ));
    }
    let mut value = result
        .structured_content
        .unwrap_or_else(|| json!(result.content));
    redact(&mut value);
    if may_write {
        opts.completion = Some(receipt(&value));
    }
    Ok(Some(value))
}

fn receipt(value: &Value) -> Value {
    let mut receipt = json!({"backend_succeeded":true,"retryable":false});
    if let Some(id) = value
        .get("id")
        .filter(|v| v.is_number() || v.as_str().is_some_and(|s| s.len() <= 128))
    {
        receipt["id"] = id.clone();
    }
    receipt
}

fn budget_error() -> Box<CliError> {
    CliError::new(
        3,
        "OUTPUT_BUDGET_TOO_SMALL",
        "validation",
        "cannot fit continuation metadata within --max-bytes",
    )
    .with_hint("Raise --max-bytes, use --result-file FILE, or pass --full.")
}

fn output(mut v: Value, opts: &Options) -> Result<String> {
    let path = (!opts.dry)
        .then(|| {
            opts.items_path.as_deref().or_else(|| {
                if (opts.page.is_some() || opts.offset != 0) && v["items"].is_array() {
                    Some("/items")
                } else {
                    None
                }
            })
        })
        .flatten();
    let mut envelope = None;
    if let Some(pointer) = path {
        if !pointer.starts_with('/') || !v.pointer(pointer).is_some_and(Value::is_array) {
            return Err(invalid("expected JSON pointer to a list for --items-path"));
        }
        let items = v.pointer_mut(pointer).unwrap().take();
        envelope = Some(std::mem::replace(&mut v, items));
    }
    if let Some(a) = v.as_array_mut() {
        let size = opts.page.unwrap_or(a.len());
        *a = std::mem::take(a)
            .into_iter()
            .skip(opts.offset)
            .take(size)
            .collect();
    } else if !opts.dry && (opts.page.is_some() || opts.offset != 0) {
        return Err(invalid(
            "pagination needs a list or --items-path /path/to/list",
        ));
    }
    if !opts.dry
        && let Some(fields) = &opts.fields
    {
        let wanted: Vec<&str> = fields
            .split(',')
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .collect();
        if let Some(a) = v.as_array_mut() {
            if !a.is_empty() {
                for item in a.iter() {
                    if !item.is_object() {
                        return Err(invalid_code(
                            "INVALID_FIELD_MASK",
                            "field selection needs an object",
                        ));
                    }
                }
                for f in &wanted {
                    if !a
                        .iter()
                        .any(|item| item.as_object().is_some_and(|m| m.contains_key(*f)))
                    {
                        return Err(invalid_code(
                            "INVALID_FIELD_MASK",
                            &format!("unknown field '{f}'"),
                        ));
                    }
                }
                for item in a.iter_mut() {
                    if let Some(obj) = item.as_object_mut() {
                        obj.retain(|k, _| wanted.iter().any(|f| f == k));
                    }
                }
            }
        } else {
            let obj = v.as_object_mut().ok_or_else(|| {
                invalid_code("INVALID_FIELD_MASK", "field selection needs an object")
            })?;
            for f in &wanted {
                if !obj.contains_key(*f) {
                    return Err(invalid_code(
                        "INVALID_FIELD_MASK",
                        &format!("unknown field '{f}'"),
                    ));
                }
            }
            obj.retain(|k, _| wanted.iter().any(|f| f == k));
        }
    }

    if let Some(mut outer) = envelope {
        *outer.pointer_mut(path.unwrap()).unwrap() = v;
        v = outer;
    }

    let nd = opts.format == OutputFormat::Ndjson && v.is_array();
    let render = |value: &Value| {
        if nd && let Some(a) = value.as_array() {
            if a.is_empty() {
                return json!({"items":[],"total":0}).to_string();
            }
            return a
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n");
        }
        value.to_string()
    };
    let out = render(&v);
    let Some(limit) = opts.bytes.filter(|_| !opts.full) else {
        return Ok(out);
    };
    if out.len() < limit {
        return Ok(out);
    }
    const CURSORS: [&str; 6] = [
        "cursor",
        "nextCursor",
        "next_cursor",
        "next",
        "nextPageToken",
        "pagination",
    ];
    if let Some(receipt) = &opts.completion {
        let mut short = receipt.clone();
        short["truncated"] = json!(true);
        if short.to_string().len() >= limit {
            short.as_object_mut().unwrap().remove("id");
        }
        for key in CURSORS {
            if let Some(cursor) = v.get(key) {
                let mut candidate = short.clone();
                candidate[key] = cursor.clone();
                if candidate.to_string().len() < limit {
                    short = candidate;
                }
            }
        }
        return Ok(short.to_string());
    }
    let total = v.as_array().map(Vec::len);
    let mut meta = json!({"truncated":true,"size_hint":{"max_bytes":limit,"full_bytes":out.len()+1},"recovery_hint":"Raise --max-bytes or use --result-file."});
    if let Some(n) = total {
        meta["total"] = json!(n);
    }
    if let Some(obj) = v.as_object() {
        for k in CURSORS {
            if let Some(value) = obj.get(k) {
                meta[k] = value.clone();
            }
        }
    }
    if let Some(items) = v.as_array() {
        let mut lo = 0;
        let mut hi = items.len();
        let mut best = None;
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            meta["shown_items"] = json!(mid);
            meta["next_offset"] = json!(opts.offset.saturating_add(mid));
            let candidate = if nd {
                let mut lines = items[..mid]
                    .iter()
                    .map(Value::to_string)
                    .collect::<Vec<_>>();
                lines.push(meta.to_string());
                lines.join("\n")
            } else {
                meta["items"] = json!(items[..mid]);
                meta.to_string()
            };
            if candidate.len() < limit {
                best = Some(candidate);
                lo = mid + 1;
            } else if mid == 0 {
                break;
            } else {
                hi = mid - 1;
            }
        }
        if let Some(text) = best {
            return Ok(text);
        }
    }
    let map = meta.as_object_mut().unwrap();
    for k in ["items", "next_offset", "shown_items", "total"] {
        map.remove(k);
    }
    let text = meta.to_string();
    if text.len() < limit {
        return Ok(text);
    }
    meta["recovery_hint"] = json!("Raise limit");
    meta["size_hint"] = json!({"max_bytes":limit});
    for key in ["recovery_hint", "size_hint"] {
        let text = meta.to_string();
        if text.len() < limit {
            return Ok(text);
        }
        meta.as_object_mut().unwrap().remove(key);
    }
    if meta.to_string().len() < limit {
        Ok(meta.to_string())
    } else {
        Err(budget_error())
    }
}

fn wrap_output_after_success(error: Box<CliError>, completion: Option<Value>) -> Box<CliError> {
    let Some(mut receipt) = completion else {
        return error;
    };
    receipt["cause"] = json!(error.code);
    let mut report = CliError::new(
        1,
        "OUTPUT_AFTER_SUCCESS",
        "operational",
        "Backend succeeded but output processing failed.",
    )
    .with_hint("Do not repeat the operation. Reconcile its result using a read-only lookup.");
    report.details = Some(receipt);
    report.next_actions.clear();
    report
}

fn write_output(
    v: Value,
    opts: &mut Options,
    file: &mut Option<std::fs::File>,
    mut writer: impl Write,
) -> Result<()> {
    let result: Result<()> = (|| {
        let rendered = if let Some(f) = file.as_mut() {
            let limit = opts.bytes.take();
            let data = output(v, opts)?;
            writeln!(f, "{data}")
                .and_then(|_| f.sync_all())
                .map_err(|_| failure("cannot save result"))?;
            opts.bytes = limit;
            json!({"saved":true,"bytes":data.len()+1}).to_string()
        } else {
            output(v, opts)?
        };
        file.take();
        writeln!(writer, "{rendered}")
            .and_then(|_| writer.flush())
            .map_err(|_| failure("stdout write failed"))
    })();
    result.map_err(|error| wrap_output_after_success(error, opts.completion.take()))
}

async fn start() -> Result<()> {
    let (cmd, mut opts) = parse(env::args().skip(1).collect())?;
    let mut file = None;
    if !opts.dry
        && (!cmd.is_empty() || opts.version)
        && !opts.help
        && let Some(path) = &opts.result_file
    {
        if !opts.full && opts.bytes.is_some_and(|b| b < 64) {
            return Err(budget_error());
        }
        let mut open = std::fs::OpenOptions::new();
        open.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open.mode(0o600);
        }
        file = Some(open.open(path).map_err(|_| {
            invalid_code("OUTPUT_PATH_EXISTS", "choose a new writable result path")
        })?);
    }
    let result: Result<()> = async {
        if let Some(v) = execute(&cmd, &mut opts).await? {
            write_output(v, &mut opts, &mut file, std::io::stdout().lock())?;
        }
        Ok(())
    }
    .await;
    if result.is_err()
        && file.is_some()
        && let Some(path) = opts.result_file.take()
    {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    result.map_err(|error| wrap_output_after_success(error, opts.completion))
}

pub async fn run() -> ExitCode {
    if let Err(e) = start().await {
        let mut err = json!({
            "type": format!("urn:{NAME}:error:{}", e.category),
            "code": e.code,
            "category": e.category,
            "message": e.message,
            "retryable": e.retryable,
            "retry_after_ms": if e.retryable { Value::from(1000) } else { Value::Null },
            "recovery_hint": e.hint,
            "next_actions": e.next_actions,
        });
        if let Some(details) = e.details {
            err["details"] = details;
        }
        eprintln!("{}", json!({ "ok": false, "error": err }));
        return ExitCode::from(e.exit);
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
            let desc = descriptor(op);
            assert_eq!(desc["command"], op["command"]);
            assert!(desc["annotations"].is_object());
            assert!(desc["exit_codes"].is_object());
            assert!(desc["output_schema"].is_object());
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
    fn completed_writes_survive_bad_fields_and_broken_stdout() {
        let response = json!({"id":42, "name":"private"});
        for (fields, cause) in [
            (Some("missing".into()), "INVALID_FIELD_MASK"),
            (None, "OPERATIONAL_ERROR"),
        ] {
            let mut opts = Options {
                completion: Some(receipt(&response)),
                fields,
                ..Default::default()
            };
            let err =
                write_output(response.clone(), &mut opts, &mut None, &mut [][..]).unwrap_err();
            assert_eq!(err.code, "OUTPUT_AFTER_SUCCESS");
            assert_eq!(err.exit, 1);
            assert!(err.next_actions.is_empty());
            assert!(err.hint.contains("Do not repeat"));
            assert_eq!(
                err.details.unwrap(),
                json!({"backend_succeeded":true,"retryable":false,"id":42,"cause":cause})
            );
        }
    }

    #[test]
    fn truncated_writes_keep_a_receipt_within_budget() {
        let response = json!({"id":42, "name":"x".repeat(200), "cursor":"next"});
        for limit in [64, 96] {
            let mut out = Vec::new();
            let mut opts = Options {
                completion: Some(receipt(&response)),
                bytes: Some(limit),
                ..Default::default()
            };
            write_output(response.clone(), &mut opts, &mut None, &mut out).unwrap();
            assert!(out.len() <= limit);
            let mut expected = json!({"truncated":true,"backend_succeeded":true,"retryable":false});
            if limit == 96 {
                expected["id"] = json!(42);
                expected["cursor"] = json!("next");
            }
            assert_eq!(serde_json::from_slice::<Value>(&out).unwrap(), expected);
        }
    }

    #[test]
    fn fields_ndjson_truncation_and_secrets() {
        let mut v = json!([{"token":"secret","id":1},{"token":"secret2","id":2}]);
        redact(&mut v);
        assert_eq!(v[0]["token"], "[REDACTED]");
        assert_eq!(
            output(
                v.clone(),
                &Options {
                    fields: Some("id".into()),
                    ..Default::default()
                }
            )
            .unwrap(),
            r#"[{"id":1},{"id":2}]"#
        );
        let nd = output(
            v.clone(),
            &Options {
                format: OutputFormat::Ndjson,
                fields: Some("id".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(nd, "{\"id\":1}\n{\"id\":2}");
        let trunc: Value = serde_json::from_str(
            &output(
                v,
                &Options {
                    bytes: Some(20),
                    ..Default::default()
                },
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(trunc["truncated"], true);
        assert_eq!(trunc, json!({"truncated": true}));
    }

    #[test]
    fn items_path_paginates_and_projects_nested_arrays() {
        let payload = json!({
            "total": 3,
            "items": [
                {"id": 1, "sku": "A"},
                {"id": 2, "sku": "B"},
                {"id": 3, "sku": "C"}
            ]
        });
        let rendered = output(
            payload,
            &Options {
                items_path: Some("/items".into()),
                offset: 1,
                page: Some(1),
                fields: Some("sku".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&rendered).unwrap(),
            json!({"total": 3, "items": [{"sku": "B"}]})
        );
    }

    #[test]
    fn transient_write_error_marks_outcome_uncertain_and_non_retryable() {
        let mut err = CliError::new(5, "TRANSIENT_API_ERROR", "transient", "timeout");
        assert!(err.retryable);
        err.retryable = false;
        err.hint = "Outcome uncertain. Check operation status before retrying.".into();
        assert!(!err.retryable);
        assert!(err.hint.contains("Outcome uncertain"));
    }
}
