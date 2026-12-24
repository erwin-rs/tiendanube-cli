use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::client::Cause;
use crate::core::{
    output::{self, OutputFormat, OutputOptions},
    storage::atomic_write_bytes,
};
use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use clap::Args;
use rmcp::model::{CallToolResult, JsonObject, Tool};
use serde_json::{Map, Value, json};

use crate::server::Server;

const STRIP_PREFIX: &str = "tiendanube_";
const APP_TAG: &str = "tiendanube";

#[derive(Args)]
pub struct ToolsArgs {
    /// Filtra herramientas por texto en nombre, comando o descripción.
    #[arg(short, long)]
    pub search: Option<String>,
    /// Devuelve JSON compacto para agentes y scripts.
    #[arg(long)]
    pub json: bool,
    /// Indenta la salida JSON para lectura humana.
    #[arg(long)]
    pub pretty: bool,
}

#[derive(Args)]
pub struct DescribeArgs {
    /// Nombre exacto de la herramienta (ej. tiendanube_doctor) o alias corto (ej. doctor).
    pub tool: String,
    /// Indenta la salida JSON para lectura humana.
    #[arg(long)]
    pub pretty: bool,
}

#[derive(Args)]
pub struct ExecArgs {
    /// Nombre exacto de la herramienta (ej. tiendanube_products_list) o alias corto (ej. products-list).
    pub tool: String,
    /// Lee un objeto JSON por stdin, en UTF-8.
    #[arg(long, conflicts_with_all = ["params","params_file"])]
    pub stdin: bool,
    /// Valida esquema y ruta sin usar la red ni escribir archivos.
    #[arg(long)]
    pub dry_run: bool,
    /// Confirma una operación que puede cambiar o borrar datos de la tienda.
    #[arg(long)]
    pub yes: bool,
    /// Formato de Cli-craft para la salida estándar.
    #[arg(long, value_enum, conflicts_with = "pretty")]
    pub format: Option<OutputFormat>,
    /// Solicita JSON compacto.
    #[arg(long, conflicts_with = "format")]
    pub json: bool,
    /// Objeto JSON con argumentos de la herramienta.
    #[arg(long)]
    pub params: Option<String>,
    /// Ruta a un archivo JSON con argumentos de la herramienta.
    #[arg(long = "params-file")]
    pub params_file: Option<PathBuf>,
    /// Argumento clave=valor (repetible; valores JSON válidos se parsean automáticamente).
    #[arg(long = "arg")]
    pub args: Vec<String>,
    /// Campos a proyectar separados por coma (soporta rutas con punto, ej. id,name.es).
    #[arg(long)]
    pub fields: Option<String>,
    /// Guarda la salida completa en un archivo y devuelve solo un resumen compacto.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Permite que --out reemplace un archivo que ya existe.
    #[arg(long)]
    pub overwrite: bool,
    /// Si la salida supera N caracteres, la guarda en disco y devuelve un resumen acotado (0 = sin límite).
    #[arg(long = "max-chars", default_value_t = 0)]
    pub max_chars: usize,
    /// Incluye base64 en bloques de imagen en lugar de solo la ruta guardada.
    #[arg(long = "include-base64")]
    pub include_base64: bool,
    /// Devuelve el sobre estructurado para integraciones CLI (ok/result).
    #[arg(long, hide = true)]
    pub envelope: bool,
    /// Indenta la salida JSON para lectura humana (por defecto: JSON compacto).
    #[arg(long)]
    pub pretty: bool,
}

pub fn slugify(tool_name: &str) -> String {
    let stripped = tool_name.strip_prefix(STRIP_PREFIX).unwrap_or(tool_name);
    stripped
        .replace(['_', '.'], "-")
        .trim_matches('-')
        .to_ascii_lowercase()
}

/// Anything that can change the store asks for --yes. Previews and raw GETs only read.
pub fn needs_confirmation(read_only: bool, tool: &str, params: &Value) -> bool {
    !(read_only
        || tool == "tiendanube_create_combo" && params["dry_run"] == true
        || tool == "tiendanube_api_request" && params["method"].as_str().unwrap_or("GET") == "GET")
}

fn emit(text: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{text}")
        .and_then(|_| out.flush())
        .context("stdout write failed")
}

/// Create the `--out` file before the call, so a taken path fails before any write.
fn reserve(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let mut open = fs::OpenOptions::new();
    open.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    open.open(path).map(drop).with_context(|| {
        format!(
            "No se creó {}. Next step: choose a new path or add --overwrite.",
            path.display()
        )
    })
}

fn resolve_tool<'a>(tools: &'a [Tool], reference: &str) -> Result<&'a Tool> {
    if let Some(exact) = tools.iter().find(|t| t.name.as_ref() == reference) {
        return Ok(exact);
    }
    let norm = reference
        .trim()
        .replace(['_', '.'], "-")
        .trim_matches('-')
        .to_ascii_lowercase();
    if let Some(by_slug) = tools.iter().find(|t| slugify(t.name.as_ref()) == norm) {
        return Ok(by_slug);
    }
    bail!(
        "Herramienta desconocida '{reference}'. Usá `tiendanube-mcp tools --search <texto>` para ver las disponibles."
    )
}

fn dump_json(value: &Value, pretty: bool) -> Result<String> {
    if pretty {
        Ok(serde_json::to_string_pretty(value)?)
    } else {
        Ok(output::to_compact_json(value).map_err(craft_error)?)
    }
}

fn cache_subdir(kind: &str) -> PathBuf {
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir);
    let dir = base.join("cli-craft/tiendanube").join(kind);
    let _ = fs::create_dir_all(&dir);
    dir
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn save_image(mime: &str, b64: &str) -> Result<Value> {
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "bin",
    };
    let raw = STANDARD
        .decode(b64)
        .context("No se pudo decodificar la imagen base64")?;
    let path = cache_subdir("images").join(format!("{APP_TAG}_{}.{ext}", now_millis()));
    atomic_write_bytes(&path, &raw, true).map_err(craft_error)?;
    Ok(json!({
        "type": "image",
        "mimeType": mime,
        "path": path.display().to_string(),
        "bytes": raw.len(),
    }))
}

fn parse_text_or_json(text: &str) -> Value {
    let trimmed = text.trim();
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(parsed) = serde_json::from_str::<Value>(trimmed)
    {
        return parsed;
    }
    Value::String(text.to_owned())
}

fn unpack_call_result(call_result: &CallToolResult, include_base64: bool) -> Result<Value> {
    let raw = serde_json::to_value(call_result)?;
    let is_error = raw.get("isError").and_then(Value::as_bool).unwrap_or(false);
    let structured = raw
        .get("structuredContent")
        .filter(|v| !v.is_null())
        .cloned();

    let mut texts: Vec<String> = Vec::new();
    let mut images: Vec<Value> = Vec::new();
    let mut other: Vec<Value> = Vec::new();

    if let Some(items) = raw.get("content").and_then(Value::as_array) {
        for item in items {
            match item.get("type").and_then(Value::as_str) {
                Some("text") => {
                    texts.push(
                        item.get("text")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                    );
                }
                Some("image") => {
                    let mime = item
                        .get("mimeType")
                        .and_then(Value::as_str)
                        .unwrap_or("image/png");
                    let b64 = item.get("data").and_then(Value::as_str).unwrap_or_default();
                    let mut saved = save_image(mime, b64)?;
                    if include_base64 && let Some(obj) = saved.as_object_mut() {
                        obj.insert("base64".to_owned(), Value::String(b64.to_owned()));
                    }
                    images.push(saved);
                }
                _ => other.push(item.clone()),
            }
        }
    }

    let parsed_data = if let Some(s) = structured {
        s
    } else if texts.len() == 1 {
        parse_text_or_json(&texts[0])
    } else if !texts.is_empty() {
        Value::Array(texts.iter().map(|t| parse_text_or_json(t)).collect())
    } else {
        Value::Null
    };

    let mut out = Map::new();
    out.insert("isError".to_owned(), Value::Bool(is_error));
    out.insert("data".to_owned(), parsed_data);
    if !images.is_empty() {
        out.insert("images".to_owned(), Value::Array(images));
    }
    if !other.is_empty() {
        out.insert("other".to_owned(), Value::Array(other));
    }
    Ok(Value::Object(out))
}

fn get_dotted<'a>(item: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let first = parts.next()?;
    let mut cur = item.get(first)?;
    for part in parts {
        cur = cur.as_object()?.get(part)?;
    }
    Some(cur)
}

fn project_object(item: &Map<String, Value>, fields: &[&str]) -> Value {
    let mut out = Map::new();
    for &field in fields {
        if field.contains('.') {
            if let Some(val) = get_dotted(item, field) {
                out.insert(field.to_owned(), val.clone());
            }
        } else if let Some(val) = item.get(field) {
            out.insert(field.to_owned(), val.clone());
        }
    }
    Value::Object(out)
}

fn project_fields(data: &Value, fields_csv: &str) -> Value {
    let parsed = output::parse_fields(Some(fields_csv)).unwrap_or_default();
    let fields: Vec<_> = parsed.iter().map(String::as_str).collect();
    if fields.is_empty() {
        return data.clone();
    }
    match data {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|el| match el {
                    Value::Object(map) => project_object(map, &fields),
                    other => other.clone(),
                })
                .collect(),
        ),
        Value::Object(map) => {
            let direct = project_object(map, &fields);
            if direct.as_object().is_some_and(|m| !m.is_empty()) {
                return direct;
            }
            let mut out = Map::new();
            let mut projected_list = false;
            for (k, v) in map {
                if let Value::Array(list) = v
                    && list.first().is_some_and(Value::is_object)
                {
                    let projected: Vec<Value> = list
                        .iter()
                        .map(|el| match el {
                            Value::Object(m) => project_object(m, &fields),
                            other => other.clone(),
                        })
                        .collect();
                    out.insert(k.clone(), Value::Array(projected));
                    projected_list = true;
                } else if (!v.is_object() && !v.is_array())
                    || matches!(k.as_str(), "paging" | "pagination" | "meta" | "summary")
                {
                    out.insert(k.clone(), v.clone());
                }
            }
            if projected_list {
                Value::Object(out)
            } else {
                direct
            }
        }
        other => other.clone(),
    }
}

fn summarize_saved(path: &Path, raw_text: &str, data: &Value) -> Value {
    let mut summary = Map::new();
    summary.insert(
        "saved".to_owned(),
        Value::String(path.display().to_string()),
    );
    summary.insert("bytes".to_owned(), json!(raw_text.len()));
    summary.insert("chars".to_owned(), json!(raw_text.chars().count()));
    match data {
        Value::Array(items) => {
            summary.insert("type".to_owned(), json!("list"));
            summary.insert("count".to_owned(), json!(items.len()));
            if let Some(Value::Object(first)) = items.first() {
                let keys: Vec<Value> = first.keys().take(12).map(|k| json!(k)).collect();
                summary.insert("sample_keys".to_owned(), Value::Array(keys));
            }
        }
        Value::Object(map) => {
            summary.insert("type".to_owned(), json!("dict"));
            let keys: Vec<Value> = map.keys().take(16).map(|k| json!(k)).collect();
            summary.insert("keys".to_owned(), Value::Array(keys));
            for (k, v) in map {
                if let Value::Array(list) = v {
                    summary.insert(format!("{k}_count"), json!(list.len()));
                }
            }
        }
        _ => {
            summary.insert("type".to_owned(), json!("scalar"));
        }
    }
    Value::Object(summary)
}

fn parse_arguments(args: &ExecArgs) -> Result<JsonObject> {
    let mut map = JsonObject::new();
    if args.stdin {
        map = serde_json::from_reader(std::io::stdin().lock())
            .context("stdin debe contener un objeto JSON. Next step: check UTF-8 input.")?;
    }
    if let Some(path) = &args.params_file {
        let content = fs::read_to_string(path)
            .with_context(|| format!("No se pudo leer {}", path.display()))?;
        let parsed: Value = serde_json::from_str(&content)
            .with_context(|| format!("JSON inválido en {}", path.display()))?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| anyhow!("--params-file debe contener un objeto JSON"))?;
        for (k, v) in obj {
            map.insert(k.clone(), v.clone());
        }
    }
    if let Some(raw) = &args.params {
        let parsed: Value = serde_json::from_str(raw).context("JSON inválido en --params")?;
        let obj = parsed
            .as_object()
            .ok_or_else(|| anyhow!("--params debe ser un objeto JSON"))?;
        for (k, v) in obj {
            map.insert(k.clone(), v.clone());
        }
    }
    for kv in &args.args {
        let Some((k, v)) = kv.split_once('=') else {
            bail!("Formato inválido en --arg '{kv}': se esperaba clave=valor");
        };
        let value =
            serde_json::from_str::<Value>(v).unwrap_or_else(|_| Value::String(v.to_owned()));
        map.insert(k.to_owned(), value);
    }
    Ok(map)
}

impl ToolsArgs {
    pub fn run(self) -> Result<ExitCode> {
        let server = Server::new(true)?;
        let filter = self.search.as_deref().map(str::to_ascii_lowercase);
        let mut rows = Vec::new();
        for tool in server.tools() {
            let name = tool.name.as_ref();
            let slug = slugify(name);
            let desc = tool
                .description
                .as_deref()
                .and_then(|d| d.lines().next())
                .unwrap_or_default();
            if let Some(ref q) = filter {
                let hay = format!("{name} {slug} {desc}").to_ascii_lowercase();
                if !hay.contains(q) {
                    continue;
                }
            }
            let short: String = desc.chars().take(100).collect();
            rows.push(json!({
                "command": slug,
                "tool": name,
                "description": short,
            }));
        }
        if self.json {
            let payload = json!({
                "name": APP_TAG,
                "count": rows.len(),
                "tools": rows,
            });
            println!("{}", dump_json(&payload, self.pretty)?);
        } else {
            for r in &rows {
                println!(
                    "  {:38} ({}) - {}",
                    r["command"].as_str().unwrap_or_default(),
                    r["tool"].as_str().unwrap_or_default(),
                    r["description"].as_str().unwrap_or_default()
                );
            }
            println!("\nTotal: {} tools", rows.len());
        }
        Ok(ExitCode::SUCCESS)
    }
}

impl DescribeArgs {
    pub fn run(self) -> Result<ExitCode> {
        let server = Server::new(true)?;
        let tool = resolve_tool(server.tools(), &self.tool)?;
        let val = serde_json::to_value(tool)?;
        println!("{}", dump_json(&val, self.pretty)?);
        Ok(ExitCode::SUCCESS)
    }
}

impl ExecArgs {
    pub async fn run(self) -> Result<ExitCode> {
        let server = Server::new(true)?;
        let tool = resolve_tool(server.tools(), &self.tool)?;
        let tool_name = tool.name.to_string();
        let params = parse_arguments(&self)?;
        if let Some(properties) = tool
            .input_schema
            .get("properties")
            .and_then(Value::as_object)
            && let Some(extra) = params.keys().find(|k| !properties.contains_key(*k))
        {
            bail!(
                "Unknown parameter {extra}. Next step: run describe {}.",
                self.tool
            )
        }

        let read_only = tool.annotations.as_ref().and_then(|a| a.read_only_hint) == Some(true);
        let writes = needs_confirmation(read_only, &tool_name, &Value::Object(params.clone()));
        if self.dry_run {
            let mut plan = server.plan(&tool_name, params)?;
            plan["requires_confirmation"] = json!(writes);
            emit(&dump_json(&plan, self.pretty)?)?;
            return Ok(ExitCode::SUCCESS);
        }
        if writes && !self.yes {
            // Report invalid input first: it needs no confirmation to be fixed.
            server.plan(&tool_name, params)?;
            return Err(Cause::Confirmation(format!(
                "{tool_name} may change or delete data and requires --yes. Next step: preview it with --dry-run and add --yes only when the user authorized this exact action."
            ))
            .into());
        }
        let reserved = match &self.out {
            Some(path) if !self.overwrite => {
                reserve(path)?;
                Some(path.clone())
            }
            _ => None,
        };
        let result = self.call(&server, &tool_name, params, writes).await;
        // A result is never empty, so an empty reservation means that nothing was saved.
        if let Some(path) = reserved
            && fs::metadata(&path).is_ok_and(|m| m.len() == 0)
        {
            let _ = fs::remove_file(path);
        }
        result
    }

    async fn call(
        &self,
        server: &Server,
        tool_name: &str,
        params: JsonObject,
        writes: bool,
    ) -> Result<ExitCode> {
        let call_result = match server.invoke_tool(tool_name, Some(params)).await {
            Ok(res) => res,
            Err(err) => {
                if self.envelope {
                    emit(&dump_json(
                        &json!({"ok": false, "result": {"isError": true, "data": err.to_string()}}),
                        self.pretty,
                    )?)?;
                    return Ok(ExitCode::from(crate::direct::exit_code(&err)));
                }
                return Err(err);
            }
        };
        let receipt = (writes && call_result.is_error != Some(true)).then(|| {
            crate::direct::receipt(
                call_result
                    .structured_content
                    .as_ref()
                    .unwrap_or(&Value::Null),
            )
        });
        self.deliver(&call_result, tool_name)
            .map_err(|error| match receipt {
                Some(receipt) => anyhow!(
                    "OUTPUT_AFTER_SUCCESS: the operation succeeded but its output failed ({error}). Receipt: {receipt}. Next step: do not repeat it; check the result with a read."
                ),
                None => error,
            })
    }

    fn deliver(&self, call_result: &CallToolResult, tool_name: &str) -> Result<ExitCode> {
        let mut unpacked = unpack_call_result(call_result, self.include_base64)?;
        crate::direct::redact(&mut unpacked);

        let is_error = unpacked
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if self.envelope {
            emit(&dump_json(
                &json!({"ok": !is_error,"result":unpacked}),
                self.pretty,
            )?)?;
            return Ok(if is_error {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            });
        }
        if is_error {
            emit(&dump_json(&unpacked, self.pretty)?)?;
            return Ok(ExitCode::FAILURE);
        }

        let has_media = unpacked.get("images").is_some() || unpacked.get("other").is_some();
        let mut data = if has_media {
            unpacked.clone()
        } else {
            unpacked.get("data").cloned().unwrap_or(Value::Null)
        };

        if let Some(ref fields_csv) = self.fields {
            data = project_fields(&data, fields_csv);
        }

        if let Some(ref out_path) = self.out {
            if let Some(parent) = out_path.parent()
                && !parent.as_os_str().is_empty()
                && self.overwrite
            {
                fs::create_dir_all(parent)?;
            }
            let rendered = dump_json(&data, self.pretty)?;
            atomic_write_bytes(out_path, format!("{rendered}\n").as_bytes(), true)
                .map_err(craft_error)?;
            let summary = summarize_saved(out_path, &rendered, &data);
            emit(&dump_json(&summary, self.pretty)?)?;
            return Ok(ExitCode::SUCCESS);
        }

        let rendered = dump_json(&data, self.pretty)?;
        let char_len = rendered.chars().count();
        if self.max_chars > 0 && char_len > self.max_chars {
            let safe_tool = tool_name.replace(['/', '.'], "_");
            let spill = cache_subdir("outputs")
                .join(format!("{APP_TAG}_{safe_tool}_{}.json", now_millis()));
            atomic_write_bytes(&spill, format!("{rendered}\n").as_bytes(), true)
                .map_err(craft_error)?;
            let preview: String = rendered.chars().take(self.max_chars.min(1200)).collect();
            let envelope = json!({
                "truncated": true,
                "saved_to": spill.display().to_string(),
                "total_chars": char_len,
                "max_chars": self.max_chars,
                "hint": "Use --fields or --out to filter before printing, or read saved_to.",
                "preview": preview,
            });
            emit(&dump_json(&envelope, self.pretty)?)?;
            return Ok(ExitCode::SUCCESS);
        }

        if let Some(format) = self.format {
            let opts = OutputOptions {
                format,
                fields: None,
                limit: 200,
                cursor: None,
                max_bytes: None,
                full: true,
                quiet: true,
                verbose: false,
            };
            emit(&output::render_value(&data, None, tool_name, &opts).map_err(craft_error)?)?;
        } else {
            emit(&rendered)?;
        }
        Ok(ExitCode::SUCCESS)
    }
}

fn craft_error(error: crate::core::error::AppError) -> anyhow::Error {
    anyhow!("{} Next step: {}", error.message, error.recovery_hint)
}
