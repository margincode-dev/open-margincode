//! `av checks`: new notes are checked against the code by the person's own agent, by themselves
//! once the person said yes to what it costs ([`on`]). Each note gets two looks (`av dream`, then
//! `av dream --verify` under another name), when a session starts or ends ([`follow`]), up to a
//! number of notes a day that is counted before an agent starts. Nothing here starts an agent
//! for a project without that yes, and only a person at a terminal can give it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use margincode_agentrun::slots::{self, Kind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::{CliError, Client, Result};
use crate::dream::{self, Dream};
use crate::{local, start, taskfile};

/// Whether a person is told of the checks, by `av init` and once at a session's start, when a
/// project has notes nobody checked. `false`: only who types `av checks on` gets them.
const OFFERED: bool = true;
pub const LIMIT: u32 = 10;
pub const MODEL: &str = "sonnet";
/// Both looks at one note: an estimate, from agents that read small projects.
const TOKENS_A_NOTE: u64 = 11_000;
/// One agent reads at most this many: with more in one run the last ones are looked at less.
const BATCH: u32 = 10;
/// Fewer notes than this are not worth a question.
const OFFER_FROM: u64 = 3;
/// So many looks in a row without an answer turn the checks off.
const FAILURES: u32 = 3;
const TIMEOUT: Duration = Duration::from_secs(900);
const LOG_MAX_BYTES: u64 = 1 << 20;
const KEY: &str = "ANTHROPIC_API_KEY";
/// A review of a verdict needs another name than its author's.
const FIRST: &str = "av-checker";
const SECOND: &str = "av-second-look";

/// What this computer knows of one project's checks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Project {
    on: bool,
    /// Notes a day.
    limit: u32,
    model: String,
    /// Another agent's command, for who does not use Claude Code.
    cmd: Vec<String>,
    /// The person said yes while an API key was set, so they know it pays.
    key: bool,
    /// The day (since 1970, UTC) the two counts are of.
    day: u64,
    first: u32,
    second: u32,
    total: u64,
    /// What Claude Code said it used: new tokens, and those it read again from its cache.
    used: u64,
    cached: u64,
    /// Checked since a session was last told.
    untold: u32,
    /// Looks in a row whose agent failed.
    failed: u32,
    offered: bool,
}

impl Project {
    fn left(&self, second: bool, today: u64) -> u32 {
        let used = if second { self.second } else { self.first };
        self.limit
            .saturating_sub(if self.day == today { used } else { 0 })
    }

    fn spent(&self) -> String {
        match self.used {
            0 => format!("{}, an estimate", tokens(self.total)),
            used => format!(
                "{} tokens used, and {} read again from Claude Code's cache",
                thousands(used),
                thousands(self.cached)
            ),
        }
    }

    fn count(&mut self, second: bool, today: u64, notes: u32) {
        if self.day != today {
            (self.day, self.first, self.second) = (today, 0, 0);
        }
        if second {
            self.second += notes;
        } else {
            self.first += notes;
            self.total += u64::from(notes);
            self.untold += notes;
        }
    }
}

/// What Claude Code printed for each round (`--output-format json`): new tokens, tokens read
/// again from its cache, and its last words.
fn usage(printed: &[u8]) -> (u64, u64, String) {
    let (mut new, mut cached, mut said) = (0, 0, String::new());
    let rounds = serde_json::Deserializer::from_slice(printed).into_iter::<Value>();
    for r in rounds.map_while(|r| r.ok()) {
        let of = |k: &str| r["usage"][k].as_u64().unwrap_or(0);
        new += of("input_tokens") + of("cache_creation_input_tokens") + of("output_tokens");
        cached += of("cache_read_input_tokens");
        said = r["result"].as_str().unwrap_or_default().to_owned();
    }
    (new, cached, said)
}

fn today() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

fn fail(e: impl std::fmt::Display) -> CliError {
    CliError::Local(e.to_string())
}

fn file() -> PathBuf {
    local::av_home().join("checks.json")
}

fn key_of(url: &str, repo: &str) -> String {
    format!("{} {repo}", url.trim_end_matches('/'))
}

fn all() -> Result<BTreeMap<String, Project>> {
    let file = file();
    match std::fs::read(&file) {
        Ok(text) => serde_json::from_slice(&text)
            .map_err(|e| fail(format!("{} is not valid: {e}", file.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(fail(format!("cannot read {}: {e}", file.display()))),
    }
}

fn of(url: &str, repo: &str) -> Result<Project> {
    Ok(all()?.remove(&key_of(url, repo)).unwrap_or_default())
}

/// Changes what is kept of one project, one `av` at a time.
fn change<T>(url: &str, repo: &str, change: impl FnOnce(&mut Project) -> T) -> Result<T> {
    let file = file();
    let failed = |e: std::io::Error| fail(format!("cannot write {}: {e}", file.display()));
    std::fs::create_dir_all(local::av_home()).map_err(failed)?;
    let lock = std::fs::File::create(file.with_extension("lock")).map_err(failed)?;
    lock.lock().map_err(failed)?;
    let mut all = all()?;
    let done = change(all.entry(key_of(url, repo)).or_default());
    let text = serde_json::to_string_pretty(&all).map_err(fail)?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, &file))
        .map_err(failed)?;
    Ok(done)
}

fn key_set() -> bool {
    std::env::var_os(KEY).is_some_and(|v| !v.is_empty())
}

/// 110000 as `110,000`.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn tokens(notes: u64) -> String {
    format!("about {} tokens", thousands(notes * TOKENS_A_NOTE))
}

/// What the person says yes to.
fn cost(p: &Project, key: bool) -> String {
    let agent = match p.cmd.first() {
        None => format!("your own Claude Code ({})", p.model),
        Some(program) => format!("your own agent (`{program}`)"),
    };
    let pays = match (p.cmd.is_empty(), key) {
        (false, _) => "Whatever pays for that agent pays for it.".to_owned(),
        (true, false) => "It uses your Claude plan, as your own sessions do.".to_owned(),
        (true, true) => format!("{KEY} is set here: that key is billed for it."),
    };
    format!(
        "av can check each new note against the code, so that agents are told which ones are wrong.\n\
         {agent} looks at each note twice and only reads the code.\n\n\
         \x20 a note         {}: an estimate from small projects, a large one takes more\n\
         \x20 at most a day  {} notes, {}\n\
         \x20 without new notes, nothing\n\
         \x20 `av checks` shows what it really used\n\n\
         {pays} `av checks off` ends it at any time.\n",
        tokens(1),
        p.limit,
        tokens(u64::from(p.limit)),
    )
}

/// `av checks on`: shows the cost and asks. An agent's shell is no terminal, so no agent can say
/// yes to its person's money.
pub fn on(
    url: &str,
    repo: &str,
    limit: Option<u32>,
    model: Option<&str>,
    cmd: &[String],
) -> Result<()> {
    let mut wanted = of(url, repo)?;
    wanted.limit = limit.unwrap_or(match wanted.limit {
        0 => LIMIT,
        kept => kept,
    });
    if let Some(model) = model {
        wanted.model = model.to_owned();
    } else if wanted.model.is_empty() {
        wanted.model = MODEL.to_owned();
    }
    if !cmd.is_empty() {
        wanted.cmd = cmd.to_vec();
    }
    if wanted.cmd.is_empty() && start::find("claude").is_none() {
        return Err(fail(
            "the checks run with Claude Code, and there is no `claude` command here. For another \
             agent, give the command that starts it: `av checks on -- COMMAND \"Read DREAM.md and \
             do what it says\"`",
        ));
    }
    if !start::can_ask() {
        return Err(fail(
            "the checks use your own tokens, so only you can turn them on: run `av checks on` in a \
             terminal",
        ));
    }
    let key = key_set();
    println!("{}", cost(&wanted, key));
    if !start::yes_to(&format!("Check the notes of {repo}?"), false)? {
        println!("Nothing was turned on.");
        return Ok(());
    }
    change(url, repo, |p| {
        (p.on, p.offered, p.key, p.failed) = (true, true, key, 0);
        (p.limit, p.model, p.cmd) = (wanted.limit, wanted.model, wanted.cmd);
    })?;
    println!(
        "On for {repo}. New notes are checked when a session starts or ends; `av checks` shows \
         what was found."
    );
    Ok(())
}

pub fn off(url: &str, repo: &str) -> Result<()> {
    change(url, repo, |p| (p.on, p.offered) = (false, true))?;
    println!("Off for {repo}: no agent is started to check notes. What was found stays.");
    Ok(())
}

/// Notes that wait for a first look and verdicts that wait for a second one.
fn waiting(client: &Client, repo: &str) -> Result<(u64, u64)> {
    let r = client.get(&format!("/v1/repos/{repo}/dreams/waiting"), &[])?;
    let of = |k: &str| r[k].as_u64().unwrap_or(0);
    Ok((of("review"), of("verify")))
}

/// `av checks`.
pub fn status(client: &Client, repo: &str) -> Result<()> {
    let url = client.base();
    let p = of(url, repo)?;
    let (new, second) = waiting(client, repo)?;
    if p.on {
        let used = p.limit - p.left(false, today());
        println!(
            "on for {repo}: {used} of at most {} notes today, {} in all",
            p.limit, p.total,
        );
        println!("{}", p.spent());
    } else {
        println!("off for {repo}: `av checks on` shows what it costs, and asks");
    }
    println!("{new} notes nobody checked, {second} waiting for a second look");
    let r = client.get(
        &format!("/v1/repos/{repo}/verdicts"),
        &[("state", "effective"), ("limit", "200")],
    )?;
    let found: Vec<&Value> = r["verdicts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["author_agent"] == FIRST)
        .collect();
    let wrong: Vec<&&Value> = found
        .iter()
        .filter(|v| v["verdict"] != "confirmed")
        .collect();
    if !found.is_empty() {
        println!(
            "{} found right, {} not:",
            found.len() - wrong.len(),
            wrong.len()
        );
    }
    for v in wrong {
        println!("  {}", dream::verdict_line(v));
    }
    Ok(())
}

/// When a session starts or ends in `dir`: [`run`]s the checks of its project in a process of its
/// own, so that the session does not wait, when its person said yes and the day has notes left.
/// What it says is in `$AV_HOME/checks.log`.
pub fn follow(client: &Client, dir: &Path) {
    let url = client.base();
    let may = |p: &Project| p.on && p.left(false, today()) + p.left(true, today()) > 0;
    // the agent of a check has hooks too
    if std::env::var_os("AV_DREAM").is_some() || !all().is_ok_and(|all| all.values().any(may)) {
        return;
    }
    let Some(repo) = project_of(client, dir) else {
        return;
    };
    if !of(url, &repo).is_ok_and(|p| may(&p)) {
        return;
    }
    let run = || -> std::io::Result<()> {
        let file = local::av_home().join("checks.log");
        let full = std::fs::metadata(&file).is_ok_and(|m| m.len() > LOG_MAX_BYTES);
        let log = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(!full)
            .truncate(full)
            .open(file)?;
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--url", url, "checks", "--repo", &repo, "run"])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        // the end of the hook, or Ctrl-C in the agent, does not stop it
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        cmd.spawn().map(|_| ())
    };
    if let Err(e) = run() {
        eprintln!("av: notes were not checked: {e}");
    }
}

fn project_of(client: &Client, dir: &Path) -> Option<String> {
    let Some((_, task)) = taskfile::find(dir) else {
        return local::known_repo(client, dir).ok()?.map(|(_, repo)| repo);
    };
    let r = client.get(&format!("/v1/tasks/{}", task.task), &[]).ok()?;
    r["task"]["repo"].as_str().map(str::to_owned)
}

/// `av checks run`: both looks at the notes that wait, until none does or the day's number is
/// reached. One at a time on this computer. A look that fails ends it, and counts.
pub fn run(client: &Client, repo: &str) -> Result<()> {
    let url = client.base();
    if !of(url, repo)?.on {
        println!("checks: off for {repo}");
        return Ok(());
    }
    let Some(_alone) = slots::take(&local::av_home().join("checks"), 1).map_err(fail)? else {
        println!("checks: already running");
        return Ok(());
    };
    loop {
        let (new, _) = waiting(client, repo)?;
        let looked = look(client, repo, false, new)?;
        let (_, second) = waiting(client, repo)?;
        if !look(client, repo, true, second)? && !looked {
            return Ok(());
        }
    }
}

/// One agent's look at up to [`BATCH`] of the `there` that wait. `false`: none is left for today.
fn look(client: &Client, repo: &str, second: bool, there: u64) -> Result<bool> {
    let url = client.base();
    let today = today();
    let (p, notes) = change(url, repo, |p| {
        let may = if p.on { p.left(second, today) } else { 0 };
        let notes = may.min(BATCH).min(u32::try_from(there).unwrap_or(BATCH));
        if notes > 0 {
            p.count(second, today, notes);
        }
        (p.clone(), notes)
    })?;
    if notes == 0 {
        return Ok(false);
    }
    let claude = || {
        let program = start::find("claude")
            .ok_or_else(|| fail("there is no `claude` command here any more"))?;
        Ok::<_, CliError>(vec![
            program.to_string_lossy().into_owned(),
            "-p".to_owned(),
            "Read DREAM.md and do what it says".to_owned(),
            "--output-format".to_owned(),
            "json".to_owned(),
        ])
    };
    let (cmd, model) = match p.cmd.is_empty() {
        true => (claude()?, Some(p.model.as_str())),
        false => (p.cmd.clone(), None),
    };
    // a Claude Code session's hook started this, and Claude Code does not run inside another
    let mut without = vec!["CLAUDECODE"];
    if !p.key {
        without.push(KEY);
    }
    let printed = tempfile::NamedTempFile::new().map_err(fail)?;
    let d = Dream {
        agent: if second { SECOND } else { FIRST },
        url,
        repo,
        verify: second,
        area: None,
        limit: Some(notes),
        fix_rounds: 1,
        timeout: TIMEOUT,
        max_agents: Kind::Agents.limit_from_env().map_err(fail)?,
        budget_usd: None,
        model,
        effort: None,
        promote: false,
        conflicts: false,
        fresh: !second,
        also_read: &[],
        tool_limits: dream::tool_limits_on(),
        without: &without,
        printed: p.cmd.is_empty().then_some(printed.path()),
        slots_dir: Kind::Agents.host_dir(),
        dreams_dir: slots::av_home().join("dreams"),
        cmd: &cmd,
    };
    let done = dream::run(client, &d);
    let worked = matches!(done, Ok(true));
    let (new, cached, said) = usage(&std::fs::read(printed.path()).unwrap_or_default());
    println!("{said}");
    change(url, repo, |p| {
        p.used += new;
        p.cached += cached;
        p.failed = if worked { 0 } else { p.failed + 1 };
        p.on &= p.failed < FAILURES;
    })?;
    match done? {
        true => Ok(true),
        false => Err(fail("the agent that checks notes failed")),
    }
}

/// What a session's start tells the person, if anything: what was checked since, or, once in a
/// project, that the checks exist.
pub fn at_start(client: &Client, repo: &str) -> Option<String> {
    let url = client.base();
    let p = of(url, repo).ok()?;
    if p.failed >= FAILURES {
        change(url, repo, |p| (p.failed, p.untold) = (0, 0)).ok()?;
        return Some(format!(
            "av stopped checking this project's notes: the agent that does it failed {FAILURES} \
             times in a row ({} says why). `av checks on` starts it again.",
            local::av_home().join("checks.log").display()
        ));
    }
    if p.untold > 0 {
        let n = change(url, repo, |p| std::mem::take(&mut p.untold)).ok()?;
        return Some(format!(
            "av checked {n} notes of this project against the code since it last told you. \
             `av checks` shows what it found and what it used, `av checks off` ends it."
        ));
    }
    if p.on || p.offered || !offered_at(url) {
        return None;
    }
    let (new, _) = waiting(client, repo).ok()?;
    if new < OFFER_FROM {
        return None;
    }
    change(url, repo, |p| p.offered = true).ok()?;
    Some(format!(
        "av has {new} notes about this project that nobody checked against the code. Your own \
         Claude Code can do it in the background: {} a note (an estimate), at most {LIMIT} notes a day. Nothing \
         runs until you say yes: run `av checks on` in a terminal. This is said once.",
        tokens(1)
    ))
}

/// A server for a team has its own checks.
fn offered_at(url: &str) -> bool {
    OFFERED && local::local_port(url).is_some() && start::find("claude").is_some()
}

/// The line of it in what `av init` says at its end.
pub fn init_line(url: &str) -> Option<String> {
    offered_at(url).then(|| {
        format!(
            "Your own Claude Code can check new notes against the code, {} a note (an estimate): `av checks on` \
             shows the cost and asks",
            tokens(1)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_has_its_number_of_notes_for_each_look_and_the_next_day_has_it_again() {
        let mut p = Project {
            limit: 10,
            ..Default::default()
        };
        p.count(false, 5, 7);
        assert_eq!((p.left(false, 5), p.left(true, 5)), (3, 10));
        p.count(true, 5, 10);
        assert_eq!((p.left(false, 5), p.left(true, 5)), (3, 0));
        assert_eq!((p.left(false, 6), p.left(true, 6)), (10, 10));
        p.count(false, 6, 2);
        assert_eq!((p.left(false, 6), p.left(true, 6)), (8, 10));
        assert_eq!((p.total, p.untold), (9, 9));
    }

    #[test]
    fn what_claude_code_says_it_used_is_added_up_over_its_rounds() {
        let round = r#"{"result":"done","usage":{"input_tokens":5,"output_tokens":20,
            "cache_creation_input_tokens":1000,"cache_read_input_tokens":7000}}"#;
        let two = format!("{round}\n{round}\n");
        assert_eq!(usage(two.as_bytes()), (2050, 14000, "done".to_owned()));
        assert_eq!(usage(b"no json"), (0, 0, String::new()));
    }

    #[test]
    fn the_cost_says_what_a_note_and_a_full_day_take_and_who_pays() {
        let p = Project {
            limit: 10,
            model: MODEL.into(),
            ..Default::default()
        };
        let plan = cost(&p, false);
        for said in [
            "about 11,000 tokens",
            "10 notes, about 110,000 tokens",
            "your Claude plan",
            "av checks off",
        ] {
            assert!(plan.contains(said), "{said}: {plan}");
        }
        let key = cost(&p, true);
        assert!(
            key.contains("that key is billed") && !key.contains("plan"),
            "{key}"
        );
    }
}
