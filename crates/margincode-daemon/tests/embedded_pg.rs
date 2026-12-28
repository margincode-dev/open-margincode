//! Lite mode: the daemon's own Postgres when `AV_DATABASE_URL` is unset.
//!
//! Skips, with a line on stderr, unless `AV_TEST_PG_INSTALL_DIR` names a PostgreSQL installation
//! (the directory holding `bin/`, e.g. `/usr/lib/postgresql/16`), so it never downloads.

use margincode_daemon::EmbeddedPg;
use sqlx::{Connection, PgConnection};

/// The installation to start lite mode's Postgres from, or `None` after a line straight to stderr:
/// the test harness keeps a passing test's output, and a skip must be seen.
pub fn install_dir() -> Option<std::ffi::OsString> {
    let dir = std::env::var_os("AV_TEST_PG_INSTALL_DIR").filter(|v| !v.is_empty() && v != "none");
    if dir.is_none() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED embedded_pg: AV_TEST_PG_INSTALL_DIR is unset, empty or `none`; lite mode's \
             Postgres was NOT started"
        );
    }
    dir
}

/// A temporary directory that the server's user can enter when the tests run as root.
pub fn home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    home
}

/// `sudo av up` with another user's `AV_HOME` must not take their data away from them.
#[cfg(unix)]
#[tokio::test]
async fn as_root_a_folder_of_another_user_is_refused_and_stays_theirs() {
    use std::os::unix::fs::{MetadataExt, chown, lchown, symlink};
    if !margincode_testutil::is_root() {
        return;
    }
    let home = home();
    let pg = home.path().join("pg");
    std::fs::create_dir_all(pg.join("data")).unwrap();
    chown(&pg, Some(12345), Some(12345)).unwrap();
    let mode = pg.metadata().unwrap().mode();
    let refused = EmbeddedPg::start(&pg, Some(home.path().join("none"))).await;
    let error = refused.err().expect("refused").to_string();
    assert!(error.contains("belongs to user 12345"), "{error}");
    let after = pg.metadata().unwrap();
    assert_eq!((after.uid(), after.mode()), (12345, mode));

    // nor does their link lead root to a folder of root's
    let (roots, link) = (home.path().join("roots"), home.path().join("link"));
    std::fs::create_dir(&roots).unwrap();
    symlink(&roots, &link).unwrap();
    lchown(&link, Some(12345), Some(12345)).unwrap();
    let refused = EmbeddedPg::start(&link, Some(home.path().join("none"))).await;
    let error = refused.err().expect("refused").to_string();
    assert!(error.contains("belongs to user 12345"), "{error}");
    assert!(!roots.join("data").exists());

    // a folder of root's in a folder of theirs, which they could swap for another
    let inside = home.path().join("theirs/pg");
    std::fs::create_dir_all(&inside).unwrap();
    chown(inside.parent().unwrap(), Some(12345), Some(12345)).unwrap();
    let refused = EmbeddedPg::start(&inside, Some(home.path().join("none"))).await;
    let error = refused.err().expect("refused").to_string();
    assert!(error.contains("theirs belongs to user 12345"), "{error}");
    assert!(!inside.join("data").exists());
}

/// As root, what root runs stays root's: the server's user gets the data alone.
#[cfg(unix)]
#[tokio::test]
async fn as_root_the_servers_user_owns_only_the_data() {
    use std::os::unix::fs::{MetadataExt, chown};
    let Some(install) = install_dir().filter(|_| margincode_testutil::is_root()) else {
        return;
    };
    let home = home();
    let dir = home.path().join("pg");
    // data made by another server user (`nobody`, before `postgres` was installed) stays theirs
    std::fs::create_dir_all(dir.join("data")).unwrap();
    chown(dir.join("data"), Some(65534), Some(65534)).unwrap();
    let pg = EmbeddedPg::start(&dir, Some(install.into())).await.unwrap();
    let owner = |path: &str| dir.join(path).metadata().unwrap().uid();
    assert_eq!((owner(""), owner("password")), (0, 0));
    assert_eq!((owner("data"), owner("data/PG_VERSION")), (65534, 65534));
    // cargo set this for the test, as a shell sets a key for root
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    #[cfg(target_os = "linux")]
    {
        let pid = std::fs::read_to_string(dir.join("data/postmaster.pid")).unwrap();
        let env = format!("/proc/{}/environ", pid.lines().next().unwrap().trim());
        let env = String::from_utf8_lossy(&std::fs::read(env).unwrap()).into_owned();
        assert!(!env.contains("CARGO"), "{env:?}");
    }
    pg.stop().await.unwrap();
}

/// Kills the server whose data is under `dir`, as the kernel does when memory runs out.
pub fn kill(dir: &std::path::Path) {
    let pid_file = std::fs::read_to_string(dir.join("data/postmaster.pid")).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", pid_file.lines().next().unwrap().trim()])
        .status()
        .unwrap();
    assert!(killed.success());
}

#[tokio::test]
async fn embedded_postgres_keeps_its_data_and_password_across_restarts() {
    let Some(install) = install_dir() else {
        return;
    };
    let home = home();
    let dir = home.path().join("pg");

    let pg = EmbeddedPg::start(&dir, Some(install.clone().into()))
        .await
        .unwrap();
    let mut conn = PgConnection::connect(pg.url()).await.unwrap();
    sqlx::raw_sql("CREATE TABLE kept (n int); INSERT INTO kept VALUES (42)")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let first_url = pg.url().to_owned();
    pg.stop().await.unwrap();
    assert!(
        PgConnection::connect(&first_url).await.is_err(),
        "stopped server still answers"
    );

    let pg = EmbeddedPg::start(&dir, Some(install.into())).await.unwrap();
    let mut conn = PgConnection::connect(pg.url()).await.unwrap();
    let (n,): (i32,) = sqlx::query_as("SELECT n FROM kept")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(n, 42);
    conn.close().await.unwrap();
    pg.stop().await.unwrap();
}

#[tokio::test]
async fn embedded_postgres_starts_after_a_crash_left_its_pid_file() {
    let Some(install) = install_dir() else {
        return;
    };
    let home = home();
    let dir = home.path().join("pg");
    let pg = EmbeddedPg::start(&dir, Some(install.clone().into()))
        .await
        .unwrap();
    kill(&dir);
    std::mem::forget(pg); // a crashed daemon runs no destructor either
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let pg = EmbeddedPg::start(&dir, Some(install.into())).await.unwrap();
    let mut conn = PgConnection::connect(pg.url()).await.unwrap();
    let (n,): (i32,) = sqlx::query_as("SELECT 1")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(n, 1);
    conn.close().await.unwrap();
    pg.stop().await.unwrap();
}

/// After a hard stop of the whole container the numbers start over, and the one in the pid file is
/// another program's.
#[cfg(unix)]
#[tokio::test]
async fn embedded_postgres_leaves_the_program_alone_that_has_its_old_number() {
    let Some(install) = install_dir() else {
        return;
    };
    let home = home();
    let dir = home.path().join("pg");
    let pg = EmbeddedPg::start(&dir, Some(install.clone().into()))
        .await
        .unwrap();
    kill(&dir);
    std::mem::forget(pg);
    let mut other = std::process::Command::new("sleep")
        .arg("120")
        .spawn()
        .unwrap();
    let file = dir.join("data/postmaster.pid");
    let left = std::fs::read_to_string(&file).unwrap();
    let (_, rest) = left.split_once('\n').unwrap();
    std::fs::write(&file, format!("{}\n{rest}", other.id())).unwrap();

    let started = std::time::Instant::now();
    let pg = EmbeddedPg::start(&dir, Some(install.into())).await.unwrap();
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
    assert!(PgConnection::connect(pg.url()).await.is_ok());
    pg.stop().await.unwrap();
    assert!(other.try_wait().unwrap().is_none(), "it was stopped");
    other.kill().unwrap();
    other.wait().unwrap();
}

#[tokio::test]
async fn embedded_postgres_syncs_what_it_answers_as_stored_to_the_disk() {
    let Some(install) = install_dir() else {
        return;
    };
    let home = home();
    let pg = EmbeddedPg::start(&home.path().join("pg"), Some(install.into()))
        .await
        .unwrap();
    let mut conn = PgConnection::connect(pg.url()).await.unwrap();
    let (fsync,): (String,) = sqlx::query_as("SHOW fsync")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(fsync, "on");
    conn.close().await.unwrap();
    pg.stop().await.unwrap();
}
