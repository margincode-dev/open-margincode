use std::io::IsTerminal;

use axum::Router;
use margincode_daemon::{BoxError, Config, run_with};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        match arg.as_str() {
            "-V" | "--version" if args.next().is_none() => {
                println!("margincode-daemon {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "-h" | "--help" if args.next().is_none() => {
                println!(
                    "margincode-daemon {}\n\n\
                     Usage: margincode-daemon [OPTIONS]\n\n\
                     Options:\n  \
                       -h, --help     Print help\n  \
                       -V, --version  Print version",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            other => {
                eprintln!(
                    "margincode-daemon: unexpected argument {other:?} (try --help or --version)"
                );
                std::process::exit(2);
            }
        }
    }
    tracing_subscriber::fmt()
        // `av up` sends the log to a file
        .with_ansi(std::io::stdout().is_terminal())
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,jj_lib=warn")),
        )
        .init();
    if let Err(e) = run().await {
        eprintln!("margincode-daemon: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), BoxError> {
    run_with(Config::from_env()?, |state| async {
        Ok::<_, BoxError>((state, Router::new()))
    })
    .await
}
