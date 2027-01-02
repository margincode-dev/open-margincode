//! `av watch`: start an agent CLI only when there is work for it (Plan 9). It asks the daemon
//! what `next` would give the agent (a dry run: nothing is taken) every `--every` seconds, and
//! when something fits, runs the given command with `AV_AGENT` and `AV_URL` set and waits for it.
//! The command is expected to take the work itself (`start_task` with no arguments, or
//! `av next`). This runs on the user's machine; the daemon still never starts a process.
//! Without a command it takes the task itself and starts the person's own tool on it (`ready.rs`).
//!
//! The command also gets `AV_HOOK_WAIT_SECS=0` unless this process has the variable set: the
//! watch is the loop that waits for work, so the Stop hook of the agent it started does not also
//! wait (up to 600 s, holding the slot) and carry the session into another task (T2).
//!
//! `--max-agents N` caps the agents running at once on this host, across every watch that shares
//! `$AV_HOME`: an agent runs only while its watch holds one of N slots
//! (`margincode_agentrun::slots`, shared with anything else that starts agents on the host).
//!
//! `--dream D` runs a review dream of `--repo` when one is due (`dream::run_if_due`), before the
//! look for work and inside the slot the watch holds, with the same command: the command tells
//! the two apart by `AV_DREAM`. One try every `D` per watch, whatever came of it, so a command
//! that fails a dream is not started again against the same limit.
//!
//! On Unix the command runs in a process group of its own, as `av dream`'s agent does: a signal
//! to `av` while it runs kills that group and ends the watch (`dream::interrupt`). Outside the
//! terminal's foreground group, a command that reads the terminal is stopped, so the command is
//! expected to be headless.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::client::{CliError, Client, Result};
use crate::dream::{self, Dream, IfDue};
use crate::ready::Ready;
use margincode_agentrun::slots;

const MAX_BACKOFF: Duration = Duration::from_secs(300);
/// How often a busy watch looks at the latest: the daemon forgets who looks after 90 s
/// (`AppState::looking`).
const STILL_HERE: Duration = Duration::from_secs(45);
/// The watch already waits for work, so a watched command's Stop hook (`hook::stop`) must not.
const HOOK_WAIT: &str = "AV_HOOK_WAIT_SECS";

pub struct Watch<'a> {
    pub agent: &'a str,
    pub url: &'a str,
    pub repo: Option<&'a str>,
    pub every: Duration,
    pub max_runs: Option<u32>,
    pub once: bool,
    pub max_agents: Option<u32>,
    /// `--dream`: how old the repository's last review may get.
    pub dream: Option<Duration>,
    pub slots_dir: PathBuf,
    pub dreams_dir: PathBuf,
    pub work: &'a Work<'a>,
}

/// What a watch does about work that fits.
pub enum Work<'a> {
    /// Runs this, which takes it.
    Command(&'a [String]),
    /// Takes it and has the person's tool do it.
    Tasks(Ready),
}

impl Work<'_> {
    pub fn agent<'a>(&'a self, asked: &'a str) -> &'a str {
        match self {
            Work::Command(_) => asked,
            Work::Tasks(ready) => &ready.agent,
        }
    }
}

/// The due review dream, with `av dream`'s defaults. `None`: none was due. The watch holds the
/// slot, so the dream takes none.
fn dream_if_due(
    client: &Client,
    w: &Watch,
    cmd: &[String],
    period: Duration,
) -> Result<Option<bool>> {
    let d = Dream {
        agent: w.agent,
        url: w.url,
        repo: w.repo.unwrap_or_default(),
        verify: false,
        area: None,
        limit: None,
        fix_rounds: 1,
        timeout: Duration::from_secs(1800),
        max_agents: None,
        budget_usd: None,
        model: None,
        effort: None,
        promote: false,
        conflicts: false,
        fresh: false,
        without: &[],
        printed: None,
        also_read: &[],
        tool_limits: dream::tool_limits_on(),
        slots_dir: w.slots_dir.clone(),
        dreams_dir: w.dreams_dir.clone(),
        cmd,
    };
    Ok(match dream::run_if_due(client, &d, period)? {
        IfDue::NotDue(_) => None,
        IfDue::Ran(ok) => Some(ok),
    })
}

/// What fits now. In the background: a watch neither wakes a hosted daemon that sleeps nor keeps
/// it awake. One that sleeps has no work, as adding a task wakes it.
fn peek(client: &Client, w: &Watch, skip: &[String]) -> Result<Option<Value>> {
    let mut look = json!({"agent": w.agent, "session": "av-watch", "repo": w.repo,
                          "skip_tasks": skip, "dry_run": true});
    if let Work::Tasks(ready) = w.work {
        ready.asks(&mut look);
    }
    match client.in_background().post("/v1/backlog/next", &look) {
        Ok(r) => {
            if let Work::Tasks(ready) = w.work {
                ready.heard(client, &r)?;
            }
            Ok(Some(r["would"].clone()).filter(|v| !v.is_null()))
        }
        Err(CliError::Api { body, .. }) if body["asleep"] == true => Ok(None),
        Err(e) => Err(e),
    }
}

/// Goes on looking while `run` does a task, so that whoever adds the next one is told that this
/// watch takes it.
fn while_busy<T>(client: &Client, w: &Watch, skip: &[String], run: impl FnOnce() -> T) -> T {
    let (done, wait) = mpsc::channel::<()>();
    let looks = client.in_background();
    let every = w.every.min(STILL_HERE);
    std::thread::scope(|s| {
        s.spawn(move || {
            while wait.recv_timeout(every) == Err(RecvTimeoutError::Timeout) {
                let _ = peek(&looks, w, skip);
            }
        });
        let ran = run();
        drop(done);
        ran
    })
}

/// Runs the command and waits for it. `Ok(false)`: it failed. `Err` when a signal came while it
/// ran; its process group is ended by then.
#[cfg(unix)]
fn run_command(command: Command, shown: &str) -> Result<bool> {
    use crate::dream::{interrupt, interrupted};
    let caught = interrupt::catch();
    let waited = margincode_agentrun::process::run_until(command, Duration::MAX, &interrupt::STOP);
    drop(caught);
    match waited {
        Ok(w) if w.stopped => Err(CliError::Local(format!(
            "interrupted; {shown} and its processes were ended"
        ))),
        _ if interrupted() => Err(CliError::Local(
            "interrupted; no further run was started".into(),
        )),
        Ok(w) if w.exit == Some(0) => Ok(true),
        Ok(w) => {
            match w.exit {
                Some(code) => eprintln!("watch: {shown} failed (exit {code})"),
                None => eprintln!("watch: {shown} failed (ended by a signal)"),
            }
            Ok(false)
        }
        Err(e) => {
            eprintln!("watch: {shown} failed to start ({e})");
            Ok(false)
        }
    }
}

#[cfg(not(unix))]
fn run_command(mut command: Command, shown: &str) -> Result<bool> {
    match command.status() {
        Ok(s) if s.success() => Ok(true),
        Ok(s) => {
            eprintln!("watch: {shown} failed ({s})");
            Ok(false)
        }
        Err(e) => {
            eprintln!("watch: {shown} failed to start ({e})");
            Ok(false)
        }
    }
}

/// One of the host's agent slots, when there is a limit. False: none is free now, which is said once.
fn take_slot(w: &Watch, slot: &mut Option<std::fs::File>, said_full: &mut bool) -> Result<bool> {
    let Some(n) = w.max_agents else {
        return Ok(true);
    };
    *slot = slots::take(&w.slots_dir, n)
        .map_err(|e| CliError::Local(format!("agent slots in {}: {e}", w.slots_dir.display())))?;
    if slot.is_some() {
        *said_full = false;
        return Ok(true);
    }
    let full = format!("watch: all {n} agent slots on this host are in use");
    if w.once {
        println!("{full}");
    } else if !*said_full {
        println!("{full}; waiting");
        *said_full = true;
    }
    Ok(false)
}

pub fn run(client: &Client, w: &Watch) -> Result<()> {
    // tasks its tool gave up on: it is not handed them again
    let mut skip: Vec<String> = Vec::new();
    // tasks in a row that a tool ended with an error and left undone
    let mut failed = 0u32;
    let mut runs = 0u32;
    let mut pause = w.every;
    let mut said_full = false;
    let mut dream_tried: Option<Instant> = None;
    loop {
        // a slot first: while the host is full there is nothing to ask the daemon. A watch that
        // takes the tasks itself looks before it, so that people see it is there
        let looks_first = matches!(w.work, Work::Tasks(_));
        let mut slot = None;
        if !looks_first && !take_slot(w, &mut slot, &mut said_full)? {
            if w.once {
                return Ok(());
            }
            std::thread::sleep(w.every);
            continue;
        }
        if let Some(period) = w.dream
            && let Work::Command(cmd) = w.work
            && dream_tried.is_none_or(|t| t.elapsed() >= period)
        {
            let ran = match dream_if_due(client, w, cmd, period) {
                Ok(ran) => ran,
                Err(e) if dream::interrupted() || w.once => return Err(e),
                // out of reach: the look for work below says so and waits
                Err(CliError::Unreachable { .. }) => None,
                Err(e) => {
                    eprintln!("watch: dream: {e}");
                    Some(false)
                }
            };
            if let Some(ok) = ran {
                dream_tried = Some(Instant::now());
                if !ok {
                    eprintln!(
                        "watch: the dream failed; the next try is in {}",
                        dream::span(period)
                    );
                }
                drop(slot);
                runs += 1;
                if w.once || w.max_runs.is_some_and(|m| runs >= m) {
                    return Ok(());
                }
                std::thread::sleep(w.every);
                continue;
            }
        }
        let would = match peek(client, w, &skip) {
            Ok(v) => v,
            Err(e) if w.once => return Err(e),
            Err(e) => {
                drop(slot);
                pause = (pause * 2).min(MAX_BACKOFF);
                eprintln!("watch: {e}; looking again in {}s", pause.as_secs());
                std::thread::sleep(pause);
                continue;
            }
        };
        let Some(work) = would else {
            drop(slot); // nothing to run: free the slot while waiting
            if w.once {
                println!("watch: nothing for {} now", w.agent);
                return Ok(());
            }
            std::thread::sleep(w.every);
            continue;
        };
        if looks_first && !take_slot(w, &mut slot, &mut said_full)? {
            if w.once {
                return Ok(());
            }
            std::thread::sleep(w.every);
            continue;
        }
        let mut given = None;
        let (mut command, shown) = match w.work {
            Work::Command(cmd) => {
                let shown = cmd.join(" ");
                println!(
                    "watch: {} {}/{} -> running {shown}",
                    work["from"].as_str().unwrap_or_default(),
                    work["repo"].as_str().unwrap_or_default(),
                    work["title"].as_str().unwrap_or_default()
                );
                let mut command = Command::new(&cmd[0]);
                command.args(&cmd[1..]);
                (command, shown)
            }
            Work::Tasks(ready) => match ready.take(client, &skip) {
                Ok(Some(task)) => {
                    let command = ready.command(&task)?;
                    given = Some((ready, task));
                    (command, ready.tool_name().to_owned())
                }
                Ok(None) => {
                    drop(slot); // another agent was faster
                    if w.once {
                        println!("watch: nothing for {} now", w.agent);
                        return Ok(());
                    }
                    std::thread::sleep(w.every);
                    continue;
                }
                Err(e) if w.once => return Err(e),
                Err(e) => {
                    drop(slot);
                    pause = (pause * 2).min(MAX_BACKOFF);
                    eprintln!("watch: {e}; looking again in {}s", pause.as_secs());
                    std::thread::sleep(pause);
                    continue;
                }
            },
        };
        command.env("AV_AGENT", w.agent).env("AV_URL", w.url);
        if std::env::var_os(HOOK_WAIT).is_none() {
            command.env(HOOK_WAIT, "0");
        }
        let last = w.once || w.max_runs.is_some_and(|m| runs + 1 >= m);
        let ran = if last {
            run_command(command, &shown)
        } else {
            while_busy(client, w, &skip, || run_command(command, &shown))
        };
        if let (Err(_), Some((ready, task))) = (&ran, &given) {
            ready.kept(task);
        }
        let mut ok = ran?;
        if let Some((ready, task)) = given {
            let done = ready.after(client, &task);
            if !done {
                skip.push(task.id);
            }
            failed = if done || ok { 0 } else { failed + 1 };
            if failed == 2 {
                // signed out, or its plan's limit reached: it would take every task and do none
                return Err(CliError::Local(format!(
                    "{0} ended with an error on two tasks in a row, so av watch stops here and \
                     leaves the other tasks alone. See what {0} says, then start `av watch` again",
                    ready.tool_name()
                )));
            }
            ok &= done;
        }
        drop(slot); // the agent is done: another watch may start one
        runs += 1;
        if w.once || w.max_runs.is_some_and(|m| runs >= m) {
            return Ok(());
        }
        // after a failure wait longer each time, so a broken command does not spin
        pause = if ok {
            w.every
        } else {
            (pause * 2).min(MAX_BACKOFF)
        };
        std::thread::sleep(pause);
    }
}
