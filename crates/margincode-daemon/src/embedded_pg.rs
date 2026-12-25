//! Lite mode: with no `AV_DATABASE_URL` the daemon runs its own user-space Postgres under `$AV_HOME/pg`, so a laptop
//! needs neither Docker nor a database server.

use std::path::{Path, PathBuf};
use std::time::Duration;

use margincode_core::{AvError, Result};
use postgresql_embedded::{PostgreSQL, Settings, Status, VersionReq};

/// The database the daemon uses inside its own server. It keeps the project's earlier name:
/// every existing data directory holds a database called this, and a new name would start
/// those installs on an empty one. Nobody sees it.
const DATABASE: &str = "scholion";
/// Same major as compose and CI; a data directory only opens with the major that created it.
const MAJOR: &str = "^16";

pub struct EmbeddedPg {
    pg: PostgreSQL,
    url: String,
}

impl EmbeddedPg {
    /// Starts (installing and initializing on first use) the server whose data is in `dir`.
    /// `install_dir` is an existing PostgreSQL installation (the directory holding `bin/`) to use
    /// instead of the bundled or downloaded one. A server left running by a crashed daemon is
    /// stopped first, so call this only after this process owns the daemon's listen address.
    pub async fn start(dir: &Path, install_dir: Option<PathBuf>) -> Result<EmbeddedPg> {
        std::fs::create_dir_all(dir).map_err(|e| failed("create", dir, e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            // it holds the server's password; a mounted disk may refuse, and the daemon still runs
            if let Err(e) = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)) {
                tracing::warn!(dir = %dir.display(), error = %e, "cannot close it to other users");
            }
        }
        let mut settings = Settings::new();
        settings.data_dir = dir.join("data");
        settings.password_file = dir.join("password");
        settings.temporary = false;
        settings.timeout = Some(Duration::from_secs(60));
        settings.host = "127.0.0.1".into();
        settings
            .configuration
            .insert("listen_addresses".into(), "127.0.0.1".into());
        // TCP only: a distribution's Postgres puts its socket in /var/run/postgresql, which only
        // the `postgres` user may write, and every connection here is TCP anyway.
        settings
            .configuration
            .insert("unix_socket_directories".into(), "''".into());
        // postgresql_embedded starts the server with `-F` (fsync off), and a power cut then loses
        // records already answered as stored; this `-c` comes after it, and the last one wins.
        settings.configuration.insert("fsync".into(), "on".into());
        let given_install = install_dir.is_some();
        match install_dir {
            Some(path) => {
                settings.installation_dir = path;
                settings.trust_installation_dir = true;
            }
            None => {
                settings.installation_dir = dir.join("install");
                settings.version = VersionReq::parse(MAJOR).expect("valid version requirement");
            }
        }
        // initdb wrote the password on first use; later starts must log in with that one.
        if let Ok(saved) = std::fs::read_to_string(&settings.password_file) {
            settings.password = saved.trim().to_owned();
        }
        let mut pg = PostgreSQL::new(settings);
        if let Err(e) = pg.setup().await {
            if given_install || !set_libstdcxx_aside(&pg.settings().installation_dir) {
                return Err(failed("set up", dir, e));
            }
            pg.setup().await.map_err(|e| failed("set up", dir, e))?;
        }
        ensure_utc_zone(&pg.settings().installation_dir);
        if pg.status() == Status::Started {
            // A pid file from a daemon that died without stopping it: stop that server if it still
            // runs; if it does not, Postgres itself removes the stale file on start.
            reap(&pg);
            if !forget_reused_pid(&pg) {
                let _ = pg.stop().await;
            }
        }
        start_server(&mut pg)
            .await
            .map_err(|e| failed("start", dir, e))?;
        if !pg
            .database_exists(DATABASE)
            .await
            .map_err(|e| failed("query", dir, e))?
        {
            pg.create_database(DATABASE)
                .await
                .map_err(|e| failed("create the database in", dir, e))?;
        }
        let url = pg.settings().url(DATABASE);
        Ok(EmbeddedPg { pg, url })
    }

    /// Watches the server until `stopping` and starts it again when it dies (killed for memory, a
    /// full disk): on the same port, so this process's pools find it by themselves. Returns only
    /// when it could not be started again.
    pub(crate) async fn keep_up(&mut self, stopping: impl Future) -> AvError {
        tokio::select! {
            e = self.watch() => return e,
            _ = stopping => {}
        }
        std::future::pending().await
    }

    async fn watch(&mut self) -> AvError {
        let mut failures = 0;
        loop {
            // each look costs the server about 2 ms of processor time
            tokio::time::sleep(Duration::from_secs(2)).await;
            if self.listens().await {
                failures = 0;
                continue;
            }
            tracing::error!("lite mode: the embedded postgres is gone; starting it again");
            reap(&self.pg);
            match start_server(&mut self.pg).await {
                Ok(()) => tracing::info!("lite mode: the embedded postgres is back"),
                // a query still running in the dead server holds its memory, and no new one starts
                Err(e) if failures < 10 => {
                    failures += 1;
                    tracing::warn!(error = %e, "lite mode: the embedded postgres did not start");
                }
                Err(e) => return failed("start again", &self.pg.settings().data_dir, e),
            }
        }
    }

    /// Whether anything listens on the server's port, as it does while it recovers from a crash.
    async fn listens(&self) -> bool {
        let to = ("127.0.0.1", self.pg.settings().port);
        !matches!(
            tokio::net::TcpStream::connect(to).await,
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused
        )
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub async fn stop(self) -> Result<()> {
        self.pg
            .stop()
            .await
            .map_err(|e| AvError::Store(format!("stop embedded postgres: {e}")))
    }
}

/// Starts the server; the error ends with its log's last lines.
async fn start_server(pg: &mut PostgreSQL) -> std::result::Result<(), String> {
    let log = pg.settings().data_dir.join("start.log");
    pg.start()
        .await
        .map_err(|e| format!("{e}; {}:\n{}", log.display(), tail(&log, 10)))
}

fn pid_file(pg: &PostgreSQL) -> PathBuf {
    pg.settings().data_dir.join("postmaster.pid")
}

/// The process number in the server's pid file.
#[cfg(unix)]
fn server_pid(pg: &PostgreSQL) -> Option<i32> {
    let file = std::fs::read_to_string(pid_file(pg)).ok()?;
    let pid = file.lines().next()?.trim().parse().ok()?;
    (pid > 0).then_some(pid)
}

/// Reaps a dead server that is this process's child, as it is when the daemon is process 1 of its
/// container: Postgres does not start while the process its pid file names exists, even dead.
#[cfg(unix)]
fn reap(pg: &PostgreSQL) {
    if let Some(pid) = server_pid(pg) {
        // SAFETY: waitpid(2) allows a null status; WNOHANG returns at once, and a process that is
        // alive or not a child of this one is left as it is
        unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
    }
}

/// Removes the pid file when its number is another program's by now, and says whether it did. After
/// a restart of the machine or the container the numbers start over, and it can even be a thread of
/// this process. `pg_ctl stop` would interrupt that program and wait a minute for it to end, and
/// Postgres would not start while it runs.
#[cfg(unix)]
fn forget_reused_pid(pg: &PostgreSQL) -> bool {
    let Some(pid) = server_pid(pg) else {
        return false;
    };
    // SAFETY: kill(2) with signal 0 only asks whether the process is there
    let alive = unsafe { libc::kill(pid, 0) } == 0;
    alive && !is_postgres(pid) && std::fs::remove_file(pid_file(pg)).is_ok()
}

/// Whether the live process `pid` is a Postgres; one that cannot be read counts as one.
#[cfg(unix)]
fn is_postgres(pid: i32) -> bool {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).or_else(|_| {
        // no /proc on macOS; its `comm` is the program's path
        std::process::Command::new("ps")
            .args(["-o", "comm=", "-p", &pid.to_string()])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
    });
    name.map_or(true, |name| {
        let name = name.trim();
        name.is_empty() || Path::new(name).file_name().is_some_and(|n| n == "postgres")
    })
}

#[cfg(not(unix))]
fn forget_reused_pid(_: &PostgreSQL) -> bool {
    false
}

#[cfg(not(unix))]
fn reap(_: &PostgreSQL) {}

fn failed(what: &str, dir: &Path, e: impl std::fmt::Display) -> AvError {
    AvError::Store(failure(what, dir, e, running_as_root()))
}

/// Says root only to root: anyone else would be sent after the wrong cause.
fn failure(what: &str, dir: &Path, e: impl std::fmt::Display, root: bool) -> String {
    let root_hint = if root {
        "Postgres refuses to run as root; "
    } else {
        ""
    };
    format!(
        "embedded postgres: could not {what} {}: {e} ({root_hint}AV_DATABASE_URL uses another \
         server instead)",
        dir.display()
    )
}

#[cfg(unix)]
fn running_as_root() -> bool {
    // SAFETY: geteuid has no preconditions and cannot fail
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
fn running_as_root() -> bool {
    false
}

fn tail(path: &Path, n: usize) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// The theseus Postgres bundle carries Debian 12's `libstdc++.so.6`, which needs glibc 2.36, while
/// the rest of the bundle runs on 2.34. Where that keeps Postgres from starting, the system's own
/// `libstdc++` does the job if it is GCC 12's or newer, so rename the bundled one. True when it
/// was renamed.
fn set_libstdcxx_aside(installation_dir: &Path) -> bool {
    let runs = std::process::Command::new(installation_dir.join("bin/postgres"))
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    let bundled = installation_dir.join("lib/libstdc++.so.6");
    !runs && std::fs::rename(&bundled, bundled.with_extension("6.bundled")).is_ok()
}

/// The theseus Postgres bundle drops tzdata link entries (`UTC`, `GMT`, ...), and sqlx always
/// sends `TimeZone=UTC`, so restore `UTC` from the identical `UCT` file when it is missing.
fn ensure_utc_zone(installation_dir: &Path) {
    let zones = installation_dir.join("share/timezone");
    let utc = zones.join("UTC");
    if utc.exists() || !zones.is_dir() {
        return;
    }
    let src = if Path::new("/usr/share/zoneinfo/UTC").exists() {
        PathBuf::from("/usr/share/zoneinfo/UTC")
    } else {
        zones.join("UCT")
    };
    let _ = std::fs::copy(src, utc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_bundled_libstdcxx_is_set_aside_only_when_postgres_cannot_run_with_it() {
        for (program, set_aside) in [("/usr/bin/false", true), ("/usr/bin/true", false)] {
            let dir = tempfile::tempdir().unwrap();
            let (bin, lib) = (dir.path().join("bin"), dir.path().join("lib"));
            std::fs::create_dir(&bin).unwrap();
            std::fs::create_dir(&lib).unwrap();
            std::fs::write(lib.join("libstdc++.so.6"), "").unwrap();
            std::os::unix::fs::symlink(program, bin.join("postgres")).unwrap();

            assert_eq!(set_libstdcxx_aside(dir.path()), set_aside, "{program}");
            assert_eq!(lib.join("libstdc++.so.6").exists(), !set_aside, "{program}");
        }
    }

    /// `pg/password` opens the database to anyone who can read it, and initdb's file is 0644.
    #[cfg(unix)]
    #[tokio::test]
    async fn only_the_owner_can_enter_a_new_or_an_existing_directory() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let old = home.path().join("old");
        std::fs::create_dir(&old).unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).unwrap();
        for dir in [old, home.path().join("new")] {
            let no_postgres = home.path().join("none");
            assert!(EmbeddedPg::start(&dir, Some(no_postgres)).await.is_err());
            let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", dir.display());
        }
    }

    #[test]
    fn the_database_keeps_its_name() {
        assert_eq!(DATABASE, "scholion", "existing installs would open empty");
    }

    #[test]
    fn the_root_hint_is_given_only_to_root() {
        let dir = Path::new("/home/me/.margincode/pg");
        let as_root = failure("set up", dir, "initdb failed", true);
        let as_user = failure("set up", dir, "initdb failed", false);
        assert!(as_root.contains("refuses to run as root"), "{as_root}");
        assert!(!as_user.contains("root"), "{as_user}");
        assert!(as_user.contains("AV_DATABASE_URL"), "{as_user}");
    }
}
