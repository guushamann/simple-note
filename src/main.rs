mod auth;
mod checklist;
mod mcp;
mod md;
mod store;
mod views;
mod web;

use std::{path::PathBuf, sync::Arc};

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn data_dir() -> PathBuf {
    PathBuf::from(env("SN_DATA_DIR").unwrap_or_else(|| "data".into()))
}

const HELP: &str = "simple-note — notes & checklists as Markdown files

USAGE:
  simple-note [serve]   run the web server (default)
  simple-note mcp       run the MCP server over stdio
  simple-note --help

CONFIG (environment or .env file):
  SN_USER, SN_PASSWORD   login credentials (required for serve)
  SN_API_TOKEN           bearer token for /mcp and API clients (enables /mcp)
  SN_DATA_DIR            data directory            [default: ./data]
  SN_BIND / SN_PORT      listen address            [default: 127.0.0.1:3000]
  SN_HTTPS=true          mark the session cookie Secure (behind a TLS proxy)
  SN_SESSION_SECRET      optional fixed cookie-signing secret
";

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "serve".into());
    match cmd.as_str() {
        "-h" | "--help" | "help" => print!("{HELP}"),
        "mcp" => {
            let store = open_store();
            if let Err(e) = mcp::serve_stdio(&store) {
                eprintln!("mcp: {e}");
                std::process::exit(1);
            }
        }
        "serve" => serve().await,
        other => {
            eprintln!("unknown command '{other}'\n\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn open_store() -> store::Store {
    let dir = data_dir();
    store::Store::open(&dir).unwrap_or_else(|e| {
        eprintln!("cannot open data dir {}: {e}", dir.display());
        std::process::exit(1);
    })
}

async fn serve() {
    let (Some(user), Some(password)) = (env("SN_USER"), env("SN_PASSWORD")) else {
        eprintln!("SN_USER and SN_PASSWORD must be set (environment or .env file)\n\n{HELP}");
        std::process::exit(1);
    };
    let secure = env("SN_HTTPS").is_some_and(|v| v == "true" || v == "1");
    let auth = auth::Auth::new(user, password, env("SN_API_TOKEN"), env("SN_SESSION_SECRET"), secure);
    if !auth.has_token() {
        eprintln!("note: SN_API_TOKEN not set, /mcp is disabled");
    }
    let app = web::router(web::App::new(Arc::new(open_store()), Arc::new(auth)));
    let addr = format!("{}:{}", env("SN_BIND").unwrap_or_else(|| "127.0.0.1".into()), env("SN_PORT").unwrap_or_else(|| "3000".into()));
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap_or_else(|e| {
        eprintln!("cannot bind {addr}: {e}");
        std::process::exit(1);
    });
    eprintln!("simple-note listening on http://{addr} (data: {})", data_dir().display());
    axum::serve(listener, app).await.unwrap();
}
