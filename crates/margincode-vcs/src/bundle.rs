use std::path::Path;
use std::time::Duration;

use margincode_core::{AvError, Result, check_backup_branch};

use crate::jj::{branch_ref, git_cmd, git_cmd_timeout};

const TIMEOUT: Duration = Duration::from_secs(300);

/// The full name of the one ref the git bundle `bundle` (absolute) holds.
pub fn bundle_ref(bundle: &Path) -> Result<String> {
    let parent = bundle
        .parent()
        .ok_or_else(|| AvError::Invalid("the bundle is in no directory".into()))?;
    let heads = git_cmd(parent, &["bundle", "list-heads", &bundle.to_string_lossy()])
        .map_err(|_| AvError::Invalid("the body is not a git bundle".into()))?;
    let one_ref = match heads.lines().collect::<Vec<_>>()[..] {
        [line] => line.split_once(' ').map(|(_, name)| name.to_owned()),
        _ => None,
    };
    one_ref.ok_or_else(|| AvError::Invalid("the bundle must hold exactly one ref".into()))
}

/// Makes the bare repository `into` from the git bundle `bundle` (absolute), which holds one ref
/// and its whole history; that ref becomes `branch` and `HEAD`. What is wrong with the bundle is
/// [`AvError::Invalid`], and never says where the file is.
pub fn unbundle(bundle: &Path, branch: &str, into: &Path) -> Result<()> {
    check_backup_branch(branch)?;
    let from = bundle_ref(bundle)?;
    let file = bundle.to_string_lossy();
    init_bare(into)?;
    let to = branch_ref(into, branch)?;
    git_cmd_timeout(
        into,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--",
            &file,
            &format!("{from}:{to}"),
        ],
        TIMEOUT,
    )
    .map_err(|_| {
        AvError::Invalid(
            "the bundle does not hold the whole history of its branch, is damaged, or took over \
             5 minutes to read"
                .into(),
        )
    })?;
    git_cmd(into, &["symbolic-ref", "HEAD", &to])?;
    Ok(())
}

pub fn init_bare(into: &Path) -> Result<()> {
    let parent = into.parent().unwrap_or(into);
    let into = into.to_string_lossy();
    git_cmd(parent, &["init", "--bare", "--quiet", "--", &into]).map(|_| ())
}

/// Writes to `bundle` (absolute) the commits `branch` of the bare repository `from` gained since
/// the commit `since`, or all it has, as a git bundle of that branch.
pub fn bundle_since(from: &Path, branch: &str, since: Option<&str>, bundle: &Path) -> Result<()> {
    let branch = branch_ref(from, branch)?;
    let what = match since {
        Some(since) => newer_than(from, &branch, since)?,
        None => branch,
    };
    let to = bundle.to_string_lossy();
    let args = ["bundle", "create", "--quiet", &to, &what];
    git_cmd_timeout(from, &args, TIMEOUT).map(|_| ())
}

fn newer_than(from: &Path, branch: &str, since: &str) -> Result<String> {
    if since.len() < 40 || !since.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AvError::Invalid(format!("{since:?} is not a commit id")));
    }
    git_cmd(from, &["merge-base", "--is-ancestor", since, branch])
        .map_err(|_| AvError::Invalid(format!("this project's main has no commit {since}")))?;
    let range = format!("{since}..{branch}");
    if git_cmd(from, &["rev-list", "--count", &range])? == "0" {
        return Err(AvError::Invalid(format!("main has nothing after {since}")));
    }
    Ok(range)
}
