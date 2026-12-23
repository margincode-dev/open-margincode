use std::path::Path;
use std::time::Duration;

use margincode_core::{AvError, Result, check_backup_branch};

use crate::jj::{branch_ref, git_cmd, git_cmd_timeout};

const TIMEOUT: Duration = Duration::from_secs(300);

/// Makes the bare repository `into` from the git bundle `bundle` (absolute), which holds one ref
/// and its whole history; that ref becomes `branch` and `HEAD`. What is wrong with the bundle is
/// [`AvError::Invalid`], and never says where the file is.
pub fn unbundle(bundle: &Path, branch: &str, into: &Path) -> Result<()> {
    check_backup_branch(branch)?;
    let file = bundle.to_string_lossy();
    let parent = bundle
        .parent()
        .ok_or_else(|| AvError::Invalid("the bundle is in no directory".into()))?;
    let heads = git_cmd(parent, &["bundle", "list-heads", &file])
        .map_err(|_| AvError::Invalid("the body is not a git bundle".into()))?;
    let one_ref = match heads.lines().collect::<Vec<_>>()[..] {
        [line] => line.split_once(' ').map(|(_, name)| name),
        _ => None,
    };
    let from =
        one_ref.ok_or_else(|| AvError::Invalid("the bundle must hold exactly one ref".into()))?;
    git_cmd(
        parent,
        &["init", "--bare", "--quiet", "--", &into.to_string_lossy()],
    )?;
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
