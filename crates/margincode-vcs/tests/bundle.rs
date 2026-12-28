use std::path::{Path, PathBuf};
use std::process::Command;

use margincode_core::{AvError, Vcs};
use margincode_vcs::{JjVcs, unbundle};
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
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A repository with two commits on `trunk`, a tag and one more branch.
fn project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    git(p, &["init", "-q", "-b", "trunk"]);
    std::fs::write(p.join("a.txt"), "one\n").unwrap();
    git(p, &["add", "."]);
    git(p, &["commit", "-qm", "first"]);
    std::fs::write(p.join("a.txt"), "two\n").unwrap();
    git(p, &["commit", "-qam", "second"]);
    git(p, &["tag", "v1"]);
    git(p, &["branch", "other"]);
    dir
}

fn bundle(repo: &Path, out: &TempDir, what: &[&str]) -> PathBuf {
    let file = out.path().join("sent.bundle");
    let mut args = vec!["bundle", "create", "-q", file.to_str().unwrap()];
    args.extend(what);
    git(repo, &args);
    file
}

fn refused(r: margincode_core::Result<()>, says: &str) {
    match r {
        Err(AvError::Invalid(m)) => assert!(m.contains(says), "{m}"),
        other => panic!("expected Invalid({says}), got {other:?}"),
    }
}

#[tokio::test]
async fn a_bundle_becomes_a_repository_the_import_takes() {
    let (src, tmp) = (project(), TempDir::new().unwrap());
    let sent = bundle(src.path(), &tmp, &["trunk"]);
    let bare = tmp.path().join("bare");
    unbundle(&sent, "main", &bare).unwrap();

    assert_eq!(git(&bare, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    assert_eq!(
        git(&bare, &["for-each-ref", "--format=%(refname)"]),
        "refs/heads/main"
    );
    let vcs = JjVcs::new(tmp.path().join("store"), tmp.path().join("ws"));
    let main = vcs.init_repo("demo", &bare).await.unwrap();
    assert_eq!(main.0, git(src.path(), &["rev-parse", "trunk"]));
    assert_eq!(vcs.history("demo", 10).await.unwrap().len(), 2);
}

#[test]
fn a_file_that_is_no_bundle_is_refused_without_its_path() {
    let tmp = TempDir::new().unwrap();
    let file = tmp.path().join("sent.bundle");
    std::fs::write(&file, "not a bundle").unwrap();
    let r = unbundle(&file, "main", &tmp.path().join("bare"));
    let said = format!("{r:?}");
    refused(r, "not a git bundle");
    assert!(!said.contains(tmp.path().to_str().unwrap()), "{said}");
}

#[test]
fn a_bundle_of_more_than_one_ref_is_refused() {
    let (src, tmp) = (project(), TempDir::new().unwrap());
    let sent = bundle(src.path(), &tmp, &["trunk", "other"]);
    refused(
        unbundle(&sent, "main", &tmp.path().join("bare")),
        "exactly one ref",
    );
}

#[test]
fn a_bundle_that_needs_commits_it_does_not_hold_is_refused() {
    let (src, tmp) = (project(), TempDir::new().unwrap());
    let sent = bundle(src.path(), &tmp, &["trunk~1..trunk"]);
    let r = unbundle(&sent, "main", &tmp.path().join("bare"));
    let said = format!("{r:?}");
    refused(r, "does not hold the whole history");
    assert!(!said.contains(tmp.path().to_str().unwrap()), "{said}");
}

#[test]
fn a_branch_name_git_would_not_take_is_refused() {
    let (src, tmp) = (project(), TempDir::new().unwrap());
    let sent = bundle(src.path(), &tmp, &["trunk"]);
    for bad in ["", "--upload-pack=x", "a..b", "a b"] {
        let r = unbundle(&sent, bad, &tmp.path().join("bare"));
        assert!(matches!(r, Err(AvError::Invalid(_))), "{bad}: {r:?}");
        assert!(!tmp.path().join("bare").exists(), "{bad}");
    }
}
