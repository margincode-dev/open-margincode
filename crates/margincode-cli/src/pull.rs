//! `av pull`: what a project's main gained on its server (tasks merged there), brought into this
//! checkout. Work here is never changed: the commits go to `margincode/main`, and main moves to
//! them only when it has nothing of its own.

use crate::client::{Client, Result};
use crate::send::{Project, There, fail, git, run_git, there};
use crate::urlencode;

/// Returns the line to print.
pub fn pull(client: &Client, p: &Project) -> Result<String> {
    let (name, branch) = (&p.name, &p.branch);
    let (head, shared) = match there(client, p)? {
        There::Code { head, shared, .. } => (head, shared),
        There::NotesOnly => {
            return Err(fail(format!("{name} keeps only notes there, and no code")));
        }
        There::No => {
            return Err(fail(format!("{name} is not there: `av send` sends it")));
        }
    };
    let mine = format!("refs/heads/{branch}");
    if p.has_commit(&head) && p.follows(&head, &mine) {
        return Ok(format!(
            "nothing new: {branch} here has every commit {name} has there"
        ));
    }
    let short = format!("margincode/{branch}");
    let theirs = format!("refs/remotes/{short}");
    fetch(client, p, &head, &shared, &theirs)?;

    if git(&p.root, &["show-ref", "--verify", "--quiet", &mine]).is_none() {
        return Ok(format!("what {name} has there is in {short}"));
    }
    let range = format!("{mine}..{theirs}");
    let n = run_git(&p.root, &["rev-list", "--count", &range])?;
    let new = format!("{n} new commit{}", if n == "1" { "" } else { "s" });
    if !p.follows(&mine, &theirs) {
        return Ok(format!(
            "{new} of {name} in {short}; {branch} here has others: on {branch}, `git merge \
             {short}` puts them together"
        ));
    }
    let moved = if git(&p.root, &["symbolic-ref", "HEAD"]).as_ref() == Some(&mine) {
        run_git(&p.root, &["merge", "--quiet", "--ff-only", &theirs])
    } else {
        // git refuses it for a branch that another worktree has checked out
        run_git(
            &p.root,
            &["fetch", "--quiet", ".", &format!("{theirs}:{mine}")],
        )
    };
    if let Err(e) = moved {
        return Ok(format!(
            "{new} of {name} in {short}, and {branch} was not moved to them: {e}"
        ));
    }
    if let Some((_, sent)) = crate::login::sent_from(client.base(), &p.root) {
        crate::login::set_sent(
            &p.root,
            Some(crate::login::Sent {
                stuck: None,
                ..sent
            }),
        )?;
    }
    Ok(format!("{new} of {name} in {branch}"))
}

/// Makes `theirs` the server's `head`; `shared` is the newest commit of the server that is here.
fn fetch(client: &Client, p: &Project, head: &str, shared: &str, theirs: &str) -> Result<()> {
    if p.has_commit(head) {
        return run_git(&p.root, &["update-ref", theirs, head]).map(|_| ());
    }
    let dir = tempfile::tempdir().map_err(|e| fail(format!("no temporary directory: {e}")))?;
    let file = dir.path().join("newer.bundle");
    let mut out = std::fs::File::create(&file)
        .map_err(|e| fail(format!("cannot write what the server sends: {e}")))?;
    let path = format!(
        "/v1/repos/{}/trunk/bundle?branch={}&since={shared}",
        urlencode(&p.name),
        urlencode(&p.branch)
    );
    client.get_to(&path, &mut out)?;
    let from = file.to_string_lossy();
    let refs = format!("+refs/heads/{}:{theirs}", p.branch);
    let args = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
    run_git(&p.root, &[&args[..], &[&from, &refs]].concat()).map(|_| ())
}
