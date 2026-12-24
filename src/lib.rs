mod auth;
mod catalog;
mod catalog_audit;
mod cli_exec;
mod client;
#[path = "cli_craft/mod.rs"]
#[allow(dead_code)]
mod core;
mod direct;
mod doctor;
mod format;
mod guidance;
mod http;
mod installer;
mod onboarding;
mod server;
mod state;
mod workflows;

use std::process::ExitCode;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::json;

#[derive(Parser)]
#[command(
    version,
    about = "Tiendanube y Nuvemshop. Usá tiendanube schema o tiendanube products list --help. MCP opcional mediante serve."
)]
struct Cli {
    /// Alias de compatibilidad para `doctor`.
    #[arg(long, hide = true)]
    check: bool,
    /// Salida JSON para `--check`.
    #[arg(long, hide = true)]
    json: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Guía la conexión de Tiendanube / Nuvemshop con Claude Code o Codex.
    Onboard,
    /// Guarda las credenciales de la tienda (ID, token, región y User-Agent).
    #[command(visible_alias = "setup")]
    Configure(onboarding::ConfigureArgs),
    /// Autoriza una aplicación del Portal de Partners mediante OAuth.
    #[command(visible_alias = "authorize")]
    Login(onboarding::LoginArgs),
    /// Arranca el servidor MCP (por defecto stdio).
    Serve(ServeArgs),
    /// Diagnostica la instalación, la tienda y los permisos.
    Doctor(doctor::DoctorArgs),
    /// Recorre el catálogo y devuelve un resumen por variante.
    CatalogAudit(CatalogAuditArgs),
    /// Registra el servidor en Claude Code y/o Codex.
    Install(installer::InstallArgs),
    /// Quita el servidor de Claude Code y/o Codex.
    Uninstall(installer::UninstallArgs),
    /// Lista el estado de los clientes compatibles (Claude Code y Codex).
    Clients(installer::ClientsArgs),
    /// Muestra o rota el token del transporte HTTP.
    HttpToken(http::TokenArgs),
    /// Imprime la referencia completa de herramientas en Markdown.
    ToolsDoc,
    /// Lista las herramientas disponibles (modo CLI nativo directo).
    Tools(cli_exec::ToolsArgs),
    /// Muestra el esquema JSON de una herramienta.
    Describe(cli_exec::DescribeArgs),
    /// Ejecuta cualquier herramienta directamente en Rust (sin servidor MCP ni daemon).
    #[command(visible_alias = "call")]
    Exec(cli_exec::ExecArgs),
}

#[derive(Args)]
struct CatalogAuditArgs {
    #[command(flatten)]
    options: catalog_audit::AuditOptions,
    /// Devuelve JSON compacto para agentes y scripts.
    #[arg(long)]
    json: bool,
}

#[derive(Clone, ValueEnum)]
enum Transport {
    Stdio,
    Http,
}

#[derive(Args)]
struct ServeArgs {
    #[arg(long, default_value = "stdio")]
    transport: Transport,
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    #[arg(long, default_value_t = 3000)]
    port: u16,
    #[arg(long = "allowed-host")]
    allowed_hosts: Vec<String>,
}

impl Command {
    fn json(&self) -> bool {
        match self {
            Self::Configure(args) => args.json,
            Self::Login(args) => args.json,
            Self::Doctor(args) => args.json,
            Self::CatalogAudit(args) => args.json,
            Self::Install(args) => args.json,
            Self::Uninstall(args) => args.json,
            Self::Clients(args) => args.json,
            Self::HttpToken(args) => args.json,
            Self::Tools(args) => args.json,
            Self::Describe(_) | Self::Exec(_) => true,
            Self::Onboard | Self::Serve(_) | Self::ToolsDoc => false,
        }
    }

    async fn run(self) -> Result<ExitCode> {
        match self {
            Self::Onboard => return onboarding::guided_install().await,
            Self::Configure(args) => return args.run().await,
            Self::Login(args) => return args.run().await,
            Self::Serve(args) => match args.transport {
                Transport::Stdio => server::Server::new(true)?.stdio().await?,
                Transport::Http => http::serve(&args.host, args.port, args.allowed_hosts).await?,
            },
            Self::Doctor(args) => return args.run().await,
            Self::CatalogAudit(args) => {
                let result = catalog_audit::audit(&client::Api::new(), args.options, true).await?;
                if args.json {
                    println!("{result}");
                } else {
                    println!("{}", format::pretty(&result));
                }
                if result["complete"] != true {
                    return Ok(ExitCode::FAILURE);
                }
            }
            Self::Install(args) => return args.run().await,
            Self::Uninstall(args) => return args.run().await,
            Self::Clients(args) => return args.run().await,
            Self::HttpToken(args) => args.run()?,
            Self::ToolsDoc => print!("{}", guidance::tool_reference()),
            Self::Tools(args) => return args.run(),
            Self::Describe(args) => return args.run(),
            Self::Exec(args) => return args.run().await,
        }
        Ok(ExitCode::SUCCESS)
    }
}

async fn run_default_server() -> Result<ExitCode> {
    if state::env_value("TRANSPORT").is_some_and(|value| value.eq_ignore_ascii_case("http")) {
        let host = state::env_value("HOST").unwrap_or_else(|| "127.0.0.1".to_owned());
        let port = state::env_value("PORT")
            .map(|value| value.parse::<u16>())
            .transpose()?
            .unwrap_or(3000);
        let allowed_hosts = state::env_value("ALLOWED_HOSTS")
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|host| !host.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        http::serve(&host, port, allowed_hosts).await?;
    } else {
        server::Server::new(true)?.stdio().await?;
    }
    Ok(ExitCode::SUCCESS)
}

#[tokio::main]
pub async fn run() -> ExitCode {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut argv: Vec<_> = std::env::args_os().collect();
    let executable = argv
        .first()
        .and_then(|path| std::path::Path::new(path).file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let modern = matches!(executable.as_str(), "tiendanube" | "tiendanube-tools");
    let first = argv.get(1).and_then(|arg| arg.to_str()).unwrap_or_default();
    let admin = matches!(
        first,
        "help"
            | "onboard"
            | "configure"
            | "setup"
            | "login"
            | "authorize"
            | "serve"
            | "install"
            | "uninstall"
            | "clients"
            | "http-token"
            | "tools-doc"
            | "tools"
            | "describe"
            | "call"
            | "exec"
            | "--check"
    ) || (first == "doctor"
        && argv
            .iter()
            .skip(2)
            .all(|a| a == "--offline" || a == "--no-probe" || a == "--json"));
    // Old MCP launchers use no arguments for stdio. Only explicit CLI names
    // get the new no-argument help and direct typed command parser.
    if !admin
        && (modern || matches!(first, "schema" | "version") || first.starts_with("tiendanube-"))
    {
        return direct::run().await;
    }
    if !admin
        && !first.is_empty()
        && !first.starts_with('-')
        && !matches!(first, "doctor" | "catalog-audit")
    {
        argv.insert(1, "call".into());
    }
    if executable == "cli-craft-tiendanube" && argv.len() == 1 {
        argv.push("--help".into());
    }
    let cli = Cli::parse_from(argv);
    let (as_json, result) = if let Some(command) = cli.command {
        (command.json(), command.run().await)
    } else if cli.check {
        (cli.json, doctor::DoctorArgs::check(cli.json).run().await)
    } else {
        (false, run_default_server().await)
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            if as_json {
                println!("{}", json!({"ok": false, "error": error.to_string()}));
            } else {
                eprintln!("{error}");
            }
            ExitCode::from(direct::exit_code(&error))
        }
    }
}
