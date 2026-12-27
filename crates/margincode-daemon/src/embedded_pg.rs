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

/// Where a root daemon keeps its server when others cannot enter `AV_HOME`.
const ROOT_DIR: &str = "/var/lib/margincode";

pub struct EmbeddedPg {
    pg: PostgreSQL,
    url: String,
    user: Option<User>,
}

impl EmbeddedPg {
    /// Starts (installing and initializing on first use) the server whose data is in `dir`.
    /// `install_dir` is an existing PostgreSQL installation (the directory holding `bin/`) to use
    /// instead of the bundled or downloaded one. A server left running by a crashed daemon is
    /// stopped first, so call this only after this process owns the daemon's listen address.
    pub async fn start(dir: &Path, install_dir: Option<PathBuf>) -> Result<EmbeddedPg> {
        #[cfg(unix)]
        if server_user().is_some()
            && let Some(why) = changeable(dir)
        {
            return Err(AvError::Store(format!(
                "embedded postgres: {why}, and this daemon runs as root: run av as the user that \
                 {} is for, or set AV_PG_DIR to a folder that only root can change",
                dir.display()
            )));
        }
        std::fs::create_dir_all(dir).map_err(|e| failed("create", dir, e))?;
        let user = server_user().map(|user| user.prepare(dir)).transpose()?;
        if user.is_none() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // it holds the server's password; a mounted disk may refuse, and the daemon still runs
                if let Err(e) =
                    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                {
                    tracing::warn!(dir = %dir.display(), error = %e, "cannot close it to other users");
                }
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
        if let Some(user) = user {
            settings.port = free_port().map_err(|e| failed("find a port for", dir, e))?;
            user.share_password(&settings.password_file, &settings.password)
                .map_err(|e| failed("write the password in", dir, e))?;
        }
        let mut pg = PostgreSQL::new(settings);
        if let Err(e) = pg.setup().await {
            let installed = pg.settings().installation_dir.join("bin/initdb").exists();
            let aside = !given_install && set_libstdcxx_aside(&pg.settings().installation_dir);
            match user {
                // `setup` installs as root, and only its initdb is refused
                Some(user) if installed => init_as(&pg, user, dir, given_install)
                    .await
                    .map_err(|e| failed("set up", dir, e))?,
                _ if !aside => return Err(failed("set up", dir, e)),
                _ => {}
            }
            pg.setup().await.map_err(|e| failed("set up", dir, e))?;
        }
        ensure_utc_zone(&pg.settings().installation_dir);
        if pg.status() == Status::Started {
            // A pid file from a daemon that died without stopping it: stop that server if it still
            // runs; if it does not, Postgres itself removes the stale file on start.
            reap(&pg);
            if !forget_reused_pid(&pg) {
                let _ = stop_server(&pg, user).await;
            }
        }
        start_server(&mut pg, user)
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
        Ok(EmbeddedPg { pg, url, user })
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
            match start_server(&mut self.pg, self.user).await {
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
        stop_server(&self.pg, self.user)
            .await
            .map_err(|e| AvError::Store(format!("stop embedded postgres: {e}")))
    }
}

/// Starts the server; the error ends with its log's last lines.
async fn start_server(pg: &mut PostgreSQL, user: Option<User>) -> std::result::Result<(), String> {
    let log = pg.settings().data_dir.join("start.log");
    let started = match user {
        None => pg.start().await.map_err(|e| e.to_string()),
        Some(user) => {
            let mut options = format!("-F -p {}", pg.settings().port);
            for (key, value) in &pg.settings().configuration {
                options += &format!(" -c {key}={value}");
            }
            let mut start = user.command(pg, "pg_ctl");
            start.args(["start", "-w", "-o", &options, "-l"]).arg(&log);
            run(start, pg).await
        }
    };
    started.map_err(|e| format!("{e}; {}:\n{}", log.display(), tail(&log, 10)))
}

async fn stop_server(pg: &PostgreSQL, user: Option<User>) -> std::result::Result<(), String> {
    match user {
        None => pg.stop().await.map_err(|e| e.to_string()),
        Some(user) => {
            let mut stop = user.command(pg, "pg_ctl");
            stop.args(["stop", "-w", "-m", "fast"]);
            run(stop, pg).await
        }
    }
}

/// What `PostgreSQL::setup` does after installing, as `user`.
async fn init_as(
    pg: &PostgreSQL,
    user: User,
    dir: &Path,
    given_install: bool,
) -> std::result::Result<(), String> {
    #[cfg(unix)]
    if !given_install {
        open_to_read(&dir.join("install")).map_err(|e| e.to_string())?;
    }
    let mut init = user.command(pg, "initdb");
    init.args(["--username=postgres", "--auth=password", "--encoding=UTF8"])
        .arg("--pwfile")
        .arg(&pg.settings().password_file);
    run(init, pg).await
}

/// `chmod -R a+rX`: root unpacked the binaries, under a umask that may keep others out.
#[cfg(unix)]
fn open_to_read(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let meta = path.symlink_metadata()?;
    if meta.is_symlink() {
        return Ok(());
    }
    let mode = meta.permissions().mode();
    let run = if mode & 0o100 != 0 { 0o111 } else { 0 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o444 | run))?;
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            open_to_read(&entry?.path())?;
        }
    }
    Ok(())
}

async fn run(
    mut command: tokio::process::Command,
    pg: &PostgreSQL,
) -> std::result::Result<(), String> {
    let limit = pg.settings().timeout.unwrap_or(Duration::MAX);
    let out = tokio::time::timeout(limit, command.kill_on_drop(true).output())
        .await
        .map_err(|_| format!("no answer in {limit:?}"))?
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

/// The user a root daemon runs Postgres as, which refuses to run as root itself.
#[derive(Clone, Copy)]
struct User {
    uid: u32,
    gid: u32,
}

#[cfg(unix)]
impl User {
    /// `program` of the installation, on the server's data.
    fn command(self, pg: &PostgreSQL, program: &str) -> tokio::process::Command {
        let data = &pg.settings().data_dir;
        let mut c =
            tokio::process::Command::new(pg.settings().installation_dir.join("bin").join(program));
        c.uid(self.uid).gid(self.gid).arg("-D").arg(data);
        // root's may hold keys, and that user's other processes can read this one's
        c.env_clear().envs(std::env::vars_os().filter(|(name, _)| {
            let name = name.to_string_lossy();
            matches!(&*name, "PATH" | "LANG" | "TZ" | "LD_LIBRARY_PATH") || name.starts_with("LC_")
        }));
        // root's own folder may be closed to it
        c.current_dir(data.parent().unwrap_or(data));
        c
    }

    /// Gives the server's user `data` in `dir` and nothing else: root runs the programs beside it,
    /// so only root may change those. Data that is there already keeps its owner, who is then the
    /// server's user.
    fn prepare(self, dir: &Path) -> Result<User> {
        use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
        let open = || {
            // a strict umask would keep the server's user out
            let way_in = std::fs::Permissions::from_mode(0o755);
            if dir.parent() == Some(Path::new(ROOT_DIR)) {
                std::fs::set_permissions(ROOT_DIR, way_in.clone())?;
            }
            std::fs::set_permissions(dir, way_in)?;
            let data = dir.join("data");
            std::fs::create_dir_all(&data)?;
            let made = data.metadata()?;
            if made.uid() != 0 {
                return Ok(User {
                    uid: made.uid(),
                    gid: made.gid(),
                });
            }
            std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700))?;
            chown(&data, Some(self.uid), Some(self.gid))?;
            Ok::<_, std::io::Error>(self)
        };
        open().map_err(|e| failed("prepare", dir, e))
    }

    /// Writes the password file on first use; the server's user can read it and not change it.
    fn share_password(self, file: &Path, password: &str) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, chown};
        if !file.exists() {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(file)?
                .write_all(password.as_bytes())?;
        }
        chown(file, Some(0), Some(self.gid))?;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o640))
    }
}

#[cfg(not(unix))]
impl User {
    fn command(self, pg: &PostgreSQL, program: &str) -> tokio::process::Command {
        let _ = (self.uid, self.gid);
        tokio::process::Command::new(pg.settings().installation_dir.join("bin").join(program))
    }

    fn prepare(self, _: &Path) -> Result<User> {
        Ok(self)
    }

    fn share_password(self, _: &Path, _: &str) -> std::io::Result<()> {
        Ok(())
    }
}

/// `None` unless this process is root and the system has a `postgres` or `nobody` user.
fn server_user() -> Option<User> {
    if !running_as_root() {
        return None;
    }
    user_in(&std::fs::read_to_string("/etc/passwd").ok()?)
}

fn user_in(passwd: &str) -> Option<User> {
    let named = |name: &str| {
        let line = passwd.lines().find(|l| l.split(':').next() == Some(name))?;
        let mut ids = line.split(':').skip(2).map(str::parse);
        match (ids.next()?, ids.next()?) {
            (Ok(uid), Ok(gid)) if uid != 0 => Some(User { uid, gid }),
            _ => None,
        }
    };
    named("postgres").or_else(|| named("nobody"))
}

fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port())
}

/// The server's directory when `AV_PG_DIR` names none: `pg` in `av_home`. For root it is one of its
/// own under `ROOT_DIR` when others cannot enter `av_home`, as in `/root`: another user runs it; or
/// when another user can change `av_home`. A directory that holds data already stays the one,
/// whatever the permissions are by now.
pub(crate) fn default_dir(av_home: &Path) -> PathBuf {
    let dir = av_home.join("pg");
    if server_user().is_none() || dir.join("data/PG_VERSION").exists() {
        return dir;
    }
    let own = Path::new(ROOT_DIR).join(one_name(av_home));
    if !own.join("data/PG_VERSION").exists() && root_can_use(av_home) {
        return dir;
    }
    own
}

/// `path` as the name of one folder; two paths never get the same.
fn one_name(path: &Path) -> String {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.into());
    // without a slash at the end or a doubled one
    let path: PathBuf = path.components().collect();
    let path = path.to_string_lossy();
    path.trim_start_matches('/')
        .replace('%', "%25")
        .replace('/', "%2F")
}

#[cfg(unix)]
fn root_can_use(path: &Path) -> bool {
    others_can_enter(path) && changeable(path).is_none()
}

#[cfg(not(unix))]
fn root_can_use(_: &Path) -> bool {
    true
}

/// Why a user other than root could put another folder in the place of `path`, whose programs root
/// runs: the folder or link on the way to it that is theirs, or that they can write in.
#[cfg(unix)]
fn changeable(path: &Path) -> Option<String> {
    changeable_through(path, 0)
}

#[cfg(unix)]
fn changeable_through(path: &Path, links: u8) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let path = std::path::absolute(path).unwrap_or_else(|_| path.into());
    if links > 40 {
        return Some(format!("{} is a loop of links", path.display()));
    }
    path.ancestors().find_map(|at| {
        let meta = at.symlink_metadata().ok()?;
        if meta.uid() != 0 {
            return Some(format!("{} belongs to user {}", at.display(), meta.uid()));
        }
        if meta.is_symlink() {
            let to = at.parent()?.join(std::fs::read_link(at).ok()?);
            return changeable_through(&to, links + 1);
        }
        let mode = meta.mode();
        // in a sticky folder such as /tmp nobody can replace what is root's
        let writable = mode & 0o002 != 0 || (mode & 0o020 != 0 && meta.gid() != 0);
        (writable && mode & 0o1000 == 0)
            .then(|| format!("other users can write in {}", at.display()))
    })
}

/// Whether every existing folder from the root down to `path` lets any user through.
#[cfg(unix)]
fn others_can_enter(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.ancestors()
        .filter_map(|p| p.metadata().ok())
        .all(|m| m.permissions().mode() & 0o001 != 0)
}

#[cfg(not(unix))]
fn others_can_enter(_: &Path) -> bool {
    true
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
    let no_user = running_as_root() && server_user().is_none();
    AvError::Store(failure(what, dir, e, no_user))
}

/// Says root only to a root that has nobody to run it: anyone else would be sent after the wrong
/// cause.
fn failure(what: &str, dir: &Path, e: impl std::fmt::Display, no_user: bool) -> String {
    let root_hint = if no_user {
        "Postgres refuses to run as root, and there is no user `postgres` or `nobody` to run it; "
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

/// The last `n` lines of `path`; never through a link, which the server's user could put there.
fn tail(path: &Path, n: usize) -> String {
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut open, libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let text = open
        .open(path)
        .and_then(std::io::read_to_string)
        .unwrap_or_default();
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
            // root's is open, and the password in it is not
            let closed = if server_user().is_some() {
                0o755
            } else {
                0o700
            };
            assert_eq!(mode & 0o777, closed, "{}", dir.display());
            if server_user().is_some() {
                let password = std::fs::metadata(dir.join("password")).unwrap();
                assert_eq!(password.permissions().mode() & 0o777, 0o640);
            }
        }
    }

    #[test]
    fn two_homes_never_share_a_folder() {
        let names = ["/a/b", "/a-b", "/a+b", "/a%2Fb"].map(|home| one_name(Path::new(home)));
        assert_eq!(names, ["a%2Fb", "a-b", "a+b", "a%252Fb"]);
        assert_eq!(one_name(Path::new("/a//b/")), "a%2Fb");
        assert!(one_name(Path::new(".x")).ends_with("%2F.x"));
    }

    #[cfg(unix)]
    #[test]
    fn the_log_is_not_read_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (log, link) = (dir.path().join("log"), dir.path().join("link"));
        std::fs::write(&log, "one\ntwo\n").unwrap();
        std::os::unix::fs::symlink(&log, &link).unwrap();
        assert!(tail(&log, 1).contains("two"));
        assert!(!tail(&link, 1).contains("two"));
    }

    #[test]
    fn the_database_keeps_its_name() {
        assert_eq!(DATABASE, "scholion", "existing installs would open empty");
    }

    #[test]
    fn root_runs_the_server_as_postgres_or_nobody() {
        let ids = |passwd: &str| user_in(passwd).map(|u| (u.uid, u.gid));
        let nobody = "root:x:0:0:root:/root:/bin/sh\nnobody:x:65534:65533::/:/bin/false\n";
        assert_eq!(ids(nobody), Some((65534, 65533)));
        let both = format!("{nobody}postgres:x:105:106::/var/lib/postgresql:/bin/sh\n");
        assert_eq!(ids(&both), Some((105, 106)));
        assert_eq!(ids("root:x:0:0:root:/root:/bin/sh\n"), None);
        assert_eq!(ids("nobody:x:0:0::/:/bin/false\n"), None, "root again");
    }

    #[cfg(unix)]
    #[test]
    fn a_closed_folder_above_the_home_keeps_others_out() {
        use std::os::unix::fs::PermissionsExt;
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("me/.margincode");
        std::fs::create_dir_all(&home).unwrap();
        let mode = |m| std::fs::set_permissions(top.path(), std::fs::Permissions::from_mode(m));
        mode(0o700).unwrap();
        assert!(!others_can_enter(&home));
        let moved = default_dir(&home);
        assert_eq!(
            moved.starts_with(ROOT_DIR),
            server_user().is_some(),
            "{moved:?}"
        );
        mode(0o755).unwrap();
        assert!(others_can_enter(&home));
        assert_eq!(default_dir(&home), home.join("pg"));
        std::fs::create_dir_all(home.join("pg/data")).unwrap();
        std::fs::write(home.join("pg/data/PG_VERSION"), "16").unwrap();
        mode(0o700).unwrap();
        assert_eq!(default_dir(&home), home.join("pg"), "the data stays found");
    }

    #[cfg(unix)]
    #[test]
    fn root_keeps_out_of_a_home_that_another_user_can_change() {
        use std::os::unix::fs::{PermissionsExt, chown, symlink};
        if server_user().is_none() {
            return;
        }
        let top = tempfile::tempdir().unwrap();
        let mode = |p: &Path, m| {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
        };
        mode(top.path(), 0o755);
        let alice = top.path().join("alice");
        let home = alice.join("av");
        std::fs::create_dir_all(&home).unwrap();
        mode(&alice, 0o755);
        mode(&home, 0o755);
        assert_eq!(default_dir(&home), home.join("pg"));

        // the home is root's, and the folder above it is not
        chown(&alice, Some(12345), Some(12345)).unwrap();
        assert!(default_dir(&home).starts_with(ROOT_DIR));
        let link = top.path().join("link");
        symlink(&home, &link).unwrap();
        assert!(default_dir(&link).starts_with(ROOT_DIR));

        chown(&alice, Some(0), Some(0)).unwrap();
        mode(&alice, 0o777);
        assert!(default_dir(&home).starts_with(ROOT_DIR));
        mode(&alice, 0o1777);
        assert_eq!(default_dir(&home), home.join("pg"));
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
