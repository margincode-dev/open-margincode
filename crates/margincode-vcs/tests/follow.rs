//! Trunk follows a remote branch whose history was rewritten while it holds nothing of its own.

use std::path::{Path, PathBuf};
use std::process::Command;

use margincode_core::{Advance, ChangeId, MergeOutcome, Vcs};
use margincode_vcs::JjVcs;
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A repository `demo` imported from `src`, which the tests go on committing to and follow.
struct Env {
    src: TempDir,
    _store: TempDir,
    ws: TempDir,
    vcs: JjVcs,
    first: ChangeId,
}

async fn env() -> Env {
    let src = TempDir::new().unwrap();
    git(src.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(src.path().join("a.py"), "one = 1\ntwo = 2\nthree = 3\n").unwrap();
    git(src.path(), &["add", "-A"]);
    git(src.path(), &["commit", "-q", "-m", "init"]);
    let (store, ws) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let vcs = JjVcs::new(store.path().to_path_buf(), ws.path().to_path_buf());
    let first = vcs.init_repo("demo", &src_path(&src)).await.unwrap();
    Env {
        src,
        _store: store,
        ws,
        vcs,
        first,
    }
}

/// As the daemon keeps a repo's `git_source`.
fn src_path(src: &TempDir) -> PathBuf {
    src.path().canonicalize().unwrap()
}

impl Env {
    fn url(&self) -> String {
        src_path(&self.src).to_str().unwrap().to_owned()
    }
    fn head(&self) -> ChangeId {
        ChangeId(git(self.src.path(), &["rev-parse", "HEAD"]))
    }
    /// Writes `path` and commits it, or puts it into the last commit.
    fn commit(&self, path: &str, text: &str, amend: bool) -> ChangeId {
        std::fs::write(self.src.path().join(path), text).unwrap();
        git(self.src.path(), &["add", "-A"]);
        let how: &[&str] = if amend { &["--amend"] } else { &[] };
        let args = [&["commit", "-q", "-m", path], how].concat();
        git(self.src.path(), &args);
        self.head()
    }
    async fn advance(&self) -> Advance {
        self.advance_from(&self.url()).await
    }
    async fn advance_from(&self, url: &str) -> Advance {
        self.vcs.advance_trunk("demo", url, "main").await.unwrap()
    }
    async fn trunk(&self) -> ChangeId {
        self.vcs.trunk("demo").await.unwrap()
    }
    async fn main_file(&self, path: &str) -> Option<String> {
        let read = self.vcs.read_file("demo", &self.trunk().await, path).await;
        read.ok().map(|b| String::from_utf8(b).unwrap())
    }
    /// A task that writes `path`; its head.
    async fn task(&self, slug: &str, path: &str, text: &str) -> ChangeId {
        self.vcs.create_workspace("demo", slug).await.unwrap();
        std::fs::write(self.ws_file(slug, path), text).unwrap();
        self.vcs.snapshot("demo", slug).await.unwrap()
    }
    fn ws_file(&self, slug: &str, path: &str) -> PathBuf {
        self.ws.path().join("demo").join(slug).join(path)
    }
    async fn merge(&self, slug: &str, head: &ChangeId) -> ChangeId {
        let out = self.vcs.merge_task("demo", slug, head, slug).await.unwrap();
        match out {
            MergeOutcome::Merged { main, .. } => main,
            other => panic!("{other:?}"),
        }
    }
}

fn bare() -> (TempDir, String) {
    let d = TempDir::new().unwrap();
    git(d.path(), &["init", "-q", "--bare", "-b", "main"]);
    let url = d.path().to_str().unwrap().to_owned();
    (d, url)
}

#[tokio::test(flavor = "multi_thread")]
async fn trunk_follows_an_amended_commit_and_goes_on_from_there() {
    let e = env().await;
    // the imported commit itself, before any advance
    let amended = e.commit("b.py", "b = 1\n", true);
    let moved = Advance::Rewritten {
        from: e.first.clone(),
        to: amended.clone(),
    };
    assert_eq!(e.advance().await, moved);
    assert_eq!(e.trunk().await, amended);
    assert_eq!(e.advance().await, Advance::UpToDate { head: amended });

    let second = e.commit("c.py", "c = 1\n", false);
    assert!(matches!(e.advance().await, Advance::FastForwarded { .. }));
    let third = e.commit("c.py", "c = 2\n", true);
    let moved = Advance::Rewritten {
        from: second.clone(),
        to: third.clone(),
    };
    assert_eq!(e.advance().await, moved);
    assert_eq!(e.main_file("c.py").await.as_deref(), Some("c = 2\n"));
    // a record may name the commit main left
    let old = e.vcs.read_file("demo", &second, "c.py").await.unwrap();
    assert_eq!(old, b"c = 1\n");
    let found = e.vcs.resolve_commit("demo", &second.0[..12]).await;
    assert_eq!(found.unwrap(), second);
}

#[tokio::test(flavor = "multi_thread")]
async fn trunk_follows_a_force_push_to_an_older_commit() {
    let e = env().await;
    let second = e.commit("b.py", "b = 1\n", false);
    assert!(matches!(e.advance().await, Advance::FastForwarded { .. }));
    git(e.src.path(), &["reset", "-q", "--hard", &e.first.0]);
    let moved = Advance::Rewritten {
        from: second,
        to: e.first.clone(),
    };
    assert_eq!(e.advance().await, moved);
    assert_eq!(e.trunk().await, e.first);
    assert_eq!(e.main_file("b.py").await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn trunk_with_a_merge_of_its_own_stays() {
    let e = env().await;
    let second = e.commit("b.py", "b = 1\n", false);
    e.advance().await;
    let head = e.task("t1", "c.py", "c = 3\n").await;
    let ours = e.merge("t1", &head).await;
    let ahead = Advance::Ahead {
        trunk: ours.clone(),
        remote: second,
    };
    assert_eq!(e.advance().await, ahead);

    git(e.src.path(), &["reset", "-q", "--hard", &e.first.0]);
    let ahead = Advance::Ahead {
        trunk: ours.clone(),
        remote: e.first.clone(),
    };
    assert_eq!(e.advance().await, ahead, "reset to an older commit");

    let theirs = e.commit("b.py", "b = 2\n", false);
    let diverged = Advance::Diverged {
        trunk: ours.clone(),
        remote: theirs,
    };
    assert_eq!(e.advance().await, diverged.clone());
    assert_eq!(e.advance().await, diverged, "and again");
    assert_eq!(e.trunk().await, ours);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_the_remote_had_is_no_longer_trunks_own() {
    let e = env().await;
    let head = e.task("t1", "c.py", "c = 3\n").await;
    let ours = e.merge("t1", &head).await;
    let (remote, url) = bare();
    e.vcs.push_backup("demo", &url, None).await.unwrap();
    git(e.src.path(), &["pull", "-q", &url, "main"]);
    let amended = e.commit("c.py", "c = 4\n", true);
    git(e.src.path(), &["push", "-qf", &url, "main"]);
    let moved = Advance::Rewritten {
        from: ours,
        to: amended,
    };
    assert_eq!(e.advance_from(&url).await, moved);
    drop(remote);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_remote_that_never_had_trunks_commit_does_not_move_it_back() {
    let e = env().await;
    // the checkout is ahead of the remote; both are followed
    let (_remote, url) = bare();
    git(e.src.path(), &["push", "-q", &url, "main"]);
    assert!(matches!(
        e.advance_from(&url).await,
        Advance::UpToDate { .. }
    ));
    let local = e.commit("b.py", "b = 1\n", false);
    assert!(matches!(e.advance().await, Advance::FastForwarded { .. }));
    for _ in 0..2 {
        assert!(matches!(e.advance_from(&url).await, Advance::Ahead { .. }));
        assert_eq!(e.trunk().await, local);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_open_across_the_rewrite_keeps_its_work_and_takes_the_new_trunk_on_sync() {
    let e = env().await;
    e.commit("b.py", "dropped = 1\n", false);
    e.advance().await;
    let head = e.task("t1", "a.py", "one = 10\ntwo = 2\nthree = 3\n").await;
    let amended = e.commit("b.py", "kept = 1\n", true);
    assert!(matches!(e.advance().await, Advance::Rewritten { .. }));

    assert_eq!(e.vcs.snapshot("demo", "t1").await.unwrap(), head);
    let read = |path| std::fs::read_to_string(e.ws_file("t1", path)).unwrap();
    assert_eq!(read("a.py"), "one = 10\ntwo = 2\nthree = 3\n");
    assert_eq!(read("b.py"), "dropped = 1\n");

    let synced = e.vcs.rebase_workspace("demo", "t1").await.unwrap();
    assert_eq!(synced.base, amended);
    assert!(synced.conflicts.is_empty(), "{:?}", synced.conflicts);
    assert_eq!(read("b.py"), "kept = 1\n");
    e.merge("t1", &synced.head).await;
    let a = e.main_file("a.py").await;
    assert_eq!(a.as_deref(), Some("one = 10\ntwo = 2\nthree = 3\n"));
    assert_eq!(e.main_file("b.py").await.as_deref(), Some("kept = 1\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_open_across_the_rewrite_merges_only_its_own_change() {
    let e = env().await;
    e.commit("b.py", "dropped = 1\n", false);
    e.advance().await;
    let head = e.task("t1", "a.py", "one = 10\ntwo = 2\nthree = 3\n").await;
    git(e.src.path(), &["reset", "-q", "--hard", &e.first.0]);
    assert!(matches!(e.advance().await, Advance::Rewritten { .. }));
    e.merge("t1", &head).await;
    assert_eq!(e.main_file("b.py").await, None, "not brought back");
    let a = e.main_file("a.py").await;
    assert_eq!(a.as_deref(), Some("one = 10\ntwo = 2\nthree = 3\n"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backups_own_branch_follows_the_rewrite_and_no_other_branch_is_forced() {
    let e = env().await;
    let (remote, url) = bare();
    let at = |branch: &str| git(remote.path(), &["rev-parse", branch]);
    let push = async |branch| e.vcs.push_backup("demo", &url, branch).await;
    push(None).await.unwrap();
    push(Some("av-main")).await.unwrap();
    push(Some("shared")).await.unwrap();
    git(
        remote.path(),
        &["update-ref", "refs/heads/shared", &{
            let theirs = e.commit("x.py", "x = 1\n", false);
            git(e.src.path(), &["push", "-q", &url, "main:theirs"]);
            git(e.src.path(), &["reset", "-q", "--hard", &e.first.0]);
            theirs.0
        }],
    );
    let theirs = at("shared");

    let amended = e.commit("b.py", "b = 1\n", true);
    assert!(matches!(e.advance().await, Advance::Rewritten { .. }));
    assert_eq!(push(Some("av-main")).await.unwrap(), amended);
    assert_eq!(at("av-main"), amended.0);
    assert!(push(Some("shared")).await.is_err(), "someone else wrote it");
    assert_eq!(at("shared"), theirs);
    assert!(push(None).await.is_err(), "main is never forced");
    assert_eq!(at("main"), e.first.0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backups_own_branch_goes_back_with_an_undo() {
    let e = env().await;
    let (remote, url) = bare();
    let head = e.task("t1", "c.py", "c = 3\n").await;
    let merged = e.merge("t1", &head).await;
    let push = async || e.vcs.push_backup("demo", &url, Some("av-main")).await;
    assert_eq!(push().await.unwrap(), merged);
    e.vcs.undo_merge("demo", &e.first, &merged).await.unwrap();
    assert_eq!(push().await.unwrap(), e.first);
    assert_eq!(git(remote.path(), &["rev-parse", "av-main"]), e.first.0);
}

#[tokio::test]
async fn an_import_stopped_in_its_clone_does_not_keep_the_name() {
    let e = env().await;
    let half = e._store.path().join("half");
    std::fs::create_dir_all(half.join("main")).unwrap();
    std::fs::create_dir_all(half.join("git/objects")).unwrap();
    let src = src_path(&e.src);
    assert_eq!(e.vcs.init_repo("half", &src).await.unwrap(), e.first);
    let other = e._store.path().join("other");
    std::fs::create_dir_all(other.join("cache")).unwrap();
    let taken = e.vcs.init_repo("other", &src).await.unwrap_err();
    assert!(taken.to_string().ends_with("already exists"), "{taken}");
    assert!(other.join("cache").exists());
    for name in ["half", "demo"] {
        let again = e.vcs.init_repo(name, &src).await.unwrap_err().to_string();
        assert!(
            again.ends_with(&format!("repo {name} already exists")),
            "{again}"
        );
        assert_eq!(e.vcs.trunk(name).await.unwrap(), e.first, "left as it was");
    }
}

#[tokio::test]
async fn renames_are_the_files_gone_from_one_place_and_found_at_another() {
    let e = env().await;
    let p = e.src.path();
    let lines = |n: usize| -> String { (0..n).map(|i| format!("line_{i} = {i}\n")).collect() };
    std::fs::write(p.join("b.py"), lines(20)).unwrap();
    std::fs::write(p.join("c.py"), lines(8)).unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "two more"]);
    e.advance().await;
    let from = e.trunk().await;

    std::fs::create_dir(p.join("lib")).unwrap();
    git(p, &["mv", "a.py", "lib/a.py"]);
    std::fs::remove_file(p.join("b.py")).unwrap();
    std::fs::write(p.join("lib/b.py"), format!("{}last = 1\n", lines(18))).unwrap();
    // a copy, and a file that is new
    std::fs::copy(p.join("c.py"), p.join("lib/c.py")).unwrap();
    std::fs::write(p.join("lib/new.py"), "import os\n").unwrap();
    git(p, &["add", "-A"]);
    git(p, &["commit", "-qm", "move"]);
    e.advance().await;
    let to = e.trunk().await;
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    let mut moved = e.vcs.renames("demo", &from, &to).await.unwrap();
    moved.sort();
    assert_eq!(moved, [pair("a.py", "lib/a.py"), pair("b.py", "lib/b.py")]);
    assert_eq!(e.vcs.renames("demo", &to, &to).await.unwrap(), []);
}
