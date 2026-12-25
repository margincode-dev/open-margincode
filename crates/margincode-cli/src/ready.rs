//! `av watch` without a command: this computer takes a project's tasks as they are added, and the
//! person's own Claude Code or Codex does them, one at a time, with nobody at the keyboard.

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::agents::Agent;
use crate::client::{CliError, Client, Result};
use crate::handed::{Folder, Handed};
use crate::start::find;
use crate::{local, login, remote, show, waiting};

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
    /// Also takes what other people and agents wrote.
    anyone: bool,
    /// The daemon can tell who wrote a task.
    knows: bool,
    /// How many tasks of others the person was told of.
    others: AtomicU64,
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
        anyone: bool,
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
        let agent = named.unwrap_or(tool.name).to_owned();
        let look = json!({"agent": agent, "session": "av-ready", "repo": here, "take": ["work"],
                          "own": true, "dry_run": true});
        let knows = client.post("/v1/backlog/next", &look)?["own_only"] == true;
        let ready = Ready {
            repo: here,
            agent,
            root,
            tool,
            program,
            anyone,
            knows,
            others: AtomicU64::new(0),
        };
        if !(knows || ready.may_take_all(client)) {
            return Err(ready.unsure(client));
        }
        Ok(ready)
    }

    /// Whether a task that may be another person's can be taken: its text is an order to a tool that
    /// works with nobody at the keyboard. This machine's own daemon has its person's tasks only.
    fn may_take_all(&self, client: &Client) -> bool {
        self.anyone || login::on_this_machine(client.base())
    }

    fn unsure(&self, client: &Client) -> CliError {
        fail(format!(
            "{} does not say who wrote a task, so anyone who can add one there could have {} do it \
             on this computer. If that is fine, run `av watch --anyone`",
            client.base(),
            self.tool_name()
        ))
    }

    /// What a look or a call for work asks for.
    pub fn asks(&self, body: &mut Value) {
        body["repo"] = json!(self.repo);
        body["take"] = json!(["work"]);
        body["own"] = json!(!self.anyone);
    }

    /// The answer to a look: refused when it may hold tasks that are not to be taken. Says when
    /// more of them wait than before.
    pub fn heard(&self, client: &Client, answer: &Value) -> Result<()> {
        if answer["own_only"] != true && !self.may_take_all(client) {
            return Err(self.unsure(client));
        }
        let others = answer["others"].as_u64().unwrap_or(0);
        if others > self.others.swap(others, Ordering::Relaxed) {
            println!(
                "{} from other people or agents {} too. To have one done here, open {} and say \
                 \"take the next task\", or start `av watch --anyone`.",
                if others == 1 {
                    "1 task".to_owned()
                } else {
                    format!("{others} tasks")
                },
                if others == 1 { "waits" } else { "wait" },
                self.tool_name()
            );
        }
        Ok(())
    }

    pub fn tool_name(&self) -> &'static str {
        self.tool.agent.name()
    }

    /// `at_once`: how many agents may run on this computer.
    pub fn print(&self, at_once: u32) {
        let (tool, repo) = (self.tool_name(), &self.repo);
        println!(
            "Ready. {tool} on this computer takes the tasks of {repo} by itself from now on and \
             does them without asking you. That uses your own {tool} plan or key."
        );
        match at_once {
            1 => println!(
                "One task at a time on this computer, each in its own copy of the project."
            ),
            n => println!(
                "At most {n} tasks at once on this computer, one for each av watch, each in its \
                 own copy of the project."
            ),
        }
        if self.anyone {
            println!(
                "It takes every task, also one that other people or agents wrote: what a task \
                 says is an instruction to {tool}."
            );
        } else if self.knows {
            println!(
                "It takes only what you added or accepted yourself. `av watch --anyone` also \
                 takes what other people and agents wrote."
            );
        }
        println!("Press Ctrl+C to stop.");
    }

    pub fn take(&self, client: &Client, skip: &[String]) -> Result<Option<Given>> {
        let session = uuid::Uuid::new_v4().to_string();
        let mut ask = json!({"agent": self.agent, "session": session, "budget": 800,
                             "skip_tasks": skip});
        self.asks(&mut ask);
        let r = client.post_naming_owner("/v1/backlog/next", &ask)?;
        let task = &r["task"];
        let (Some(id), Some(title)) = (task["id"].as_str(), task["title"].as_str()) else {
            return Ok(None);
        };
        let title = waiting::plain(title);
        let handed = Handed::of(&r, session);
        let folder = Folder::of(client, task, &handed.session, handed.generation, &self.root)?;
        println!("Started \"{title}\" in {}", folder.dir.display());
        let show = folder
            .is_checkout()
            .then(|| show::invitation(client, id))
            .flatten();
        Ok(Some(Given {
            prompt: prompt(&title, &r, &handed, &folder, show),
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

/// What the tool is told. `show`: what the server asks for, to show people the work.
fn prompt(
    title: &str,
    r: &Value,
    handed: &Handed,
    folder: &Folder,
    show: Option<String>,
) -> String {
    let given = if handed.bundle { "bundle" } else { "pack" };
    let pack = r[given]["markdown"].as_str().unwrap_or_default();
    let todo = r["next"].as_str().unwrap_or_default();
    let show = show.map(|say| format!("\n\n{say}")).unwrap_or_default();
    format!(
        "av gave you this task: \"{title}\". Do it now and finish it. Nobody is at the keyboard: \
         decide small things yourself and say in a record what you decided. This folder is your \
         own copy of the project; work only in it. Check your work, with the project's own tests \
         if it has some. Then run `av submit --record \"decision: why you did it this way @ \
         path:Symbol\"` in this folder, which also sends your files. If your shell cannot reach \
         av, use the av tools `record` and `submit`. If you cannot finish it, run `av handoff` \
         with what is done and what remains. {todo}{show}\n\n{}",
        folder.named_in(pack)
    )
}
