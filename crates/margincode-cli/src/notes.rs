//! `av notes`: a task's records as a Markdown block for its pull request, posted with `gh`
//! because the daemon is out of a CI job's reach. The block sits between two markers, one per
//! task, so posting again replaces it in place and an unchanged block is not sent.

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use crate::client::{CliError, Result};
use margincode_core::screen::HELD_TEXT;

pub const END: &str = "<!-- /margincode:notes -->";
/// Changed files whose earlier records the block looks up (`records/at`, one request each).
pub const MAX_FILES: usize = 20;
const MAX_BODY_CHARS: usize = 600;

pub fn start_marker(task_id: &str) -> String {
    format!("<!-- margincode:notes v1 task={task_id} -->")
}

/// What other tasks recorded about one changed file: the `records/at` answer for it.
pub struct FileNotes {
    pub path: String,
    /// The answer's record lines (`- rec:… kind: summary`, with `  anchors:` lines).
    pub lines: Vec<String>,
}

impl FileNotes {
    /// From `GET /v1/tasks/{id}/records/at` (`markdown`: a heading, the record lines, a footer).
    pub fn from_records_at(path: &str, answer: &Value) -> Option<FileNotes> {
        let md = answer["markdown"].as_str().unwrap_or_default();
        let lines: Vec<String> = md
            .lines()
            .filter(|l| l.starts_with("- ") || l.starts_with("  "))
            .map(str::to_owned)
            .collect();
        (!lines.is_empty()).then(|| FileNotes {
            path: path.to_owned(),
            lines,
        })
    }
}

/// Makes record text inert inside the block. Records are written by agents that read untrusted
/// content, so the text may try to break out: hidden characters are dropped
/// (`margincode_core::hidden::strip`), no HTML, entity, image, link or code span can form (`&`,
/// `<` and `>` as entities, each character escaped once; `\\`, `[`, `]`, backticks and `|`
/// escaped), it cannot close the block's comment markers, and GitHub links nothing in it: a word
/// joiner (U+2060, added after the strip) breaks `@name`, `#123` (so `owner/repo#123`), `GH-123`,
/// `www.` and `://`. GitHub matches those in the rendered text, where an HTML entity or a
/// backslash escape is already undone: so `&commat;name` or `&#x23;123` keeps its `&` escaped and
/// renders as typed. Line breaks are kept.
pub fn sanitize(text: &str) -> String {
    let text = margincode_core::hidden::strip(text);
    let mut out = String::with_capacity(text.len());
    let mut prev: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let digit_next = chars.peek().is_some_and(char::is_ascii_digit);
        if c == '.' && ends_with_any_case(&out, "www") {
            out.push(WORD_JOINER);
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '[' | ']' | '`' | '|' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
        let after_word = prev.is_some_and(|p| p.is_alphanumeric() || p == '.' || p == '_');
        let mention =
            c == '@' && !after_word && chars.peek().is_some_and(|n| n.is_ascii_alphanumeric());
        let issue = (c == '#' || (c == '-' && ends_with_any_case(&out, "gh-"))) && digit_next;
        if mention || issue || (c == ':' && chars.clone().take(2).eq(['/', '/'])) {
            out.push(WORD_JOINER);
        }
        prev = Some(c);
    }
    out
}

fn ends_with_any_case(text: &str, tail: &str) -> bool {
    text.len()
        .checked_sub(tail.len())
        .and_then(|at| text.get(at..))
        .is_some_and(|t| t.eq_ignore_ascii_case(tail))
}

/// Reads the same and keeps GitHub from linking what it splits.
const WORD_JOINER: char = '\u{2060}';

/// `text` cut to `max` characters, with `…` when it was longer.
pub(crate) fn clip(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// Most characters of a path, symbol or id shown in a code span.
const MAX_CODE_CHARS: usize = 200;

/// `text` for inside a code span: hidden characters, control characters (line breaks too) and
/// backticks, which would end the span or the line, are dropped, `<` and `>` are entities so no
/// comment marker forms, and it is cut to `MAX_CODE_CHARS`. `&` needs no escape: GitHub decodes no
/// entity in a code span and links nothing there.
pub fn code(text: &str) -> String {
    let kept: String = margincode_core::hidden::strip(text)
        .chars()
        .filter(|c| !c.is_control() && *c != '`')
        .collect();
    clip(&kept, MAX_CODE_CHARS)
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The root of a home directory, up to its user name. Windows forms (`C:\Users` and
/// `/mnt/c/Users` in any case, `/c/Users`) are group 2; Unix forms (`/home`,
/// `/var|usr|export/home`, `/Users`, macOS's data volume, WSL's `\\wsl$\DISTRO\home`) are group 3
/// and case-sensitive, so a route such as `/users/42` is not one. Separators may be doubled or JSON-escaped. The root
/// must start a path: not after a path character, `/` or `~` (`/srv/home`, `~/home`,
/// `https://home`), but after a short flag (`-I/home/...`) or `file://`.
static HOME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)(^-[a-zA-Z]|^|:/{2,}|[^a-zA-Z0-9_.~/\-]-[a-zA-Z]|[^a-zA-Z0-9_.~/\-])(?:((?i:[a-z]:[\\/]+users)|[\\/]+mnt[\\/]+[a-zA-Z][\\/]+(?i:users)|[\\/]+[a-zA-Z][\\/]+Users)|((?i:[\\/]{2,}wsl(?:\$|\.localhost))[\\/]+[^\\/\s]+[\\/]+home|\\?/(?:(?:var|usr|export)\\?/)?home|\\?/(?:System\\?/Volumes\\?/Data\\?/)?Users))[\\/]+",
    )
    .unwrap()
});

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || "._-$@+'%".contains(c)
}

/// The length of the user name at the start of `rest`. A Windows name may hold spaces, but only
/// before a capitalised word that a separator closes: `C:\Users\Ana B\x` is one name, while
/// `cd C:\Users\ana && dir` and `xcopy C:\Users\ana backup\x` are not.
fn home_name(rest: &str, windows: bool) -> usize {
    let word = |s: &str| s.find(|c: char| !is_name_char(c)).unwrap_or(s.len());
    let mut end = word(rest);
    let mut at = end;
    while windows && rest[at..].starts_with(' ') {
        let next = &rest[at + 1..];
        let w = word(next);
        if w == 0 || !next.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit()) {
            break;
        }
        at += 1 + w;
        if rest[at..].starts_with(['\\', '/']) {
            end = at;
            break;
        }
    }
    rest[..end].trim_end_matches(['.', '\'']).len()
}

/// Every home directory in `text` as `~`. By pattern rather than this machine's home, because the
/// block may hold paths from whichever machine validated.
pub(crate) fn hide_homes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for c in HOME.captures_iter(text) {
        let m = c.get(0).unwrap();
        if m.start() < last {
            continue;
        }
        let name = home_name(&text[m.end()..], c.get(2).is_some());
        if name == 0 {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        out.push_str(&c[1]);
        out.push('~');
        last = m.end() + name;
    }
    out.push_str(&text[last..]);
    out
}

/// A check's command and exit code, from its body.
fn check_run(rec: &Value) -> Option<(String, i64)> {
    if s(&rec["kind"]) != "validation" {
        return None;
    }
    let body = serde_json::from_str::<Value>(s(&rec["body"])).ok()?;
    Some((s(&body["command"]).to_owned(), body["exit_code"].as_i64()?))
}

/// The records the block shows: not superseded, and not a check that failed at an older head
/// when the same command has since passed at the task's head (a failure that was never fixed
/// stays, however the head moved).
pub fn shown<'a>(task: &Value, records: &'a [Value]) -> Vec<&'a Value> {
    let head = s(&task["task"]["head_change"]);
    let at_head = |r: &Value| !head.is_empty() && s(&r["change_id"]) == head;
    let passed: Vec<String> = records
        .iter()
        .filter(|r| at_head(r))
        .filter_map(check_run)
        .filter(|(cmd, code)| *code == 0 && !cmd.is_empty())
        .map(|(cmd, _)| cmd)
        .collect();
    records
        .iter()
        .filter(|r| r["superseded_by"].is_null())
        .filter(|r| {
            let fixed = !at_head(r)
                && !s(&r["change_id"]).is_empty()
                && check_run(r).is_some_and(|(cmd, code)| code != 0 && passed.contains(&cmd));
            !fixed
        })
        .collect()
}

pub(crate) fn one_line(text: &str) -> String {
    sanitize(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn short_id(id: &str) -> String {
    format!(
        "rec:{}",
        id.replace('-', "").chars().take(8).collect::<String>()
    )
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn anchors(rec: &Value) -> String {
    let list: Vec<String> = rec["anchors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| match a["symbol"].as_str().filter(|x| !x.is_empty()) {
            Some(sym) => format!("`{}:{}`", code(s(&a["path"])), code(sym)),
            None => format!("`{}`", code(s(&a["path"]))),
        })
        .collect();
    if list.is_empty() {
        String::new()
    } else {
        format!(" · {}", list.join(", "))
    }
}

fn body_lines(body: &str) -> Vec<String> {
    let body = body.trim();
    if body.is_empty() {
        return vec![];
    }
    let mut text: String = body.chars().take(MAX_BODY_CHARS).collect();
    if text.len() < body.len() {
        text.push_str(" …");
    }
    sanitize(&text)
        .lines()
        .map(|l| format!("  > {}", l.trim_end()).trim_end().to_owned())
        .collect()
}

/// The handoff's state (a `HandoffState` JSON body) as one line.
fn handoff_line(body: &str) -> String {
    let Ok(state) = serde_json::from_str::<Value>(body) else {
        return one_line(body);
    };
    ["done", "remaining", "broken", "questions"]
        .iter()
        .filter_map(|k| {
            let v = state[*k].as_str().unwrap_or_default().trim();
            (!v.is_empty()).then(|| format!("{k}: {}", one_line(v)))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

const SECTIONS: [(&str, &str); 6] = [
    ("decision", "Decisions"),
    ("attempt", "Dead ends"),
    ("note", "Notes"),
    ("review", "Review findings"),
    ("handoff", "Handoffs"),
    ("validation", "Checks"),
];

/// The block for one task: `task` is the `GET /v1/tasks/{id}` answer, `records` the task's
/// records (`GET /v1/tasks/{id}/records`), `files` what other tasks recorded about the files it
/// changes. Superseded records are left out. Ends with a newline.
pub fn render(task: &Value, records: &[Value], files: &[FileNotes]) -> String {
    let t = &task["task"];
    let id = s(&t["id"]);
    let live = shown(task, records);
    let mut out = vec![
        start_marker(id),
        "### Margincode: why this change".to_owned(),
        String::new(),
    ];
    let mut status = s(&t["status"]).replace('_', " ");
    if let Some(v) = task["verdict"].as_object() {
        let verdict = match v.get("verdict").and_then(Value::as_str) {
            Some("approve") => "approved",
            Some("request_changes") => "changes requested",
            _ => "reviewed",
        };
        status.push_str(&format!(
            "; {verdict} by {}",
            one_line(v.get("reviewer").and_then(Value::as_str).unwrap_or("?"))
        ));
    }
    if let Some(by) = task["merge"]["merged_by"].as_str() {
        status.push_str(&format!("; merged by {}", one_line(by)));
    }
    // held for a person (the daemon's `screen::task_text_held`): neither is published
    let held = task["text_held"] == true;
    let title = if held { HELD_TEXT } else { s(&t["title"]) };
    out.push(format!(
        "**{}** (`{}/{}`, {status}, owner {})",
        one_line(title),
        code(s(&t["repo"])),
        code(s(&t["slug"])),
        one_line(s(&t["owner_agent"]))
    ));
    let goal = stated_intent(t, records, held);
    let goal = goal.trim();
    if !goal.is_empty() && goal != title.trim() {
        out.push(String::new());
        for l in sanitize(goal).lines() {
            out.push(format!("> {l}").trim_end().to_owned());
        }
    }
    let mut ids = vec![];
    let mut any = false;
    for (kind, heading) in SECTIONS {
        let recs: Vec<&&Value> = live.iter().filter(|r| s(&r["kind"]) == kind).collect();
        if recs.is_empty() {
            continue;
        }
        out.push(String::new());
        out.push(format!("**{heading}**"));
        for r in recs {
            // a draft is av's copy of the agent's closing words: nobody recorded it
            let draft = r["draft"].as_bool().unwrap_or(false);
            any |= kind != "validation" && !draft;
            let rid = code(&short_id(s(&r["id"])));
            let text = if kind == "handoff" {
                let state = handoff_line(s(&r["body"]));
                if state.is_empty() {
                    one_line(s(&r["summary"]))
                } else {
                    state
                }
            } else if let Some((cmd, exit)) = check_run(r).filter(|(cmd, _)| !cmd.is_empty()) {
                format!("`{}` exit {exit}", code(&cmd))
            } else {
                one_line(s(&r["summary"]))
            };
            let mark = if draft {
                margincode_core::standing::DRAFT_MARK
            } else {
                ""
            };
            let mark = format!(
                "{mark}{}",
                margincode_core::standing::outside_mark_from_json(r)
            );
            out.push(format!(
                "- {text}{mark} (`{rid}`, {}){}",
                one_line(s(&r["author_agent"])),
                anchors(r)
            ));
            if !matches!(kind, "handoff" | "validation") {
                out.extend(body_lines(s(&r["body"])));
            }
            ids.push(rid);
        }
    }
    if !any {
        out.push(String::new());
        out.push("_No decisions, dead ends or notes were recorded for this task._".to_owned());
    }
    let changed = task["changed"].as_array().map_or(0, Vec::len);
    if !files.is_empty() {
        let n: usize = files
            .iter()
            .map(|f| f.lines.iter().filter(|l| l.starts_with("- ")).count())
            .sum();
        out.push(String::new());
        out.push(format!(
            "<details><summary>Recorded earlier about the changed files ({} of {changed}, {n} {})</summary>",
            files.len(),
            if n == 1 { "record" } else { "records" }
        ));
        for f in files {
            out.push(String::new());
            out.push(format!("`{}`", code(&f.path)));
            out.extend(f.lines.iter().map(|l| sanitize(l)));
        }
        out.push(String::new());
        out.push("</details>".to_owned());
    }
    out.push(String::new());
    let listed = if ids.is_empty() {
        String::new()
    } else {
        format!(" Records: {}.", ids.join(" "))
    };
    out.push(format!(
        "<sub>Written by `av notes` from the task's records.{listed} `av expand <id>` prints one in \
         full; after the merge, `av why path:line` names this task.</sub>"
    ));
    out.push(END.to_owned());
    hide_homes(&out.join("\n")) + "\n"
}

/// The daemon's merge message rule (`flow::stated_intent`): once the intent made from the goal
/// was superseded, the newest live intent; until then the goal. While the title and goal are
/// `held`, the intent made from them is not among `records` (held), so any intent there restates
/// it, and without one nothing is stated.
fn stated_intent(task: &Value, records: &[Value], held: bool) -> String {
    let intents: Vec<&Value> = records
        .iter()
        .filter(|r| s(&r["kind"]) == "intent")
        .collect();
    let restated = held
        || intents
            .first()
            .is_some_and(|r| !r["superseded_by"].is_null());
    match intents.iter().rev().find(|r| r["superseded_by"].is_null()) {
        Some(live) if restated && s(&live["body"]).trim().is_empty() => {
            s(&live["summary"]).to_owned()
        }
        Some(live) if restated => format!("{}\n\n{}", s(&live["summary"]), s(&live["body"]).trim()),
        _ if held => String::new(),
        _ => s(&task["goal"]).to_owned(),
    }
}

/// Where a block that starts with `start` and ends with `end` sits in `text`.
pub fn find_block(text: &str, start: &str, end: &str) -> Option<std::ops::Range<usize>> {
    let from = text.find(start)?;
    let to = text[from..].find(end)? + from + end.len();
    Some(from..to)
}

pub fn replace_block(text: &str, start: &str, end: &str, block: &str) -> String {
    let block = block.trim_end_matches('\n');
    match find_block(text, start, end) {
        Some(r) => format!("{}{block}{}", &text[..r.start], &text[r.end..]),
        None if text.trim().is_empty() => format!("{block}\n"),
        None => format!("{}\n\n{block}\n", text.trim_end()),
    }
}

#[derive(Debug, PartialEq)]
pub enum Posted {
    Created,
    Updated(u64),
    Unchanged(u64),
    /// No comment held the block and none was to be made.
    Skipped,
}

/// The `gh` program (`AV_GH` overrides it, e.g. in tests).
fn gh_program() -> String {
    std::env::var("AV_GH")
        .ok()
        .filter(|g| !g.trim().is_empty())
        .unwrap_or_else(|| "gh".to_owned())
}

fn gh(args: &[&str], gh_repo: Option<&str>, stdin: Option<&str>) -> Result<String> {
    let prog = gh_program();
    let mut cmd = Command::new(&prog);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(r) = gh_repo {
        cmd.env("GH_REPO", r);
    }
    cmd.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = cmd.spawn().map_err(|e| {
        CliError::Local(format!(
            "cannot run {prog} (the GitHub CLI; install it or set AV_GH): {e}"
        ))
    })?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes())
            .map_err(|e| CliError::Local(format!("{prog}: {e}")))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| CliError::Local(format!("{prog}: {e}")))?;
    if !out.status.success() {
        return Err(CliError::Local(format!(
            "{prog} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Every JSON object in `gh api --paginate` output: page arrays back to back, or one value per
/// line.
fn comments_of(output: &str) -> Vec<Value> {
    let mut out = vec![];
    for v in serde_json::Deserializer::from_str(output)
        .into_iter::<Value>()
        .map_while(std::result::Result::ok)
    {
        match v {
            Value::Array(items) => out.extend(items),
            other => out.push(other),
        }
    }
    out
}

pub fn current_pr(gh_repo: Option<&str>) -> Result<u64> {
    let out = gh(
        &["pr", "view", "--json", "number", "--jq", ".number"],
        gh_repo,
        None,
    )?;
    out.trim().parse().map_err(|_| {
        CliError::Local(format!(
            "gh pr view did not name a pull request for this branch ({:?}); pass --pr N",
            out.trim()
        ))
    })
}

/// Where a tool's block sits in a pull request's comments.
#[derive(Clone, Copy)]
pub struct Marks<'a> {
    pub start: &'a str,
    pub end: &'a str,
    /// Only a comment that begins with `start` holds the block: one that quotes it further down
    /// is a person's, and is left alone.
    pub leading: bool,
    /// Only a comment by this GitHub login holds the block (`None`: anyone's; an empty login
    /// matches no comment, so a new one is made).
    pub poster: Option<&'a str>,
}

impl Marks<'_> {
    fn held_by(&self, comment: &Value) -> bool {
        let body = s(&comment["body"]);
        self.poster
            .is_none_or(|p| !p.is_empty() && s(&comment["user"]["login"]) == p)
            && (!self.leading || body.trim_start().starts_with(self.start))
            && find_block(body, self.start, self.end).is_some()
    }
}

/// The login `gh` posts as (`gh api user`), or `None` when it cannot tell: a workflow's
/// `GITHUB_TOKEN` may not read `/user`.
pub fn gh_login(gh_repo: Option<&str>) -> Option<String> {
    let login = gh(&["api", "user", "--jq", ".login"], gh_repo, None).ok()?;
    let login = login.trim();
    (!login.is_empty()).then(|| login.to_owned())
}

/// Puts `block` (between the marks) on pull request `pr`: in the comment that already holds
/// one, else in a new comment unless `create` is false.
pub fn post(
    pr: u64,
    gh_repo: Option<&str>,
    marks: Marks,
    block: &str,
    create: bool,
) -> Result<Posted> {
    let Marks { start, end, .. } = marks;
    let listed = gh(
        &[
            "api",
            "--paginate",
            &format!("repos/{{owner}}/{{repo}}/issues/{pr}/comments"),
        ],
        gh_repo,
        None,
    )?;
    let existing = comments_of(&listed).into_iter().find(|c| marks.held_by(c));
    match existing {
        Some(c) => {
            let id = c["id"].as_u64().ok_or_else(|| {
                CliError::Local("gh api: a comment without a numeric id".to_owned())
            })?;
            let body = s(&c["body"]).replace("\r\n", "\n");
            let new = replace_block(&body, start, end, block);
            if new == body {
                return Ok(Posted::Unchanged(id));
            }
            gh(
                &[
                    "api",
                    "-X",
                    "PATCH",
                    &format!("repos/{{owner}}/{{repo}}/issues/comments/{id}"),
                    "--input",
                    "-",
                ],
                gh_repo,
                Some(&json!({ "body": new }).to_string()),
            )?;
            Ok(Posted::Updated(id))
        }
        None if !create => Ok(Posted::Skipped),
        None => {
            gh(
                &[
                    "api",
                    "-X",
                    "POST",
                    &format!("repos/{{owner}}/{{repo}}/issues/{pr}/comments"),
                    "--input",
                    "-",
                ],
                gh_repo,
                Some(&json!({ "body": block }).to_string()),
            )?;
            Ok(Posted::Created)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: &str = "3f0c2b1a-0000-4000-8000-000000000001";

    fn fixture() -> (Value, Vec<Value>, Vec<FileNotes>) {
        let task = json!({
            "task": {"id": TASK, "repo": "pantry", "slug": "atomic-save", "title": "Atomic save",
                     "goal": "Write pantry.json atomically so a crash cannot truncate it.",
                     "status": "in_review", "owner_agent": "claude"},
            "changed": ["pantry/store.py", "pantry/cli.py", "tests/test_store.py"],
            "merge": {"merged_by": null},
            "verdict": {"reviewer": "codex", "verdict": "approve"},
        });
        let rec = |id: &str, kind: &str, summary: &str, body: &str, anchors: Value| {
            json!({"id": id, "kind": kind, "summary": summary, "body": body,
                   "author_agent": "claude", "anchors": anchors, "superseded_by": null})
        };
        let records = vec![
            rec(
                "a1000000-0000-4000-8000-000000000000",
                "intent",
                "Atomic save",
                "",
                json!([]),
            ),
            rec(
                "b2000000-0000-4000-8000-000000000000",
                "decision",
                "Write to a temp file in the same dir, then os.replace",
                "os.replace is atomic on POSIX and Windows\nwhen both paths are on one volume.",
                json!([{"path": "pantry/store.py", "symbol": "save"}]),
            ),
            rec(
                "c3000000-0000-4000-8000-000000000000",
                "attempt",
                "tried os.rename; fails on Windows if the target exists",
                "",
                json!([{"path": "pantry/store.py", "symbol": null}]),
            ),
            {
                let mut old = rec(
                    "d4000000-0000-4000-8000-000000000000",
                    "note",
                    "superseded: fsync is not needed",
                    "",
                    json!([]),
                );
                old["superseded_by"] = json!("e5000000-0000-4000-8000-000000000000");
                old
            },
            rec(
                "e5000000-0000-4000-8000-000000000000",
                "note",
                "fsync the temp file before replace; ask @alice about NFS <!-- x -->",
                "",
                json!([]),
            ),
            {
                let mut r = rec(
                    "f6000000-0000-4000-8000-000000000000",
                    "review",
                    "missing a test for a crash between write and replace",
                    "",
                    json!([{"path": "tests/test_store.py", "symbol": null}]),
                );
                r["author_agent"] = json!("codex");
                r
            },
            rec(
                "a7000000-0000-4000-8000-000000000000",
                "validation",
                "`pytest -q` exit 0",
                "",
                json!([]),
            ),
        ];
        let files = vec![FileNotes {
            path: "pantry/store.py".into(),
            lines: vec![
                "- rec:99990000 decision: load() returns {} for a missing file".into(),
                "  anchors: pantry/store.py:load".into(),
            ],
        }];
        (task, records, files)
    }

    #[test]
    fn render_matches_the_golden_file() {
        let (task, records, files) = fixture();
        let got = render(&task, &records, &files);
        let want = include_str!("../tests/golden/notes.md").replace("\r\n", "\n");
        if got != want {
            let _ = std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/notes.md.actual"),
                &got,
            );
        }
        assert_eq!(got, want, "see tests/golden/notes.md.actual");
    }

    #[test]
    fn a_restated_intent_is_the_goal_quoted() {
        let (task, mut records, files) = fixture();
        records[0]["superseded_by"] = json!("b8000000-0000-4000-8000-000000000000");
        records.push(json!({"id": "b8000000-0000-4000-8000-000000000000", "kind": "intent",
            "summary": "Atomic save through a temp file", "body": "The lock file was the first design.",
            "author_agent": "claude", "anchors": [], "superseded_by": null}));
        let got = render(&task, &records, &files);
        assert!(
            got.contains(
                "> Atomic save through a temp file\n>\n> The lock file was the first design.\n"
            ),
            "{got}"
        );
        assert!(!got.contains("crash cannot truncate"), "{got}");
    }

    #[test]
    fn a_title_and_goal_held_for_a_person_are_not_published() {
        let (mut task, mut records, files) = fixture();
        task["text_held"] = json!(true);
        // the held intent is not among the records an agent reads
        records.remove(0);
        let got = render(&task, &records, &files);
        assert!(got.contains("**(held for a person)**"), "{got}");
        assert!(!got.contains("Atomic save"), "{got}");
        assert!(!got.contains("crash cannot truncate"), "{got}");
        records.push(
            json!({"id": "b8000000-0000-4000-8000-000000000000", "kind": "intent",
            "summary": "Atomic save through a temp file", "body": "",
            "author_agent": "claude", "anchors": [], "superseded_by": null}),
        );
        let got = render(&task, &records, &files);
        assert!(got.contains("> Atomic save through a temp file\n"), "{got}");
        assert!(!got.contains("crash cannot truncate"), "{got}");
    }

    #[test]
    fn home_directories_are_not_published() {
        for (text, want) in [
            (
                "cd /home/zoltan/src && cargo test",
                "cd ~/src && cargo test",
            ),
            (
                "PATH=/usr/bin:/home/zoltan/.cargo/bin",
                "PATH=/usr/bin:~/.cargo/bin",
            ),
            ("PATH=/home/zoltan:/usr/bin", "PATH=~:/usr/bin"),
            ("-v /home/zoltan:/work", "-v ~:/work"),
            ("gcc -I/home/zoltan/inc x.c", "gcc -I~/inc x.c"),
            (
                "cat x >/home/zoltan/out 2>/Users/zoltan/err",
                "cat x >~/out 2>~/err",
            ),
            (
                "file:///home/zoltan/x and [/home/zoltan/a]",
                "file://~/x and [~/a]",
            ),
            ("**/home/zoltan/a** {/home/zoltan,/x}", "**~/a** {~,/x}"),
            ("/var/home/zoltan/x", "~/x"),
            ("see /home/zoltan. Next", "see ~. Next"),
            ("`/home/zoltan`, \"/Users/zoltan/z\"", "`~`, \"~/z\""),
            (
                r"logs in C:\Users\Zoltan Q\proj\out.txt",
                r"logs in ~\proj\out.txt",
            ),
            (r"cd C:\Users\zoltan && dir D:\proj", r"cd ~ && dir D:\proj"),
            (r"xcopy C:\Users\zoltan D:\backup\x", r"xcopy ~ D:\backup\x"),
            (r"c:\users\zoltan\x and C:\USERS\zoltan\y", r"~\x and ~\y"),
            (r"\\?\C:\Users\zoltan\x", r"\\?\~\x"),
            (
                r#""C:\\Users\\zoltan\\x" \/home\/zoltan\/x"#,
                r#""~\\x" ~\/x"#,
            ),
            (
                "C:/Users/zoltan/x /c/Users/zoltan/y /mnt/c/Users/zoltan/z",
                "~/x ~/y ~/z",
            ),
            ("file:///C:/Users/zoltan/x", "file:///~/x"),
            (
                "https://example.com/home/page/ /srv/home/x/ ./home/x",
                "https://example.com/home/page/ /srv/home/x/ ./home/x",
            ),
            (
                "already ~/x and /home/ alone",
                "already ~/x and /home/ alone",
            ),
            (
                "GET /users/42 ~/home/foo cd ~/Users/x https://home/dash release-a/home/x",
                "GET /users/42 ~/home/foo cd ~/Users/x https://home/dash release-a/home/x",
            ),
            (
                r"\\wsl$\Ubuntu\home\zoltan\x \\wsl.localhost\Debian\home\zoltan\y",
                r"~\x ~\y",
            ),
            (
                "/usr/home/zoltan/x /export/home/zoltan/y /System/Volumes/Data/Users/zoltan/z",
                "~/x ~/y ~/z",
            ),
            (
                "/Users/O'Zoltan/x '/home/zoltan' file:///C:/Users/Zoltan%20Q/x",
                "~/x '~' file:///~/x",
            ),
            (r"xcopy C:\Users\zoltan backup\x", r"xcopy ~ backup\x"),
            (
                "RUSTFLAGS=\"-L/home/zoltan/lib\" CFLAGS='-I/home/zoltan/inc'",
                "RUSTFLAGS=\"-L~/lib\" CFLAGS='-I~/inc'",
            ),
            ("-I/home/zoltan/x", "-I~/x"),
            ("/mnt/c/users/zoltan/x /c/users/list", "~/x /c/users/list"),
        ] {
            assert_eq!(hide_homes(text), want, "{text}");
        }
        let (task, mut records, files) = fixture();
        records.push(
            json!({"id": "b9000000-0000-4000-8000-000000000000", "kind": "validation",
            "summary": "`cd /home/zoltan/src && cargo test` exit 0", "body": "",
            "author_agent": "claude", "anchors": [], "superseded_by": null}),
        );
        let got = render(&task, &records, &files);
        assert!(
            !got.contains("zoltan") && got.contains("\\`cd ~/src &amp;&amp; cargo test\\` exit 0"),
            "{got}"
        );
    }

    #[test]
    fn failed_checks_at_older_heads_are_left_out() {
        let (mut task, mut records, files) = fixture();
        task["task"]["head_change"] = json!("h2");
        let check = |n: u8, cmd: &str, code: i64, head: &str| {
            json!({"id": format!("c{n}000000-0000-4000-8000-000000000000"), "kind": "validation",
                   "summary": format!("`{cmd}` exit {code}"),
                   "body": json!({"command": cmd, "exit_code": code, "head_change": head}).to_string(),
                   "change_id": head, "author_agent": "claude", "anchors": [], "superseded_by": null})
        };
        records.extend([
            check(1, "fixed", 1, "h1"),
            check(2, "never-rerun", 1, "h1"),
            check(3, "old-pass", 0, "h1"),
            check(4, "head-fail", 2, "h2"),
            check(5, "fixed", 0, "h2"),
        ]);
        let got = render(&task, &records, &files);
        assert!(
            !got.contains("`fixed` exit 1") && !got.contains("rec:c1000000"),
            "{got}"
        );
        for kept in [
            "`never-rerun` exit 1",
            "`old-pass` exit 0",
            "`head-fail` exit 2",
            "`fixed` exit 0",
        ] {
            assert!(got.contains(kept), "{kept} not in {got}");
        }
        let ids: Vec<&str> = shown(&task, &records).iter().map(|r| s(&r["id"])).collect();
        assert!(
            !ids.contains(&"c1000000-0000-4000-8000-000000000000"),
            "{ids:?}"
        );
        records.retain(|r| s(&r["id"]) != "c5000000-0000-4000-8000-000000000000");
        let got = render(&task, &records, &files);
        assert!(
            got.contains("`fixed` exit 1"),
            "the command has not passed at the head, so its failure stays: {got}"
        );
    }

    #[test]
    fn render_without_records_says_so_and_still_closes_the_block() {
        let (task, _, _) = fixture();
        let md = render(&task, &[], &[]);
        assert!(md.starts_with(&start_marker(TASK)), "{md}");
        assert!(md.trim_end().ends_with(END), "{md}");
        assert!(md.contains("No decisions, dead ends or notes"), "{md}");
    }

    #[test]
    fn a_draft_is_marked_and_alone_is_no_recorded_note() {
        let (task, _, _) = fixture();
        let draft = json!({"id": "b9000000-0000-4000-8000-000000000000", "kind": "note",
                           "summary": "made save atomic", "body": "", "author_agent": "claude",
                           "anchors": [], "superseded_by": null, "draft": true});
        let md = render(&task, &[draft], &[]);
        assert!(
            md.contains("- made save atomic (draft, unchecked) ("),
            "{md}"
        );
        assert!(md.contains("No decisions, dead ends or notes"), "{md}");
    }

    /// The task's own records, read by the person reviewing the pull request: one written after
    /// outside content says so; unknown (`null`) and none seen (`[]`) say nothing.
    #[test]
    fn a_record_written_after_outside_content_is_marked() {
        let (task, _, _) = fixture();
        let rec = |id: &str, summary: &str, outside: Value| {
            json!({"id": id, "kind": "decision", "summary": summary, "body": "",
                   "author_agent": "claude", "anchors": [], "superseded_by": null,
                   "outside": outside})
        };
        let md = render(
            &task,
            &[
                rec(
                    "c1000000-0000-4000-8000-000000000000",
                    "read the docs",
                    json!(["web"]),
                ),
                rec(
                    "c2000000-0000-4000-8000-000000000000",
                    "unknown",
                    Value::Null,
                ),
                rec(
                    "c3000000-0000-4000-8000-000000000000",
                    "none seen",
                    json!([]),
                ),
            ],
            &[],
        );
        assert!(
            md.contains("- read the docs (after outside content) ("),
            "{md}"
        );
        assert!(md.contains("- unknown (`"), "{md}");
        assert!(md.contains("- none seen (`"), "{md}");
    }

    #[test]
    fn hostile_record_text_stays_text() {
        let (task, mut records, mut files) = fixture();
        records.push(
            json!({"id": "b9000000-0000-4000-8000-000000000000", "kind": "note",
            "summary": "![x](https://e.vil/p.png) <img src=x> [a](b) `c`",
            "body": "<details>\n[y](z)", "author_agent": "<b>eve</b>",
            "anchors": [{"path": "a`b\n<!-- /margincode:notes -->", "symbol": "s`<i>"}],
            "superseded_by": null}),
        );
        files[0].path = "p`\n-->".into();
        files[0]
            .lines
            .push("- rec:1 note: ![i](http://x) <script>".into());
        let got = render(&task, &records, &files);
        assert_eq!(got.matches(END).count(), 1, "{got}");
        assert!(got.trim_end().ends_with(END), "{got}");
        let inner = got.trim_end().trim_end_matches(END);
        let inner = inner
            .replace("<details><summary>", "")
            .replace("</summary>", "")
            .replace("</details>", "")
            .replace("<sub>", "")
            .replace("</sub>", "")
            .replace("`av expand <id>`", "");
        let inner = &inner[inner.find('\n').unwrap()..];
        assert!(!inner.contains('<'), "{got}");
        assert!(!inner.replace("\\]", "").contains("]("), "{got}");
    }

    #[test]
    fn sanitize_keeps_markers_closed_and_mentions_quiet() {
        let s = sanitize("a --> b <!-- c @bob mail me@x.org @");
        assert!(!s.contains("-->") && !s.contains("<!--"), "{s}");
        assert!(s.contains("@\u{2060}bob"), "{s}");
        assert!(s.contains("me@x.org"), "an address is not a mention: {s}");
        assert!(s.ends_with('@'), "{s}");
    }

    #[test]
    fn sanitize_breaks_references_and_drops_hidden_characters() {
        let wj = '\u{2060}';
        let s = sanitize("see #123, GH-45, gh-6, o/r#7, www.e.com, WWW.x.org; C# #x a-1");
        for want in [
            format!("#{wj}123"),
            format!("GH-{wj}45"),
            format!("gh-{wj}6"),
            format!("o/r#{wj}7"),
            format!("www{wj}.e.com"),
            format!("WWW{wj}.x.org"),
        ] {
            assert!(s.contains(&want), "{want:?} in {s:?}");
        }
        assert!(s.contains("C# #x a-1"), "{s:?}");
        assert_eq!(
            sanitize("a\u{202E}b\u{200B}c\u{2066}d\u{E0041}e"),
            "abcde",
            "hidden characters go before the escaping adds its joiners"
        );
        assert_eq!(code("p\u{202E}a\u{200B}th"), "path");
        let long = "x".repeat(300);
        assert_eq!(clip(&long, 64), format!("{}…", "x".repeat(64)));
        assert_eq!(clip("short", 64), "short");
    }

    #[test]
    fn sanitize_escapes_ampersands_so_no_entity_forms_a_reference() {
        let wj = '\u{2060}';
        assert_eq!(sanitize("&commat;name"), "&amp;commat;name");
        assert_eq!(sanitize("&#x23;123"), "&amp;#x23;123");
        assert_eq!(sanitize("&#35;123"), format!("&amp;#{wj}35;123"));
        assert_eq!(sanitize("&#64;name"), format!("&amp;#{wj}64;name"));
        assert_eq!(sanitize("a & b"), "a &amp; b");
        assert_eq!(
            sanitize("<&>"),
            "&lt;&amp;&gt;",
            "each character escaped once"
        );
    }

    #[test]
    fn replacing_a_block_is_idempotent_and_leaves_the_rest() {
        let (task, records, files) = fixture();
        let block = render(&task, &records, &files);
        let other = "<!-- margincode:notes v1 task=other -->\nold\n<!-- /margincode:notes -->";
        let text = format!("Intro by a human.\n\n{other}\n");
        let marks = (start_marker(TASK), END);
        let replace = |text: &str, block: &str| replace_block(text, &marks.0, marks.1, block);
        let once = replace(&text, &block);
        assert!(once.starts_with("Intro by a human.") && once.contains(other));
        assert_eq!(replace(&once, &block), once, "same block, same text");
        let newer = block.replace("Atomic save**", "Atomic save v2**");
        let twice = replace(&once, &newer);
        assert_eq!(twice.matches(&start_marker(TASK)).count(), 1, "{twice}");
        assert!(twice.contains("Atomic save v2") && twice.contains(other));
        assert_eq!(replace("", &block), block);
    }

    #[test]
    fn comments_are_read_from_paginated_and_line_output() {
        let pages = r#"[{"id":1,"body":"a"}][{"id":2,"body":"b"}]"#;
        assert_eq!(comments_of(pages).len(), 2);
        assert_eq!(comments_of("{\"id\":1}\n{\"id\":2}\n").len(), 2);
        assert!(comments_of("").is_empty());
    }

    #[test]
    fn records_at_answer_keeps_only_record_lines() {
        let answer = json!({"markdown": "**av: recorded about `a.py`** (by other tasks)\n- rec:1 note: x\n  anchors: a.py\nFull text: `av expand <id>`.", "records": ["rec:1"]});
        let f = FileNotes::from_records_at("a.py", &answer).unwrap();
        assert_eq!(f.lines, vec!["- rec:1 note: x", "  anchors: a.py"]);
        assert!(FileNotes::from_records_at("a.py", &json!({"markdown": ""})).is_none());
    }
}
