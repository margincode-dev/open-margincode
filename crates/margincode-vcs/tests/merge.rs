use std::path::Path;
use std::process::Command;

use margincode_core::{AvError, ChangeId, MergeOutcome, Vcs};
use margincode_vcs::JjVcs;
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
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

fn fixture_git_repo() -> TempDir {
    let d = TempDir::new().unwrap();
    git(d.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(d.path().join("a.py"), "one = 1\ntwo = 2\nthree = 3\n").unwrap();
    std::fs::create_dir_all(d.path().join("pkg")).unwrap();
    std::fs::write(d.path().join("pkg/b.py"), "def b():\n    return 2\n").unwrap();
    git(d.path(), &["add", "-A"]);
    git(d.path(), &["commit", "-q", "-m", "init"]);
    d
}

struct Env {
    _src: TempDir,
    store: TempDir,
    ws: TempDir,
    vcs: JjVcs,
    main: ChangeId,
}

impl Env {
    fn write(&self, slug: &str, path: &str, text: &str) {
        let p = self.ws.path().join("demo").join(slug).join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    fn read(&self, slug: &str, path: &str) -> String {
        std::fs::read_to_string(self.ws.path().join("demo").join(slug).join(path)).unwrap()
    }
    async fn main_file(&self, path: &str) -> String {
        let trunk = self.vcs.trunk("demo").await.unwrap();
        String::from_utf8(self.vcs.read_file("demo", &trunk, path).await.unwrap()).unwrap()
    }
    fn git_ref(&self) -> String {
        git(
            &self.store.path().join("demo/git"),
            &["rev-parse", "refs/heads/main"],
        )
    }
    async fn task(&self, slug: &str, files: &[(&str, &str)]) -> ChangeId {
        self.vcs.create_workspace("demo", slug).await.unwrap();
        for (path, text) in files {
            self.write(slug, path, text);
        }
        self.vcs.snapshot("demo", slug).await.unwrap()
    }
    async fn merge(&self, slug: &str, head: &ChangeId) -> MergeOutcome {
        self.vcs
            .merge_task("demo", slug, head, &format!("merge {slug}"))
            .await
            .unwrap()
    }
}

async fn env() -> Env {
    env_with(|v| v).await
}

async fn env_with(tweak: impl FnOnce(JjVcs) -> JjVcs) -> Env {
    let src = fixture_git_repo();
    let store = TempDir::new().unwrap();
    let ws = TempDir::new().unwrap();
    let vcs = tweak(JjVcs::new(
        store.path().to_path_buf(),
        ws.path().to_path_buf(),
    ));
    let main = vcs.init_repo("demo", src.path()).await.unwrap();
    Env {
        _src: src,
        store,
        ws,
        vcs,
        main,
    }
}

fn merged(outcome: MergeOutcome) -> (ChangeId, ChangeId) {
    match outcome {
        MergeOutcome::Merged { pre_merge, main } => (pre_merge, main),
        other => panic!("expected a merge, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_advances_main_and_exports_git_ref() {
    let e = env().await;
    let head = e.task("t1", &[("c.py", "c = 3\n")]).await;
    let (pre, main) = merged(e.merge("t1", &head).await);
    assert_eq!(pre, e.main);
    assert_eq!(e.vcs.trunk("demo").await.unwrap(), main);
    assert_eq!(e.git_ref(), main.0);
    assert_eq!(e.main_file("c.py").await, "c = 3\n");
}

fn main_author(e: &Env) -> String {
    git(
        &e.store.path().join("demo/git"),
        &[
            "log",
            "-1",
            "--format=%an <%ae>|%cn <%ce>",
            "refs/heads/main",
        ],
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_commit_carries_the_configured_author() {
    let e = env_with(|v| v.with_author("Ada Lovelace", "ada@example.com")).await;
    let head = e
        .task(
            "t1",
            &[(
                "c.py", "c = 3
",
            )],
        )
        .await;
    merged(e.merge("t1", &head).await);
    assert_eq!(
        main_author(&e),
        "Ada Lovelace <ada@example.com>|Ada Lovelace <ada@example.com>"
    );

    let e = env().await;
    let head = e
        .task(
            "t1",
            &[(
                "c.py", "c = 3
",
            )],
        )
        .await;
    merged(e.merge("t1", &head).await);
    assert_eq!(
        main_author(&e),
        "Margincode <margincode@localhost>|Margincode <margincode@localhost>",
        "unset: as before"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn disjoint_tasks_both_merge_onto_a_moved_main() {
    let e = env().await;
    let h1 = e
        .task("t1", &[("a.py", "one = 10\ntwo = 2\nthree = 3\n")])
        .await;
    let h2 = e
        .task("t2", &[("pkg/b.py", "def b():\n    return 20\n")])
        .await;
    merged(e.merge("t1", &h1).await);
    merged(e.merge("t2", &h2).await);
    assert_eq!(e.main_file("a.py").await, "one = 10\ntwo = 2\nthree = 3\n");
    assert_eq!(e.main_file("pkg/b.py").await, "def b():\n    return 20\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_conflict_leaves_main_untouched() {
    let e = env().await;
    let h1 = e
        .task("t1", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    let h2 = e
        .task("t2", &[("a.py", "one = 1\ntwo = 222\nthree = 3\n")])
        .await;
    let (_, after_first) = merged(e.merge("t1", &h1).await);
    match e.merge("t2", &h2).await {
        MergeOutcome::Conflicted { paths } => assert_eq!(paths, vec!["a.py"]),
        other => panic!("expected a conflict, got {other:?}"),
    }
    assert_eq!(e.vcs.trunk("demo").await.unwrap(), after_first);
    assert_eq!(e.git_ref(), after_first.0);
    assert_eq!(e.main_file("a.py").await, "one = 1\ntwo = 22\nthree = 3\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_refuses_when_workspace_changed_after_the_expected_head() {
    let e = env().await;
    let head = e.task("t1", &[("c.py", "c = 3\n")]).await;
    e.write("t1", "c.py", "c = 4\n");
    let err = e
        .vcs
        .merge_task("demo", "t1", &head, "merge")
        .await
        .unwrap_err();
    assert!(matches!(err, AvError::IllegalState(_)), "{err:?}");
    assert_eq!(e.vcs.trunk("demo").await.unwrap(), e.main);
}

#[tokio::test(flavor = "multi_thread")]
async fn rebase_writes_markers_then_a_fix_merges() {
    let e = env().await;
    let h1 = e
        .task("t1", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    e.task("t2", &[("a.py", "one = 1\ntwo = 222\nthree = 3\n")])
        .await;
    merged(e.merge("t1", &h1).await);

    let rebased = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert_eq!(rebased.conflicts, vec!["a.py"]);
    assert_eq!(rebased.base, e.vcs.trunk("demo").await.unwrap());
    assert!(
        e.read("t2", "a.py").contains("<<<<<<<"),
        "{}",
        e.read("t2", "a.py")
    );

    e.write("t2", "a.py", "one = 1\ntwo = 2222\nthree = 3\n");
    let fixed = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert!(fixed.conflicts.is_empty(), "{:?}", fixed.conflicts);
    let (_, main) = merged(e.merge("t2", &fixed.head).await);
    assert_eq!(e.git_ref(), main.0);
    assert_eq!(
        e.main_file("a.py").await,
        "one = 1\ntwo = 2222\nthree = 3\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_sync_onto_the_same_work_keeps_the_head() {
    let e = env().await;
    let theirs = e.task("t1", &[("theirs.py", "x = 1\n")]).await;
    e.task("t2", &[("ours.py", "y = 2\n")]).await;
    let onto = |head| e.vcs.rebase_workspace_onto("demo", "t2", head);
    let first = onto(&theirs).await.unwrap();
    let again = onto(&theirs).await.unwrap();
    assert_eq!((&again.head, &again.base), (&first.head, &first.base));

    e.write("t1", "theirs.py", "x = 11\n");
    let theirs = e.vcs.snapshot("demo", "t1").await.unwrap();
    let moved = onto(&theirs).await.unwrap();
    assert_ne!(moved.base, first.base);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_replaced_by_a_file_can_be_settled_by_writing_the_file() {
    let e = env().await;
    let h1 = e
        .task("t1", &[("pkg/b.py", "def b():\n    return 3\n")])
        .await;
    e.vcs.create_workspace("demo", "t2").await.unwrap();
    let pkg = e.ws.path().join("demo/t2/pkg");
    std::fs::remove_dir_all(&pkg).unwrap();
    e.write("t2", "pkg", "one file now\n");
    e.vcs.snapshot("demo", "t2").await.unwrap();
    merged(e.merge("t1", &h1).await);

    let rebased = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert_eq!(rebased.conflicts, vec!["pkg"]);
    // nothing written yet: what the workspace says about the conflict is not a file's text
    let again = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert_eq!(again.conflicts, vec!["pkg"]);

    e.write("t2", "pkg", "one file, 3 kept\n");
    let fixed = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert!(fixed.conflicts.is_empty(), "{:?}", fixed.conflicts);
    e.write("t2", "pkg", "one file, 4 now\n");
    let head = e.vcs.snapshot("demo", "t2").await.unwrap();
    merged(e.merge("t2", &head).await);
    assert_eq!(e.main_file("pkg").await, "one file, 4 now\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_takes_the_place_of_a_folder_with_a_conflict_is_kept() {
    let e = env_with(|v| v.with_write_hook(stop_at("file", 2))).await;
    let h1 = e
        .task("t1", &[("pkg/b.py", "def b():\n    return 3\n")])
        .await;
    for slug in ["file", "link"] {
        e.task(slug, &[("pkg/b.py", "def b():\n    return 4\n")])
            .await;
    }
    merged(e.merge("t1", &h1).await);
    for slug in ["file", "link"] {
        let rebased = e.vcs.rebase_workspace("demo", slug).await.unwrap();
        assert_eq!(rebased.conflicts, vec!["pkg/b.py"]);
        std::fs::remove_dir_all(e.ws.path().join("demo").join(slug).join("pkg")).unwrap();
    }

    e.write("file", "pkg", "one file now\n");
    std::os::unix::fs::symlink("a.py", e.ws.path().join("demo/link/pkg")).unwrap();
    // jj takes two steps here: killed between them, the file is found again
    let _ = e.vcs.snapshot("demo", "file").await;
    for slug in ["link", "file"] {
        let head = e.vcs.snapshot("demo", slug).await.unwrap();
        let files = e.vcs.list_files("demo", &head).await.unwrap();
        assert_eq!(files, vec!["a.py", "pkg"], "{slug}");
        assert_eq!(e.vcs.snapshot("demo", slug).await.unwrap(), head);
    }
    let head = e.vcs.snapshot("demo", "file").await.unwrap();
    merged(e.merge("file", &head).await);
    assert_eq!(e.main_file("pkg").await, "one file now\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_conflicted_head_reads_as_its_workspace_holds_it() {
    let e = env().await;
    let h1 = e
        .task("t1", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    e.task("t2", &[("a.py", "one = 1\ntwo = 222\nthree = 3\n")])
        .await;
    merged(e.merge("t1", &h1).await);
    let rebased = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert_eq!(rebased.conflicts, vec!["a.py"]);

    let read = e
        .vcs
        .read_file("demo", &rebased.head, "a.py")
        .await
        .unwrap();
    let read = String::from_utf8(read).unwrap();
    assert!(read.contains("\n<<<<<<< "), "{read}");
    assert_eq!(read, e.read("t2", "a.py"));
}

#[tokio::test(flavor = "multi_thread")]
async fn rebase_without_conflict_brings_in_main() {
    let e = env().await;
    let h1 = e.task("t1", &[("c.py", "c = 3\n")]).await;
    e.task("t2", &[("d.py", "d = 4\n")]).await;
    merged(e.merge("t1", &h1).await);
    let rebased = e.vcs.rebase_workspace("demo", "t2").await.unwrap();
    assert!(rebased.conflicts.is_empty());
    assert_eq!(e.read("t2", "c.py"), "c = 3\n");
    assert_eq!(e.read("t2", "d.py"), "d = 4\n");
    let changed = e
        .vcs
        .changed_paths("demo", &rebased.base, &rebased.head)
        .await
        .unwrap();
    assert_eq!(changed, vec!["d.py"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_restores_main_and_git_ref() {
    let e = env().await;
    let head = e.task("t1", &[("c.py", "c = 3\n")]).await;
    let (pre, main) = merged(e.merge("t1", &head).await);
    e.vcs.undo_merge("demo", &pre, &main).await.unwrap();
    assert_eq!(e.vcs.trunk("demo").await.unwrap(), e.main);
    assert_eq!(e.git_ref(), e.main.0);
    let err = e.vcs.read_file("demo", &e.main, "c.py").await.unwrap_err();
    assert!(matches!(err, AvError::NotFound(_)));
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_is_refused_after_a_later_merge() {
    let e = env().await;
    let h1 = e.task("t1", &[("c.py", "c = 3\n")]).await;
    let h2 = e.task("t2", &[("d.py", "d = 4\n")]).await;
    let (pre1, main1) = merged(e.merge("t1", &h1).await);
    let (_, main2) = merged(e.merge("t2", &h2).await);
    let err = e.vcs.undo_merge("demo", &pre1, &main1).await.unwrap_err();
    assert!(matches!(err, AvError::IllegalState(_)), "{err:?}");
    assert_eq!(e.vcs.trunk("demo").await.unwrap(), main2);
    assert_eq!(e.main_file("d.py").await, "d = 4\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn trunk_log_lists_merges_newest_first_with_their_messages() {
    let e = env().await;
    let a = e
        .task("ta", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    let (_, main_a) = merged(e.merge("ta", &a).await);
    let b = e
        .task("tb", &[("pkg/b.py", "def b():\n    return 3\n")])
        .await;
    let (pre_b, main_b) = merged(e.merge("tb", &b).await);
    let log = e.vcs.trunk_log("demo", 10).await.unwrap();
    assert_eq!(log[0].change, main_b);
    assert_eq!(log[0].parents, vec![pre_b.clone()]);
    assert!(log[0].description.contains("merge tb"), "{:?}", log[0]);
    assert_eq!(log[1].change, main_a);
    assert!(log[1].description.contains("merge ta"));
    assert_eq!(log[2].change, e.main, "then the imported main");
    assert_eq!(e.vcs.trunk_log("demo", 1).await.unwrap().len(), 1);
}

fn bare_remote() -> TempDir {
    let d = TempDir::new().unwrap();
    git(d.path(), &["init", "-q", "--bare", "-b", "main"]);
    d
}

#[tokio::test(flavor = "multi_thread")]
async fn push_backup_to_local_bare_remote_has_main_commit() {
    let e = env().await;
    let remote = bare_remote();
    let url = remote.path().to_str().unwrap().to_owned();
    let a = e
        .task("ta", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    let (_, main) = merged(e.merge("ta", &a).await);
    let pushed = e.vcs.push_backup("demo", &url, None).await.unwrap();
    assert_eq!(pushed, main);
    assert_eq!(
        git(remote.path(), &["rev-parse", "refs/heads/main"]),
        main.0
    );
    // nothing new: pushing again is a no-op that still succeeds
    assert_eq!(e.vcs.push_backup("demo", &url, None).await.unwrap(), main);
}

#[tokio::test(flavor = "multi_thread")]
async fn push_backup_non_fast_forward_is_an_error_not_a_force() {
    let e = env().await;
    let remote = bare_remote();
    let url = remote.path().to_str().unwrap().to_owned();
    e.vcs.push_backup("demo", &url, None).await.unwrap();
    let other = TempDir::new().unwrap();
    git(other.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(other.path().join("x"), "x").unwrap();
    git(other.path(), &["add", "-A"]);
    git(other.path(), &["commit", "-q", "-m", "elsewhere"]);
    git(other.path(), &["push", "-q", "--force", &url, "main:main"]);
    let theirs = git(remote.path(), &["rev-parse", "refs/heads/main"]);
    let a = e
        .task("ta", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    merged(e.merge("ta", &a).await);
    let err = e.vcs.push_backup("demo", &url, None).await.unwrap_err();
    assert!(matches!(err, AvError::Vcs(_)), "{err:?}");
    assert_eq!(
        git(remote.path(), &["rev-parse", "refs/heads/main"]),
        theirs,
        "never forced"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn push_backup_rejects_option_like_and_ext_remotes() {
    let e = env().await;
    for bad in [
        "--upload-pack=touch /tmp/x",
        "-x",
        "ext::sh -c touch% /tmp/x",
        "",
    ] {
        let err = e.vcs.push_backup("demo", bad, None).await.unwrap_err();
        assert!(matches!(err, AvError::Invalid(_)), "{bad}: {err:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn backup_errors_never_carry_the_remotes_credentials() {
    let e = env().await;
    let refused = "https://user:s3cr3t-tok@127.0.0.1:1/r.git";
    let push = e.vcs.push_backup("demo", refused, None).await.unwrap_err();
    let fetch = e
        .vcs
        .advance_trunk("demo", refused, "main")
        .await
        .unwrap_err();
    let bad = e
        .vcs
        .push_backup("demo", "-https://user:s3cr3t-tok@h/r.git", None)
        .await
        .unwrap_err();
    for err in [push, fetch, bad] {
        let text = err.to_string();
        assert!(
            text.contains("127.0.0.1:1") || text.contains("//h/"),
            "{text}"
        );
        assert!(!text.contains("s3cr3t-tok"), "{text}");
        assert!(!text.contains("user:"), "{text}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn push_backup_to_a_named_branch_leaves_the_trunk_name_alone() {
    let e = env().await;
    let remote = bare_remote();
    let url = remote.path().to_str().unwrap().to_owned();
    let a = e
        .task("ta", &[("a.py", "one = 1\ntwo = 22\nthree = 3\n")])
        .await;
    let (_, main) = merged(e.merge("ta", &a).await);
    let pushed = e
        .vcs
        .push_backup("demo", &url, Some("av/phase-1"))
        .await
        .unwrap();
    assert_eq!(pushed, main);
    assert_eq!(
        git(remote.path(), &["rev-parse", "refs/heads/av/phase-1"]),
        main.0
    );
    let trunk = std::process::Command::new("git")
        .current_dir(remote.path())
        .args(["rev-parse", "--verify", "-q", "refs/heads/main"])
        .output()
        .unwrap();
    assert!(
        !trunk.status.success(),
        "main was not pushed under its own name"
    );
    // pushing again is a no-op
    assert_eq!(
        e.vcs
            .push_backup("demo", &url, Some("av/phase-1"))
            .await
            .unwrap(),
        main
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn push_backup_rejects_branch_names_git_would_not_accept() {
    let e = env().await;
    let remote = bare_remote();
    let url = remote.path().to_str().unwrap().to_owned();
    for bad in ["", "-x", "a..b", "a b", "x.lock", "/x", "x/", "a:b", "a~1"] {
        let err = e
            .vcs
            .push_backup("demo", &url, Some(bad))
            .await
            .unwrap_err();
        assert!(matches!(err, AvError::Invalid(_)), "{bad:?}: {err:?}");
    }
}

/// Writes an executable `hooks/NAME` in `git_dir` for each name; each appends its name to `marker`.
fn hooks_that_mark(git_dir: &Path, names: &[&str], marker: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let hooks = git_dir.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    for name in names {
        let path = hooks.join(name);
        let script = format!("#!/bin/sh\necho {name} >> '{}'\n", marker.display());
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// Config in `git_dir` that names commands git would run on the remote side of a fetch or push.
fn config_that_marks(git_dir: &Path, marker: &Path) {
    let alt = TempDir::new().unwrap();
    git(alt.path(), &["init", "-q", "--bare"]);
    std::fs::write(
        git_dir.join("objects/info/alternates"),
        format!("{}\n", alt.path().join("objects").display()),
    )
    .unwrap();
    std::mem::forget(alt);
    let mark = |what: &str| {
        format!(
            "sh -c 'echo {what} >> \"{}\"; exec \"$@\"' --",
            marker.display()
        )
    };
    git(
        git_dir,
        &[
            "config",
            "core.alternateRefsCommand",
            &mark("alternate-refs"),
        ],
    );
    git(
        git_dir,
        &[
            "config",
            "uploadpack.packObjectsHook",
            &mark("pack-objects-hook"),
        ],
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_backup_push_to_a_path_runs_none_of_the_remotes_hooks() {
    let e = env().await;
    let remote = bare_remote();
    let marks = TempDir::new().unwrap();
    let marker = marks.path().join("marker");
    hooks_that_mark(
        remote.path(),
        &[
            "pre-receive",
            "update",
            "post-receive",
            "post-update",
            "reference-transaction",
            "push-to-checkout",
            "proc-receive",
        ],
        &marker,
    );
    config_that_marks(remote.path(), &marker);
    let path = remote.path().to_str().unwrap().to_owned();
    let file_url = format!("file://{path}");
    assert_eq!(
        e.vcs.push_backup("demo", &path, None).await.unwrap(),
        e.main
    );
    assert_eq!(
        e.vcs
            .push_backup("demo", &file_url, Some("av-main"))
            .await
            .unwrap(),
        e.main
    );
    assert_eq!(
        git(remote.path(), &["rev-parse", "refs/heads/main"]),
        e.main.0
    );
    assert_eq!(
        git(remote.path(), &["rev-parse", "refs/heads/av-main"]),
        e.main.0
    );
    let ran = std::fs::read_to_string(&marker).unwrap_or_default();
    assert!(ran.is_empty(), "the remote ran: {ran}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_for_advance_runs_no_hook_and_no_remote_command() {
    let e = env().await;
    let remote = bare_remote();
    let path = remote.path().to_str().unwrap().to_owned();
    e.vcs.push_backup("demo", &path, None).await.unwrap();
    let marks = TempDir::new().unwrap();
    let marker = marks.path().join("marker");
    // the fetch writes refs/av/advance/main in the store's own git dir
    hooks_that_mark(
        &e.store.path().join("demo/git"),
        &["reference-transaction", "post-index-change"],
        &marker,
    );
    hooks_that_mark(remote.path(), &["pre-receive", "post-update"], &marker);
    config_that_marks(remote.path(), &marker);
    for url in [path.clone(), format!("file://{path}")] {
        let out = e.vcs.advance_trunk("demo", &url, "main").await.unwrap();
        assert_eq!(
            out,
            margincode_core::Advance::UpToDate {
                head: e.main.clone()
            }
        );
    }
    let ran = std::fs::read_to_string(&marker).unwrap_or_default();
    assert!(ran.is_empty(), "ran: {ran}");
}

/// The store's git config names an ssh command that records its arguments and environment,
/// then fails, as an unreachable host would.
fn recording_ssh(e: &Env, out: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let script = out.join("ssh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{0}/args'\nenv > '{0}/env'\nexit 1\n",
            out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &e.store.path().join("demo/git"),
        &["config", "core.sshCommand", script.to_str().unwrap()],
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn git_gets_none_of_the_daemons_environment_and_ssh_asks_for_the_plain_programs() {
    assert!(
        std::env::var_os("CARGO_MANIFEST_DIR").is_some(),
        "cargo sets it for the test: it stands for a secret in the daemon's environment"
    );
    let e = env().await;
    let out = TempDir::new().unwrap();
    recording_ssh(&e, out.path());
    let url = "ssh://git@example.invalid/r.git";
    assert!(e.vcs.push_backup("demo", url, None).await.is_err());
    let env = std::fs::read_to_string(out.path().join("env")).unwrap();
    assert!(env.contains("PATH="), "{env}");
    assert!(!env.contains("CARGO_MANIFEST_DIR="), "{env}");
    assert!(!env.contains("GIT_CONFIG_PARAMETERS="), "{env}");
    assert!(e.vcs.advance_trunk("demo", url, "main").await.is_err());
    let args = std::fs::read_to_string(out.path().join("args")).unwrap();
    let lines: Vec<&str> = args.lines().collect();
    assert_eq!(lines.len(), 2, "{args}");
    assert!(lines[0].ends_with("git-receive-pack '/r.git'"), "{args}");
    assert!(lines[1].ends_with("git-upload-pack '/r.git'"), "{args}");
}

#[tokio::test(flavor = "multi_thread")]
async fn transports_that_run_a_command_are_refused_for_push_and_fetch() {
    let e = env().await;
    for bad in [
        "ext::sh -c touch% /tmp/x",
        "EXT::sh",
        "fd::17",
        "foo::bar",
        "::x",
        "ftp://h/r.git",
        "foo://h/r.git",
        "-oProxyCommand=x",
        "a\nb",
    ] {
        let push = e.vcs.push_backup("demo", bad, None).await.unwrap_err();
        assert!(matches!(push, AvError::Invalid(_)), "{bad:?}: {push:?}");
        let fetch = e.vcs.advance_trunk("demo", bad, "main").await.unwrap_err();
        assert!(matches!(fetch, AvError::Invalid(_)), "{bad:?}: {fetch:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn trunk_branch_is_the_branch_the_import_took_its_trunk_from() {
    let e = env().await;
    assert_eq!(e.vcs.trunk_branch("demo").await.unwrap(), "main");
    let src = fixture_git_repo();
    git(src.path(), &["branch", "-m", "main", "trunk-line"]);
    e.vcs.init_repo("other", src.path()).await.unwrap();
    assert_eq!(e.vcs.trunk_branch("other").await.unwrap(), "trunk-line");
    assert!(e.vcs.trunk_branch("nope").await.is_err());
}

/// Stops the `nth` write of workspace `slug`'s files before it begins, as a daemon killed there.
fn stop_at(slug: &'static str, nth: usize) -> impl Fn(&str) + Send + Sync + 'static {
    let seen = std::sync::atomic::AtomicUsize::new(0);
    move |s: &str| {
        let first = s == slug && seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == nth;
        assert!(!first, "stopped here by the test");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_that_stops_before_writing_files_does_not_take_back_mains_work() {
    let e = env_with(|v| v.with_write_hook(stop_at("t2", 1))).await;
    let h1 = e
        .task("t1", &[("a.py", "one = 10\ntwo = 2\nthree = 3\n")])
        .await;
    e.task("t2", &[("d.py", "d = 4\n")]).await;
    merged(e.merge("t1", &h1).await);
    e.vcs.rebase_workspace("demo", "t2").await.unwrap_err();

    let head = e.vcs.snapshot("demo", "t2").await.unwrap();
    merged(e.merge("t2", &head).await);
    assert_eq!(e.main_file("a.py").await, "one = 10\ntwo = 2\nthree = 3\n");
    assert_eq!(e.main_file("d.py").await, "d = 4\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_that_stops_before_writing_files_is_finished_not_taken_for_deletions() {
    let e = env_with(|v| v.with_write_hook(stop_at("t1", 1))).await;
    let head = e.task("t1", &[("c.py", "c = 3\n")]).await;
    e.vcs.remove_workspace("demo", "t1").await.unwrap();
    e.vcs
        .restore_workspace("demo", "t1", &head)
        .await
        .unwrap_err();

    e.write("t1", "d.py", "d = 4\n");
    let now = e.vcs.snapshot("demo", "t1").await.unwrap();
    assert_eq!(
        e.vcs.changed_paths("demo", &e.main, &now).await.unwrap(),
        vec!["c.py", "d.py"]
    );
    assert_eq!(e.read("t1", "c.py"), "c = 3\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_store_where_only_gits_main_moved_takes_merges_again() {
    let e = env().await;
    let h1 = e.task("t1", &[("c.py", "c = 3\n")]).await;
    // what a daemon killed inside the merge leaves: git's main moved, jj's did not
    let (pre, lost) = merged(e.merge("t1", &h1).await);
    e.vcs.undo_merge("demo", &pre, &lost).await.unwrap();
    let git_dir = e.store.path().join("demo/git");
    git(&git_dir, &["update-ref", "refs/heads/main", &lost.0]);

    let vcs = JjVcs::new(e.store.path().to_path_buf(), e.ws.path().to_path_buf());
    let backup = TempDir::new().unwrap();
    git(backup.path(), &["init", "-q", "--bare"]);
    let url = backup.path().to_string_lossy().into_owned();
    let pushed = vcs.push_backup("demo", &url, None).await.unwrap();
    assert_eq!(pushed, e.main, "the lost merge is not sent");
    let (_, main) = merged(vcs.merge_task("demo", "t1", &h1, "again").await.unwrap());
    assert_eq!(e.git_ref(), main.0);
    assert_eq!(e.main_file("c.py").await, "c = 3\n");
    vcs.push_backup("demo", &url, None).await.unwrap();
    assert_eq!(
        git(backup.path(), &["rev-parse", "refs/heads/main"]),
        main.0
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_commit_somebody_put_on_gits_main_is_not_dropped() {
    let e = env().await;
    let h1 = e.task("t1", &[("c.py", "c = 3\n")]).await;
    let h2 = e.task("t2", &[("d.py", "d = 4\n")]).await;
    let git_dir = e.store.path().join("demo/git");
    let tree = format!("{}^{{tree}}", h2.0);
    let args = ["commit-tree", &tree, "-p", &e.main.0, "-m", "theirs"];
    let theirs = git(&git_dir, &args);
    git(&git_dir, &["update-ref", "refs/heads/main", &theirs]);

    let vcs = JjVcs::new(e.store.path().to_path_buf(), e.ws.path().to_path_buf());
    assert_eq!(vcs.trunk("demo").await.unwrap(), e.main);
    let merge = vcs.merge_task("demo", "t1", &h1, "merge t1").await;
    assert!(merge.is_err(), "{merge:?}");
    assert_eq!(e.git_ref(), theirs);
    // brought in as any other branch, it is main's, and merges pass
    let url = git_dir.to_string_lossy().into_owned();
    vcs.advance_trunk("demo", &url, "main").await.unwrap();
    assert_eq!(vcs.trunk("demo").await.unwrap().0, theirs);
    merged(vcs.merge_task("demo", "t1", &h1, "merge t1").await.unwrap());
    assert_eq!(e.main_file("d.py").await, "d = 4\n");
}
