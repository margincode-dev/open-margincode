//! The daemon's start-up as a library call. `margincode-daemon` is `run_with` with no extras; a
//! binary built on Margincode (the commercial edition's daemon) calls it with a `customize` step that
//! adds its services, migrations and routes, so it starts exactly like the Community daemon.

use std::future::Future;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;

use crate::{
    AppState, BACKUP_TICK, Config, EmbedChoice, EmbeddedPg, backup_tick, build_state,
    refill_if_lost, rehash_newly_read, router_with, start_backups, sync_repos, worker_tick,
};

/// How often the vector index is compared with Postgres ([`refill_if_lost`]), and how long to
/// wait after a try that failed.
const LOST_INDEX_TICK: Duration = Duration::from_secs(600);
const LOST_INDEX_RETRY: Duration = Duration::from_secs(60);

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Binds `cfg.listen`, then [`serve_with`] until Ctrl-C or SIGTERM (`av down`, `docker stop`).
///
/// The listener is bound before lite mode touches its Postgres: a second daemon fails here instead
/// of stopping the server the first one runs.
pub async fn run_with<F, Fut>(cfg: Config, customize: F) -> Result<(), BoxError>
where
    F: FnOnce(AppState) -> Fut,
    Fut: Future<Output = Result<(AppState, Router<AppState>), BoxError>>,
{
    std::fs::create_dir_all(&cfg.store_root)?;
    std::fs::create_dir_all(&cfg.ws_root)?;
    let listener = TcpListener::bind(&cfg.listen).await?;
    serve_with(cfg, listener, customize, shutdown_signal()).await
}

/// Starts the daemon on `listener` and serves until `shutdown` completes.
///
/// Order: Postgres (lite mode starts its own when `cfg.database_url` is unset, starts it again when
/// it dies, and ends with an error when it cannot), the core state,
/// the `repos` table sync, then `customize`, which gets the built state and returns it (with any
/// `with_extension`, `with_merge_guard`, `with_caller_resolver`, `with_usage_sink`, `with_mcp_tools`,
/// `with_vcs_layer` added, and after any `migrate_extension`) plus extra routes. Those are served through [`router_with`], behind the
/// same token as `/v1`. An error from `customize` stops start-up before anything is served. Then
/// the outbox worker and backups start, and the server runs. When `shutdown` completes, every
/// handle from [`AppState::shutdown`] turns `true` (so an extension's background tasks stop with
/// the daemon), then open connections are drained and the server stops.
///
/// The returned future is not `Send` when `customize` awaits sqlx queries (a higher-ranked
/// lifetime limit of sqlx), so await it in `main` rather than `tokio::spawn` it.
pub async fn serve_with<F, Fut, S>(
    cfg: Config,
    listener: TcpListener,
    customize: F,
    shutdown: S,
) -> Result<(), BoxError>
where
    F: FnOnce(AppState) -> Fut,
    Fut: Future<Output = Result<(AppState, Router<AppState>), BoxError>>,
    S: Future<Output = ()> + Send + 'static,
{
    std::fs::create_dir_all(&cfg.store_root)?;
    std::fs::create_dir_all(&cfg.ws_root)?;
    if let Some(url) = &cfg.database_url {
        return serve_state(&cfg, url, listener, customize, shutdown).await;
    }
    let mut pg = EmbeddedPg::start(&cfg.pg_dir, cfg.pg_install_dir.clone()).await?;
    tracing::info!(dir = %cfg.pg_dir.display(), "lite mode: embedded postgres started");
    let url = pg.url().to_owned();
    // a daemon that is stopping leaves the server alone: the next one may be starting its own
    let (stopping, stopped) = tokio::sync::oneshot::channel::<()>();
    let shutdown = async move {
        shutdown.await;
        let _ = stopping.send(());
    };
    let served = tokio::select! {
        served = serve_state(&cfg, &url, listener, customize, shutdown) => served,
        e = pg.keep_up(stopped) => return Err(e.into()),
    };
    pg.stop().await?;
    served
}

/// Everything between Postgres being up and the server stopping; lite mode's Postgres is stopped
/// by the caller whether this succeeds or not.
async fn serve_state<F, Fut, S>(
    cfg: &Config,
    database_url: &str,
    listener: TcpListener,
    customize: F,
    shutdown: S,
) -> Result<(), BoxError>
where
    F: FnOnce(AppState) -> Fut,
    Fut: Future<Output = Result<(AppState, Router<AppState>), BoxError>>,
    S: Future<Output = ()> + Send + 'static,
{
    let state = build_state(cfg, database_url).await?;
    // repos imported before the `repos` table existed: list them too (never fatal)
    match sync_repos(&state).await {
        Ok(0) => {}
        Ok(n) => tracing::info!(added = n, "repos table: added repos found on disk"),
        Err(e) => tracing::warn!(error = %e, "repos table: could not sync with the store on disk"),
    }
    match &cfg.embed {
        Some(EmbedChoice::Ollama { model, base_url }) => {
            tracing::info!(%model, %base_url, "embedder: ollama");
        }
        Some(EmbedChoice::Api { base_url, api_key }) => {
            tracing::info!(%base_url, api_key = api_key.is_some(), "embedder: api");
        }
        Some(EmbedChoice::OpenAi {
            base_url,
            model,
            api_key,
        }) => {
            tracing::info!(%base_url, %model, api_key = api_key.is_some(), "embedder: openai");
        }
        None => tracing::info!("embedder: off"),
    }
    let (state, extra) = customize(state).await?;
    // after `customize`, which may put another engine in front of the repos
    if let Err(e) = rehash_newly_read(&state).await {
        tracing::warn!(error = %e, "notes on files this version reads for the first time");
    }
    let drain = match state.worker() {
        Some(worker) => {
            tracing::info!(qdrant = ?cfg.qdrant_url, "semantic layer on: outbox worker started");
            let state = state.clone();
            Some(tokio::spawn(async move {
                let mut look = tokio::time::Instant::now();
                loop {
                    if let Err(e) = worker_tick(state.pool(), &worker).await {
                        tracing::warn!(error = %e, "outbox drain failed");
                    }
                    if look <= tokio::time::Instant::now() {
                        // an index that does not answer may still be starting
                        let wait = match refill_if_lost(&state).await {
                            Ok(_) => LOST_INDEX_TICK,
                            Err(_) => LOST_INDEX_RETRY,
                        };
                        look = tokio::time::Instant::now() + wait;
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }))
        }
        None => {
            tracing::info!("semantic layer off (needs an embedder and AV_QDRANT_URL)");
            None
        }
    };
    start_backups(&state, &cfg.backup_remotes).await?;
    let backups = {
        let state = state.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(BACKUP_TICK);
            loop {
                every.tick().await;
                if let Err(e) = backup_tick(&state).await {
                    tracing::warn!(error = %e, "backup retry failed");
                }
            }
        })
    };
    let reclaims = crate::disk::spawn_sweep(&state);
    tracing::info!(
        listen = %listener.local_addr().map(|a| a.to_string()).unwrap_or_else(|_| cfg.listen.clone()),
        ws_host_root = %cfg.ws_host_root.display(),
        "margincode-daemon ready"
    );
    let shutdown = {
        let state = state.clone();
        async move {
            shutdown.await;
            state.signal_shutdown();
        }
    };
    let served = axum::serve(listener, router_with(state, extra))
        .with_graceful_shutdown(shutdown)
        .await;
    if let Some(task) = drain {
        task.abort();
    }
    backups.abort();
    if let Some(task) = reclaims {
        task.abort();
    }
    served?;
    Ok(())
}

/// Ctrl-C, or SIGTERM (`av down`, `docker stop`).
pub async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                match term.as_mut() {
                    Some(t) => { t.recv().await; }
                    None => std::future::pending::<()>().await,
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
