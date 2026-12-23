//! `av start URL CODE`: from the line a person copied from the board to a working agent.

use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::agents::Agent;
use crate::client::{CliError, Client, Result, caller_from_env};
use crate::send::{self, Project, What};
use crate::{local, login};

const MAX_JOB_CHARS: usize = 2000;
/// A new workspace takes some seconds to be made.
const WORKSPACE_WAIT: Duration = Duration::from_secs(120);

pub struct StartArgs<'a> {
    pub address: &'a str,
    pub code: &'a str,
    pub agent: Agent,
    pub name: Option<&'a str>,
    pub notes_only: bool,
    pub yes: bool,
    pub launch: bool,
    pub agent_name: &'a str,
}

fn fail(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

/// Everything that can fail on this machine is checked before the server is asked, and
/// everything is shown before the code is used.
pub fn start(args: StartArgs) -> Result<()> {
    let base = login::start_address(args.address)?;
    let program = program(args.agent)
        .ok_or_else(|| fail("av start connects one agent CLI: for another client use av login"))?;
    let project = Project::here(args.name, args.notes_only)?;
    let tool = board_name(args.agent);
    // only one that av opens itself needs a command: Cursor is often an app without one
    let opens = args.launch && takes_job(args.agent);
    if opens && !on_path(program) {
        return Err(fail(format!(
            "{tool} is not installed here (no `{program}` command): install it first, or pick \
             another tool on the board. The line stays good for 30 minutes"
        )));
    }
    let asked = args.yes || (std::io::stdin().is_terminal() && std::io::stdout().is_terminal());
    if !asked {
        return Err(fail(
            "av start asks before it sends anything: run it in a terminal, or pass --yes",
        ));
    }

    let setup = login::setup(&base, args.code)?;
    let job = checked_job(&setup.job)?;
    println!("Margincode at {base}");
    let show = |what: &str, value: String| println!("  {what:<11}{value}");
    show(
        "account",
        format!("{} in {}", plain(&setup.account), plain(&setup.org)),
    );
    show(
        "project",
        format!("{} ({})", project.name, project.root.display()),
    );
    show(
        "sends",
        if args.notes_only {
            "none of the code: only the notes agents write are kept there".into()
        } else {
            format!(
                "a copy of {} to the workspace of {} there, and new commits of {} when a session \
                 starts; what git ignores or is not committed stays here",
                project.contents(),
                plain(&setup.org),
                project.branch
            )
        },
    );
    show("connects", format!("{tool} on this machine"));
    if !job.is_empty() {
        show("first job", job.clone());
    }
    if !args.yes && !confirmed()? {
        println!("Nothing was sent. The line stays good for 30 minutes.");
        return Ok(());
    }

    let (url, signed_in) = login::redeem(&base, args.code, &project.root)?;
    set_up(&args, &project, &url, &signed_in.token).map_err(|e| {
        fail(format!(
            "{e}\nThe line is used up: copy a new one from the board and paste it here to go on"
        ))
    })?;
    if !opens || job.is_empty() {
        let root = project.root.display();
        print!("Ready. Now open {tool} in {root}");
        if job.is_empty() {
            println!();
        } else {
            println!(" and paste its first job:\n  {job}");
        }
        return Ok(());
    }
    println!("Starting {tool}...");
    launch(args.agent, program, &job, &project.root, &signed_in.token)
}

fn set_up(args: &StartArgs, project: &Project, url: &str, token: &str) -> Result<()> {
    let client = Client::new(url, Some(token.to_owned()), caller_from_env()?);
    wait_for_workspace(&client)?;
    let what = match args.notes_only {
        true => What::NotesOnly,
        false => What::All,
    };
    println!("{}", send::send(&client, project, what)?);
    // `wire` leaves an existing Claude Code entry alone; it may hold another login's token
    if args.agent == Agent::Claude
        && let Err(e) = local::claude_mcp_remove(false)
    {
        eprintln!("av: {e}");
    }
    let agents = [args.agent];
    let token = Some(token);
    local::wire(url, token, &agents, None, args.agent_name, false, false)?;
    if !args.notes_only {
        local::seed_memory_or_warn(&client, &project.name, true, crate::DEFAULT_MINE_AT_INIT);
    }
    Ok(())
}

fn wait_for_workspace(client: &Client) -> Result<()> {
    if local::healthy(client) {
        return Ok(());
    }
    println!("Waiting for your workspace...");
    let deadline = Instant::now() + WORKSPACE_WAIT;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(1));
        if local::healthy(client) {
            return Ok(());
        }
    }
    Err(fail(format!(
        "the workspace did not answer within {} s",
        WORKSPACE_WAIT.as_secs()
    )))
}

fn confirmed() -> Result<bool> {
    print!("Go ahead? [Y/n] ");
    let mut answer = String::new();
    std::io::stdout()
        .flush()
        .and_then(|()| std::io::stdin().lock().read_line(&mut answer))
        .map_err(|e| fail(format!("no answer: {e}")))?;
    // no newline: the input ended without an answer
    Ok(answer.ends_with('\n') && matches!(answer.trim(), "" | "y" | "Y" | "yes" | "Yes"))
}

/// What a server sent, fit to print: no control character moves the cursor or hides text.
fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// The first job as one line. It becomes an argument of the agent CLI, so one that the CLI would
/// read as an option (`-`), a command (`/`) or a shell line (`!`) is refused.
fn checked_job(job: &str) -> Result<String> {
    let one_line = job.split_whitespace().collect::<Vec<_>>().join(" ");
    let job = plain(&one_line);
    if job.is_empty() || job.starts_with(char::is_alphanumeric) {
        Ok(job.chars().take(MAX_JOB_CHARS).collect())
    } else {
        Err(fail(
            "refused: the job in this line does not start with a letter or a digit: write it \
             again on the board and copy the new line",
        ))
    }
}

/// What a board calls an agent: Cursor's app and its CLI read the same files.
fn board_name(agent: Agent) -> &'static str {
    match agent {
        Agent::Cursor => "Cursor",
        agent => agent.name(),
    }
}

/// The command of an agent CLI.
fn program(agent: Agent) -> Option<&'static str> {
    Some(match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Grok => "grok",
        Agent::Gemini => "gemini",
        Agent::Cursor => "cursor-agent",
        Agent::Antigravity => "agy",
        Agent::Opencode => "opencode",
        Agent::McpJson => return None,
    })
}

/// The CLIs whose documentation gives a way to open them with a first prompt.
fn takes_job(agent: Agent) -> bool {
    matches!(
        agent,
        Agent::Claude | Agent::Codex | Agent::Grok | Agent::Gemini
    )
}

/// `program` in a directory of `PATH`: with a Windows ending there.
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

fn on_path(program: &str) -> bool {
    find(program).is_some()
}

/// Runs the agent in the project until it ends. `av` is on its `PATH`, for the hooks, even when
/// this terminal does not have it yet; `AV_TOKEN` is this login's, whatever the terminal had.
fn launch(agent: Agent, program: &str, job: &str, root: &Path, token: &str) -> Result<()> {
    let mut path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
    {
        let dirs = std::env::split_paths(&path).chain([dir.to_owned()]);
        path = std::env::join_paths(dirs).unwrap_or(path);
    }
    let mut cmd = Command::new(find(program).unwrap_or_else(|| program.into()));
    if agent == Agent::Gemini {
        cmd.arg("-i");
    }
    cmd.arg(job)
        .current_dir(root)
        .env("PATH", path)
        .env("AV_TOKEN", token);
    let failed = |e: std::io::Error| fail(format!("cannot start {program}: {e}"));
    #[cfg(unix)]
    return Err(failed(std::os::unix::process::CommandExt::exec(&mut cmd)));
    #[cfg(not(unix))]
    cmd.status().map(|_| ()).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_one_plain_line_and_never_an_option_or_a_command() {
        assert_eq!(
            checked_job("  Read my\nproject \u{1b}[2J").unwrap(),
            "Read my project [2J"
        );
        assert_eq!(
            checked_job("Đọc dự án của tôi").unwrap(),
            "Đọc dự án của tôi"
        );
        assert_eq!(checked_job(" ").unwrap(), "");
        for refused in ["--yolo", "/clear", "!rm -rf .", "\u{1b}-p", "@file"] {
            assert!(checked_job(refused).is_err(), "{refused:?}");
        }
        assert_eq!(
            checked_job(&"a".repeat(3000)).unwrap().chars().count(),
            MAX_JOB_CHARS
        );
    }
}
