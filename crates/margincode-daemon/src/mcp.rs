//! MCP server (Plan 3 Task 8): JSON-RPC 2.0 over streamable HTTP at `/mcp`, answering every
//! request with plain JSON (no SSE stream). Only what agents need is implemented: `initialize`,
//! `ping`, `tools/list`, `tools/call` and notifications. Each tool is an in-process request to the
//! daemon's own `/v1` routes, so it behaves exactly like the HTTP API and the CLI.
//!
//! The MCP session is the ledger session (each connection dedups its own packs) and remembers the
//! task the agent started or claimed, with the claim generation its writes carry. The agent name is
//! the `X-Av-Agent` header of `initialize`, else the client's `clientInfo.name`; the guard is asked
//! whether the caller may act as it (`Guarded::ActAs`). The caller is found for each `POST /mcp`
//! on its own (`auth::resolve_caller`), and a session answers only the caller that opened it: to
//! another it is not there.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use crate::AppState;
use crate::ext::ToolAnnotations;

const PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const SESSION_HEADER: &str = "mcp-session-id";
/// Largest request axum accepts on `/mcp`; the real limits below answer with JSON-RPC errors.
pub(crate) const MAX_REQUEST_BYTES: usize = 8 << 20;
const MAX_ARGUMENTS_BYTES: usize = 1 << 20;
const MAX_TEXT_BYTES: usize = 64 << 10;
const SESSION_IDLE: Duration = Duration::from_secs(24 * 3600);

const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const PARSE_ERROR: i64 = -32700;
const INTERNAL_ERROR: i64 = -32603;
/// The code the MCP SDKs give for an unknown session; clients look for it (and for the words
/// "Session not found") before they initialize again by themselves.
const SESSION_NOT_FOUND: i64 = -32001;

#[derive(Clone)]
pub(crate) struct McpSession {
    /// Who opened it (`CallerResolver`); its id alone lets no other caller in.
    caller: Option<crate::ext::Caller>,
    agent: String,
    /// The agent named itself (`X-Av-Agent`), not only its client: workspaces it is handed name it as owner.
    named: bool,
    /// The client's own name (`clientInfo.name`): the session's tool in `agent_sessions`.
    client: Option<String>,
    /// The protocol revision `initialize` agreed on: `tools/list` gives only the fields it defines.
    protocol: &'static str,
    /// The tasks this session started, claimed or resumed, oldest first, each with the claim
    /// generation it writes under. Usually one at a time; an agent CLI's subagents share their
    /// parent's session (checked with Claude Code), so a team can hold several.
    tasks: Vec<(String, Option<i64>)>,
    starts: Vec<StartCall>,
    last_used: Instant,
}

/// A `start_task` call of a session (F10). Claude Code (2.1.325) gives up on a slow call: it
/// resets the call's socket 60 s after it sent it, sends `notifications/cancelled` only when its
/// `MCP_TOOL_TIMEOUT` is shorter than that (none at the default 60 s), and retries about 1 s
/// later in the same session. The start goes on, and its answer goes to the retry instead of
/// being lost; the retry makes no second task.
#[derive(Clone)]
struct StartCall {
    request: String,
    asked: Value,
    cancelled: bool,
    /// `None` while it runs; then `Some` of the task it gave, or `Some(None)` for none.
    done: tokio::sync::watch::Receiver<Option<Option<Done>>>,
    stop: tokio::task::AbortHandle,
    /// Where its `next` call is: only a start still waiting for work may be stopped.
    phase: crate::routing_api::NextPhase,
}

#[derive(Clone)]
struct Done {
    text: String,
    task: String,
    generation: Option<i64>,
}

const SESSION_STARTS: usize = 8;

/// How many tasks a session remembers; older ones need `task_id`.
const SESSION_TASKS: usize = 32;

pub(crate) fn community_tool_names() -> Vec<String> {
    tools()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str().map(str::to_owned))
        .collect()
}

fn listed_tools(st: &AppState, protocol: &str) -> Value {
    let mut all = tools();
    if let Some(list) = all.as_array_mut() {
        list.extend(st.mcp_tools.iter().map(|t| t.definition()));
        for tool in list.iter_mut().filter_map(Value::as_object_mut) {
            match protocol {
                "2024-11-05" => {
                    tool.remove("title");
                    tool.remove("annotations");
                }
                "2025-03-26" => {
                    tool.remove("title");
                }
                _ => {}
            }
        }
    }
    all
}

pub(crate) type Sessions = Arc<Mutex<HashMap<String, McpSession>>>;

const INSTRUCTIONS: &str = "Margincode (av): context-first version control. `start_task` (or \
`claim_task`), work in the workspace it names, `record` decisions and dead ends when they happen \
(kind=attempt with why, right after an approach fails), then `submit` with any last records inline; \
submit checkpoints for you. `get_context` gives more context on demand. Call `checkpoint` only to \
refresh `get_context` mid-task. Workspace edits are snapshotted into commits, so `git status` shows \
nothing. `start_task` with no title or goal gives your next job; to review: `review_task`, run its \
tests in its workspace, `validate`, `post_review`, then `merge` if approved.";

fn tools() -> Value {
    let task_id = json!({"type": "string", "description": "Task id (default: this session's or your agent's open task)."});
    let repo = json!({"type": "string", "description": "Default: the task's repo."});
    let at =
        json!({"type": "string", "description": "main (default), task:<slug> or a commit id."});
    let checkout = json!({"type": "boolean"});
    let memory =
        json!({"type": "string", "description": "This repo's open task, else its memory."});
    let anchors = json!({"type": "array", "description": "Code the record is about.", "items": {
        "type": "object", "required": ["path"],
        "properties": {"path": {"type": "string"}, "symbol": {"type": "string"}}}});
    // Fields are described once under `record`: every byte of this list is sent on every turn.
    let record_item = json!({"type": "object", "required": ["kind", "summary"], "properties": {
        "kind": {"type": "string", "enum": ["intent", "decision", "attempt", "note"]},
        "summary": {"type": "string"}, "body": {"type": "string"}, "anchors": anchors,
        "receipt": {"type": "string"}, "supersedes": {"type": "string"}}});
    let mut list = json!([
        {"name": "start_task", "description": "Start a task: creates its isolated workspace and returns the workspace path and a first context pack. Omit title and goal for your next job: a review or merge of others' work, a handoff, else a backlog task that fits you. wait: seconds to wait for one.",
         "inputSchema": {"type": "object", "properties": {
            "repo": {"type": "string"}, "title": {"type": "string"}, "goal": {"type": "string"},
            "budget": {"type": "integer", "description": "Token budget of the pack (default 800)."},
            "wait": {"type": "integer"}, "checkout": checkout.clone()}}},
        {"name": "checkpoint", "description": "Snapshot the workspace and refresh the code index. Only needed to refresh `get_context` mid-task; `submit` checkpoints for you.",
         "inputSchema": {"type": "object", "properties": {"task_id": task_id}}},
        {"name": "record", "description": "Record a decision, attempt (dead end), note or intent, anchored to code. Use kind=attempt immediately when an approach fails, with why. Body: where it lives, a test or command that shows it. Long summaries move to body.",
         "inputSchema": {"type": "object", "required": ["kind", "summary"], "properties": {
            "kind": {"type": "string", "enum": ["intent", "decision", "attempt", "note"]},
            "summary": {"type": "string"}, "body": {"type": "string"}, "anchors": anchors,
            "receipt": {"type": "string", "description": "The rcp:… id of the pack you worked from."},
            "supersedes": {"type": "string", "description": "rec:… id of a record this corrects."},
            "task_id": task_id, "repo": memory.clone()}}},
        {"name": "get_context", "description": "A token-budgeted context pack for the task (small by default; pass a larger budget for more): code, decisions, dead ends, conventions, other agents' live work. Items sent earlier in this session are referenced, not resent.",
         "inputSchema": {"type": "object", "properties": {
            "budget": {"type": "integer", "description": "Token budget (default 800)."},
            "code": {"type": "string", "enum": ["signatures", "full"], "description": "`signatures` (default): path, lines and signature of each code item; `full`: with its source."},
            "focus": {"type": "string"}, "task_id": task_id, "repo": memory,
            "checkout": {"type": "boolean", "description": "true: you work in a checkout (av remote clone)."}}}},
        {"name": "expand", "description": "Full text of an item id shown in a pack (rec:… or sym:…).",
         "inputSchema": {"type": "object", "required": ["item_id"], "properties": {
            "item_id": {"type": "string"}, "task_id": task_id}}},
        {"name": "read_symbol", "description": "Full source of a symbol by its numeric id (the N of sym:N).",
         "inputSchema": {"type": "object", "required": ["id"], "properties": {
            "id": {"type": "integer"}, "task_id": task_id}}},
        {"name": "search_history", "description": "Full-text search over the repo's records: earlier decisions, dead ends and notes.",
         "inputSchema": {"type": "object", "required": ["query"], "properties": {
            "query": {"type": "string"}, "limit": {"type": "integer", "description": "At most 20."},
            "repo": {"type": "string", "description": "Default: the task's repo."}}}},
        {"name": "handoff", "description": "Hand the task to another agent: what is done, what remains, what is broken, open questions. Needs a recorded decision, attempt or note.",
         "inputSchema": {"type": "object", "required": ["done", "remaining"], "properties": {
            "done": {"type": "string"}, "remaining": {"type": "string"},
            "broken": {"type": "string"}, "questions": {"type": "string"}, "task_id": task_id,
            "needs": {"type": "array", "items": {"type": "string"}, "description": "Tags the next agent must have, e.g. [\"image\"]."}}}},
        {"name": "ask", "description": "Ask a person when you would otherwise guess about something a person would want a say in, then follow what it answers. A person's own answer comes later, in the pack. At most 3 open per task; to withdraw one, `record` a note superseding it.",
         "inputSchema": {"type": "object", "required": ["question", "options", "recommended", "why", "depends", "undo"], "properties": {
            "question": {"type": "string"},
            "options": {"type": "array", "items": {"type": "string"}, "description": "2 to 4."},
            "recommended": {"type": "string", "description": "The one you would take."},
            "why": {"type": "string"}, "depends": {"type": "string", "description": "Work resting on it."},
            "undo": {"type": "string", "enum": ["workspace", "outside"], "description": "workspace: a wrong option costs only redoing this task's work; outside: more."},
            "done": {"type": "string"}, "remaining": {"type": "string"},
            "anchors": {"type": "array", "items": anchors["items"]}, "task_id": task_id}}},
        {"name": "post_backlog", "description": "Add follow-up work to the backlog for any agent. Optional or unsure? propose with why: a human accepts it first.",
         "inputSchema": {"type": "object", "required": ["title", "goal"], "properties": {
            "title": {"type": "string"}, "goal": {"type": "string"}, "repo": repo.clone(),
            "propose": {"type": "boolean"}, "why": {"type": "string"}, "target": {"type": "string"},
            "after": {"type": "array", "items": {"type": "string"}}}}},
        {"name": "claim_task", "description": "Take over a handed-off task (or an open one whose lease expired); returns the workspace and the handoff bundle.",
         "inputSchema": {"type": "object", "required": ["task_id"], "properties": {
            "task_id": {"type": "string"}, "budget": {"type": "integer"}, "checkout": checkout}}},
        {"name": "submit", "description": "Send the task to review; checkpoints for you. Needs changes and a recorded decision, attempt or note. Pass the last ones as `records` (same fields as `record`) to record and submit in one call; if any is invalid nothing is written and the task stays open.",
         "inputSchema": {"type": "object", "properties": {
            "records": {"type": "array", "items": record_item},
            "task_id": task_id}}},
        {"name": "review_task", "description": "The review bundle of a task: tests at its head, risks, a conventions checklist, changes and records.",
         "inputSchema": {"type": "object", "required": ["task_id"], "properties": {
            "task_id": {"type": "string"}, "budget": {"type": "integer"}}}},
        {"name": "post_review", "description": "Approve a task in review (needs a passing validation at its head) or request changes with findings. The reviewer must not be its owner.",
         "inputSchema": {"type": "object", "required": ["task_id", "verdict"], "properties": {
            "task_id": {"type": "string"},
            "verdict": {"type": "string", "enum": ["approve", "request_changes"]},
            "findings": {"type": "array", "items": {"type": "object", "required": ["summary"], "properties": {
                "summary": {"type": "string"}, "body": {"type": "string"}, "anchors": anchors}}}}}},
        {"name": "merge", "description": "Merge an approved task into main. A conflict leaves main untouched and names the paths.",
         "inputSchema": {"type": "object", "properties": {"task_id": task_id}}},
        {"name": "undo", "description": "Undo this task's merge while it is still the newest change on main (only the agent that merged).",
         "inputSchema": {"type": "object", "properties": {"task_id": task_id}}},
        {"name": "status", "description": "The task's status, owner, generation, changed files, verdict, merge and backup state.",
         "inputSchema": {"type": "object", "properties": {"task_id": task_id}}},
        {"name": "validate", "description": "Report that a check command ran in the workspace, with its exit code, bound to the task's current head (approval needs a passing one). This is an attestation: run the command yourself first; the daemon does not run it.",
         "inputSchema": {"type": "object", "required": ["command", "exit_code"], "properties": {
            "command": {"type": "string"}, "exit_code": {"type": "integer"},
            "output_tail": {"type": "string", "description": "The last lines of the output."},
            "checks": {"type": "array", "description": "Results of the task's required convention checks (each convention's check command, run by you in the workspace); approval needs every one to exit 0.",
                "items": {"type": "object", "required": ["convention_id", "exit_code"], "properties": {
                    "convention_id": {"type": "integer"}, "exit_code": {"type": "integer"},
                    "output_tail": {"type": "string"}}}},
            "task_id": task_id}}},
        {"name": "sync", "description": "Rebase the task onto the current main, or `onto` a task that is in review (its slug). Conflicts are left as markers in the files.",
         "inputSchema": {"type": "object", "properties": {"onto": {"type": "string"}, "task_id": task_id}}},
        {"name": "abandon", "description": "End the task for good (owner only); its records stay searchable.",
         "inputSchema": {"type": "object", "properties": {"task_id": task_id}}},
        {"name": "list_conventions", "description": "Every convention of the repo: path glob, whether it is required, its check command, and the rule.",
         "inputSchema": {"type": "object", "properties": {"repo": repo.clone()}}},
        {"name": "why", "description": "Why a line of main is the way it is: the merge that last changed it, that task's goal, and its decisions, dead ends and notes.",
         "inputSchema": {"type": "object", "required": ["path", "line"], "properties": {
            "path": {"type": "string"}, "line": {"type": "integer", "description": "1-based."},
            "repo": repo.clone()}}},
        {"name": "read_file", "description": "A file's content at a commit, without a workspace. `at`: main (default), task:<slug> (that task's last checkpoint) or a commit id.",
         "inputSchema": {"type": "object", "required": ["path"], "properties": {
            "path": {"type": "string"}, "at": at.clone(), "repo": repo.clone()}}},
        {"name": "list_files", "description": "Every file at a commit, without a workspace.",
         "inputSchema": {"type": "object", "properties": {"at": at.clone(), "repo": repo.clone()}}},
        {"name": "diff", "description": "Unified diff between two commits (each main, task:<slug> or a commit id; `to` defaults to main).",
         "inputSchema": {"type": "object", "required": ["from"], "properties": {
            "from": {"type": "string"}, "to": {"type": "string"}, "repo": repo.clone()}}},
        {"name": "log", "description": "Main's history, newest first; with `path`, only the commits that changed it.",
         "inputSchema": {"type": "object", "properties": {
            "path": {"type": "string"}, "limit": {"type": "integer"}, "repo": repo}}}
    ]);
    for tool in list.as_array_mut().into_iter().flatten() {
        if let Some((title, hints)) = tool["name"].as_str().and_then(classified) {
            tool["title"] = json!(title);
            tool["annotations"] = hints.json(title);
        }
    }
    list
}

const READS: ToolAnnotations = ToolAnnotations::READ_ONLY;
const WRITES: ToolAnnotations = ToolAnnotations {
    read_only: false,
    destructive: false,
    idempotent: false,
    open_world: false,
};

/// Each Community tool's title and annotations, from what its route does. `merge` and `undo`
/// start a push to the repo's backup remote when one is set, so they reach outside the daemon.
fn classified(name: &str) -> Option<(&'static str, ToolAnnotations)> {
    Some(match name {
        "start_task" => ("Start a task", WRITES),
        "checkpoint" => ("Checkpoint the workspace", WRITES),
        "record" => ("Record a decision or dead end", WRITES),
        "get_context" => ("Get the context pack", READS),
        "expand" => ("Expand a pack item", READS),
        "read_symbol" => ("Read a symbol", READS),
        "search_history" => ("Search the records", READS),
        "handoff" => ("Hand off the task", WRITES),
        "ask" => ("Ask a person", WRITES),
        "post_backlog" => ("Add to the backlog", WRITES),
        "claim_task" => ("Claim a task", WRITES),
        "submit" => ("Submit for review", WRITES),
        "review_task" => ("Get a task's review bundle", READS),
        "post_review" => ("Post a review verdict", WRITES),
        "merge" => (
            "Merge into main",
            ToolAnnotations {
                open_world: true,
                ..WRITES
            },
        ),
        "undo" => (
            "Undo a merge",
            ToolAnnotations {
                destructive: true,
                open_world: true,
                ..WRITES
            },
        ),
        "status" => ("Task status", READS),
        "validate" => ("Report a check's result", WRITES),
        "sync" => ("Sync with main", WRITES),
        "abandon" => (
            "Abandon the task",
            ToolAnnotations {
                destructive: true,
                ..WRITES
            },
        ),
        "list_conventions" => ("List conventions", READS),
        "why" => ("Explain a line of main", READS),
        "read_file" => ("Read a file", READS),
        "list_files" => ("List files", READS),
        "diff" => ("Diff two commits", READS),
        "log" => ("History of main", READS),
        _ => return None,
    })
}

struct RpcError {
    code: i64,
    message: String,
}

fn invalid(message: impl Into<String>) -> RpcError {
    RpcError {
        code: INVALID_PARAMS,
        message: message.into(),
    }
}

fn reply(id: &Value, outcome: Result<Value, RpcError>) -> Value {
    match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(e) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": e.code, "message": e.message}})
        }
    }
}

fn http(status: StatusCode, body: Value) -> Response {
    (status, axum::Json(body)).into_response()
}

fn json_type_ok(kind: &str, v: &Value) -> bool {
    match kind {
        "string" => v.is_string(),
        "integer" => v.is_i64() || v.is_u64(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        _ => true,
    }
}

/// Required properties present, declared types right (one level, plus array items' required keys).
fn check_args(schema: &Value, args: &Value) -> Result<(), RpcError> {
    let Some(obj) = args.as_object() else {
        return Err(invalid("arguments must be an object"));
    };
    for key in schema["required"].as_array().into_iter().flatten() {
        let key = key.as_str().unwrap_or_default();
        if obj.get(key).is_none_or(Value::is_null) {
            return Err(invalid(format!("missing required argument `{key}`")));
        }
    }
    for (key, prop) in schema["properties"].as_object().into_iter().flatten() {
        let Some(v) = obj.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let kind = prop["type"].as_str().unwrap_or_default();
        if !json_type_ok(kind, v) {
            return Err(invalid(format!("argument `{key}` must be of type {kind}")));
        }
        if let Some(allowed) = prop["enum"].as_array()
            && !allowed.contains(v)
        {
            return Err(invalid(format!(
                "argument `{key}` must be one of {allowed:?}"
            )));
        }
        if kind == "array"
            && let Some(item_kind) = prop["items"]["type"].as_str()
            && item_kind != "object"
            && let Some(bad) = v
                .as_array()
                .into_iter()
                .flatten()
                .find(|i| !json_type_ok(item_kind, i))
        {
            return Err(invalid(format!(
                "`{key}` must be a list of {item_kind}s, got {bad}"
            )));
        }
        if kind == "array" && prop["items"]["type"] == "object" {
            for item in v.as_array().into_iter().flatten() {
                check_args(&prop["items"], item)
                    .map_err(|e| invalid(format!("in `{key}`: {}", e.message)))?;
            }
        }
    }
    Ok(())
}

fn check_sizes(v: &Value) -> Result<(), RpcError> {
    match v {
        Value::Object(map) => {
            for (key, val) in map {
                if let Some(s) = val.as_str() {
                    // counted as stored: without its `<private>` spans
                    let n = margincode_core::private::strip(s).chars().count();
                    if key == "summary" && n > margincode_core::MAX_SUMMARY_CHARS {
                        return Err(invalid(format!(
                            "`summary` has {n} characters; at most {}",
                            margincode_core::MAX_SUMMARY_CHARS
                        )));
                    }
                    if s.len() > MAX_TEXT_BYTES {
                        return Err(invalid(format!(
                            "`{key}` is {} bytes; at most {MAX_TEXT_BYTES}",
                            s.len()
                        )));
                    }
                }
                check_sizes(val)?;
            }
            Ok(())
        }
        Value::Array(items) => items.iter().try_for_each(check_sizes),
        _ => Ok(()),
    }
}

fn fit_summary_in(item: &mut Value) -> Option<(usize, usize)> {
    let summary = item.get("summary")?.as_str()?.to_owned();
    let body = item.get("body").and_then(Value::as_str).unwrap_or_default();
    let (headline, new_body) = margincode_core::fit_summary(&summary, body)?;
    let orig = summary.chars().count();
    let kept = headline.chars().count();
    item["summary"] = json!(headline);
    item["body"] = json!(new_body);
    Some((orig, kept))
}

/// Fits overlong summaries on `record`, `submit`'s inline `records`, and `post_review`'s
/// `findings` the same way the CLI does, before size checks run on the resulting body.
fn fit_tool_summaries(name: &str, args: &mut Value) -> Option<String> {
    match name {
        "record" => fit_summary_in(args).map(|(orig, kept)| {
            format!("note: summary was {orig} chars, kept {kept}; the whole text is in body")
        }),
        "submit" => {
            for item in args
                .get_mut("records")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                fit_summary_in(item);
            }
            None
        }
        "post_review" => {
            for item in args
                .get_mut("findings")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                fit_summary_in(item);
            }
            None
        }
        _ => None,
    }
}

async fn inner(
    st: &AppState,
    method: &str,
    uri: &str,
    body: Option<Value>,
    generation: Option<i64>,
) -> (StatusCode, Value) {
    inner_with(st, method, uri, body, generation, None, None).await
}

async fn inner_with(
    st: &AppState,
    method: &str,
    uri: &str,
    body: Option<Value>,
    generation: Option<i64>,
    phase: Option<crate::routing_api::NextPhase>,
    session: Option<&McpSession>,
) -> (StatusCode, Value) {
    let client = session.and_then(|s| s.client.as_deref());
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .extension(crate::provenance::ViaMcp::of(client));
    if let Some(phase) = phase {
        req = req.extension(phase);
    }
    if session.is_some_and(|s| s.named) {
        req = req.extension(crate::task_file::NamedByAgent);
    }
    if let Some(g) = generation {
        req = req.header(crate::flow::GENERATION_HEADER, g.to_string());
    }
    let body = match body {
        Some(v) => {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let router = crate::api::routes().with_state(st.clone());
    let resp = match router.oneshot(req.body(body).expect("valid request")).await {
        Ok(r) => r,
        Err(never) => match never {},
    };
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().filter(|s| !s.is_empty())
}

/// The id `given` names: an id, `repo/slug`, or a slug in any repo (an error lists the matches if several).
async fn task_ref(st: &AppState, given: &str) -> Result<String, RpcError> {
    let given = given.trim();
    if Uuid::parse_str(given).is_ok() {
        return Ok(given.to_owned());
    }
    let found = match given.split_once('/') {
        Some((repo, slug)) => match st.store.task_by_slug(repo, slug).await {
            Ok(t) => vec![t],
            Err(margincode_core::AvError::NotFound(_)) => vec![],
            Err(e) => return Err(invalid(e.to_string())),
        },
        None => st
            .store
            .tasks_with_slug(given)
            .await
            .map_err(|e| invalid(e.to_string()))?,
    };
    match found.as_slice() {
        [t] => Ok(t.id.to_string()),
        [] => Err(invalid(format!(
            "no task {given:?}: pass a task id, a slug or repo/slug"
        ))),
        many => Err(invalid(format!(
            "{given:?} names several tasks; pass one of: {}",
            many.iter()
                .map(|t| format!("{}/{}", t.repo, t.slug))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// The session `sid`, when the caller of this request opened it.
fn session(st: &AppState, sid: &str) -> Option<McpSession> {
    st.mcp
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(sid)
        .filter(|s| s.caller == crate::ext::current_caller())
        .cloned()
}

fn remember(st: &AppState, sid: &str, task: &str, generation: Option<i64>) {
    if let Some(s) = st
        .mcp
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(sid)
    {
        s.tasks.retain(|(t, _)| t != task);
        s.tasks.push((task.to_owned(), generation));
        if s.tasks.len() > SESSION_TASKS {
            s.tasks.remove(0);
        }
    }
}

/// The `repo` argument, else the repo of the session's task.
async fn repo_arg(st: &AppState, s: &McpSession, args: &Value) -> Result<String, RpcError> {
    if let Some(r) = str_arg(args, "repo") {
        return Ok(r.to_owned());
    }
    if str_arg(args, "task_id").is_none() && s.tasks.is_empty() {
        return Err(invalid(
            "no repository: pass `repo`, or `task_id` to read a task's repository",
        ));
    }
    let (task, _) = target(st, s, args).await?;
    let (_, t) = inner(st, "GET", &format!("/v1/tasks/{}", enc(&task)), None, None).await;
    Ok(t["task"]["repo"].as_str().unwrap_or_default().to_owned())
}

/// The task a tool acts on and the generation to write under (only for the session's own tasks).
/// Without `task_id`: the session's task; when it holds several, the one still open, and when
/// more than one is open, an error that names them rather than a guess. A session that holds
/// none (its task was started by the CLI, as in a checkout) gets its agent's one open task.
async fn target(
    st: &AppState,
    s: &McpSession,
    args: &Value,
) -> Result<(String, Option<i64>), RpcError> {
    target_or_none(st, s, args, None)
        .await?
        .ok_or_else(|| invalid(NO_TASK))
}

/// Every tool's answer on a server without a project, as one started from an MCP registry's entry is.
const NO_PROJECT: &str = "This server has no project yet, so it can remember nothing. Ask the \
     person to run this in the project's folder, and then to start a new session there: \
     npx margincode@latest install";

const NO_TASK: &str = "no task: pass `task_id`, or call start_task or claim_task first";

/// `target`, with `None` where the session and its agent hold no task at all. With `repo`, only
/// tasks of that repo count: a note about one project never lands in a task of another.
async fn target_or_none(
    st: &AppState,
    s: &McpSession,
    args: &Value,
    repo: Option<&str>,
) -> Result<Option<(String, Option<i64>)>, RpcError> {
    if let Some(t) = str_arg(args, "task_id") {
        let generation = s.tasks.iter().find(|(id, _)| id == t).and_then(|(_, g)| *g);
        return Ok(Some((t.to_owned(), generation)));
    }
    let mut tasks = s.tasks.clone();
    if let Some(repo) = repo {
        let mut there = Vec::new();
        for t in tasks {
            let Ok(id) = t.0.parse().map(margincode_core::TaskId) else {
                continue;
            };
            if st.store.get_task(id).await.is_ok_and(|t| t.repo == repo) {
                there.push(t);
            }
        }
        tasks = there;
    }
    let Some(last) = tasks.last() else {
        return agents_open_task(st, s, repo).await;
    };
    if tasks.len() == 1 {
        return Ok(Some(last.clone()));
    }
    let mut open = Vec::new();
    for (id, generation) in &tasks {
        let Ok(uuid) = id.parse::<Uuid>() else {
            continue;
        };
        if let Ok(task) = st.store.get_task(margincode_core::TaskId(uuid)).await
            && task.status == margincode_core::TaskStatus::Open
            && task.owner_agent == s.agent
        {
            open.push((
                id.clone(),
                *generation,
                format!("{}/{}", task.repo, task.slug),
            ));
        }
    }
    match open.len() {
        0 => Ok(Some(last.clone())),
        1 => {
            let (id, generation, _) = open.remove(0);
            Ok(Some((id, generation)))
        }
        _ => Err(invalid(format!(
            "this session holds several open tasks ({}): pass `task_id` (a slug works)",
            open.iter()
                .map(|(_, _, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// The one open task the session's agent owns, written to as with `task_id`: under no claim
/// generation, and remembered nowhere, so a second open task is seen by the next call. With
/// `repo`, its one open task there.
async fn agents_open_task(
    st: &AppState,
    s: &McpSession,
    repo: Option<&str>,
) -> Result<Option<(String, Option<i64>)>, RpcError> {
    // An unnamed session has its client's name, which every session of that client shares.
    let mut open = if s.named {
        st.pg
            .open_tasks_of(&s.agent)
            .await
            .map_err(|e| invalid(e.to_string()))?
    } else {
        Vec::new()
    };
    open.retain(|t| repo.is_none_or(|r| t.repo == r));
    match open.as_slice() {
        [task] => Ok(Some((task.id.to_string(), None))),
        [] => Ok(None),
        many => Err(invalid(format!(
            "no task: {} owns several open tasks ({}): pass `task_id` (a slug works)",
            s.agent,
            many.iter()
                .map(|t| format!("{}/{}", t.repo, t.slug))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

fn record_body(args: &Value, agent: &str) -> Value {
    json!({"kind": args["kind"], "summary": args["summary"], "body": args["body"],
           "anchors": args["anchors"], "receipt": args["receipt"],
           "supersedes": args["supersedes"], "agent": agent})
}

fn recorded(r: &Value) -> String {
    let short = |id: &Value| {
        id.as_str()
            .unwrap_or_default()
            .replace('-', "")
            .chars()
            .take(8)
            .collect::<String>()
    };
    let mut said = format!(
        "recorded rec:{} ({})",
        short(&r["id"]),
        r["kind"].as_str().unwrap_or_default()
    );
    // `demo/memory`: only the answer of a repo's memory names its task
    if let Some((repo, _)) = r["task"].as_str().and_then(|t| t.rsplit_once('/')) {
        said.push_str(&format!(" in the memory of {repo}"));
    }
    if r["supersedes"].is_string() {
        let old = short(&r["supersedes"]);
        said.push_str(&if r["held"].is_string() {
            format!(", to supersede rec:{old} once released")
        } else {
            format!(", supersedes rec:{old}")
        });
    }
    for w in r["warnings"].as_array().into_iter().flatten() {
        said.push_str(&format!("\nwarning: {}", w.as_str().unwrap_or_default()));
    }
    if let Some(held) = r["held"].as_str() {
        said.push_str(&format!("\n{held}"));
    }
    said
}

/// `{base}/context` with the session as the pack's ledger and the tool's budget, focus and code.
fn context_uri(base: &str, sid: &str, client: Option<&str>, args: &Value) -> String {
    let mut uri = format!(
        "{base}/context?session={}&budget={}",
        enc(sid),
        args["budget"].as_u64().unwrap_or(800)
    );
    if let Some(c) = client {
        uri.push_str(&format!("&tool={}", enc(c)));
    }
    if let Some(f) = str_arg(args, "focus") {
        uri.push_str(&format!("&focus={}", enc(f)));
    }
    if let Some(c) = str_arg(args, "code") {
        uri.push_str(&format!("&code={}", enc(c)));
    }
    uri
}

fn pack_text(r: &Value) -> String {
    let mut text = r["markdown"].as_str().unwrap_or_default().to_owned();
    if let Some(rcp) = r["receipt"].as_str() {
        text.push_str(&format!("\nreceipt: {rcp}"));
    }
    text
}

/// A tool called with no task anywhere, or none in the `repo` it names: `record` and
/// `get_context` given `repo` use that repo's memory (`memory.rs`), and `expand` of a record goes to its repo's memory expand route. The
/// rest need a task.
async fn memory_call(
    st: &AppState,
    sid: &str,
    client: Option<&str>,
    agent: &str,
    name: &str,
    args: &Value,
) -> Result<Call, RpcError> {
    let repo = str_arg(args, "repo").map(enc);
    let item = str_arg(args, "item_id").unwrap_or_default();
    Ok(match (name, repo) {
        ("record", Some(r)) => (
            "POST",
            format!("/v1/repos/{r}/records"),
            Some(record_body(args, agent)),
            None,
            recorded,
        ),
        ("get_context", Some(r)) => (
            "GET",
            context_uri(&format!("/v1/repos/{r}"), sid, client, args),
            None,
            None,
            pack_text,
        ),
        ("record" | "get_context", None) => {
            return Err(invalid(
                "no task: pass `repo` for that repository's memory, or `task_id`, or call \
                 start_task or claim_task first",
            ));
        }
        ("expand", _) if item.starts_with("rec:") => {
            let repo = memory_repo_of(st, &item["rec:".len()..])
                .await
                .ok_or_else(|| invalid(NO_TASK))?;
            (
                "GET",
                format!(
                    "/v1/repos/{}/items/{}?session={}",
                    enc(&repo),
                    enc(item),
                    enc(sid)
                ),
                None,
                None,
                |r| r["full"].as_str().unwrap_or_default().to_owned(),
            )
        }
        _ => return Err(invalid(NO_TASK)),
    })
}

/// The repo of the record `prefix` names; its memory route makes the memory task if need be.
async fn memory_repo_of(st: &AppState, prefix: &str) -> Option<String> {
    let rec = st.store.find_record(prefix).await.ok()?;
    Some(st.store.get_task(rec.task_id).await.ok()?.repo)
}

/// An answer's `held` line (`api::tell_held`), on a line of its own, or nothing.
fn held_line(r: &Value) -> String {
    r["held"]
        .as_str()
        .map(|h| format!("\n{h}"))
        .unwrap_or_default()
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// The task route's answer for an agent: a title and goal held for a person are not shown.
fn status_text(v: &Value) -> String {
    let mut v = v.clone();
    if v["text_held"] == true {
        v["task"]["title"] = json!(margincode_core::screen::HELD_TEXT);
        v["task"]["goal"] = json!(margincode_core::screen::HELD_TEXT);
    }
    pretty(&v)
}

/// Method, URI, JSON body, generation header, and how the response becomes the tool's text.
type Call = (
    &'static str,
    String,
    Option<Value>,
    Option<i64>,
    fn(&Value) -> String,
);

/// `text`'s `Err` is a tool error (the daemon refused); `started` is what `remember` keeps.
struct Ran {
    text: Result<String, String>,
    started: Option<(String, Option<i64>)>,
}

/// Where a task's files are, for an agent on another computer than the daemon's. `av submit` and
/// not the `submit` tool: only the command sends what changed in the checkout.
fn get_the_files(task: &str) -> String {
    format!(
        "not on this computer yet. In the project's folder run `av remote clone {task}` and work \
         only in the folder it prints; when done, run `av submit` there (it sends your files)"
    )
}

/// Runs one tool. The `Err` is a protocol error (unknown tool, bad arguments).
async fn run_tool(
    st: &AppState,
    sid: &str,
    s: &McpSession,
    name: &str,
    args: &Value,
    phase: Option<crate::routing_api::NextPhase>,
) -> Result<Ran, RpcError> {
    let agent = s.agent.as_str();
    let elsewhere = st.caller_elsewhere();
    let checkout = elsewhere || args["checkout"] == true;
    let (method, uri, body, generation, render): Call = match name {
        "start_task" if args["title"].is_null() && args["goal"].is_null() => (
            "POST",
            "/v1/backlog/next".into(),
            Some(json!({"repo": args["repo"], "agent": agent, "session": sid,
                        "budget": args["budget"], "wait_secs": args["wait"],
                        "remote_checkout": checkout})),
            None,
            |r| {
                if r["task"].is_null() && r["at_capacity"].is_object() {
                    let open = &r["at_capacity"]["open"];
                    return format!(
                        "You hold {open} open task{}, your limit: submit or hand off one before \
                         taking new work. Reviews of others' work are still \
                         offered; call start_task again with wait to get one.",
                        if open == 1 { "" } else { "s" }
                    );
                }
                if r["task"].is_null() {
                    return format!(
                        "No task is waiting for you ({} queued for other agents or still \
                         reserved). Call start_task again with wait (seconds) to wait for one, \
                         start your own with repo, title and goal, or ask the user.",
                        r["queued"]
                    );
                }
                if r["from"] == "review" {
                    return format!(
                        "review: task {} ({}/{}), owner: {}\nworkspace: {}\n{}",
                        r["task"]["id"].as_str().unwrap_or_default(),
                        r["task"]["repo"].as_str().unwrap_or_default(),
                        r["task"]["slug"].as_str().unwrap_or_default(),
                        r["task"]["owner_agent"].as_str().unwrap_or_default(),
                        r["task"]["workspace_path"].as_str().unwrap_or_default(),
                        r["next"].as_str().unwrap_or_default()
                    );
                }
                let md = if ["handoff", "abandoned", "conflicted", "changes_requested"]
                    .iter()
                    .any(|from| r["from"] == *from)
                {
                    &r["bundle"]["markdown"]
                } else {
                    &r["pack"]["markdown"]
                };
                // a conflicted task, or one sent back with requested changes, says what to do first
                let todo = r["next"]
                    .as_str()
                    .map(|n| format!("{n}\n\n"))
                    .unwrap_or_default();
                format!(
                    "workspace: {}\ntask: {} ({})\ngeneration: {}\n\n{todo}{}",
                    r["task"]["workspace_path"].as_str().unwrap_or_default(),
                    r["task"]["id"].as_str().unwrap_or_default(),
                    r["task"]["slug"].as_str().unwrap_or_default(),
                    r["task"]["generation"],
                    md.as_str().unwrap_or_default()
                )
            },
        ),
        "start_task" => {
            for key in ["repo", "title", "goal"] {
                if str_arg(args, key).is_none() {
                    return Err(invalid(format!(
                        "start_task needs `{key}` (repo, title and goal), or none of title and \
                         goal to take the next backlog task"
                    )));
                }
            }
            (
                "POST",
                "/v1/tasks".into(),
                Some(
                    json!({"repo": args["repo"], "title": args["title"], "goal": args["goal"],
                                "agent": agent, "session": sid, "budget": args["budget"],
                                "remote_checkout": checkout}),
                ),
                None,
                |r| {
                    format!(
                        "workspace: {}\ntask: {} ({})\ngeneration: {}{}\n\n{}",
                        r["task"]["workspace_path"].as_str().unwrap_or_default(),
                        r["task"]["id"].as_str().unwrap_or_default(),
                        r["task"]["slug"].as_str().unwrap_or_default(),
                        r["task"]["generation"],
                        held_line(r),
                        r["pack"]["markdown"].as_str().unwrap_or_default()
                    )
                },
            )
        }
        "claim_task" => (
            "POST",
            format!(
                "/v1/tasks/{}/claim",
                enc(str_arg(args, "task_id").unwrap_or_default())
            ),
            Some(json!({"agent": agent, "budget": args["budget"],
                        "remote_checkout": checkout})),
            None,
            |r| {
                format!(
                    "workspace: {}\ntask: {} ({})\ngeneration: {}\n\n{}",
                    r["task"]["workspace_path"].as_str().unwrap_or_default(),
                    r["task"]["id"].as_str().unwrap_or_default(),
                    r["task"]["slug"].as_str().unwrap_or_default(),
                    r["generation"],
                    r["bundle"]["markdown"].as_str().unwrap_or_default()
                )
            },
        ),
        "search_history" => {
            let repo = repo_arg(st, s, args).await?;
            let limit = args["limit"].as_u64().unwrap_or(10);
            (
                "GET",
                format!(
                    "/v1/repos/{}/search?q={}&limit={limit}",
                    enc(&repo),
                    enc(str_arg(args, "query").unwrap_or_default())
                ),
                None,
                None,
                |r| {
                    let hits = r["records"].as_array().cloned().unwrap_or_default();
                    if hits.is_empty() {
                        return "no matching records".to_owned();
                    }
                    let mut lines: Vec<String> = hits
                        .iter()
                        .map(|h| {
                            format!(
                                "- rec:{} {}: {}{}",
                                &h["id"].as_str().unwrap_or_default().replace('-', "")[..8],
                                margincode_core::standing::kind_from_json(h),
                                h["summary"].as_str().unwrap_or_default(),
                                margincode_core::standing::verdict_mark_from_json(h),
                            )
                        })
                        .collect();
                    if r["some_words"] == true {
                        let note = "no record has all of these words; these have some:";
                        lines.insert(0, note.to_owned());
                    }
                    lines.join("\n")
                },
            )
        }
        "post_backlog" => {
            let repo = repo_arg(st, s, args).await?;
            (
                "POST",
                "/v1/backlog".into(),
                Some(
                    json!({"repo": repo, "title": args["title"], "goal": args["goal"],
                            "propose": args["propose"].as_bool().unwrap_or(false),
                            "why": args["why"], "target": args["target"],
                            "after": args["after"].as_array().cloned().unwrap_or_default(),
                            "posted_by": agent, "from_agent": true}),
                ),
                None,
                |r| {
                    let what = if r["state"] == "proposed" {
                        "proposed (a human accepts it before any agent gets it)"
                    } else {
                        "queued"
                    };
                    format!(
                        "{what}: {} · {}",
                        r["id"].as_str().unwrap_or_default(),
                        r["title"].as_str().unwrap_or_default()
                    )
                },
            )
        }
        "list_conventions" => {
            let repo = repo_arg(st, s, args).await?;
            (
                "GET",
                format!("/v1/repos/{}/conventions", enc(&repo)),
                None,
                None,
                |r| {
                    let list = r["conventions"].as_array().cloned().unwrap_or_default();
                    if list.is_empty() {
                        return "no conventions".to_owned();
                    }
                    list.iter()
                        .map(|c| {
                            let required = if c["required"] == true {
                                " (required)"
                            } else {
                                ""
                            };
                            let check = c["check_command"]
                                .as_str()
                                .map(|cmd| format!(" [check: {cmd}]"))
                                .unwrap_or_default();
                            format!(
                                "- conv:{} ({}){required}{check} {}",
                                c["id"],
                                c["scope_glob"].as_str().unwrap_or_default(),
                                c["text"].as_str().unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                },
            )
        }
        "why" => {
            let repo = repo_arg(st, s, args).await?;
            let path = str_arg(args, "path").ok_or_else(|| invalid("path is required"))?;
            let line = args["line"]
                .as_u64()
                .ok_or_else(|| invalid("line (1-based) is required"))?;
            (
                "GET",
                format!(
                    "/v1/repos/{}/why?path={}&line={line}",
                    enc(&repo),
                    enc(path)
                ),
                None,
                None,
                |r| {
                    let commit = r["commit"].as_str().unwrap_or_default();
                    let mut out = format!(
                        "{}\nlast changed in {} {}",
                        r["line_text"].as_str().unwrap_or_default(),
                        &commit[..commit.len().min(12)],
                        r["commit_description"].as_str().unwrap_or_default()
                    );
                    if r["task"].is_object() {
                        out.push_str(&format!(
                            "\ntask {}: {}",
                            r["task"]["slug"].as_str().unwrap_or_default(),
                            r["task"]["goal"].as_str().unwrap_or_default()
                        ));
                        for rec in r["records"].as_array().into_iter().flatten() {
                            out.push_str(&format!(
                                "\n- {} {}: {}{}{}",
                                rec["id"].as_str().unwrap_or_default(),
                                margincode_core::standing::kind_from_json(rec),
                                rec["summary"].as_str().unwrap_or_default(),
                                margincode_core::standing::verdict_mark_from_json(rec),
                                margincode_core::superseded_mark_from_json(rec),
                            ));
                        }
                    }
                    out
                },
            )
        }
        "read_file" => {
            let repo = repo_arg(st, s, args).await?;
            let path = str_arg(args, "path").ok_or_else(|| invalid("path is required"))?;
            (
                "GET",
                format!(
                    "/v1/repos/{}/files/{}?at={}",
                    enc(&repo),
                    path.split('/').map(enc).collect::<Vec<_>>().join("/"),
                    enc(str_arg(args, "at").unwrap_or("main"))
                ),
                None,
                None,
                |r| match r["content"].as_str() {
                    Some(text) => text.to_owned(),
                    None => format!("binary file, {} bytes", r["bytes"]),
                },
            )
        }
        "list_files" => {
            let repo = repo_arg(st, s, args).await?;
            (
                "GET",
                format!(
                    "/v1/repos/{}/tree?at={}",
                    enc(&repo),
                    enc(str_arg(args, "at").unwrap_or("main"))
                ),
                None,
                None,
                |r| {
                    let files = r["files"].as_array().cloned().unwrap_or_default();
                    files
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join("\n")
                },
            )
        }
        "diff" => {
            let repo = repo_arg(st, s, args).await?;
            let from = str_arg(args, "from").ok_or_else(|| invalid("from is required"))?;
            (
                "GET",
                format!(
                    "/v1/repos/{}/diff?from={}&to={}",
                    enc(&repo),
                    enc(from),
                    enc(str_arg(args, "to").unwrap_or("main"))
                ),
                None,
                None,
                |r| {
                    let files = r["files"].as_array().cloned().unwrap_or_default();
                    if files.is_empty() {
                        return "no changes".to_owned();
                    }
                    files
                        .iter()
                        .map(|f| match f["diff"].as_str() {
                            Some(d) if !d.is_empty() => d.to_owned(),
                            _ => format!(
                                "{} {} (binary)\n",
                                f["status"].as_str().unwrap_or_default(),
                                f["path"].as_str().unwrap_or_default()
                            ),
                        })
                        .collect::<String>()
                },
            )
        }
        "log" => {
            let repo = repo_arg(st, s, args).await?;
            let limit = args["limit"].as_u64().unwrap_or(20);
            let path = str_arg(args, "path")
                .map(|p| format!("&path={}", enc(p)))
                .unwrap_or_default();
            (
                "GET",
                format!("/v1/repos/{}/log?limit={limit}{path}", enc(&repo)),
                None,
                None,
                |r| {
                    let commits = r["commits"].as_array().cloned().unwrap_or_default();
                    commits
                        .iter()
                        .map(|c| {
                            let change = c["change"].as_str().unwrap_or_default();
                            let title = c["description"]
                                .as_str()
                                .unwrap_or_default()
                                .lines()
                                .next()
                                .unwrap_or_default();
                            format!("{} {title}", &change[..change.len().min(12)])
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                },
            )
        }
        "review_task" => (
            "GET",
            format!(
                "/v1/tasks/{}/bundle?kind=pr&budget={}&remote_checkout={elsewhere}",
                enc(str_arg(args, "task_id").unwrap_or_default()),
                args["budget"].as_u64().unwrap_or(4000)
            ),
            None,
            None,
            |r| r["markdown"].as_str().unwrap_or_default().to_owned(),
        ),
        "post_review" => (
            "POST",
            format!(
                "/v1/tasks/{}/review",
                enc(str_arg(args, "task_id").unwrap_or_default())
            ),
            Some(json!({"reviewer": agent, "verdict": args["verdict"],
                            "findings": args.get("findings").cloned().unwrap_or(json!([]))})),
            None,
            pretty,
        ),
        _ => 'call: {
            let repo = matches!(name, "record" | "get_context")
                .then(|| str_arg(args, "repo"))
                .flatten();
            let Some((task, generation)) = target_or_none(st, s, args, repo).await? else {
                break 'call memory_call(st, sid, s.client.as_deref(), agent, name, args).await?;
            };
            let t = enc(&task);
            let sess = enc(sid);
            match name {
                "checkpoint" => (
                    "POST",
                    format!("/v1/tasks/{t}/checkpoint"),
                    None,
                    generation,
                    pretty,
                ),
                "record" => (
                    "POST",
                    format!("/v1/tasks/{t}/records"),
                    Some(record_body(args, agent)),
                    generation,
                    recorded,
                ),
                "get_context" => {
                    let mut uri =
                        context_uri(&format!("/v1/tasks/{t}"), sid, s.client.as_deref(), args);
                    if checkout {
                        uri.push_str("&remote_checkout=true");
                    }
                    ("GET", uri, None, None, pack_text)
                }
                "expand" | "read_symbol" => {
                    let item = match name {
                        "expand" => str_arg(args, "item_id").unwrap_or_default().to_owned(),
                        _ => format!("sym:{}", args["id"]),
                    };
                    (
                        "GET",
                        format!("/v1/tasks/{t}/items/{}?session={sess}", enc(&item)),
                        None,
                        None,
                        |r| r["full"].as_str().unwrap_or_default().to_owned(),
                    )
                }
                "handoff" => (
                    "POST",
                    format!("/v1/tasks/{t}/handoff"),
                    Some(
                        json!({"agent": agent, "done": args["done"], "remaining": args["remaining"],
                                    "broken": args.get("broken").cloned().unwrap_or(json!("")),
                                    "questions": args.get("questions").cloned().unwrap_or(json!("")),
                                    "needs": args.get("needs").filter(|v| !v.is_null()).cloned()
                                        .unwrap_or(json!([]))}),
                    ),
                    generation,
                    |r| {
                        format!(
                            "{}{}\n\n{}",
                            r["status"].as_str().unwrap_or_default(),
                            held_line(r),
                            r["bundle"]["markdown"].as_str().unwrap_or_default()
                        )
                    },
                ),
                "ask" => (
                    "POST",
                    format!("/v1/tasks/{t}/questions"),
                    Some(json!({"agent": agent, "question": args["question"],
                                "options": args["options"], "recommended": args["recommended"],
                                "why": args["why"], "depends": args["depends"],
                                "undo": args["undo"], "anchors": args["anchors"],
                                "state": {"done": args.get("done").filter(|v| !v.is_null())
                                              .cloned().unwrap_or(json!("")),
                                          "remaining": args.get("remaining").filter(|v| !v.is_null())
                                              .cloned().unwrap_or(json!(""))}})),
                    generation,
                    |r| {
                        format!(
                            "{}{}\n(question {}; {} open on this task, {} allowed)",
                            r["told"].as_str().unwrap_or_default(),
                            held_line(r),
                            r["handle"].as_str().unwrap_or_default(),
                            r["open"],
                            margincode_core::question::MAX_OPEN_QUESTIONS
                        )
                    },
                ),
                "submit" => (
                    "POST",
                    format!("/v1/tasks/{t}/submit"),
                    Some(json!({"agent": agent,
                                "records": args.get("records").filter(|v| !v.is_null()).cloned()
                                    .unwrap_or(json!([]))})),
                    generation,
                    pretty,
                ),
                "merge" => (
                    "POST",
                    format!("/v1/tasks/{t}/merge"),
                    Some(json!({"agent": agent})),
                    None,
                    pretty,
                ),
                "undo" => (
                    "POST",
                    format!("/v1/tasks/{t}/undo"),
                    Some(json!({"agent": agent})),
                    None,
                    pretty,
                ),
                "validate" => (
                    "POST",
                    format!("/v1/tasks/{t}/validate"),
                    Some(json!({"agent": agent, "command": args["command"],
                                "exit_code": args["exit_code"],
                                "output_tail": args.get("output_tail").cloned().unwrap_or(json!("")),
                                "checks": args.get("checks").cloned().unwrap_or(json!([]))})),
                    generation,
                    |r| {
                        let head = r["head"].as_str().unwrap_or_default();
                        let head = &head[..head.len().min(12)];
                        if r["passed"] == true {
                            format!("validation passed (exit 0) at head {head}")
                        } else {
                            format!("validation failed (non-zero exit) at head {head}")
                        }
                    },
                ),
                "sync" => (
                    "POST",
                    format!("/v1/tasks/{t}/sync"),
                    Some(json!({"agent": agent, "onto": args.get("onto")})),
                    generation,
                    |r| {
                        let conflicts = r["conflicts"].as_array().cloned().unwrap_or_default();
                        let status = r["status"].as_str().unwrap_or_default();
                        let onto = r["onto"].as_str().unwrap_or("main");
                        if conflicts.is_empty() {
                            format!("synced onto {onto}: no conflicts (task {status})")
                        } else {
                            let paths: Vec<&str> =
                                conflicts.iter().filter_map(Value::as_str).collect();
                            format!(
                                "synced onto {onto} with conflicts in {}: fix the markers, then \
                                 checkpoint and submit (task {status})",
                                paths.join(", ")
                            )
                        }
                    },
                ),
                "abandon" => (
                    "POST",
                    format!("/v1/tasks/{t}/abandon"),
                    Some(json!({"agent": agent})),
                    generation,
                    |r| match r["workspace"].as_str() {
                        Some("removed") => format!(
                            "task {}; its workspace was removed",
                            r["status"].as_str().unwrap_or_default()
                        ),
                        _ => format!("task {}", r["status"].as_str().unwrap_or_default()),
                    },
                ),
                "status" => ("GET", format!("/v1/tasks/{t}"), None, None, status_text),
                other => return Err(invalid(format!("unknown tool: {other}"))),
            }
        }
    };
    let (status, mut out) = inner_with(st, method, &uri, body, generation, phase, Some(s)).await;
    // a render is a plain `fn`, so the daemon's path it would print is replaced here
    if checkout
        && ["start_task", "claim_task"].contains(&name)
        && (elsewhere || out["from"] != "review")
        && let Some(id) = out["task"]["id"].as_str()
    {
        let named = match (elsewhere, out["from"] == "review") {
            (false, _) => "your checkout".to_owned(),
            (true, false) => get_the_files(id),
            (true, true) => format!("not on this computer; `av remote clone {id}` makes a copy"),
        };
        out["task"]["workspace_path"] = json!(named);
    }
    if status.is_success() {
        let mut started = None;
        match name {
            "start_task" => {
                // `{"task": null}`: nothing was waiting, so there is nothing to remember; a
                // review is someone else's task, so it is not this session's either
                if let Some(id) = out["task"]["id"].as_str()
                    && out["from"] != "review"
                {
                    let generation = out["task"]["generation"].as_i64();
                    remember(st, sid, id, generation);
                    started = Some((id.to_owned(), generation));
                }
            }
            "claim_task" => remember(
                st,
                sid,
                out["task"]["id"].as_str().unwrap_or_default(),
                out["generation"].as_i64(),
            ),
            "read_file" => note_read_file(st, s, args),
            _ => {}
        }
        return Ok(Ran {
            text: Ok(render(&out)),
            started,
        });
    }
    let message = out["error"]
        .as_str()
        .map_or_else(|| out.to_string(), str::to_owned);
    if status == StatusCode::BAD_REQUEST {
        // malformed input the route itself refused: a protocol error, as for the schema checks
        return Err(invalid(message));
    }
    Ok(Ran {
        text: Err(message),
        started: None,
    })
}

/// A `read_file` opened that path for the session's task, if it has one in the repo read: found
/// on a task of its own, so the answer does not wait for it.
fn note_read_file(st: &AppState, s: &McpSession, args: &Value) {
    let (st, s, args) = (st.clone(), s.clone(), args.clone());
    tokio::spawn(async move {
        let Ok((task, _)) = target(&st, &s, &args).await else {
            return;
        };
        let Ok(id) = task_ref(&st, &task).await else {
            return;
        };
        let Ok(id) = id.parse::<Uuid>().map(margincode_core::TaskId) else {
            return;
        };
        let Ok(t) = st.store.get_task(id).await else {
            return;
        };
        if str_arg(&args, "repo").is_some_and(|r| r != t.repo) {
            return;
        }
        if let Some(path) = str_arg(&args, "path") {
            crate::outcomes::note_read(&st, id, path, false);
        }
    });
}

fn with_session<R>(st: &AppState, sid: &str, f: impl FnOnce(&mut McpSession) -> R) -> Option<R> {
    st.mcp
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(sid)
        .map(f)
}

/// The client cancelled call `request`: if it is a start, its answer is kept for a retry.
fn gave_up(st: &AppState, sid: &str, request: &str) {
    with_session(st, sid, |s| {
        for c in &mut s.starts {
            if c.request == request {
                c.cancelled = true;
            }
        }
    });
}

/// A call's future dropped before it answered: its socket closed (Claude Code resets a call's
/// socket 60 s after it sent it; at its default timeout that is the only sign it gave up). A start
/// the call still holds that waits for work stops and takes nothing for a client that may be gone;
/// any other is kept for a retry as if cancelled. A start a retry took over is that retry's.
struct Unanswered<'a> {
    st: &'a AppState,
    sid: &'a str,
    request: &'a str,
    armed: bool,
}

impl Drop for Unanswered<'_> {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        with_session(self.st, self.sid, |s| {
            let Some(i) = s.starts.iter().position(|c| c.request == self.request) else {
                return; // a retry took it over
            };
            if s.starts[i].done.borrow().is_none() && s.starts[i].phase.stop() {
                s.starts.remove(i).stop.abort();
            } else {
                s.starts[i].cancelled = true;
            }
        });
    }
}

/// Whether the task `d` gave is still this agent's under the generation it was given at.
async fn still_open(st: &AppState, d: &Done) -> bool {
    let (status, out) = inner(st, "GET", &format!("/v1/tasks/{}", d.task), None, None).await;
    status.is_success()
        && matches!(out["task"]["status"].as_str(), Some("open" | "conflicted"))
        && out["task"]["generation"].as_i64() == d.generation
}

/// `start_task` (F10): a retry of a start this session cancelled gets that start's answer,
/// waiting for it while it still runs; any other call starts as before. The start runs on a task
/// of its own while a call holds it (see `Unanswered`).
async fn start_tool(
    st: &AppState,
    sid: &str,
    s: &McpSession,
    args: &Value,
    request: &str,
) -> Result<Result<String, String>, RpcError> {
    let asked = json!({"repo": args["repo"], "title": args["title"], "goal": args["goal"]});
    let mut unanswered = Unanswered {
        st,
        sid,
        request,
        armed: true,
    };
    // the newest cancelled start that asked the same, and gave a task or still runs; it is now
    // this call's, so a cancelled retry leaves it to the next one
    let earlier = with_session(st, sid, |s| {
        let c =
            s.starts.iter_mut().rev().find(|c| {
                c.cancelled && c.asked == asked && !matches!(*c.done.borrow(), Some(None))
            })?;
        c.request = request.to_owned();
        c.cancelled = false;
        Some(c.done.clone())
    })
    .flatten();
    let mut cancelled = false;
    if let Some(mut done) = earlier {
        let gave = match done.wait_for(Option::is_some).await {
            Ok(d) => d.clone().flatten(),
            Err(_) => None, // the start stopped
        };
        if let Some(d) = gave
            && still_open(st, &d).await
        {
            unanswered.armed = false;
            return Ok(Ok(d.text));
        }
        // nothing to hand over: start anew, still cancelled if this call was cancelled meanwhile;
        // a call whose entry a later retry took over was cancelled, and that retry starts instead
        let entry = with_session(st, sid, |s| {
            let i = s.starts.iter().position(|c| c.request == request)?;
            Some(s.starts.remove(i).cancelled)
        })
        .flatten();
        match entry {
            Some(c) => cancelled = c,
            None => {
                unanswered.armed = false;
                return Ok(Err(
                    "start_task was cancelled; a later call took it over".into()
                ));
            }
        }
    }

    let (tx, rx) = tokio::sync::watch::channel(None);
    let phase = crate::routing_api::NextPhase::default();
    let run = {
        let (st, sid, s, args, phase) = (
            st.clone(),
            sid.to_owned(),
            s.clone(),
            args.clone(),
            phase.clone(),
        );
        // a spawned task does not inherit the request's caller
        let caller = crate::ext::current_caller();
        tokio::spawn(async move {
            let ran = run_tool(&st, &sid, &s, "start_task", &args, Some(phase));
            let ran = crate::ext::CALLER.scope(caller, ran).await;
            let done = match &ran {
                Ok(Ran {
                    text: Ok(text),
                    started: Some((task, generation)),
                }) => Some(Done {
                    text: text.clone(),
                    task: task.clone(),
                    generation: *generation,
                }),
                _ => None,
            };
            let _ = tx.send(Some(done));
            ran
        })
    };
    with_session(st, sid, |s| {
        s.starts.push(StartCall {
            request: request.to_owned(),
            asked,
            cancelled,
            done: rx,
            stop: run.abort_handle(),
            phase,
        });
        // the oldest finished one goes; one that runs stays until it is done
        if s.starts.len() > SESSION_STARTS
            && let Some(i) = s.starts.iter().position(|c| c.done.borrow().is_some())
        {
            s.starts.remove(i);
        }
    });
    let ran = run.await;
    unanswered.armed = false;
    let ran = ran.map_err(|e| RpcError {
        code: INTERNAL_ERROR,
        message: format!("start_task stopped: {e}"),
    })?;
    Ok(ran?.text)
}

async fn call_tool(
    st: &AppState,
    sid: &str,
    s: &McpSession,
    params: &Value,
    request: &Value,
) -> Result<Value, RpcError> {
    let name = params["name"].as_str().unwrap_or_default();
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let size = serde_json::to_vec(&args)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    if size > MAX_ARGUMENTS_BYTES {
        return Err(invalid(format!(
            "arguments are {size} bytes; at most {MAX_ARGUMENTS_BYTES}"
        )));
    }
    // A shared name was refused at registration, so this search cannot hide a Community tool.
    if let Some(ext) = st.mcp_tools.iter().find(|t| t.name == name) {
        check_args(&ext.input_schema, &args)?;
        check_sizes(&args)?;
        let (text, is_error) = match ext.handler.call(&s.agent, args).await {
            Ok(text) => (text, false),
            Err(text) => (text, true),
        };
        return Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}));
    }
    let tools = tools();
    let Some(tool) = tools
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t["name"] == name)
    else {
        return Err(invalid(format!("unknown tool: {name}")));
    };
    check_args(&tool["inputSchema"], &args)?;
    // a server with a token may be another machine's, and takes a project with `av send`
    if st.token.is_none() && st.store.list_repos().await.is_ok_and(|r| r.is_empty()) {
        return Ok(json!({"content": [{"type": "text", "text": NO_PROJECT}], "isError": true}));
    }
    let mut args = args;
    let fit_note = fit_tool_summaries(name, &mut args);
    check_sizes(&args)?;
    if let Some(given) = args["task_id"].as_str() {
        args["task_id"] = json!(task_ref(st, given).await?);
    }
    let ran = if name == "start_task" {
        start_tool(st, sid, s, &args, &request.to_string()).await?
    } else {
        run_tool(st, sid, s, name, &args, None).await?.text
    };
    let (text, is_error) = match ran {
        Ok(mut text) => {
            if let Some(note) = fit_note {
                text.push('\n');
                text.push_str(&note);
            }
            (text, false)
        }
        Err(text) => (text, true),
    };
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
}

/// `X-Av-Task` pins a new session to an existing task, as if it had claimed it: tools default to
/// that task and write under its current generation. The benchmark's av arms use it, so the
/// agent's prompt need not name the task.
async fn pinned_task(
    st: &AppState,
    headers: &HeaderMap,
) -> Result<Option<(String, i64)>, RpcError> {
    let Some(raw) = headers.get("x-av-task") else {
        return Ok(None);
    };
    let id = raw
        .to_str()
        .ok()
        .and_then(|v| Uuid::parse_str(v.trim()).ok())
        .ok_or_else(|| invalid("X-Av-Task is not a task id"))?;
    match st.store.get_task(margincode_core::TaskId(id)).await {
        Ok(task) => Ok(Some((id.to_string(), task.generation))),
        Err(_) => Err(invalid(format!("X-Av-Task: no task {id}"))),
    }
}

async fn initialize(
    st: &AppState,
    headers: &HeaderMap,
    params: &Value,
) -> Result<(String, Value), (StatusCode, RpcError)> {
    let pinned = pinned_task(st, headers)
        .await
        .map_err(|e| (StatusCode::OK, e))?;
    let own_name = headers
        .get("x-av-agent")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|a| !a.is_empty());
    let named = own_name.is_some();
    let client = params["clientInfo"]["name"].as_str().map(str::to_owned);
    let agent = own_name
        .or(params["clientInfo"]["name"].as_str())
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .unwrap_or("mcp")
        .to_owned();
    // Resolve profile aliases (`av agent set --alias`) so routing, ownership and fencing use one name.
    let mut agent = match st.store.list_profiles().await {
        Ok(profiles) => margincode_core::routing::resolve(&profiles, &agent)
            .map(|p| p.name.clone())
            .unwrap_or(agent),
        Err(_) => agent,
    };
    st.own_name(&mut agent)
        .await
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, invalid(e.to_string())))?;
    st.may_act_as(&agent)
        .await
        .map_err(|e| (StatusCode::UNPROCESSABLE_ENTITY, invalid(e.to_string())))?;
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = PROTOCOL_VERSIONS
        .into_iter()
        .find(|v| *v == asked)
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    let sid = Uuid::new_v4().to_string();
    {
        let mut map = st.mcp.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, s| s.last_used.elapsed() < SESSION_IDLE);
        map.insert(
            sid.clone(),
            McpSession {
                caller: crate::ext::current_caller(),
                agent,
                named,
                client,
                protocol: version,
                tasks: pinned.map(|(t, g)| (t, Some(g))).into_iter().collect(),
                starts: Vec::new(),
                last_used: Instant::now(),
            },
        );
    }
    Ok((
        sid,
        json!({
            "protocolVersion": version,
            "capabilities": {"tools": {"listChanged": false}},
            "serverInfo": {"name": "Margincode", "version": env!("CARGO_PKG_VERSION")},
            "instructions": INSTRUCTIONS,
        }),
    ))
}

pub(crate) async fn post(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return http(
            StatusCode::BAD_REQUEST,
            reply(
                &Value::Null,
                Err(RpcError {
                    code: PARSE_ERROR,
                    message: "not JSON".into(),
                }),
            ),
        );
    };
    let id = msg.get("id").cloned();
    let method = msg["method"].as_str().unwrap_or_default().to_owned();
    if !msg.is_object() || method.is_empty() {
        return http(
            StatusCode::BAD_REQUEST,
            reply(
                &id.unwrap_or(Value::Null),
                Err(RpcError {
                    code: INVALID_REQUEST,
                    message: "expected one JSON-RPC request object (batches are not supported)"
                        .into(),
                }),
            ),
        );
    }
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    if method == "initialize" {
        let (sid, result) = match initialize(&st, &headers, &params).await {
            Ok(ok) => ok,
            Err((status, e)) => return http(status, reply(&id.unwrap_or(Value::Null), Err(e))),
        };
        let mut resp = http(
            StatusCode::OK,
            reply(&id.unwrap_or(Value::Null), Ok(result)),
        );
        resp.headers_mut()
            .insert(SESSION_HEADER, sid.parse().expect("uuid is a valid header"));
        return resp;
    }
    let Some(sid) = headers.get(SESSION_HEADER).and_then(|v| v.to_str().ok()) else {
        return http(
            StatusCode::BAD_REQUEST,
            reply(
                &id.unwrap_or(Value::Null),
                Err(RpcError {
                    code: INVALID_REQUEST,
                    message: "missing Mcp-Session-Id: call initialize first".into(),
                }),
            ),
        );
    };
    let Some(session) = session(&st, sid) else {
        return http(
            StatusCode::NOT_FOUND,
            reply(
                &id.unwrap_or(Value::Null),
                Err(RpcError {
                    code: SESSION_NOT_FOUND,
                    message: "Session not found: initialize again".into(),
                }),
            ),
        );
    };
    if let Some(s) = st
        .mcp
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_mut(sid)
    {
        s.last_used = Instant::now();
    }
    let Some(id) = id else {
        // a notification (`notifications/initialized`, cancellations): nothing to answer; a
        // cancelled start is kept for the session's retry (F10)
        if method == "notifications/cancelled" {
            gave_up(&st, sid, &params["requestId"].to_string());
        }
        return StatusCode::ACCEPTED.into_response();
    };
    let outcome = match method.as_str() {
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": listed_tools(&st, session.protocol)})),
        "tools/call" => call_tool(&st, sid, &session, &params, &id).await,
        other => Err(RpcError {
            code: METHOD_NOT_FOUND,
            message: format!("method not supported: {other}"),
        }),
    };
    http(StatusCode::OK, reply(&id, outcome))
}

/// `GET /mcp` would open a server-to-client stream; this server never sends unprompted messages.
pub(crate) async fn get() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}

pub(crate) async fn delete(State(st): State<AppState>, headers: HeaderMap) -> Response {
    let removed = headers
        .get(SESSION_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|sid| session(&st, sid).is_some())
        .and_then(|sid| st.mcp.lock().unwrap_or_else(|e| e.into_inner()).remove(sid));
    match removed {
        Some(s) => {
            // its client is done: a start still waiting for work takes nothing
            for c in &s.starts {
                if c.done.borrow().is_none() && c.phase.stop() {
                    c.stop.abort();
                }
            }
            StatusCode::NO_CONTENT.into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
