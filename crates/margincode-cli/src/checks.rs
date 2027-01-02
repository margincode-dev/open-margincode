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
use crate::{hook, local, start, taskfile};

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
const OFFER_FROM: u32 = 3;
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
    /// The day (since 1970, UTC) the three counts are of.
    day: u64,
    first: u32,
    second: u32,
    /// Of `first`, those that had been checked before.
    again: u32,
    /// Looks left over the day's number, first and second, for the notes that waited when the
    /// person said yes to all of them.
    backlog: (u32, u32),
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
    fn left_of_day(&self, second: bool, today: u64) -> u32 {
        let used = if second { self.second } else { self.first };
        self.limit
            .saturating_sub(if self.day == today { used } else { 0 })
    }

    fn left(&self, second: bool, today: u64) -> u32 {
        let over = if second {
            self.backlog.1
        } else {
            self.backlog.0
        };
        self.left_of_day(second, today) + over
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

    /// How many of the notes that wait one agent gets now, and how many of those had been checked
    /// before. They are half of a day at most: code that changes all the time would leave the
    /// notes nobody checked without a turn.
    fn share(&self, second: bool, today: u64, there: Waiting) -> (u32, u32) {
        let left = self.left(second, today).min(BATCH);
        if second {
            return (left.min(there.verify), 0);
        }
        let used = if self.day == today { self.again } else { 0 };
        let new = left.min(there.review - there.again);
        let again = (left - new)
            .min(there.again)
            .min(self.limit.div_ceil(2).saturating_sub(used));
        (new + again, again)
    }

    fn count(&mut self, second: bool, today: u64, notes: u32, again: u32) {
        if self.day != today {
            (self.day, self.first, self.second, self.again) = (today, 0, 0, 0);
        }
        self.again += again;
        let of_day = notes.min(self.left_of_day(second, today));
        if second {
            self.second += of_day;
            self.backlog.1 = self.backlog.1.saturating_sub(notes - of_day);
        } else {
            self.first += of_day;
            self.backlog.0 = self.backlog.0.saturating_sub(notes - of_day);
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
    let looks = match p.cmd.first() {
        None => format!(
            "your own Claude Code ({}) looks at each note twice. It reads only what av \
             keeps of your projects, and it changes no code.",
            p.model
        ),
        Some(program) => format!(
            "your own agent (`{program}`) looks at each note twice. It is told to only read the \
             code, but av does not limit what that command may do."
        ),
    };
    let pays = match (p.cmd.is_empty(), key) {
        (false, _) => "Whatever pays for that agent pays for it.".to_owned(),
        (true, false) => "It uses your Claude plan, as your own sessions do.".to_owned(),
        (true, true) => format!("{KEY} is set here: that key is billed for it."),
    };
    format!(
        "av can check each new note against the code, so that agents are told which ones are wrong.\n\
         {looks}\n\n\
         \x20 a note         {}: an estimate from small projects, a large one takes more\n\
         \x20 at most a day  {} notes of this project, {}: it counts notes, not tokens, and\n\
         \x20                one look ends after {} minutes\n\
         \x20 a note is checked again when its code changes: half of a day's notes at most\n\
         \x20 without new notes, nothing\n\
         \x20 `av checks` shows what it really used\n\n\
         {pays} `av checks off` ends it at any time.\n",
        tokens(1),
        p.limit,
        tokens(u64::from(p.limit)),
        TIMEOUT.as_secs() / 60,
    )
}

/// A note of a teammate must not send a person's agent to look, nor its answer to the team.
fn on_this_computer(url: &str) -> Result<()> {
    match local::local_port(url) {
        Some(_) => Ok(()),
        None => Err(fail(format!(
            "the checks run only with a server on this computer, and this project is at {url}"
        ))),
    }
}

/// `av checks on`: shows the cost and asks. Not in an agent's shell, which mostly is no terminal
/// either: an agent does not say yes to its person's money.
pub fn on(
    client: &Client,
    repo: &str,
    limit: Option<u32>,
    model: Option<&str>,
    cmd: &[String],
) -> Result<()> {
    let url = client.base();
    on_this_computer(url)?;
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
    if !start::can_ask() || hook::in_an_agents_shell() {
        return Err(fail(
            "the checks use your own tokens, so only you can turn them on: run `av checks on` in a \
             terminal of your own",
        ));
    }
    let key = key_set();
    println!("{}", cost(&wanted, key));
    if !start::yes_to(&format!("Check the notes of {repo}?"), false)? {
        println!("Nothing was turned on.");
        return Ok(());
    }
    let there = waiting(client, repo)?;
    let old = (there.review - there.again).saturating_sub(wanted.limit);
    let all = old > 0
        && start::yes_to(
            &format!(
                "{} notes wait already, and agents trust a note nobody checked. Check them all \
                 now, once over the limit: {}, an estimate?",
                there.review - there.again,
                tokens(u64::from(old + wanted.limit)),
            ),
            false,
        )?;
    change(url, repo, |p| {
        (p.on, p.offered, p.key, p.failed) = (true, true, key, 0);
        p.backlog = if all { (old, old) } else { (0, 0) };
        (p.limit, p.model, p.cmd) = (wanted.limit, wanted.model, wanted.cmd);
    })?;
    println!(
        "On for {repo}. New notes are checked when a session starts or ends; `av checks` shows \
         what was found."
    );
    Ok(())
}

pub fn off(url: &str, repo: &str) -> Result<()> {
    change(url, repo, |p| {
        (p.on, p.offered, p.backlog) = (false, true, (0, 0))
    })?;
    println!("Off for {repo}: no agent is started to check notes. What was found stays.");
    Ok(())
}

/// What waits for a look.
#[derive(Clone, Copy, Deserialize)]
struct Waiting {
    /// Notes that wait for a first one.
    review: u32,
    /// Of those, the ones checked before, whose code changed since.
    again: u32,
    /// Verdicts that wait for a second one.
    verify: u32,
}

fn waiting(client: &Client, repo: &str) -> Result<Waiting> {
    let r = client.get(&format!("/v1/repos/{repo}/dreams/waiting"), &[])?;
    serde_json::from_value(r).map_err(fail)
}

/// `av checks`.
pub fn status(client: &Client, repo: &str) -> Result<()> {
    let url = client.base();
    let p = of(url, repo)?;
    let there = waiting(client, repo)?;
    if p.on {
        let used = p.limit - p.left_of_day(false, today());
        println!(
            "on for {repo}: {used} of at most {} notes today, {} in all",
            p.limit, p.total,
        );
        println!("{}", p.spent());
    } else {
        println!("off for {repo}: `av checks on` shows what it costs, and asks");
    }
    println!(
        "{} notes nobody checked, {} to check again, {} waiting for a second look",
        there.review - there.again,
        there.again,
        there.verify
    );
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
    on_this_computer(url)?;
    if !of(url, repo)?.on {
        println!("checks: off for {repo}");
        return Ok(());
    }
    let Some(_alone) = slots::take(&local::av_home().join("checks"), 1).map_err(fail)? else {
        println!("checks: already running");
        return Ok(());
    };
    loop {
        let looked = look(client, repo, false)?;
        if !look(client, repo, true)? && !looked {
            // what was asked for once is done
            return change(url, repo, |p| p.backlog = (0, 0));
        }
    }
}

/// One agent's look at up to [`BATCH`] of those that wait. `false`: none is left for today.
fn look(client: &Client, repo: &str, second: bool) -> Result<bool> {
    let url = client.base();
    let there = waiting(client, repo)?;
    let today = today();
    let (p, notes) = change(url, repo, |p| {
        let (notes, again) = match p.on {
            true => p.share(second, today, there),
            false => (0, 0),
        };
        if notes > 0 {
            p.count(second, today, notes, again);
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
            // keeps the file tools in the run's directory and leaves out the person's own
            // settings, whose allow rules would widen what a note can ask for (from 2.1.248)
            "--restricted".to_owned(),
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
        tool_limits: true,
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
    let there = waiting(client, repo).ok()?;
    let new = there.review - there.again;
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
    (offered_at(url) && !hook::in_an_agents_shell()).then(|| {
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
        p.count(false, 5, 7, 0);
        assert_eq!((p.left(false, 5), p.left(true, 5)), (3, 10));
        p.count(true, 5, 10, 0);
        assert_eq!((p.left(false, 5), p.left(true, 5)), (3, 0));
        assert_eq!((p.left(false, 6), p.left(true, 6)), (10, 10));
        p.count(false, 6, 2, 0);
        assert_eq!((p.left(false, 6), p.left(true, 6)), (8, 10));
        assert_eq!((p.total, p.untold), (9, 9));
    }

    #[test]
    fn notes_checked_before_get_half_of_a_day_at_most_and_come_after_the_new_ones() {
        let mut p = Project {
            limit: 10,
            ..Default::default()
        };
        let there = |review, again| Waiting {
            review,
            again,
            verify: 4,
        };
        assert_eq!(p.share(false, 5, there(20, 20)), (5, 5));
        assert_eq!(p.share(false, 5, there(23, 20)), (8, 5));
        assert_eq!(p.share(false, 5, there(30, 2)), (10, 0));
        p.count(false, 5, 5, 5);
        assert_eq!(p.share(false, 5, there(20, 20)), (0, 0));
        assert_eq!(p.share(false, 5, there(22, 20)), (2, 0));
        assert_eq!(p.share(true, 5, there(20, 20)), (4, 0));
        assert_eq!(p.share(false, 6, there(20, 20)), (5, 5));
    }

    #[test]
    fn a_yes_to_all_that_waits_is_over_the_days_number_and_only_once() {
        let mut p = Project {
            limit: 10,
            backlog: (15, 15),
            ..Default::default()
        };
        let there = |review| Waiting {
            review,
            again: 0,
            verify: 0,
        };
        for (waits, gets) in [(25, 10), (15, 10), (9, 5), (4, 0)] {
            let (notes, again) = p.share(false, 5, there(waits));
            assert_eq!(notes, gets, "{waits} wait");
            p.count(false, 5, notes, again);
        }
        assert_eq!((p.first, p.backlog, p.total), (10, (0, 15), 25));
        assert_eq!(p.share(false, 6, there(30)).0, 10, "a new day has its own");
        assert_eq!(p.left(false, 6), 10);
    }

    #[test]
    fn a_command_av_does_not_limit_is_said_to_have_no_limits() {
        let p = Project {
            limit: 10,
            cmd: vec!["codex".into()],
            ..Default::default()
        };
        let said = cost(&p, false);
        assert!(
            said.contains("av does not limit") && !said.contains("reads only what av"),
            "{said}"
        );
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
            "10 notes of this project, about 110,000 tokens",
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
