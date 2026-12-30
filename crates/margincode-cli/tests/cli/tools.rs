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
