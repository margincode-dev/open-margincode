//! A task the daemon just handed out: what it is worked on under, and its folder on this computer.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::client::{CliError, Client, Result};
use crate::{remote, taskfile};

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The session and claim generation of what `POST /v1/backlog/next` gave.
pub struct Handed {
    pub session: String,
    pub generation: Option<i64>,
    /// An existing task, claimed or resumed: it comes with its handoff bundle, not a pack.
    pub bundle: bool,
}

impl Handed {
    /// `r`: the answer to a call made as `session`.
    pub fn of(r: &Value, session: String) -> Handed {
        let bundle = matches!(
            s(&r["from"]),
            "handoff" | "abandoned" | "conflicted" | "changes_requested"
        );
        if bundle {
            Handed {
                session: s(&r["session"]).to_owned(),
                generation: r["generation"].as_i64(),
                bundle,
            }
        } else {
            Handed {
                session,
                generation: r["task"]["generation"].as_i64(),
                bundle,
            }
        }
    }
}

/// The folder a task just handed out is worked on in: the daemon's workspace when this computer
/// has it, else a checkout of the task in the project (`remote::checkout_here`).
pub struct Folder {
    pub dir: PathBuf,
    /// The daemon's name of the workspace, when `dir` is a checkout.
    elsewhere: Option<String>,
}

impl Folder {
    pub fn of(
        client: &Client,
        task: &Value,
        session: &str,
        generation: Option<i64>,
        cwd: &Path,
    ) -> Result<Folder> {
        let workspace = s(&task["workspace_path"]);
        if Path::new(workspace).is_dir() {
            let tf = taskfile::handed_out(client, task, session, generation);
            crate::write_taskfile(Path::new(workspace), &tf);
            return Ok(Folder {
                dir: workspace.into(),
                elsewhere: None,
            });
        }
        let dir = remote::checkout_here(client, task, session, cwd).map_err(|e| {
            CliError::Local(format!(
                "task {0} ({1}) is yours, but its files did not arrive here: {e}. Get them with \
                 `av remote clone {0}`",
                s(&task["id"]),
                s(&task["slug"])
            ))
        })?;
        Ok(Folder {
            dir,
            elsewhere: Some(workspace.to_owned()),
        })
    }

    pub fn is_checkout(&self) -> bool {
        self.elsewhere.is_some()
    }

    pub fn print(&self) {
        println!("workspace: {}", self.dir.display());
        if self.is_checkout() {
            println!(
                "This is your own copy of the project. Work only in it; `av submit` in it sends \
                 your changes."
            );
        }
    }

    /// A pack or bundle, with this folder where it names the daemon's.
    pub fn named_in(&self, markdown: &str) -> String {
        match &self.elsewhere {
            Some(theirs) if !theirs.is_empty() => {
                markdown.replace(theirs.as_str(), &self.dir.to_string_lossy())
            }
            _ => markdown.to_owned(),
        }
    }
}
