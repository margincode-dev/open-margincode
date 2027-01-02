//! `av start URL CODE`: from the line a person copied from the board to a working agent, in this
//! folder's project or in one the workspace has ([`place`]).

use std::ffi::OsStr;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::agents::Agent;
use crate::client::{CliError, Client, Result, caller_from_env};
use crate::place::{self, Place};
use crate::send::{self, Project};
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

/// What `av start` works on.
enum Work {
    Here(Project),
    /// The workspace has it, and this folder gets it.
    New(PathBuf),
}

fn fail(m: impl Into<String>) -> CliError {
    CliError::Local(m.into())
}

const GET_GIT: &str = if cfg!(windows) {
    "winget install --id Git.Git -e --source winget"
} else if cfg!(target_os = "macos") {
    "xcode-select --install"
} else {
    "sudo apt install git"
};

/// Where `av start` stopped, one word for the board the line came from: the person reads there what
/// to do next.
mod stopped {
    pub const GIT: &str = "git";
    pub const TOOL: &str = "tool";
    pub const FOLDER: &str = "folder";
    pub const NO: &str = "no";
    /// After the yes: the code is used up.
    pub const FAILED: &str = "failed";
}

pub fn start(args: StartArgs) -> Result<()> {
    let base = login::start_address(args.address)?;
    let mut at = None;
    let done = run(&args, &base, &mut at);
    if let Some(word) = at {
        login::stopped(&base, args.code, word);
    }
    done
}

/// What can fail on this machine is checked before the code is used, and everything is shown
/// before that too. `at`: where it stopped, when it did.
fn run(args: &StartArgs, base: &str, at: &mut Option<&'static str>) -> Result<()> {
    let program = program(args.agent)
        .ok_or_else(|| fail("av start connects one agent CLI: for another client use av login"))?;
    if !on_path("git") {
        *at = Some(stopped::GIT);
        return Err(fail(format!(
            "git is not installed here, and av needs it. Install it with\n\n    {GET_GIT}\n\nthen \
             open a new terminal and paste the board's line again: it stays good for 30 minutes"
        )));
    }
    let tool = board_name(args.agent);
    let asks = can_ask();
    let has_tool = on_path(program)
        || (args.launch && !args.yes && asks && args.agent == Agent::Claude && install_claude()?);
    if args.launch
        && !has_tool
        && let Some(install) = install_line(args.agent, cfg!(windows))
    {
        *at = Some(stopped::TOOL);
        let beside = if in_windows(program) {
            ". Windows has one, but it does not work with a project in WSL"
        } else {
            ""
        };
        return Err(fail(format!(
            "{tool} is not installed here (no `{program}` command){beside}. Install it with\n\n    \
             {install}\n\nthen open a new terminal and paste the board's line again: it stays good \
             for 30 minutes. Or pick another tool on the board"
        )));
    }
    let opens = args.launch && has_tool && takes_job(args.agent);
    if !args.yes && !asks {
        return Err(fail(
            "av start asks before it sends anything: run it in a terminal, or pass --yes",
        ));
    }

    let cwd = std::env::current_dir().map_err(|e| fail(format!("this folder is gone: {e}")))?;
    let setup = login::setup(base, args.code)?;
    let job = checked_job(&setup.job)?;
    *at = Some(stopped::FOLDER);
    let work = match its_place(args, &cwd, base, &setup)? {
        Some(Place::New(folder)) => Work::New(folder),
        place => {
            if let Some(Place::Copy(folder)) = place {
                go_to(&folder)?;
            }
            Work::Here(Project::here(name_there(args, &setup), args.notes_only)?)
        }
    };
    *at = None;
    println!("Margincode at {base}");
    let show = |what: &str, value: String| println!("{}", in_column(what, &value));
    let org = plain(&setup.org);
    show("account", format!("{} in {org}", plain(&setup.account)));
    match &work {
        Work::Here(project) => {
            let root = project.root.display();
            show("project", format!("{} ({root})", project.name));
        }
        Work::New(folder) => {
            show("project", setup.project.clone());
            show(
                "gets",
                format!(
                    "its files and history from the workspace of {org}, into a new folder: {}",
                    folder.display()
                ),
            );
        }
    }
    show("sends", sends(args, &work, &org, &setup.from));
    show("connects", format!("{tool} on this machine"));
    if !job.is_empty() {
        show("first job", job.clone());
    }
    let root = match &work {
        Work::Here(project) => &project.root,
        Work::New(folder) => folder,
    };
    if let Some(other) = place::other_project(&cwd, root) {
        println!(
            "This folder is another project, {other}. To set up that one, say no and paste the \
             line again with --name {other} at its end."
        );
    }
    if !args.yes && !confirmed()? {
        *at = Some(stopped::NO);
        println!("Nothing was changed. The line stays good for 30 minutes.");
        return Ok(());
    }
    *at = Some(stopped::FAILED);

    let sign_in = |root: &Path| login::redeem(base, args.code, root, args.agent, args.agent_name);
    let (project, url, token) = match work {
        Work::Here(project) => {
            let (url, login) = sign_in(&project.root)?;
            (project, url, login.token)
        }
        Work::New(folder) => {
            *at = Some(stopped::FOLDER);
            let made = place::make(&folder)?;
            *at = Some(stopped::FAILED);
            let undo = |_: &CliError| place::undo(&folder, made);
            let (url, login) = sign_in(&folder).inspect_err(undo)?;
            bring(&setup, &folder, &url, &login.token)
                .inspect_err(undo)
                .map_err(used_up)?;
            go_to(&folder)?;
            let project = Project::here(Some(&setup.project), false).map_err(used_up)?;
            (project, url, login.token)
        }
    };
    set_up(args, &project, &url, &token).map_err(used_up)?;
    *at = None;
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
    launch(args.agent, program, &job, &project.root, &token)
}

/// Where the project of the line is worked on. `None`: in this folder, as the line is for no
/// project the workspace has, or the person said that this folder is it.
fn its_place(
    args: &StartArgs,
    cwd: &Path,
    base: &str,
    setup: &login::Setup,
) -> Result<Option<Place>> {
    let project = &setup.project;
    if project.is_empty() || args.name.is_some() || args.notes_only {
        return Ok(None);
    }
    if plain(project) != *project {
        return Err(fail(
            "refused: the project's name has characters nobody can see",
        ));
    }
    let known = login::copy_of(base, &setup.org, project);
    place::find(cwd, project, &setup.from, known).map(Some)
}

/// 507 is the server's own disk (`AvError::InsufficientStorage`), told in words for its admin.
fn used_up(e: CliError) -> CliError {
    let next = "copy a new one from the board and paste it here";
    if matches!(&e, CliError::Api { status: 507, .. }) {
        return fail(format!(
            "the server has no room for another project right now. Nothing is wrong on this \
             computer: tell whoever invited you.\nThe line is used up: when there is room, {next}"
        ));
    }
    fail(format!("{e}\nThe line is used up: {next} to go on"))
}

fn name_there<'a>(args: &StartArgs<'a>, setup: &'a login::Setup) -> Option<&'a str> {
    let of_line = (!setup.project.is_empty() && !args.notes_only).then_some(&*setup.project);
    args.name.or(of_line)
}

fn go_to(folder: &Path) -> Result<()> {
    std::env::set_current_dir(folder)
        .map_err(|e| fail(format!("cannot go to {}: {e}", folder.display())))
}

fn sends(args: &StartArgs, work: &Work, org: &str, from: &str) -> String {
    match work {
        _ if args.notes_only => {
            "none of the code: only the notes agents write are kept there".into()
        }
        Work::Here(project) => format!(
            "a copy of {} to the workspace of {org} there, and new commits of {} when a session \
             starts; what git ignores or is not committed stays here",
            project.contents(),
            project.branch
        ),
        // `send` leaves a project alone that came from an address of its own
        Work::New(_) if !from.is_empty() => {
            "none of the code from here: only the notes agents write".into()
        }
        Work::New(_) => "nothing now, and new commits of its main branch when a session starts; \
                         what git ignores or is not committed stays here"
            .into(),
    }
}

fn bring(setup: &login::Setup, folder: &Path, url: &str, token: &str) -> Result<()> {
    let client = Client::new(url, Some(token.to_owned()), caller_from_env()?);
    let name = &setup.project;
    wait_for_workspace(&client)?;
    println!("Getting {name}...");
    place::bring(&client, name, &setup.from, folder)?;
    println!("{name} is in {}", folder.display());
    Ok(())
}

fn set_up(args: &StartArgs, project: &Project, url: &str, token: &str) -> Result<()> {
    let client = Client::new(url, Some(token.to_owned()), caller_from_env()?);
    wait_for_workspace(&client)?;
    println!("{}", send::send(&client, project, args.notes_only)?);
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

pub(crate) fn wait_for_workspace(client: &Client) -> Result<()> {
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

/// The maker's own installer of Claude Code, after a yes: whether its command is here now.
fn install_claude() -> Result<bool> {
    let Some(line) = install_line(Agent::Claude, cfg!(windows)) else {
        return Ok(false);
    };
    println!("Claude Code is not installed here. Its maker's line installs it:\n\n    {line}\n");
    if cfg!(windows) {
        println!(
            "Do you use it in WSL? Then say no, and choose WSL on the board for another line.\n"
        );
    } else if in_windows("claude") {
        println!("Windows has one, but it does not work with a project in WSL.\n");
    }
    if !yes("Install it now?")? {
        return Ok(false);
    }
    let ran = if cfg!(windows) {
        let how = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", line];
        Command::new("powershell").args(how).status()
    } else {
        Command::new("bash").args(["-c", line]).status()
    };
    let claude = find("claude").filter(|_| ran.is_ok_and(|s| s.success()));
    if cfg!(windows)
        && let Some(dir) = claude.as_deref().and_then(Path::parent)
        && let Some(said) = keep_on_path(
            dir,
            &std::env::var_os("PATH").unwrap_or_default(),
            std::env::var_os("MARGINCODE_NO_MODIFY_PATH").is_some_and(|v| v == "1"),
            add_to_user_path,
        )
    {
        println!("{said}\n");
    }
    Ok(claude.is_some())
}

/// Claude Code's installer for Windows leaves the folder of its command out of `PATH`, so
/// a new terminal does not know `claude`. Adds it, and gives what to tell the person.
fn keep_on_path(
    dir: &Path,
    path: &OsStr,
    leave: bool,
    add: impl Fn(&Path) -> bool,
) -> Option<String> {
    if std::env::split_paths(path).any(|d| d == dir) {
        return None;
    }
    let shown = dir.display();
    Some(if !leave && add(dir) {
        format!("av added {shown} to your user PATH, so that a new terminal finds claude too.")
    } else {
        format!(
            "{shown} is not in your user PATH, so a new terminal will not find claude. Add it under \
             Start > Edit environment variables for your account > Path."
        )
    })
}

fn add_to_user_path(dir: &Path) -> bool {
    let script = include_str!("add_to_path.ps1");
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("AV_NEW_PATH_DIR", dir)
        .status()
        .is_ok_and(|s| s.success())
}

fn confirmed() -> Result<bool> {
    yes("Go ahead?")
}

/// Whether a person can answer [`yes`].
pub(crate) fn can_ask() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub(crate) fn yes(question: &str) -> Result<bool> {
    yes_to(question, true)
}

/// `unsaid`: what Enter alone means.
pub(crate) fn yes_to(question: &str, unsaid: bool) -> Result<bool> {
    print!("{question} {} ", if unsaid { "[Y/n]" } else { "[y/N]" });
    let mut answer = String::new();
    std::io::stdout()
        .flush()
        .and_then(|()| std::io::stdin().lock().read_line(&mut answer))
        .map_err(|e| fail(format!("no answer: {e}")))?;
    // no newline: the input ended without an answer
    Ok(answer.ends_with('\n')
        && match answer.trim() {
            "" => unsaid,
            said => matches!(said, "y" | "Y" | "yes" | "Yes"),
        })
}

/// What a server sent, fit to print: only what a person can see, and nothing moves the cursor.
fn plain(text: &str) -> String {
    let seen: String = text.chars().filter(|c| !c.is_control()).collect();
    margincode_core::hidden::strip(&seen).into_owned()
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

/// Every agent CLI of `--for` whose command this computer has.
fn installed() -> Vec<Agent> {
    <Agent as clap::ValueEnum>::value_variants()
        .iter()
        .copied()
        // Cursor's app and its CLI read the same files
        .filter(|a| program(*a).is_some_and(on_path) || (*a == Agent::Cursor && on_path("cursor")))
        .collect()
}

pub(crate) fn installed_but(wired: &[Agent]) -> Vec<Agent> {
    let mut here = installed();
    here.retain(|a| !wired.contains(a));
    here
}

/// The agents to connect when none is named. Claude Code has no command of its own on a computer
/// where only an editor or the desktop app runs it, but its folder is there.
pub(crate) fn agents_here() -> Vec<Agent> {
    let here = installed();
    let claude = here.contains(&Agent::Claude)
        || local::home_dir().is_some_and(|home| local::claude_dir(&home).join("projects").is_dir());
    if claude || here.is_empty() {
        return vec![Agent::Claude];
    }
    println!(
        "Claude Code is not on this computer: connecting {}",
        names(&here)
    );
    here
}

pub(crate) fn names(agents: &[Agent]) -> String {
    let names: Vec<&str> = agents.iter().map(|a| board_name(*a)).collect();
    names.join(", ")
}

/// `value` in the column beside `what`, in lines of up to 78 characters; a longer word stays whole.
fn in_column(what: &str, value: &str) -> String {
    const START: usize = 13;
    let mut out = format!("  {what:<11}");
    let mut at = START;
    for word in value.split_whitespace() {
        let len = word.chars().count();
        if at > START && at + 1 + len > 78 {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', START));
            at = START;
        } else if at > START {
            out.push(' ');
            at += 1;
        }
        out.push_str(word);
        at += len;
    }
    out
}

/// The CLIs that their own help says can be opened with a first prompt: an early OpenCode 2 has no
/// `--prompt`, and OpenCode 1 does not read what av writes.
fn takes_job(agent: Agent) -> bool {
    match agent {
        Agent::McpJson => false,
        Agent::Opencode => find("opencode").is_some_and(|program| {
            let help = Command::new(&program)
                .arg("--help")
                .stdin(std::process::Stdio::null())
                .output();
            !crate::ready::is_opencode_1(&program)
                && help.is_ok_and(|o| {
                    let said = [o.stdout, o.stderr].concat();
                    String::from_utf8_lossy(&said).contains("--prompt")
                })
        }),
        _ => true,
    }
}

/// The maker's own line to install a tool that is only a command, the one the board shows
/// (`START_SETUP` in Margincode Cloud's board.html). None for one that is also an app, which a
/// computer without the command may well have.
fn install_line(agent: Agent, windows: bool) -> Option<&'static str> {
    Some(match (agent, windows) {
        (Agent::Claude, false) => "curl -fsSL https://claude.ai/install.sh | bash",
        (Agent::Claude, true) => "irm https://claude.ai/install.ps1 | iex",
        (Agent::Grok, false) => "curl -fsSL https://x.ai/cli/unified/install.sh | bash",
        (Agent::Grok, true) => "irm https://x.ai/cli/unified/install.ps1 | iex",
        (Agent::Codex, false) => "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
        (Agent::Codex, true) => {
            r#"powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex""#
        }
        (Agent::Gemini, _) => "npm install -g @google/gemini-cli",
        _ => return None,
    })
}

/// `program` in a directory of `PATH`, or in `~/.local/bin`, where Claude Code's installer puts it
/// and an open terminal does not look yet: with a Windows ending there. WSL has Windows' `PATH` after
/// its own, and a tool from there would run outside WSL, where `av` and its hooks are not.
pub fn find(program: &str) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    let own = local::home_dir().map(|h| h.join(".local").join("bin"));
    let wsl = login::in_wsl();
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|dir| !(wsl && place::windows_drive(dir).is_some()))
        .chain(own)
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

/// Whether Windows has `program`, seen from WSL.
fn in_windows(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    login::in_wsl()
        && std::env::split_paths(&path)
            .filter(|dir| place::windows_drive(dir).is_some())
            .any(|dir| {
                ["", ".exe", ".cmd"]
                    .iter()
                    .any(|e| dir.join(format!("{program}{e}")).is_file())
            })
}

/// Runs the agent in the project until it ends. `av` is on its `PATH`, for the hooks, even when
/// this terminal does not have it yet; `AV_TOKEN` is this login's, whatever the terminal had.
fn launch(agent: Agent, program: &str, job: &str, root: &Path, token: &str) -> Result<()> {
    let mut path = std::env::var_os("PATH").unwrap_or_default();
    let tool = find(program).unwrap_or_else(|| program.into());
    if let Some(dir) = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
    {
        // `keep_on_path` did not change this terminal, and Claude Code would say so
        let added = tool.parent().filter(|_| cfg!(windows)).map(Path::to_owned);
        // first, before an older `av`
        let dirs = [dir.to_owned()]
            .into_iter()
            .chain(std::env::split_paths(&path))
            .chain(added);
        path = std::env::join_paths(dirs).unwrap_or(path);
    }
    let mut cmd = Command::new(tool);
    if matches!(agent, Agent::Gemini | Agent::Antigravity) {
        cmd.arg("-i");
    } else if agent == Agent::Opencode {
        cmd.arg("--prompt");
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
    fn a_full_server_is_not_the_persons_to_clear() {
        let api = |status, message: &str| CliError::Api {
            status,
            message: message.into(),
            body: serde_json::Value::Null,
        };
        let said = used_up(api(507, "below the floor AV_DISK_MIN_FREE_GB")).to_string();
        assert!(
            said.contains("no room") && !said.contains("AV_DISK"),
            "{said}"
        );
        let said = used_up(api(500, "it broke")).to_string();
        assert!(
            said.starts_with("it broke") && said.contains("copy a new one"),
            "{said}"
        );
    }

    #[test]
    fn what_a_person_reads_before_saying_yes_stays_in_its_column() {
        assert_eq!(
            in_column("account", "ann in Acme"),
            "  account    ann in Acme"
        );
        let path = format!("/{}", "x".repeat(90));
        let text = format!("a copy of main with its history, 12 commits, to {path} in Acme there");
        let shown = in_column("sends", &text);
        let lines: Vec<&str> = shown.lines().collect();
        assert!(lines.len() > 2, "{shown}");
        assert!(lines[0].starts_with("  sends      a copy"), "{shown}");
        for l in &lines[1..] {
            assert!(
                l.starts_with(&" ".repeat(13)) && !l[13..].starts_with(' '),
                "{shown}"
            );
        }
        for l in &lines {
            assert!(l.chars().count() <= 78 || l.trim() == path, "{shown}");
        }
        let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(words(&shown)[1..], words(&text));
    }

    #[test]
    fn a_missing_tool_is_installed_with_the_line_the_board_shows() {
        for (agent, sh, powershell) in [
            (
                Agent::Claude,
                "curl -fsSL https://claude.ai/install.sh | bash",
                "irm https://claude.ai/install.ps1 | iex",
            ),
            (
                Agent::Codex,
                "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
                "powershell -ExecutionPolicy ByPass -c \"irm https://chatgpt.com/codex/install.ps1 | iex\"",
            ),
            (
                Agent::Grok,
                "curl -fsSL https://x.ai/cli/unified/install.sh | bash",
                "irm https://x.ai/cli/unified/install.ps1 | iex",
            ),
        ] {
            assert_eq!(install_line(agent, false), Some(sh));
            assert_eq!(install_line(agent, true), Some(powershell));
        }
    }

    #[test]
    fn a_new_terminal_finds_the_claude_that_av_installed() {
        let dir = Path::new("/home/José Núñez/.local/bin");
        let asked = std::cell::Cell::new(0);
        let keep = |path: &str, leave, done| {
            keep_on_path(dir, path.as_ref(), leave, |added| {
                assert_eq!(added, dir);
                asked.set(asked.get() + 1);
                done
            })
        };
        assert_eq!(keep("/bin:/home/José Núñez/.local/bin", false, true), None);
        assert_eq!(asked.get(), 0);
        let said = keep("/bin", false, true).unwrap();
        assert!(
            said.starts_with("av added /home/José Núñez/.local/bin"),
            "{said}"
        );
        for (leave, done) in [(false, false), (true, true)] {
            let said = keep("/bin", leave, done).unwrap();
            assert!(said.contains("is not in your user PATH"), "{said}");
        }
        assert_eq!(
            asked.get(),
            2,
            "MARGINCODE_NO_MODIFY_PATH=1 changes nothing"
        );
        let script = include_str!("add_to_path.ps1");
        assert!(!script.contains('"'), "it is an argument of powershell");
    }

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
        assert_eq!(
            checked_job("Read\u{200b} my project\u{e0041}").unwrap(),
            "Read my project"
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
