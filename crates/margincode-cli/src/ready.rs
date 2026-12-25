//! `av watch` without a command: this computer takes a project's tasks as they are added, and the
//! person's own Claude Code or Codex does them, one at a time, with nobody at the keyboard.

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::agents::Agent;
use crate::client::{CliError, Client, Result};
use crate::handed::{Folder, Handed};
use crate::{local, remote, waiting};

/// A tool whose documentation gives a way to work alone that still checks what it runs.
struct Tool {
    agent: Agent,
    program: &'static str,
    /// The name its MCP session has here (its `clientInfo`), so that its hooks have the same.
    name: &'static str,
    /// To read the prompt from its standard input.
    args: &'static [&'static str],
}

const TOOLS: [Tool; 2] = [
    // code.claude.com/docs/en/permission-modes: edits in the folder and the allowed commands run,
    // a classifier reviews the rest
    Tool {
        agent: Agent::Claude,
        program: "claude",
        name: "claude-code",
        args: &[
            "--allowedTools",
            "Bash(av submit *),Bash(av record *),Bash(av handoff *)",
            "--permission-mode",
            "auto",
            "-p",
        ],
    },
    // developers.openai.com/codex/noninteractive: a sandbox that writes to the folder only, and a
    // reviewer for what needs more
    Tool {
        agent: Agent::Codex,
        program: "codex",
        name: "codex",
        args: &["exec", "--approve-for-me", "-"],
    },
];

pub struct Ready {
    pub repo: String,
    pub agent: String,
    root: PathBuf,
    tool: &'static Tool,
    program: PathBuf,
}

/// A task this computer took.
pub struct Given {
    pub id: String,
    title: String,
    dir: PathBuf,
    generation: Option<i64>,
    prompt: String,
}

fn fail(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

/// `program` in a directory of the `PATH`, with a Windows ending there.
fn find(program: &str) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .flat_map(|dir| {
            endings
                .iter()
                .map(move |e| dir.join(format!("{program}{e}")))
        })
        .find(|p| p.is_file())
}

fn tool(asked: Option<Agent>) -> Result<(&'static Tool, PathBuf)> {
    let Some(asked) = asked else {
        return TOOLS
            .iter()
            .find_map(|t| Some((t, find(t.program)?)))
            .ok_or_else(|| {
                fail(
                    "neither Claude Code nor Codex is installed here (no `claude` or `codex` \
                     command). Another agent CLI works with its own command: `av watch --agent \
                     NAME -- <command>`",
                )
            });
    };
    let Some(tool) = TOOLS.iter().find(|t| t.agent == asked) else {
        return Err(fail(format!(
            "av watch starts Claude Code and Codex by itself. For {}, give it the command: `av \
             watch --agent NAME -- <command>`",
            asked.name()
        )));
    };
    match find(tool.program) {
        Some(program) => Ok((tool, program)),
        None => Err(fail(format!(
            "{} is not installed here (no `{}` command)",
            asked.name(),
            tool.program
        ))),
    }
}

impl Ready {
    /// For the project of the folder `cwd`; `named` is `--agent` or `AV_AGENT` when given.
    pub fn here(
        client: &Client,
        repo: Option<&str>,
        asked: Option<Agent>,
        named: Option<&str>,
        cwd: &Path,
    ) -> Result<Ready> {
        let (tool, program) = tool(asked)?;
        let Some((root, here)) = local::known_repo(client, cwd)? else {
            return Err(fail(format!(
                "this folder is not a project of {}: run av watch in your project's folder",
                client.base()
            )));
        };
        if repo.is_some_and(|r| r != here) {
            return Err(fail(format!(
                "this folder is the project {here}: run av watch in the other project's folder"
            )));
        }
        Ok(Ready {
            repo: here,
            agent: named.unwrap_or(tool.name).to_owned(),
            root,
            tool,
            program,
        })
    }

    pub fn tool_name(&self) -> &'static str {
        self.tool.agent.name()
    }

    pub fn print(&self) {
        println!(
            "Ready. {} on this computer does the tasks of {} from now on, one at a time, each in \
             its own copy of the project. It works without asking you and uses your own plan or \
             key. Press Ctrl+C to stop.",
            self.tool_name(),
            self.repo
        );
    }

    pub fn take(&self, client: &Client, skip: &[String]) -> Result<Option<Given>> {
        let session = uuid::Uuid::new_v4().to_string();
        let r = client.post_naming_owner(
            "/v1/backlog/next",
            &json!({"repo": self.repo, "agent": self.agent, "session": session, "budget": 800,
                    "take": ["work"], "skip_tasks": skip}),
        )?;
        let task = &r["task"];
        let (Some(id), Some(title)) = (task["id"].as_str(), task["title"].as_str()) else {
            return Ok(None);
        };
        let title = waiting::plain(title);
        let handed = Handed::of(&r, session);
        let folder = Folder::of(client, task, &handed.session, handed.generation, &self.root)?;
        println!("Started \"{title}\" in {}", folder.dir.display());
        Ok(Some(Given {
            prompt: prompt(&title, &r, &handed, &folder),
            id: id.to_owned(),
            title,
            dir: folder.dir,
            generation: handed.generation,
        }))
    }

    /// The prompt goes in as a file: an argument has a length limit, and the host's other users
    /// can read it.
    pub fn command(&self, task: &Given) -> Result<Command> {
        let mut prompt = tempfile::tempfile().map_err(|e| fail(e.to_string()))?;
        prompt
            .write_all(task.prompt.as_bytes())
            .and_then(|()| prompt.rewind())
            .map_err(|e| fail(e.to_string()))?;
        let mut command = Command::new(&self.program);
        command
            .args(self.tool.args)
            .current_dir(&task.dir)
            .stdin(prompt);
        Ok(command)
    }

    /// Where the work of a task that is still open is, and how to go on with it.
    pub fn kept(&self, task: &Given) {
        println!(
            "\"{}\" is not finished. What was done is kept in {}: open {} there to go on.",
            task.title,
            task.dir.display(),
            self.tool_name()
        );
    }

    /// Once the tool ended: sends what it had not sent. False when the task is still to be done.
    pub fn after(&self, client: &Client, task: &Given) -> bool {
        let status = match client.get(&format!("/v1/tasks/{}", task.id), &[]) {
            Ok(r) => r["task"]["status"].as_str().unwrap_or_default().to_owned(),
            Err(e) => {
                eprintln!("watch: {e}");
                self.kept(task);
                return false;
            }
        };
        if matches!(status.as_str(), "open" | "in_review")
            && let Err(e) = remote::checkpoint_task(client, &task.id, task.generation, &task.dir)
        {
            eprintln!(
                "watch: the last changes of \"{}\" were not sent: {e}",
                task.title
            );
        }
        match status.as_str() {
            "open" => {
                self.kept(task);
                return false;
            }
            "handed_off" => println!("\"{}\" was handed over to another agent.", task.title),
            _ => println!(
                "Finished \"{}\". It is on the board for you to check.",
                task.title
            ),
        }
        true
    }
}

/// What the tool is told.
fn prompt(title: &str, r: &Value, handed: &Handed, folder: &Folder) -> String {
    let given = if handed.bundle { "bundle" } else { "pack" };
    let pack = r[given]["markdown"].as_str().unwrap_or_default();
    let todo = r["next"].as_str().unwrap_or_default();
    format!(
        "av gave you this task: \"{title}\". Do it now and finish it. Nobody is at the keyboard: \
         decide small things yourself and say in a record what you decided. This folder is your \
         own copy of the project; work only in it. Check your work, with the project's own tests \
         if it has some. Then run `av submit --record \"decision: why you did it this way @ \
         path:Symbol\"` in this folder, which also sends your files. If your shell cannot reach \
         av, use the av tools `record` and `submit`. If you cannot finish it, run `av handoff` \
         with what is done and what remains. {todo}\n\n{}",
        folder.named_in(pack)
    )
}
