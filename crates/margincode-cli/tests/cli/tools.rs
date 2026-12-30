//! What each coding tool needs from av's hooks and files, with the payloads the tools really send
//! (Codex 0.180.0, Grok Build 1.0.122, Gemini CLI 0.74.1, on Linux, 2026-12-30).

use serde_json::{Value, json};

use super::*;

/// A session id no other test and no earlier run uses: the hooks keep files under it.
fn session(name: &str) -> String {
    format!("{name}-{}", uuid::Uuid::new_v4().simple())
}

fn hook(d: &Daemon, cwd: &Path, env: &[(&str, &str)], sub: &str, input: &Value) -> String {
    ok(av_stdin_env(
        &d.url,
        cwd,
        env,
        &["hook", sub],
        &input.to_string(),
    ))
}

fn answer(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text:?}"))
}

/// Codex's shell runs in a sandbox without a network, so what av asks it to run there fails.
#[test]
fn codex_is_asked_to_record_with_avs_tool_and_not_in_its_shell() {
    let (d, _scratch) = memory_only();
    let id = session("codex");
    let input = |event: &str, own: Value| {
        let mut v = json!({"session_id": id, "cwd": d.src, "hook_event_name": event,
                           "model": "gpt-6-sol", "permission_mode": "default",
                           "transcript_path": "/x.jsonl"});
        v.as_object_mut()
            .unwrap()
            .extend(own.as_object().unwrap().clone());
        v
    };
    let brief = hook(
        &d,
        &d.src,
        &[],
        "session-start",
        &input("SessionStart", json!({"source": "startup"})),
    );
    let line = brief
        .lines()
        .find(|l| l.starts_with("av: before your final message"))
        .unwrap_or_else(|| panic!("{brief}"));
    assert!(
        line.contains("av's MCP tool `record`") && line.contains("\"repo\": \"demo\""),
        "{line}"
    );
    assert!(!line.contains("--json"), "{line}");
    let example = answer(&line[line.find('{').unwrap()..line.rfind("}]}").unwrap() + 3]);
    assert_eq!(
        example["anchors"],
        json!([{"path": "src/app.py", "symbol": "changed_fn"}, {"path": "src/app.py"}])
    );

    std::fs::write(d.src.join("app/greeter.py"), "print('hello')\n").unwrap();
    let asked = answer(&hook(
        &d,
        &d.src,
        &[],
        "stop",
        &input("Stop", json!({"turn_id": "t-1", "stop_hook_active": false})),
    ));
    let reason = asked["reason"].as_str().unwrap();
    assert!(
        reason.contains("av's MCP tool `record`") && reason.contains("\"repo\": \"demo\""),
        "{reason}"
    );
    assert!(!reason.contains("--json"), "{reason}");
}

/// Claude Code asks its person about each `av record --json` in the shell, and has no "don't ask
/// again" for a command with quotes in braces. For av's tool it has.
#[test]
fn claude_code_is_asked_to_record_with_avs_tool_once_it_has_it() {
    let (d, _scratch) = memory_only();
    let home = TempDir::new().unwrap();
    let claude = |own: &[(&str, &str)], sub: &str, input: &Value| {
        let mut env = vec![
            ("HOME", home.path().to_str().unwrap()),
            ("CLAUDE_CONFIG_DIR", ""),
            ("CLAUDE_CODE_SESSION_ATTENDED", "1"),
            ("CLAUDE_PROJECT_DIR", d.src.to_str().unwrap()),
        ];
        env.extend(own);
        hook(&d, &d.src, &env, sub, input)
    };
    let line = |own: &[(&str, &str)], id: &str| {
        let brief = claude(
            own,
            "session-start",
            &json!({"session_id": id, "cwd": d.src, "hook_event_name": "SessionStart",
                    "source": "startup"}),
        );
        let line = brief
            .lines()
            .find(|l| l.starts_with("av: before your final message"));
        line.unwrap_or_else(|| panic!("{brief}")).to_owned()
    };
    let shell = line(&[], &session("claude"));
    assert!(shell.contains("av record --json -"), "{shell}");

    let config = r#"{"mcpServers": {"av": {"type": "http", "url": "http://127.0.0.1:1/mcp"}}}"#;
    std::fs::write(home.path().join(".claude.json"), config).unwrap();
    let nobody = [("CLAUDE_CODE_SESSION_ATTENDED", "0")];
    let shell = line(&nobody, &session("claude"));
    assert!(shell.contains("av record --json -"), "{shell}");

    let id = session("claude");
    let tool = line(&[], &id);
    assert!(
        tool.contains("`mcp__av__record`") && tool.contains("\"repo\": \"demo\""),
        "{tool}"
    );
    assert!(!tool.contains("--json"), "{tool}");
    std::fs::write(d.src.join("app/greeter.py"), "print('hello')\n").unwrap();
    let asked = answer(&claude(
        &[],
        "stop",
        &json!({"session_id": id, "cwd": d.src, "hook_event_name": "Stop",
                "stop_hook_active": false}),
    ));
    let reason = asked["reason"].as_str().unwrap();
    assert!(
        reason.contains("`mcp__av__record`") && !reason.contains("--json"),
        "{reason}"
    );
}

#[test]
fn codex_in_a_task_is_asked_to_record_with_avs_tool() {
    let (d, ws, _scratch) = started();
    let task = task_file(&ws)["task"].as_str().unwrap().to_owned();
    let id = session("codex");
    let input = |event: &str| {
        json!({"session_id": id, "cwd": ws, "hook_event_name": event, "model": "gpt-6-sol",
               "source": "startup", "turn_id": "t-1", "stop_hook_active": false})
    };
    let brief = hook(&d, &ws, &[], "session-start", &input("SessionStart"));
    let line = brief
        .lines()
        .find(|l| l.starts_with("av: before your final message"))
        .unwrap_or_else(|| panic!("{brief}"));
    let named = format!("\"task_id\": \"{task}\"");
    assert!(
        line.contains("av's MCP tool `record`") && line.contains(&named),
        "{line}"
    );
    std::fs::write(
        ws.join("app/greeter.py"),
        "class Greeter:\n    def hello(self, name):\n        return name.upper()\n",
    )
    .unwrap();
    let asked = answer(&hook(&d, &ws, &[], "stop", &input("Stop")));
    let reason = asked["reason"].as_str().unwrap();
    assert!(
        reason.contains("av's MCP tool `record`") && reason.contains(&named),
        "{reason}"
    );
    assert!(
        !reason.contains("av record") && !reason.contains("av submit"),
        "{reason}"
    );
}

/// What Grok sends with every event: its own names, and Claude Code's beside them.
fn grok_input(cwd: &Path, session: &str, event: &str, own: Value) -> Value {
    let own_name = match event {
        "SessionStart" => "session_start",
        "PreToolUse" => "pre_tool_use",
        "PostToolUse" => "post_tool_use",
        _ => "stop",
    };
    let mut v = json!({"hookEventName": own_name, "hook_event_name": event, "sessionId": session,
                       "session_id": session, "cwd": cwd, "workspaceRoot": cwd,
                       "permissionMode": "default", "permission_mode": "default",
                       "timestamp": "2026-12-30T04:34:05Z"});
    v.as_object_mut()
        .unwrap()
        .extend(own.as_object().unwrap().clone());
    v
}

/// Grok Build shows its model nothing of a SessionStart hook, and runs that hook beside the first
/// tool call, or not at all (`grok -p`).
#[test]
fn grok_gets_the_brief_once_with_its_first_tool_call() {
    let (d, _scratch) = memory_only();
    ok(av(
        &d,
        &d.src,
        &[
            "record",
            "--kind",
            "attempt",
            "--summary",
            "caching greetings went stale",
            "--anchor",
            "app/greeter.py",
        ],
    ));
    let home = TempDir::new().unwrap();
    let id = session("grok");
    let env = [
        ("GROK_HOOK_EVENT", "x"),
        ("GROK_SESSION_ID", id.as_str()),
        ("CLAUDE_PROJECT_DIR", d.src.to_str().unwrap()),
        ("AV_HOME", home.path().to_str().unwrap()),
    ];
    let run = |sub: &str, event: &str, own: Value| {
        hook(&d, &d.src, &env, sub, &grok_input(&d.src, &id, event, own))
    };
    let call = |id: &str| {
        json!({"tool_name": "run_terminal_command", "tool_use_id": id,
               "tool_input": {"command": "ls"}})
    };
    let last = || std::fs::read_to_string(home.path().join("last-notes.json")).unwrap_or_default();

    let said = run("session-start", "SessionStart", json!({"source": "new"}));
    assert_eq!(
        (said.as_str(), last().as_str()),
        ("", ""),
        "it reaches nobody"
    );
    let first = answer(&run("session-start", "PreToolUse", call("c-1")));
    let told = &first["hookSpecificOutput"];
    assert_eq!(told["hookEventName"], "PreToolUse", "{first}");
    let brief = told["additionalContext"].as_str().unwrap();
    assert!(
        brief.contains("caching greetings went stale")
            && brief.contains("av: before your final message"),
        "{brief}"
    );
    assert!(
        last().contains("grok") && !last().contains("antigravity"),
        "{}",
        last()
    );
    assert_eq!(run("session-start", "PreToolUse", call("c-2")), "");
    let late = run("session-start", "SessionStart", json!({"source": "load"}));
    assert_eq!(late, "");
    assert_eq!(run("session-start", "PreToolUse", call("c-3")), "");
}

#[test]
fn grok_is_answered_as_claude_code_is_when_it_reads_edits_and_stops() {
    let (d, _scratch) = memory_only();
    let args = ["record", "--kind", "note", "--summary", "greet in one line"];
    ok(av(
        &d,
        &d.src,
        &[&args[..], &["--anchor", "app/greeter.py"]].concat(),
    ));
    let id = session("grok");
    let env = [("GROK_HOOK_EVENT", "x"), ("GROK_SESSION_ID", id.as_str())];
    let run = |sub: &str, event: &str, own: Value| {
        hook(&d, &d.src, &env, sub, &grok_input(&d.src, &id, event, own))
    };
    let file = d.src.join("app/greeter.py");
    let read = json!({"tool_name": "read_file", "tool_use_id": "r-1",
                      "tool_input": {"target_file": file}});
    let notes = answer(&run("pre-read", "PreToolUse", read));
    let notes = notes["hookSpecificOutput"]["additionalContext"].as_str();
    assert!(notes.unwrap().contains("greet in one line"), "{notes:?}");

    run(
        "session-start",
        "PreToolUse",
        json!({"tool_name": "search_replace", "tool_use_id": "e-1",
        "tool_input": {"file_path": file}}),
    );
    std::fs::write(&file, "print('hello')\n").unwrap();
    let edit = json!({"tool_name": "search_replace", "tool_use_id": "e-1",
                      "tool_input": {"file_path": file}, "tool_response": {}});
    assert_eq!(run("post-edit", "PostToolUse", edit), "");
    let end = |reason: &str| json!({"reason": reason, "stop_hook_active": false});
    assert_eq!(
        run("stop", "Stop", end("shutdown")),
        "",
        "the session is over"
    );
    let asked = answer(&run("stop", "Stop", end("end_turn")));
    assert_eq!(asked["decision"], "block", "{asked}");
    assert!(
        asked["reason"].as_str().unwrap().contains("av record"),
        "{asked}"
    );
}

/// Gemini CLI takes a SessionStart hook's text only as JSON (plain text goes to the person's
/// screen), and says what it is in the environment alone, beside Claude Code's variable.
#[test]
fn gemini_gets_the_brief_as_json_and_is_asked_once_for_what_it_learned() {
    let (d, _scratch) = memory_only();
    let args = ["record", "--kind", "note", "--summary", "greet in one line"];
    ok(av(
        &d,
        &d.src,
        &[&args[..], &["--anchor", "app/greeter.py"]].concat(),
    ));
    let home = TempDir::new().unwrap();
    let id = session("gemini");
    let env = [
        ("AV_AGENT", "gemini"),
        ("GEMINI_SESSION_ID", id.as_str()),
        ("CLAUDE_PROJECT_DIR", d.src.to_str().unwrap()),
        ("AV_HOME", home.path().to_str().unwrap()),
    ];
    let run = |sub: &str, event: &str, own: Value| {
        let mut v = json!({"session_id": id, "transcript_path": "/x.jsonl", "cwd": d.src,
                           "hook_event_name": event, "timestamp": "2026-12-30T07:55:56.347Z"});
        v.as_object_mut()
            .unwrap()
            .extend(own.as_object().unwrap().clone());
        hook(&d, &d.src, &env, sub, &v)
    };
    let first = answer(&run(
        "session-start",
        "SessionStart",
        json!({"source": "startup"}),
    ));
    let told = &first["hookSpecificOutput"];
    assert_eq!(told["hookEventName"], "SessionStart", "{first}");
    let brief = told["additionalContext"].as_str().unwrap();
    assert!(brief.contains("greet in one line"), "{brief}");
    let last = std::fs::read_to_string(home.path().join("last-notes.json")).unwrap();
    assert!(
        last.contains("gemini") && !last.contains("claude-code"),
        "{last}"
    );

    std::fs::write(d.src.join("app/greeter.py"), "print('hello')\n").unwrap();
    let end = |again: bool| {
        json!({"prompt": "greet", "prompt_response": "Done.",
                                   "stop_hook_active": again})
    };
    let asked = answer(&run("stop", "AfterAgent", end(false)));
    assert_eq!(asked["decision"], "block", "{asked}");
    assert!(
        asked["reason"].as_str().unwrap().contains("av record"),
        "{asked}"
    );
    let shown = asked["systemMessage"].as_str().unwrap();
    assert!(
        shown.contains("no error") && !shown.contains("av record"),
        "{shown}"
    );
    assert_eq!(run("stop", "AfterAgent", end(true)), "");
}

/// Claude Code's NotebookEdit names its file `notebook_path`.
#[test]
fn a_notebook_edit_brings_the_files_notes_and_checkpoints_its_task() {
    let (d, ws, scratch) = started();
    let notebook = ws.join("app/explore.ipynb");
    std::fs::write(&notebook, r#"{"cells": [], "nbformat": 4}"#).unwrap();
    let args = [
        "record",
        "--kind",
        "attempt",
        "--summary",
        "plotting every hour hid the weekends",
        "--anchor",
        "app/explore.ipynb",
    ];
    ok(av(&d, &d.src, &args));
    let id = session("cc");
    // a session opened elsewhere: only the call says which task it is
    let run = |sub: &str, event: &str| {
        let input = json!({"session_id": id, "cwd": scratch.path(), "hook_event_name": event,
            "tool_name": "NotebookEdit", "tool_use_id": "n-1", "tool_input": {
                "notebook_path": notebook, "cell_id": "a", "new_source": "1", "edit_mode": "replace"}});
        hook(&d, scratch.path(), &[], sub, &input)
    };
    let told = answer(&run("pre-read", "PreToolUse"));
    let told = told["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(
        told.contains("plotting every hour hid the weekends"),
        "{told}"
    );

    let before = last_checkpoint_ms(&ws);
    run("post-edit", "PostToolUse");
    assert_ne!(last_checkpoint_ms(&ws), before);
}
