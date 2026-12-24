#![forbid(unsafe_code)]
//! Derived from Cli-craft 0.6.0 (Apache-2.0, see LICENSE-Cli-craft).
//! The reviewed flag map is generated at development time. Dispatch shares
//! the native implementation with MCP and never starts a transport.
use crate::client::{ApiError, Cause};
use crate::server::Server;
use serde_json::{Value, json};
use std::process::ExitCode;
use std::{
    collections::BTreeMap,
    env,
    io::{Read, Write},
};

const NAME: &str = "tiendanube";
const GENERATOR_VERSION: &str = "0.6.0";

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
    retry_after_ms: Option<u64>,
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
            retry_after_ms: None,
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
    let api = err.downcast_ref::<ApiError>();
    let (exit, code, category) = match (api.map(|api| api.status), err.downcast_ref::<Cause>()) {
        (Some(400 | 422), _) => (3, "API_VALIDATION_ERROR", "validation"),
        (Some(401 | 403), _) | (None, Some(Cause::Auth(_))) => (4, "AUTH_ERROR", "auth"),
        (Some(404 | 410), _) => (6, "RESOURCE_NOT_FOUND", "not_found"),
        (Some(408 | 425 | 429 | 500..=599), _) => (5, "TRANSIENT_API_ERROR", "transient"),
        (Some(_), _) => (1, "API_ERROR", "operational"),
        (None, Some(Cause::Transient(_))) => (5, "TRANSPORT_ERROR", "transient"),
        (None, Some(Cause::Confirmation(_))) => (3, "CONFIRMATION_REQUIRED", "validation"),
        (None, None) => (1, "OPERATIONAL_ERROR", "operational"),
    };
    let mut report = CliError::new(exit, code, category, &err.to_string());
    if let Some(api) = api {
        report.retry_after_ms = api.retry_after_ms;
        let mut details = json!({"status": api.status});
        if api.payload.to_string().len() <= 8192 {
            let mut body = api.payload.clone();
            redact(&mut body);
            details["body"] = body;
        }
        report.details = Some(details);
    }
    Box::new(report)
}

/// Exit code of a failure that reaches the compatibility interface.
pub(crate) fn exit_code(err: &anyhow::Error) -> u8 {
    classify_runtime_error(err).exit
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
                "description": tool["description"],
                "input_schema": schema,
                "flags": flags[id].take(),
                // Cli-craft meaning: true asks for --yes. Every write changes the store.
                "destructive": tool["annotations"]["readOnlyHint"] != true,
                "annotations": tool["annotations"].clone(),
            })
        })
        .collect())
}
const REDACTED: &str = "[REDACTED]";

/// Split `nextPageToken`, `next_page_token` and `Next-Page-Token` into the same words.
fn words(key: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut previous_lower = false;
    for c in key.chars() {
        if !c.is_alphanumeric() {
            previous_lower = false;
            out.push(String::new());
            continue;
        }
        if out.is_empty() || (c.is_uppercase() && previous_lower) {
            out.push(String::new());
        }
        previous_lower = c.is_lowercase() || c.is_numeric();
        if let Some(word) = out.last_mut() {
            word.extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Field names that hold credentials. A pagination token, a metafield `key` or a token
/// counter is data that the caller needs, so those never match.
fn is_secret_name(key: &str) -> bool {
    let words = words(key);
    let Some(last) = words.last().map(String::as_str) else {
        return false;
    };
    let previous = words.len().checked_sub(2).map_or("", |i| words[i].as_str());
    match last {
        "token" => !words.iter().any(|w| {
            matches!(
                w.as_str(),
                "page"
                    | "next"
                    | "prev"
                    | "previous"
                    | "sync"
                    | "continuation"
                    | "cursor"
                    | "pagination"
                    | "resume"
                    | "start"
                    | "end"
                    | "stop"
                    | "position"
                    | "change"
            )
        }),
        "secret" | "secrets" | "password" | "passwords" | "passwd" | "passphrase"
        | "authorization" | "authentication" | "credential" | "credentials" | "cookie"
        | "cookies" | "apikey" | "secretkey" | "privatekey" | "accesstoken" | "refreshtoken"
        | "idtoken" | "clientsecret" | "authtoken" | "bearer" => true,
        "key" => [
            "api",
            "secret",
            "private",
            "access",
            "signing",
            "encryption",
            "master",
            "service",
            "subscription",
            "auth",
        ]
        .iter()
        .any(|kind| previous.ends_with(kind)),
        _ => false,
    }
}

/// Hide credentials inside a text: JSON, `NAME=value` and `Label: value` lines, URLs with a
/// password and tokens with a well-known prefix. None when there is nothing to hide.
fn redact_text(s: &str) -> Option<String> {
    if s.starts_with(['{', '['])
        && let Ok(mut inner) = serde_json::from_str::<Value>(s)
    {
        let before = inner.clone();
        redact(&mut inner);
        return (inner != before).then(|| {
            if s.contains('\n') {
                serde_json::to_string_pretty(&inner).unwrap_or_default()
            } else {
                inner.to_string()
            }
        });
    }
    let mut changed = false;
    let lines: Vec<String> = s
        .split('\n')
        .map(|line| {
            let clean = redact_line(line);
            changed |= clean.is_some();
            clean.unwrap_or_else(|| line.to_owned())
        })
        .collect();
    let text = lines.join("\n");
    match hide_known(&text) {
        Some(clean) => Some(clean),
        None => changed.then_some(text),
    }
}

fn redact_line(s: &str) -> Option<String> {
    if s.len() > 4096 {
        return None;
    }
    if let Some((name, value)) = s.split_once('=')
        && !value.trim().is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && (is_secret_name(name)
            || words(name)
                .last()
                .is_some_and(|w| matches!(w.as_str(), "pass" | "pwd")))
    {
        return Some(format!("{name}={REDACTED}"));
    }
    if let Some((scheme, rest)) = s.split_once("://")
        && let Some(host) = rest.split(['/', '?', '#']).next()
        && let Some((login, _)) = host.rsplit_once('@')
        && let Some((user, password)) = login.split_once(':')
        && !password.is_empty()
    {
        return Some(format!(
            "{scheme}://{user}:{REDACTED}{}",
            &rest[login.len()..]
        ));
    }
    // `**Client Secret:** abc123`, `- api_key: abc123` or `| Access token | abc123 |`.
    let markup = |c: char| c.is_whitespace() || "*_`|#>-\"'".contains(c);
    let start = s.len() - s.trim_start_matches(markup).len();
    let end = start + s[start..].find([':', '=', '|'])?;
    let label = s[start..end].trim_matches(markup);
    if label.split_whitespace().count() > 4 || !is_secret_name(label) {
        return None;
    }
    let tail = &s[end + 1..];
    let mut from = end + 1 + tail.len() - tail.trim_start_matches(markup).len();
    for scheme in ["Bearer ", "Basic "] {
        if s[from..].starts_with(scheme) {
            from += scheme.len();
        }
    }
    let value = s[from..]
        .split(|c: char| c.is_whitespace() || "`|\"',;*".contains(c))
        .next()?;
    let credential = value.len() >= 8
        && (value.bytes().any(|b| b.is_ascii_digit()) || value.len() >= 20)
        && !value.starts_with(['/', '~', '['])
        && !value.contains("://")
        && !value.contains(['(', ')', '{', '}', '<', '>', '$'])
        && !value.contains("env.");
    credential.then(|| format!("{}{REDACTED}{}", &s[..from], &s[from + value.len()..]))
}

/// Hide tokens that announce themselves, such as `ghp_...`, anywhere in a text.
fn hide_known(text: &str) -> Option<String> {
    let part = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    let known = |t: &str| {
        let digit = t.bytes().any(|b| b.is_ascii_digit());
        let upper = t.bytes().any(|b| b.is_ascii_uppercase());
        let one_of = |list: &[&str]| list.iter().any(|p| t.starts_with(p));
        t.len() >= 20
            && digit
            && (one_of(&[
                "ghp_",
                "gho_",
                "ghu_",
                "ghs_",
                "github_pat_",
                "glpat-",
                "xoxb-",
                "xoxp-",
            ]) || upper && one_of(&["sk-", "AIza", "APP_USR-"])
                || t.starts_with("eyJ") && t.matches('.').count() == 2
                || t.len() == 20 && t.starts_with("AKIA") && !t.contains(['-', '_', '.'])
                || t.strip_prefix("TEST-")
                    .is_some_and(|r| r.bytes().take_while(u8::is_ascii_digit).count() >= 10))
    };
    let mut out = String::new();
    let mut copied = 0;
    let mut at = 0;
    while let Some(skip) = text[at..].find(part) {
        let start = at + skip;
        let len = text[start..]
            .find(|c| !part(c))
            .unwrap_or(text.len() - start);
        at = start + len;
        if known(text[start..at].trim_end_matches('.')) {
            out.push_str(&text[copied..start]);
            out.push_str(REDACTED);
            copied = at;
        }
    }
    (copied > 0).then(|| out + &text[copied..])
}

/// Replace credential strings. Numbers, booleans, identifiers and the shape stay intact.
pub(crate) fn redact(v: &mut Value) {
    fn walk(v: &mut Value, inside_secret: bool) {
        match v {
            Value::Object(map) => {
                // `{"name": "Authorization", "value": "..."}`
                let names_secret = ["name", "key", "header"].iter().any(|k| {
                    map.get(*k)
                        .and_then(Value::as_str)
                        .is_some_and(is_secret_name)
                });
                if names_secret
                    && let Some(Value::String(value)) = map.get_mut("value")
                    && !value.is_empty()
                {
                    *value = REDACTED.to_owned();
                }
                for (key, item) in map {
                    let name = key.to_ascii_lowercase();
                    let holder = inside_secret && matches!(name.as_str(), "value" | "data" | "raw");
                    if (is_secret_name(key) || holder) && item.is_string() {
                        if item.as_str().is_some_and(|s| !s.is_empty()) {
                            *item = json!(REDACTED);
                        }
                    } else {
                        walk(item, inside_secret || is_secret_name(key));
                    }
                }
            }

            Value::Array(items) => {
                for item in items {
                    if inside_secret && item.is_string() {
                        *item = json!(REDACTED);
                    } else {
                        walk(item, inside_secret);
                    }
                }
            }
            Value::String(s) => {
                if let Some(clean) = redact_text(s) {
                    *s = clean;
                }
            }
            _ => {}
        }
    }
    walk(v, false);
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum OutputFormat {
    #[default]
    Json,
    Ndjson,
}

#[derive(Default)]
struct Options {
    flags: BTreeMap<String, Vec<Option<String>>>,
    dry: bool,
    yes: bool,
    help: bool,
    version: bool,
    describe: bool,
    verbose: bool,
    quiet: bool,
    full: bool,
    show_secrets: bool,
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
    let mut iter = args.into_iter().peekable();
    while let Some(arg) = iter.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(String::from)
                // Leave the next option in place: `--published --dry-run` must stay a preview.
                .or_else(|| iter.next_if(|v| !v.starts_with("--")))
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
                    | "--show-secrets"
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
            "--show-secrets" => opts.show_secrets = true,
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
                // A boolean flag has no value. The command schema decides later.
                let given = value().ok();
                opts.flags
                    .entry(key[2..].to_string())
                    .or_default()
                    .push(given);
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
    // Older clients used --format pdf for label downloads.
    let op_has_format = op.is_some_and(|o| o["flags"]["arg-format"] == "format");
    if op_has_format && !matches!(lower.as_str(), "json" | "ndjson") {
        opts.flags
            .entry("arg-format".to_owned())
            .or_default()
            .push(Some(raw));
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

fn reject_extra_flags(flags: &BTreeMap<String, Vec<Option<String>>>) -> Result<()> {
    if let Some(first) = flags.keys().next() {
        return Err(usage(
            "UNKNOWN_OPTION",
            &format!("unknown option --{first}"),
        ));
    }
    Ok(())
}

/// Read `@file` for structured input. Plain strings keep a literal leading `@`.
fn structured(raw: &str, what: &str) -> Result<Value> {
    let text = match raw.strip_prefix('@') {
        Some(path) => std::fs::read_to_string(path)
            .map_err(|_| invalid(&format!("cannot read {what} from file '{path}'")))?,
        None => raw.to_owned(),
    };
    serde_json::from_str(&text).map_err(|_| invalid(&format!("expected JSON for {what}")))
}

fn accepts(schema: &Value, kind: &str) -> bool {
    schema["type"] == kind
        || schema["type"]
            .as_array()
            .is_some_and(|a| a.contains(&json!(kind)))
}

fn typed(raw: &str, schema: &Value, flag: &str) -> Result<Value> {
    if accepts(schema, "string") {
        return Ok(json!(raw));
    }
    if schema["type"].is_null() {
        return Ok(if raw.starts_with('@') && raw.len() > 1 {
            structured(raw, &format!("--{flag}"))?
        } else {
            serde_json::from_str(raw).unwrap_or_else(|_| json!(raw))
        });
    }
    if accepts(schema, "object") || accepts(schema, "array") {
        return structured(raw, &format!("--{flag}"));
    }
    serde_json::from_str(raw).map_err(|_| invalid(&format!("--{flag} expects {}", schema["type"])))
}

fn flag_value(values: &[Option<String>], schema: &Value, flag: &str) -> Result<Value> {
    let missing = || {
        usage(
            "MISSING_VALUE",
            &format!("missing value for --{flag} (use = for values starting with --)"),
        )
    };
    if let [single] = values {
        return match single {
            None if accepts(schema, "boolean") => Ok(json!(true)),
            None => Err(missing()),
            // One plain word is enough for a list with one entry.
            Some(raw) if accepts(schema, "array") && !raw.trim_start().starts_with(['[', '@']) => {
                Ok(json!([typed(raw, &schema["items"], flag)?]))
            }
            Some(raw) => typed(raw, schema, flag),
        };
    }
    if !accepts(schema, "array") {
        return Err(invalid_code(
            "DUPLICATE_OPTION",
            &format!("--{flag} accepts one value"),
        ));
    }
    values
        .iter()
        .map(|raw| typed(raw.as_deref().ok_or_else(missing)?, &schema["items"], flag))
        .collect::<Result<Vec<_>>>()
        .map(Value::Array)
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
        structured(s, "--params")?
    } else {
        json!({})
    };
    if !params.is_object() {
        return Err(invalid("expected a JSON object"));
    }
    for (flag, values) in &opts.flags {
        let key = op["flags"]
            .get(flag)
            .and_then(Value::as_str)
            .ok_or_else(|| usage("UNKNOWN_OPTION", &format!("unknown option --{flag}")))?;
        params[key] = flag_value(values, &op["input_schema"]["properties"][key], flag)?;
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
    // An undeclared effect stays null. Claiming "false" would tell an agent that it is safe.
    let read_only = op["annotations"]["readOnlyHint"]
        .as_bool()
        .map_or(Value::Null, Value::from);
    let idempotent = op["annotations"]["idempotentHint"]
        .as_bool()
        .map_or(Value::Null, Value::from);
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
        "description": op["description"],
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
            "description": "JSON result returned by the Tiendanube/Nuvemshop native backend. Credential fields read [REDACTED]; use --show-secrets with --result-file to keep them in a private file."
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

const SCHEMA_LIST_MAX: usize = 100;
const SCHEMA_PAGE: usize = 50;

/// Collect references such as `product_id`, also inside JSON text. A caller needs them to follow
/// an action that already happened, even when the rest of the answer does not fit.
fn identifiers(v: &Value, depth: u8, out: &mut serde_json::Map<String, Value>) {
    if depth > 6 || out.len() >= 6 {
        return;
    }
    match v {
        Value::Object(map) => {
            for (key, item) in map {
                let short = item.is_number()
                    || item
                        .as_str()
                        .is_some_and(|s| !s.is_empty() && s.len() <= 128);
                let names_it = words(key)
                    .last()
                    .is_some_and(|w| matches!(w.as_str(), "id" | "uuid" | "sid" | "guid"));
                if short && names_it && !is_secret_name(key) {
                    out.entry(key.clone()).or_insert_with(|| item.clone());
                } else {
                    identifiers(item, depth + 1, out);
                }
            }
        }
        Value::Array(items) => items
            .iter()
            .take(3)
            .for_each(|item| identifiers(item, depth + 1, out)),
        Value::String(text) if text.trim_start().starts_with('{') => {
            if let Ok(inner) = serde_json::from_str(text) {
                identifiers(&inner, depth + 1, out);
            }
        }
        _ => {}
    }
}

fn describes(op: &Value, word: &str) -> bool {
    string(&op["command"]).to_ascii_lowercase().contains(word)
        || string(&op["summary"]).to_ascii_lowercase().contains(word)
        || string(&op["description"])
            .to_ascii_lowercase()
            .contains(word)
}

/// Accept `products list`, `products/list` and `products_list` for `products-list`.
fn resolve<'a>(ops: &'a [Value], name: &str) -> Option<&'a Value> {
    let plain = |s: &str| s.to_ascii_lowercase().replace([' ', '_', '/', '.'], "-");
    ops.iter().find(|op| op["command"] == name).or_else(|| {
        let wanted = plain(name);
        let mut same = ops
            .iter()
            .filter(|op| plain(string(&op["command"])) == wanted);
        same.next().filter(|_| same.next().is_none())
    })
}

/// Commands that share most words with an unknown name.
fn similar(ops: &[Value], name: &str) -> Vec<String> {
    let asked = words(name);
    let mut found: Vec<(usize, usize, &str)> = ops
        .iter()
        .filter_map(|op| {
            let command = string(&op["command"]);
            let score = asked
                .iter()
                .filter(|w| w.len() > 2 && describes(op, w.trim_end_matches('s')))
                .count();
            (score > 0).then_some((score, command.len(), command))
        })
        .collect();
    found.sort_by_key(|(score, len, _)| (std::cmp::Reverse(*score), *len));
    found
        .iter()
        .take(5)
        .map(|(_, _, command)| (*command).to_owned())
        .collect()
}

fn unknown_command(ops: &[Value], path: &str, schema: bool) -> Box<CliError> {
    let message = format!("unknown command '{path}', run {NAME} schema");
    let mut error = if schema {
        not_found_err("COMMAND_NOT_FOUND", &message)
    } else {
        usage("UNKNOWN_COMMAND", &message)
    };
    let options = similar(ops, path);
    if !options.is_empty() {
        error.hint = format!(
            "Did you mean {}? Search with '{NAME} schema --search TEXT'.",
            options.join(", ")
        );
        error.details = Some(json!({ "similar": options }));
    }
    error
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
            let v = match v.as_slice() {
                [Some(one)] => one,
                _ => return Err(usage("MISSING_VALUE", &format!("--{k} takes one value"))),
            };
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
                Some(q) => q.split_whitespace().all(|word| describes(op, word)),
            })
            .map(|op| {
                json!({
                    "command": op["command"],
                    "summary": op["summary"],
                    "destructive": op["destructive"]
                })
            })
            .collect();
        // A large catalog would flood the caller's context, so page it unless asked otherwise.
        if items.len() > SCHEMA_LIST_MAX
            && opts.page.is_none()
            && !opts.full
            && opts.format == OutputFormat::Json
            && opts.items_path.is_none()
            && opts.bytes.is_none()
            && opts.result_file.is_none()
        {
            let start = opts.offset.min(items.len());
            let shown: Vec<_> = items.iter().skip(start).take(SCHEMA_PAGE).collect();
            let next = start + shown.len();
            let page = json!({
                "truncated": next < items.len(),
                "total": items.len(),
                "shown_items": shown.len(),
                "remaining": items.len() - next,
                "next_offset": if next < items.len() { json!(next) } else { Value::Null },
                "recovery_hint": "Filter with --search TEXT, continue with --offset N, or pass --full.",
                "items": shown,
            });
            opts.offset = 0;
            opts.items_path = Some("/items".into());
            return Ok(Some(page));
        }
        return Ok(Some(json!(items)));
    }

    let named = resolve(&ops, path);
    let path = named.map_or(path, |op| string(&op["command"]));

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
                    let kind = match &property["type"] {
                        Value::Null => "json".to_owned(),
                        Value::Array(many) => many.iter().map(text).collect::<Vec<_>>().join("|"),
                        one => text(one),
                    };
                    let about: String = string(&property["description"])
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(100)
                        .collect();
                    println!(
                        "    --{f} <{kind}>{} {about}",
                        if required { " required" } else { "" }
                    );
                }
            }
        }
        if !found {
            return Err(unknown_command(&ops, path, false));
        }
        println!(
            "Options: --json --format json|ndjson --describe --params JSON --stdin --dry-run --yes --fields a,b --page-size N --offset N --items-path /items --max-bytes N --result-file FILE --show-secrets --full --verbose --quiet"
        );
        println!("Exit codes: 0=ok 1=error 2=usage 3=validation 4=auth 5=transient 6=not-found");
        return Ok(None);
    }

    let op = named.ok_or_else(|| unknown_command(&ops, path, schema))?;

    if schema {
        resolve_format(opts, None)?;
        if is_schema_cmd {
            reject_extra_flags(&opts.flags)?;
        }
        return Ok(Some(descriptor(op)));
    }

    resolve_format(opts, Some(op))?;
    let params = input(op, opts)?;
    let id = string(&op["id"]);
    let may_write = crate::cli_exec::needs_confirmation(op["destructive"] != true, id, &params);
    if may_write && !opts.dry && !opts.yes {
        return Err(invalid_code(
            "CONFIRMATION_REQUIRED",
            "this command may change or delete data and requires --yes",
        )
        .with_hint(
            "Preview it with --dry-run. Add --yes only when the user authorized this exact action.",
        ));
    }
    if may_write && !opts.dry && !opts.full && opts.bytes.is_some_and(|n| n < 64) {
        return Err(invalid_code(
            "OUTPUT_BUDGET_TOO_SMALL",
            "Allow at least 64 bytes for the operation receipt.",
        ));
    }
    let server = Server::new(true).map_err(|_| failure("cannot initialize native backend"))?;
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
        plan["requires_confirmation"] = json!(may_write);
        plan["planned_actions"] = json!([action]);
        redact(&mut plan);
        return Ok(Some(plan));
    }
    if opts.verbose && !opts.quiet {
        eprintln!("[{NAME}] executing '{path}'");
    }
    let result = server.invoke_tool(id, Some(args)).await.map_err(|e| {
        let mut err = classify_runtime_error(&e);
        if err.exit == 1 && may_write {
            err.hint =
                "The action may have been applied. Check its state before trying again.".into();
        }
        if err.exit == 5 && may_write {
            err.retryable = false;
            err.retry_after_ms = None;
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
    if !opts.show_secrets {
        redact(&mut value);
    }
    if may_write {
        opts.completion = Some(receipt(&value));
    }
    Ok(Some(value))
}

pub(crate) fn receipt(value: &Value) -> Value {
    let mut receipt = json!({"backend_succeeded":true,"retryable":false});
    if let Some(id) = value
        .get("id")
        .filter(|v| v.is_number() || v.as_str().is_some_and(|s| s.len() <= 128))
    {
        receipt["id"] = id.clone();
    }
    let mut others = serde_json::Map::new();
    identifiers(value, 0, &mut others);
    // A nested `id`, as in `{"created":{"id":1}}`, is the only reference there is.
    if receipt.get("id").is_some() {
        others.shift_remove("id");
    }
    if !others.is_empty() {
        receipt["ids"] = Value::Object(others);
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
    let total_rows = v.as_array().map(Vec::len);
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
        for key in ["ids", "id"] {
            if short.to_string().len() >= limit
                && let Some(map) = short.as_object_mut()
            {
                map.shift_remove(key);
            }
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
    // List answers arrive as an envelope, so cut its rows instead of dropping all of them.
    let list = v.as_array().or_else(|| {
        v.pointer(path.unwrap_or("/items"))
            .and_then(Value::as_array)
    });
    let total = total_rows.or_else(|| list.map(Vec::len));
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
    if let Some(items) = list {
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
    if opts.show_secrets && opts.result_file.is_none() {
        return Err(invalid_code(
            "SECRETS_NEED_A_FILE",
            "--show-secrets only writes to a private file, never to the terminal",
        )
        .with_hint("Add --result-file NEW_FILE."));
    }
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
        file = Some(open.open(path).map_err(|e| {
            invalid_code(
                "OUTPUT_PATH_EXISTS",
                &format!("choose a new writable result path ({})", e.kind()),
            )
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
            "retry_after_ms": if e.retryable { json!(e.retry_after_ms.unwrap_or(1000)) } else { Value::Null },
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
            assert!(!string(&desc["description"]).is_empty());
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
            // Only reviewed reads run without --yes.
            assert_eq!(
                op["destructive"] == true,
                op["annotations"]["readOnlyHint"] != true
            );
            let mut opts = Options::default();
            opts.flags
                .insert("unknown!flag".into(), vec![Some("x".into())]);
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
    fn a_truncated_list_answer_keeps_rows_and_the_next_offset() {
        let rows: Vec<_> = (0..20)
            .map(|id| json!({"id":id,"sku":"x".repeat(20)}))
            .collect();
        let answer = json!({"count":20,"page":1,"has_more":true,"next_page":2,"items":rows});
        let opts = Options {
            bytes: Some(400),
            ..Default::default()
        };
        let cut: Value = serde_json::from_str(&output(answer, &opts).unwrap()).unwrap();
        let shown = cut["items"].as_array().unwrap().len();
        assert!(shown > 0 && shown < 20);
        assert_eq!(cut["truncated"], true);
        assert_eq!(cut["total"], 20);
        assert_eq!(cut["next_offset"], shown);
        assert!(cut.get("next_page").is_none());
        let page = Options {
            offset: 5,
            bytes: Some(300),
            page: Some(10),
            ..opts
        };
        let cut: Value =
            serde_json::from_str(&output(json!({"items":rows}), &page).unwrap()).unwrap();
        assert_eq!(cut["total"], 20);
        assert_eq!(
            cut["next_offset"],
            5 + cut["items"].as_array().unwrap().len()
        );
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
    fn redaction_keeps_data_and_hides_credentials() {
        let long = "x=".repeat(5000);
        let data = json!({
            "nextPageToken": "P", "next_page_token": "x", "key": "custom_field", "total_tokens": 30,
            "max_tokens": 5, "public_key": "ssh-rsa", "cookie_policy": "strict", "accessToken": null,
            "cookies": [], "metafields": [{"key": "color", "namespace": "n", "value": "rojo"}],
            "description": long, "next": "https://h/x?token=1", "mail": "a@b.c", "password_enabled": true
        });
        let mut same = data.clone();
        redact(&mut same);
        assert_eq!(same, data);

        let mut hidden = json!({
            "token": "s1", "client_secret": "s2", "x-api-key": "s3",
            "credentials": {"user": "u", "password": "s4"}, "cookies": [{"name": "sid", "value": "s5"}],
            "Authorization": "s6", "env": ["DB_PASSWORD=s7", "URL=postgres://u:s8@h/db"]
        });
        redact(&mut hidden);
        let mut mixed = json!({
            "headers": [{"name": "Authentication", "value": "private-token"}],
            "notes": "hello\nAuthorization: Bearer secret1234",
            "body": r#"{"access_token":"private-token"}"#
        });
        redact(&mut mixed);
        assert_eq!(mixed["headers"][0]["value"], REDACTED);
        assert_eq!(mixed["notes"], "hello\nAuthorization: Bearer [REDACTED]");
        assert_eq!(mixed["body"], r#"{"access_token":"[REDACTED]"}"#);
        assert_eq!(hidden["credentials"]["user"], "u");
        assert_eq!(hidden["cookies"][0]["name"], "sid");
        for n in 1..=8 {
            let text = hidden.to_string();
            assert!(
                !text.contains(&format!("s{n}\"")) && !text.contains(&format!("s{n}@")),
                "s{n}"
            );
        }
    }

    #[test]
    fn flags_follow_the_declared_type() {
        let line = |s: &str| parse(s.split(' ').map(str::to_owned).collect()).unwrap();
        let (cmd, opts) = line("make --loud --dry-run --yes --name x --quick");
        assert!(cmd == "make" && opts.dry && opts.yes);
        assert_eq!(opts.flags["loud"], vec![None]);
        assert_eq!(opts.flags["quick"], vec![None]);
        assert_eq!(opts.flags["name"], vec![Some("x".to_owned())]);
        assert!(parse(vec!["--fields".into(), "--dry-run".into()]).is_err());

        let word = |s: &str| vec![Some(s.to_owned())];
        let list = json!({"type":"array","items":{"type":"integer"}});
        assert_eq!(
            flag_value(&[Some("1".into()), Some("2".into())], &list, "n").unwrap(),
            json!([1, 2])
        );
        assert_eq!(flag_value(&word("7"), &list, "n").unwrap(), json!([7]));
        assert_eq!(flag_value(&word("[3]"), &list, "n").unwrap(), json!([3]));
        assert_eq!(
            flag_value(&[None], &json!({"type":"boolean"}), "b").unwrap(),
            json!(true)
        );
        assert!(flag_value(&[None], &json!({"type":"string"}), "s").is_err());

        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), r#"{"id":7}"#).unwrap();
        let at = format!("@{}", file.path().display());
        assert_eq!(structured(&at, "--params").unwrap(), json!({"id":7}));
        assert_eq!(
            flag_value(&word("@me"), &json!({"type":"string"}), "s").unwrap(),
            json!("@me")
        );
    }

    #[test]
    fn causes_map_to_exit_codes_and_keep_their_text() {
        for (status, exit) in [
            (400, 3),
            (401, 4),
            (403, 4),
            (404, 6),
            (422, 3),
            (429, 5),
            (503, 5),
            (402, 1),
        ] {
            let api = anyhow::Error::new(ApiError {
                status,
                method: "GET".into(),
                path: "/x".into(),
                payload: json!({"message":"why","token":"hidden"}),
                retry_after_ms: Some(2500),
            });
            let error = classify_runtime_error(&api.context("readable cause"));
            assert_eq!(error.exit, exit, "{status}");
            assert_eq!(error.message, "readable cause");
            assert_eq!(error.retry_after_ms, Some(2500));
            let details = error.details.unwrap();
            assert_eq!(details["body"]["message"], "why");
            assert_eq!(details["body"]["token"], REDACTED);
        }
        for (cause, exit) in [
            (Cause::Auth("a".into()), 4),
            (Cause::Transient("t".into()), 5),
            (Cause::Confirmation("c".into()), 3),
        ] {
            assert_eq!(exit_code(&cause.into()), exit);
        }
    }

    #[test]
    fn receipts_keep_references_and_unknown_names_suggest_commands() {
        let reply = json!({"id":1, "variants":[{"id":9, "product_id":1}], "access_token":"x"});
        assert_eq!(
            receipt(&reply),
            json!({"backend_succeeded":true,"retryable":false,"id":1,"ids":{"product_id":1}})
        );
        assert_eq!(
            receipt(&json!({"created":{"id":900}}))["ids"],
            json!({"id":900})
        );
        let ops = catalog().unwrap();
        assert_eq!(
            resolve(&ops, "products/list").unwrap()["command"],
            "products-list"
        );
        let error = unknown_command(&ops, "list-products", false);
        assert_eq!(error.exit, 2);
        assert!(error.hint.contains("products-list"), "{}", error.hint);
    }
}
