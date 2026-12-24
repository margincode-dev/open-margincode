//! `av prove`: a test for a recorded decision, and the proof that it is one. An agent writes the
//! test and, in `.av/decision-tests/`, a patch that breaks the decision on purpose; the test must
//! pass on the code as it is and fail with the break applied. A person approves it, and only then
//! is it a required check. Design: `docs/superpowers/specs/2026-12-24-decision-tests-design.md`.
//!
//! The break is only ever applied to a copy: a hook could checkpoint a broken workspace, and a
//! killed run would leave it broken.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use crate::client::{CliError, Client, Result};
use crate::{target_dir, trust};

const DIR: &str = ".av/decision-tests";
/// The most a file may hold: a person reads all of it before saying yes.
const MAX_LINES: usize = 100;
const MAX_BYTES: usize = 8000;
/// Lines of a test's output shown when it proves nothing.
const TAIL: usize = 20;

/// One file of `DIR`: a patch, with these four lines above it, where git ignores them.
#[derive(Debug)]
struct Proposal {
    decision: String,
    paths: String,
    test: String,
    fails_with: String,
    patch: String,
}

/// Proved, or why the test proves nothing.
type Verdict = std::result::Result<(), String>;

fn local(e: impl std::fmt::Display) -> CliError {
    CliError::Local(e.to_string())
}

fn parse(text: &str) -> std::result::Result<Proposal, String> {
    if text.lines().count() > MAX_LINES || text.len() > MAX_BYTES {
        return Err(format!(
            "a person reads all of it, so it may be at most {MAX_LINES} lines and {MAX_BYTES} bytes"
        ));
    }
    let at = text
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .find(|&i| text[i..].starts_with("diff --git ") || text[i..].starts_with("--- "))
        .unwrap_or(text.len());
    let (header, patch) = text.split_at(at);
    let field = |name: &str| {
        header
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .ok_or(format!("fill in `{name}:` above the patch"))
    };
    let proposal = Proposal {
        decision: field("Decision")?,
        paths: field("Paths")?,
        test: field("Test")?,
        fails_with: field("Fails with")?,
        // git reads blank lines after the last hunk as part of it
        patch: patch.trim_end_matches(['\n', '\r']).to_owned() + "\n",
    };
    if patch.is_empty() {
        return Err("it has no break: add a patch that goes against the decision".into());
    }
    Ok(proposal)
}

/// The checkout a file of `DIR` belongs to, and what the file says.
fn read(file: &Path) -> Result<(PathBuf, Proposal)> {
    let full = file.canonicalize().map_err(local)?;
    let root = full
        .parent()
        .filter(|dir| dir.ends_with(DIR))
        .and_then(|dir| dir.ancestors().nth(2))
        .ok_or_else(|| local(format!("keep it in the checkout's {DIR}/")))?;
    let text = std::fs::read_to_string(&full).map_err(local)?;
    Ok((root.to_owned(), parse(&text).map_err(local)?))
}

/// `av prove [FILE]...`: with no file, every one of the checkout this directory is in.
pub fn run(files: &[PathBuf]) -> Result<()> {
    let files = if files.is_empty() {
        all_here()?
    } else {
        files.to_vec()
    };
    if files.is_empty() {
        println!("no decision tests here ({DIR}/*.patch)");
        return Ok(());
    }
    let mut failed = 0;
    for file in &files {
        let (what, why) = match read(file) {
            Ok((root, p)) => (trust::line(&p.decision), prove(&root, &p)?.err()),
            Err(e) => (trust::line(&file.to_string_lossy()), Some(e.to_string())),
        };
        match why {
            None => println!("proved: {what}"),
            Some(why) => {
                failed += 1;
                println!("not proved: {what}\n  {why}");
            }
        }
    }
    if failed > 0 {
        return Err(local(format!("{failed} of {} not proved", files.len())));
    }
    Ok(())
}

fn all_here() -> Result<Vec<PathBuf>> {
    let cwd = std::env::current_dir().map_err(local)?;
    let Some(dir) = cwd.ancestors().map(|d| d.join(DIR)).find(|d| d.is_dir()) else {
        return Ok(vec![]);
    };
    let mut files = vec![];
    for entry in std::fs::read_dir(dir).map_err(local)? {
        let path = entry.map_err(local)?.path();
        if path.extension().is_some_and(|x| x == "patch") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Proves `p` in a copy of `root`, gone afterwards: a test or a person that searches the checkout
/// must not find the broken code.
fn prove(root: &Path, p: &Proposal) -> Result<Verdict> {
    let failed = |e: io::Error| local(format!("copying {}: {e}", root.display()));
    let Some(target) = target_dir::own(root) else {
        let temp = tempfile::tempdir().map_err(failed)?;
        copy_tree(root, temp.path()).map_err(failed)?;
        return two_runs(temp.path(), None, p);
    };
    // cargo rebuilds a crate whose path changed: one place for the copy keeps the build of what
    // the project depends on
    let ours = target.join("av-prove");
    let _lock = margincode_agentrun::slots::wait_for(
        &ours.join("lock"),
        1,
        std::time::Duration::from_secs(1),
        || eprintln!("av: another `av prove` runs in this checkout; waiting"),
    )
    .map_err(failed)?;
    let copy = ours.join("copy");
    let clear = || match std::fs::remove_dir_all(&copy) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(failed(e)),
        _ => Ok(()),
    };
    clear()?; // what a killed run left
    copy_tree(root, &copy).map_err(failed)?;
    let proved = two_runs(&copy, Some(&ours.join("build")), p);
    clear()?;
    proved
}

/// The break is all that differs between the runs.
fn two_runs(copy: &Path, build: Option<&Path>, p: &Proposal) -> Result<Verdict> {
    let (code, output) = run_test(copy, build, &p.test)?;
    if code != 0 {
        return Ok(Err(format!(
            "the test does not pass on the code as it is (exit {code})\n{}",
            tail(&output)
        )));
    }
    if output.contains(&p.fails_with) {
        return Ok(Err(format!(
            "a passing run already prints {:?}: name words only the failure prints",
            p.fails_with
        )));
    }
    if let Err(e) = apply(copy, &p.patch)? {
        return Ok(Err(format!(
            "the break no longer applies to the code; write it again\n{}",
            tail(&e)
        )));
    }
    let (code, output) = run_test(copy, build, &p.test)?;
    if code == 0 {
        return Ok(Err(
            "the test still passes with the decision broken: it does not check the decision (or \
             it reads the code through node_modules or .venv, which the copy shares)"
                .into(),
        ));
    }
    if !output.contains(&p.fails_with) {
        return Ok(Err(format!(
            "with the decision broken the test failed (exit {code}), but without the words {:?}: \
             it may have failed for another reason\n{}",
            p.fails_with,
            tail(&output)
        )));
    }
    Ok(Ok(()))
}

fn tail(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    trust::block(&lines[lines.len().saturating_sub(TAIL)..].join("\n"))
}

/// A command in the copy that takes no repository above it for its own.
fn in_copy(copy: &Path, program: &str) -> Command {
    let mut c = Command::new(program);
    c.current_dir(copy)
        .env("GIT_CEILING_DIRECTORIES", copy.parent().unwrap_or(copy))
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    c
}

fn run_test(copy: &Path, build: Option<&Path>, test: &str) -> Result<(i32, String)> {
    let mut c = in_copy(copy, "sh");
    c.args(["-c", test]).stdin(Stdio::null());
    if let Some(build) = build {
        c.env("CARGO_TARGET_DIR", build)
            .env_remove("CARGO_BUILD_TARGET_DIR");
    }
    let out = c
        .output()
        .map_err(|e| local(format!("cannot run sh: {e}")))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok((out.status.code().unwrap_or(-1), text))
}

/// `git apply`, which refuses a path outside the copy; the inner error is what it said.
/// `--recount`: agents write a patch by hand and miscount its lines.
fn apply(copy: &Path, patch: &str) -> Result<std::result::Result<(), String>> {
    let failed = |e: io::Error| local(format!("cannot run git: {e}"));
    let mut git = in_copy(copy, "git")
        .args(["apply", "--recount", "--whitespace=nowarn", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some(mut stdin) = git.stdin.take() {
        // git that stops reading early says why on stderr
        let _ = stdin.write_all(patch.as_bytes());
    }
    let out = git.wait_with_output().map_err(failed)?;
    Ok(if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    })
}

/// Version control, the task this checkout belongs to and cargo's output stay out of the copy.
fn left_out(dir: &Path, name: &std::ffi::OsStr) -> bool {
    name == ".git"
        || name == ".jj"
        || name == ".av-task"
        || (name == "target" && dir.join("Cargo.toml").is_file())
}

/// Installed dependencies: too big to copy, and no break is in them.
fn linked(name: &std::ffi::OsStr) -> bool {
    name == "node_modules" || name == ".venv"
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let (src, dst) = (entry.path(), to.join(&name));
        let kind = entry.file_type()?;
        if left_out(from, &name) {
            continue;
        } else if kind.is_symlink() {
            symlink(&std::fs::read_link(&src)?, &dst, src.is_dir())?;
        } else if kind.is_dir() && linked(&name) {
            symlink(&src, &dst, true)?;
        } else if kind.is_dir() {
            copy_tree(&src, &dst)?;
        } else if kind.is_file() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn symlink(to: &Path, at: &Path, _dir: bool) -> io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(windows)]
fn symlink(to: &Path, at: &Path, dir: bool) -> io::Result<()> {
    if dir {
        std::os::windows::fs::symlink_dir(to, at)
    } else {
        std::os::windows::fs::symlink_file(to, at)
    }
}

/// A decision in force, as the daemon has it: `rec:1a2b3c4d` and its summary.
fn decision(client: &Client, repo: &str, rec: &str) -> Result<(String, String)> {
    let item = crate::urlencode(rec);
    let r = client.get(&format!("/v1/repos/{repo}/items/{item}"), &[])?;
    let r = &r["record"];
    let (Some(id), Some(kind), Some(summary)) =
        (r["id"].as_str(), r["kind"].as_str(), r["summary"].as_str())
    else {
        return Err(local("the daemon is older than `av prove`; update it"));
    };
    let short = |id: &str| format!("rec:{}", &id[..id.len().min(8)]);
    if kind != "decision" {
        return Err(local(format!(
            "{} is a {}; only a decision gets a test",
            short(id),
            trust::line(kind)
        )));
    }
    if let Some(by) = r["superseded_by"].as_str() {
        return Err(local(format!(
            "{} was replaced by {}",
            short(id),
            short(by)
        )));
    }
    Ok((short(id), summary.to_owned()))
}

/// `av prove --new REC`: the file to fill in, under the checkout's root.
pub fn new(client: &Client, repo: &str, root: &Path, rec: &str) -> Result<()> {
    let (rec, summary) = decision(client, repo, rec)?;
    let file = format!("{DIR}/{}.patch", rec.trim_start_matches("rec:"));
    let path = root.join(&file);
    std::fs::create_dir_all(root.join(DIR)).map_err(local)?;
    let text = format!("Decision: {rec} {summary}\nPaths: \nTest: \nFails with: \n\n");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => local(format!("{file} is already there")),
            _ => local(format!("{file}: {e}")),
        })?;
    println!(
        "{file} written for: {}\n\
         1. Write a test that passes today and fails when somebody goes against this decision.\n\
         2. Fill the file in. Paths: one glob of the files a change to which must run the test \
         (`src/**`). Test: the command that runs only this test. Fails with: words only its \
         failure prints.\n\
         3. Below that, add a small patch (`diff --git a/... b/...`) that goes against the \
         decision, as a careless change would.\n\
         4. `av prove {file}` until it says proved. Then a person approves it: `av prove \
         --approve {file}`.",
        trust::line(&summary)
    );
    Ok(())
}

/// `av prove --approve FILE`: a person reads the decision and its break, then `av` proves it and
/// adds the test as a required check of the repository. `by` as in `av convention add`.
pub fn approve(client: &Client, repo: &str, by: &str, file: &Path) -> Result<()> {
    if !trust::on_terminal() {
        return Err(local(
            "a person approves a decision's test: run it in a terminal",
        ));
    }
    let (root, p) = read(file)?;
    let handle = p.decision.split_whitespace().next().unwrap_or_default();
    let (rec, summary) = decision(client, repo, handle)?;
    let text = format!("{summary} ({rec})");
    let conventions = format!("/v1/repos/{repo}/conventions");
    let there = client.get(&conventions, &[])?;
    if let Some(c) = there["conventions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["text"] == text.as_str() && c["check_command"].is_string())
    {
        return Err(local(format!(
            "{rec} already has an approved test: conv:{0} (`av convention rm {0}` removes it)",
            c["id"]
        )));
    }
    let question = question(repo, &rec, &summary, &p);
    if !ask(&question, &mut io::stdin().lock(), &mut io::stderr()).map_err(local)? {
        return Err(local("not approved: nothing was run or added"));
    }
    if let Err(why) = prove(&root, &p)? {
        return Err(local(format!("not proved, so nothing was added: {why}")));
    }
    let added = client.post(
        &conventions,
        &json!({"scope_glob": p.paths, "text": text, "required": true, "check": p.test,
                "by": by}),
    )?;
    trust::remember(client.base(), repo, &p.test)?;
    println!(
        "proved and approved: conv:{0} (required, check). To take it back: `av convention rm {0}`",
        added["id"]
    );
    Ok(())
}

/// The decision comes from the daemon: the file is an agent's.
fn question(repo: &str, rec: &str, summary: &str, p: &Proposal) -> String {
    format!(
        "av: a test for a decision of repo {}\n\nThe decision, {rec}:\n{}\n\
         Breaking it would look like this:\n{}\n\
         The test that must notice:\n{}\n\
         It runs for every change to:\n{}\n\
         If you say yes, av runs the test twice in a copy: on the code as it is, and with that\n\
         break. If it notices, such a change is approved only when the test passes.\n\
         Is that what breaking this decision looks like? [y/N] ",
        trust::line(repo),
        trust::block(summary),
        // a tab would show as \x09
        trust::block(&p.patch.replace('\t', "    ")),
        trust::block(&p.test),
        trust::block(&p.paths),
    )
}

fn ask(question: &str, input: &mut dyn BufRead, output: &mut dyn Write) -> io::Result<bool> {
    output.write_all(question.as_bytes())?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    Ok(matches!(answer.trim().to_lowercase().as_str(), "y" | "yes"))
}
