//! Whoever works in a workspace can swap a file or a directory for a symlink while the daemon
//! works on its files. A snapshot takes no file from outside, and what writes the workspace's files
//! writes nowhere else, the repository's store included.

use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use margincode_core::Vcs;
use margincode_vcs::{JjVcs, confinement_available};
use tempfile::TempDir;

const OUTSIDE: &str = "outside the workspace\n";

struct Env {
    _src: TempDir,
    store: TempDir,
    ws: TempDir,
    outside: TempDir,
    vcs: JjVcs,
}

async fn env() -> Env {
    let (src, store, ws, outside) = (
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    std::fs::write(outside.path().join("f.txt"), OUTSIDE).unwrap();
    std::fs::write(src.path().join("a.txt"), "a\n").unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"],
        &["commit", "-qm", "init"],
    ] {
        let git = std::process::Command::new("git")
            .current_dir(src.path())
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .status();
        assert!(git.unwrap().success());
    }
    let vcs = JjVcs::new(store.path().into(), ws.path().into());
    vcs.init_repo("demo", src.path()).await.unwrap();
    vcs.create_workspace("demo", "t1").await.unwrap();
    Env {
        _src: src,
        store,
        ws,
        outside,
        vcs,
    }
}

/// Runs `round` for two seconds, and on until one did its work (it says so), while another thread
/// keeps calling `swap(workspace, to)`.
async fn race(
    env: &Env,
    to: &Path,
    swap: impl Fn(&Path, &Path) + Send + 'static,
    round: impl AsyncFn(&JjVcs) -> bool,
) {
    let stop = Arc::new(AtomicBool::new(false));
    let swapper = {
        let (stop, dir) = (stop.clone(), env.ws.path().join("demo/t1"));
        let to = to.to_owned();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                swap(&dir, &to);
            }
        })
    };
    let (start, mut done) = (Instant::now(), 0);
    while start.elapsed() < Duration::from_secs(if done == 0 { 20 } else { 2 }) {
        done += usize::from(round(&env.vcs).await);
    }
    stop.store(true, Ordering::Relaxed);
    swapper.join().unwrap();
    assert!(done > 0, "no round did its work");
}

/// A snapshot, and that `path` in it is not the outside file. One that met a symlink may fail.
async fn snapshot_keeps_out(vcs: &JjVcs, path: &str) -> bool {
    let Ok(head) = vcs.snapshot("demo", "t1").await else {
        return false;
    };
    if let Ok(bytes) = vcs.read_file("demo", &head, path).await {
        assert_ne!(bytes, OUTSIDE.as_bytes(), "{path} is the outside file");
    }
    true
}

/// `d` is a directory of the workspace, then a symlink to `to`. The daemon may have made or
/// filled a `d` of its own meanwhile, so a step may fail.
fn swap_directory(dir: &Path, to: &Path) {
    let (real, at) = (dir.join("e"), dir.join("d"));
    let _ = std::fs::create_dir(&real);
    let _ = std::fs::write(real.join("f.txt"), "mine\n");
    if std::fs::rename(&real, &at).is_err() {
        let _ = std::fs::remove_dir_all(&at);
    }
    std::thread::sleep(Duration::from_micros(200));
    let _ = std::fs::rename(&at, &real);
    let _ = symlink(to, &at);
    std::thread::sleep(Duration::from_micros(200));
    let _ = std::fs::remove_file(&at);
}

/// Says so when the kernel has no Landlock: then nothing confines the daemon.
fn unconfined() -> bool {
    let no = !confinement_available();
    if no {
        eprintln!("skipped: no Landlock here");
    }
    no
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_follows_no_file_swapped_for_a_symlink() {
    if unconfined() {
        return;
    }
    let env = env().await;
    let swap = |dir: &Path, outside: &Path| {
        let (file, link, at) = (dir.join("f.new"), dir.join("f.link"), dir.join("f.txt"));
        std::fs::write(&file, "mine\n").unwrap();
        std::fs::rename(&file, &at).unwrap();
        std::thread::yield_now();
        symlink(outside.join("f.txt"), &link).unwrap();
        std::fs::rename(&link, &at).unwrap();
    };
    race(&env, env.outside.path(), swap, async |vcs| {
        snapshot_keeps_out(vcs, "f.txt").await
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_follows_no_directory_swapped_for_a_symlink() {
    if unconfined() {
        return;
    }
    let env = env().await;
    race(&env, env.outside.path(), swap_directory, async |vcs| {
        snapshot_keeps_out(vcs, "d/f.txt").await
    })
    .await;
}

/// The repository's store is outside too: it holds the other tasks' work.
#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_takes_no_file_from_the_repositorys_store() {
    if unconfined() {
        return;
    }
    let env = env().await;
    let store = env.store.path().join("demo/kept");
    std::fs::create_dir(&store).unwrap();
    std::fs::write(store.join("f.txt"), OUTSIDE).unwrap();
    race(&env, &store, swap_directory, async |vcs| {
        snapshot_keeps_out(vcs, "d/f.txt").await
    })
    .await;
}

/// A file written all the time, such as a log, and one replaced all the time, such as a build's
/// output, fail no snapshot.
#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_takes_files_that_keep_changing() {
    let env = env().await;
    let write = |dir: &Path, _: &Path| {
        use std::io::Write as _;
        let mut log = std::fs::File::options()
            .create(true)
            .append(true)
            .open(dir.join("run.log"))
            .unwrap();
        for _ in 0..20 {
            log.write_all(&[b'x'; 64]).unwrap();
        }
        if log.metadata().unwrap().len() > 500_000 {
            log.set_len(0).unwrap();
        }
        // made beside the workspace: jj fails on a file that goes while it looks
        let made = dir.with_file_name("out.new");
        std::fs::write(&made, format!("{:?}\n", Instant::now())).unwrap();
        std::fs::rename(&made, dir.join("out.bin")).unwrap();
    };
    race(&env, env.outside.path(), write, async |vcs| {
        let head = vcs.snapshot("demo", "t1").await.unwrap();
        vcs.read_file("demo", &head, "run.log").await.is_ok()
            && vcs.read_file("demo", &head, "out.bin").await.is_ok()
    })
    .await;
}

/// A patch that fits only the outside file never applies: nobody reads its words that way.
#[tokio::test(flavor = "multi_thread")]
async fn a_patch_reads_nothing_from_the_repositorys_store() {
    if unconfined() {
        return;
    }
    let env = env().await;
    let store = env.store.path().join("demo/kept");
    std::fs::create_dir(&store).unwrap();
    std::fs::write(store.join("f.txt"), OUTSIDE).unwrap();
    let patch = format!(
        "diff --git a/d/f.txt b/d/f.txt\n--- a/d/f.txt\n+++ b/d/f.txt\n@@ -1 +1,2 @@\n {OUTSIDE}+more\n"
    );
    race(&env, &store, swap_directory, async |vcs| {
        let applied = vcs.apply_patch("demo", "t1", patch.as_bytes()).await;
        assert!(applied.is_err(), "it read the store");
        true
    })
    .await;
}

async fn patch_writes_nothing_in(env: &Env, to: &Path) {
    let patch = b"diff --git a/d/new.txt b/d/new.txt\nnew file mode 100644\n--- /dev/null\n\
                  +++ b/d/new.txt\n@@ -0,0 +1 @@\n+new\n";
    race(env, to, swap_directory, async |vcs| {
        let done = vcs.apply_patch("demo", "t1", patch).await.is_ok();
        assert!(!to.join("new.txt").exists(), "written in {to:?}");
        for at in ["d", "e"] {
            let _ = std::fs::remove_file(env.ws.path().join("demo/t1").join(at).join("new.txt"));
        }
        done
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_patch_writes_through_no_directory_swapped_for_a_symlink() {
    if unconfined() {
        return;
    }
    let env = env().await;
    patch_writes_nothing_in(&env, env.outside.path()).await;
    patch_writes_nothing_in(&env, &env.store.path().join("demo")).await;
}

async fn rebase_writes_nothing_in(env: &Env, to: &Path) {
    let slugs = std::cell::RefCell::new(Vec::<String>::new());
    let tag = to.file_name().unwrap().to_str().unwrap();
    let tag = tag.trim_start_matches('.').to_lowercase();
    let onto_main = std::cell::Cell::new(true);
    race(env, to, swap_directory, async |vcs| {
        // most rebases fail at their snapshot: main moves on only after one that did not
        if onto_main.get() {
            let slug = format!("m{}-{tag}", slugs.borrow().len());
            let made = vcs.create_workspace("demo", &slug).await.unwrap();
            std::fs::create_dir_all(made.path.join("d")).unwrap();
            for i in 0..50 {
                std::fs::write(made.path.join(format!("d/{slug}-{i}")), "main\n").unwrap();
            }
            let head = vcs.snapshot("demo", &slug).await.unwrap();
            vcs.merge_task("demo", &slug, &head, "m").await.unwrap();
            slugs.borrow_mut().push(slug);
        }
        onto_main.set(vcs.rebase_workspace("demo", "t1").await.is_ok());
        for slug in slugs.borrow().iter() {
            for i in 0..50 {
                let file = to.join(format!("{slug}-{i}"));
                assert!(!file.exists(), "written in {to:?}");
            }
        }
        onto_main.get()
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_writes_through_no_directory_swapped_for_a_symlink() {
    if unconfined() {
        return;
    }
    let env = env().await;
    rebase_writes_nothing_in(&env, env.outside.path()).await;
    rebase_writes_nothing_in(&env, &env.store.path().join("demo")).await;
}

/// The races above seldom meet a write that nothing confines, so here one is tried at the point
/// where each kind of rebase starts to write the workspace's files.
#[tokio::test(flavor = "multi_thread")]
async fn every_rebase_is_kept_to_the_workspace_while_it_writes() {
    if unconfined() {
        return;
    }
    let env = env().await;
    let refused = Arc::new(AtomicUsize::new(0));
    let (outside, count) = (env.outside.path().join("new.txt"), refused.clone());
    let vcs =
        JjVcs::new(env.store.path().into(), env.ws.path().into()).with_write_hook(move |_| {
            if std::fs::write(&outside, "new\n").is_err() {
                count.fetch_add(1, Ordering::Relaxed);
            }
        });
    let other = vcs.create_workspace("demo", "t2").await.unwrap();
    std::fs::write(other.path.join("b.txt"), "b\n").unwrap();
    let head = vcs.snapshot("demo", "t2").await.unwrap();
    refused.store(0, Ordering::Relaxed);

    vcs.rebase_workspace_onto("demo", "t1", &head)
        .await
        .unwrap();
    assert_eq!(refused.swap(0, Ordering::Relaxed), 1, "onto a task");
    vcs.rebase_workspace("demo", "t1").await.unwrap();
    assert_eq!(refused.load(Ordering::Relaxed), 1, "onto main");
}
