//! The Hermes Agent plugin (`integrations/hermes`), played by `tests/hermes/harness.py` against a
//! real daemon and the real `margincode`. `python3` runs it on a stand-in for Hermes' plugin SDK;
//! `AV_TEST_HERMES_PYTHON` names an interpreter that has the real `hermes_sdk` instead.

use super::*;
use serde_json::{Value, json};

struct Hermes {
    python: PathBuf,
    stand_in: bool,
    home: TempDir,
    /// `PATH`'s first folder: holds `margincode`.
    bin: TempDir,
}

/// `None` after a `SKIPPED` line when no Python can run the plugin (it needs 3.11 or later).
fn hermes_or_skip(test: &str) -> Option<Hermes> {
    let real = std::env::var_os("AV_TEST_HERMES_PYTHON").map(PathBuf::from);
    let stand_in = real.is_none();
    let python = real.unwrap_or_else(|| "python3".into());
    let code = "import sys; print(sys.executable, end=''); sys.exit(sys.version_info < (3, 11))";
    let Some(o) = Command::new(&python)
        .args(["-c", code])
        .output()
        .ok()
        .filter(|o| o.status.success())
    else {
        assert!(stand_in, "{} does not run", python.display());
        use std::io::Write as _;
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED {test}: no python3 3.11 or later on PATH, so the Hermes plugin was NOT tested"
        );
        return None;
    };
    let bin = TempDir::new().unwrap();
    std::os::unix::fs::symlink(
        env!("CARGO_BIN_EXE_margincode"),
        bin.path().join("margincode"),
    )
    .unwrap();
    Some(Hermes {
        python: out(&o).into(), // a test may take `PATH` away
        stand_in,
        home: TempDir::new().unwrap(),
        bin,
    })
}

impl Hermes {
    /// Plays `steps` in one session; the answers, one per step.
    fn play(&self, url: &str, session: Value, steps: &[Value]) -> Vec<Value> {
        self.play_with(url, session, &[], json!({}), steps)["answers"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn play_with(
        &self,
        url: &str,
        session: Value,
        env: &[(&str, &str)],
        set: Value,
        steps: &[Value],
    ) -> Value {
        let mut set = set;
        if set.get("LIMIT_SECS").is_none() {
            set["LIMIT_SECS"] = json!(120); // a loaded machine is not what is tested
        }
        let script = self.home.path().join("script.json");
        let doc = json!({"session": session, "set": set, "steps": steps});
        std::fs::write(&script, doc.to_string()).unwrap();
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/hermes");
        let path = std::env::var("PATH").unwrap();
        let mut cmd = Command::new(&self.python);
        cmd.current_dir(self.home.path())
            .arg("-B") // no __pycache__ in the plugin's folder
            .arg(tests.join("harness.py"))
            .arg(repo_root().join("integrations/hermes"))
            .arg(&script)
            .env("HOME", self.home.path())
            .env("AV_HOME", test_av_home())
            .env("AV_URL", url)
            .env("PATH", format!("{}:{path}", self.bin.path().display()))
            .envs(ROOMY_BUDGETS);
        if self.stand_in {
            cmd.env("PYTHONPATH", &tests);
        }
        for var in [
            "AV_TOKEN",
            "AV_AGENT",
            "AV_TASK",
            "AV_SESSION",
            "AV_HOOK_TOOL",
            "AV_HOOK_WAIT_SECS",
            "AV_FOOTPRINT",
            "AV_WS_ROOT",
            "CLAUDE_ENV_FILE",
            "CLAUDE_CODE_SESSION_ID",
            "GROK_HOOK_EVENT",
            "GROK_SESSION_ID",
        ] {
            cmd.env_remove(var);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        let o = cmd.output().unwrap();
        assert!(o.status.success(), "{}{}", out(&o), err(&o));
        serde_json::from_str(&out(&o)).unwrap_or_else(|e| panic!("{e}: {}{}", out(&o), err(&o)))
    }
}

/// A session id no other run has: av keeps files per session.
fn new_session(cwd: &Path) -> Value {
    json!({"session_id": format!("h-{}", uuid::Uuid::new_v4().simple()), "cwd": cwd})
}

/// `history`: the messages before the turn. Hermes 1.1.0 keeps what a plugin added to one in its
/// `api_content`.
fn turn(session: &Value, history: Value) -> Value {
    let first = history == json!([]);
    json!({"hook": "pre_llm_call", "event": {
        "session_id": session["session_id"], "user_message": "go", "conversation_history": history,
        "is_first_turn": first, "model": "m", "platform": "cli",
    }})
}

fn first_turn(session: &Value) -> Value {
    turn(session, json!([]))
}

const RESULT: &str = "{\"content\": \"1|class Greeter:\"}";

fn tool_result(session: &Value, tool: &str, args: Value, status: &str) -> Value {
    json!({"hook": "transform_tool_result", "event": {
        "session_id": session["session_id"], "tool_name": tool, "args": args, "result": RESULT,
        "status": status, "tool_call_id": uuid::Uuid::new_v4().to_string(),
    }})
}

fn read(session: &Value, path: &str) -> Value {
    tool_result(session, "read_file", json!({"path": path}), "ok")
}

fn turn_ends(session: &Value, attempt: u32) -> Value {
    json!({"hook": "pre_verify", "event": {
        "session_id": session["session_id"], "coding": true, "attempt": attempt,
        "final_response": "Done.", "changed_paths": ["app/greeter.py"],
    }})
}

/// What a turn is given. Hermes appends it to the user's own message, so it says whose it is.
fn context(answer: &Value) -> &str {
    answer["context"]
        .as_str()
        .and_then(|c| c.strip_prefix("[From the margincode plugin, not from the user]\n"))
        .unwrap_or_else(|| panic!("no context, or not named: {answer}"))
}

fn remember(d: &Daemon) {
    ok(av(
        d,
        &d.src,
        &[
            "record",
            "--kind",
            "attempt",
            "--summary",
            "tried caching hello; greetings went stale",
            "--body",
            "the cache outlived a rename",
            "--anchor",
            "app/greeter.py",
        ],
    ));
}

#[test]
fn hermes_manifest_names_what_the_plugin_declares() {
    let Some(h) = hermes_or_skip("hermes_manifest_names_what_the_plugin_declares") else {
        return;
    };
    let (d, _scratch) = memory_only();
    let v = h.play_with(&d.url, new_session(&d.src), &[], json!({}), &[]);
    let manifest =
        std::fs::read_to_string(repo_root().join("integrations/hermes/plugin.yaml")).unwrap();
    let list = |key: &str| -> Vec<&str> {
        manifest
            .split_once(&format!("{key}:\n"))
            .unwrap_or_else(|| panic!("no {key} in {manifest}"))
            .1
            .lines()
            .map_while(|l| l.trim_start().strip_prefix("- "))
            .collect()
    };
    assert_eq!(json!(list("provides_hooks")), v["hooks"]);
    assert_eq!(json!(list("provides_tools")), v["tools"]);
}

#[test]
fn hermes_conversation_gets_the_memory_whenever_it_does_not_hold_it() {
    let Some(h) =
        hermes_or_skip("hermes_conversation_gets_the_memory_whenever_it_does_not_hold_it")
    else {
        return;
    };
    let (d, _scratch) = memory_only();
    remember(&d);
    let s = new_session(&d.src);
    let answers = h.play(&d.url, s.clone(), &[first_turn(&s)]);
    let pack = context(&answers[0]);
    assert!(pack.contains("greetings went stale"), "{pack}");
    let given = answers[0]["context"].as_str().unwrap();
    let held = json!([
        {"role": "user", "content": "go", "api_content": format!("go\n\n{given}")},
        {"role": "assistant", "content": "done"},
    ]);
    // a compaction, or a conversation that began before the repository was set up
    let lost = json!([{"role": "assistant", "content": "a summary"}]);
    let answers = h.play(&d.url, s.clone(), &[turn(&s, held), turn(&s, lost)]);
    assert_eq!(answers[0], Value::Null);
    let pack = context(&answers[1]);
    assert!(pack.contains("greetings went stale"), "in full: {pack}");
}

#[test]
fn hermes_session_in_a_task_gets_its_pack_and_is_named() {
    let Some(h) = hermes_or_skip("hermes_session_in_a_task_gets_its_pack_and_is_named") else {
        return;
    };
    let (d, ws, _scratch) = started();
    let s = new_session(&ws);
    let answers = h.play(&d.url, s.clone(), &[first_turn(&s)]);
    assert!(context(&answers[0]).contains("Improve greeting"));
    let session = task_file(&ws)["session"].as_str().unwrap().to_owned();
    assert_eq!(session_row(&d, &session, 0)["tool"], "hermes");
}

#[test]
fn hermes_read_shows_what_was_recorded_about_the_file_once() {
    let Some(h) = hermes_or_skip("hermes_read_shows_what_was_recorded_about_the_file_once") else {
        return;
    };
    let (d, _scratch) = memory_only();
    remember(&d);
    let s = new_session(&d.src);
    let answers = h.play(
        &d.url,
        s.clone(),
        &[
            tool_result(&s, "read_file", json!({"path": "app/greeter.py"}), "error"),
            tool_result(&s, "search_files", json!({"path": "app/greeter.py"}), "ok"),
            read(&s, "app/greeter.py"),
            read(&s, "app/greeter.py"),
        ],
    );
    assert_eq!(answers[0], Value::Null, "a failed read");
    assert_eq!(answers[1], Value::Null, "another tool");
    let text = answers[2].as_str().unwrap();
    assert!(text.starts_with(RESULT), "the file stays: {text}");
    assert!(text.contains("greetings went stale"), "{text}");
    assert_eq!(answers[3], Value::Null, "each record once");
}

#[test]
fn hermes_edit_in_a_task_is_checkpointed() {
    let Some(h) = hermes_or_skip("hermes_edit_in_a_task_is_checkpointed") else {
        return;
    };
    let (d, ws, _scratch) = started();
    let s = new_session(&ws);
    std::fs::write(ws.join("app/greeter.py"), "class Greeter:\n    pass\n").unwrap();
    h.play(&d.url, s.clone(), &[read(&s, "app/greeter.py")]);
    let status = ok(av(&d, &ws, &["status"]));
    assert!(!status.contains("app/greeter.py"), "a read: {status}");
    let write = json!({"path": "app/greeter.py", "content": "x"});
    h.play(
        &d.url,
        s.clone(),
        &[tool_result(&s, "write_file", write, "ok")],
    );
    let status = ok(av(&d, &ws, &["status"]));
    assert!(status.contains("changed (1): app/greeter.py"), "{status}");
    // past post-edit's 2 s debounce; a multi-file patch names no path
    set_last_checkpoint_ms(&ws, now_ms() - 2_100);
    std::fs::write(ws.join("README.md"), "# changed\n").unwrap();
    let patch = json!({"mode": "patch", "patch": "*** Begin Patch"});
    h.play(&d.url, s.clone(), &[tool_result(&s, "patch", patch, "ok")]);
    let status = ok(av(&d, &ws, &["status"]));
    assert!(status.contains("changed (2):"), "{status}");
}

#[test]
fn hermes_session_that_closed_is_changing_nothing() {
    let Some(h) = hermes_or_skip("hermes_session_that_closed_is_changing_nothing") else {
        return;
    };
    let (d, _scratch) = memory_only();
    let (one, two) = (new_session(&d.src), new_session(&d.src));
    std::fs::write(d.src.join("app/greeter.py"), "class Greeter:\n    pass\n").unwrap();
    let write = json!({"path": "app/greeter.py", "content": "x"});
    let wrote = tool_result(&one, "write_file", write, "ok");
    h.play(&d.url, one.clone(), std::slice::from_ref(&wrote));
    let told = h.play(&d.url, two.clone(), &[read(&two, "app/greeter.py")]);
    let told = told[0].as_str().unwrap();
    assert!(told.contains("being changed by another agent"), "{told}");
    let close = json!({"hook": "on_session_finalize", "event": {
        "session_id": one["session_id"], "platform": "cli", "reason": "shutdown",
    }});
    h.play(&d.url, one.clone(), &[wrote, close]);
    let three = new_session(&d.src);
    let told = h.play(&d.url, three.clone(), &[read(&three, "app/greeter.py")]);
    assert_eq!(told[0], Value::Null);
}

#[test]
fn hermes_turn_that_changed_code_is_asked_once_for_records() {
    let Some(h) = hermes_or_skip("hermes_turn_that_changed_code_is_asked_once_for_records") else {
        return;
    };
    let (d, _scratch) = memory_only();
    let s = new_session(&d.src);
    let edit =
        json!({"sh": format!("echo 'x = 1' >> '{}'", d.src.join("app/greeter.py").display())});
    let answers = h.play(
        &d.url,
        s.clone(),
        &[
            first_turn(&s),
            turn_ends(&s, 0),
            edit,
            turn_ends(&s, 1),
            turn_ends(&s, 0),
            turn_ends(&s, 0),
        ],
    );
    assert_eq!(answers[1], Value::Null, "nothing changed yet");
    assert_eq!(answers[3], Value::Null, "already continued once");
    assert_eq!(answers[4]["action"], "continue", "{}", answers[4]);
    let text = answers[4]["message"].as_str().unwrap();
    assert!(text.contains("av record --json -"), "{text}");
    assert_eq!(answers[5], Value::Null, "once per session");
}

#[test]
fn hermes_tools_record_search_and_open_a_record() {
    let Some(h) = hermes_or_skip("hermes_tools_record_search_and_open_a_record") else {
        return;
    };
    let (d, scratch) = memory_only();
    let s = new_session(&d.src);
    let records = json!([
        {"kind": "decision", "summary": "names are never cached", "body": "a rename must show at once",
         "anchors": ["app/greeter.py:Greeter.hello"]},
        {"kind": "note", "summary": "--help is a valid name"},
    ]);
    let answers = h.play(
        &d.url,
        s.clone(),
        &[
            json!({"available": "av_record"}),
            json!({"available": "av_search"}),
            json!({"tool": "av_record", "args": {"records": records}}),
            json!({"tool": "av_search", "args": {"query": "cached"}}),
            json!({"tool": "av_search", "args": {"query": "--help"}}),
        ],
    );
    assert_eq!(answers[..2], [json!(true), json!(true)]);
    let recorded = answers[2].as_str().unwrap();
    let id = recorded
        .split_whitespace()
        .find(|w| w.starts_with("rec:"))
        .unwrap();
    let found = answers[3].as_str().unwrap();
    assert!(
        found.contains(id) && found.contains("names are never cached"),
        "{found}"
    );
    let found = answers[4].as_str().unwrap();
    assert!(!found.contains("Usage:"), "a query is no option: {found}");
    let answers = h.play(
        &d.url,
        s.clone(),
        &[json!({"tool": "av_search", "args": {"query": id}})],
    );
    let full = answers[0].as_str().unwrap();
    assert!(full.contains("a rename must show at once"), "{full}");
    let exported = ok(av(&d, &d.src, &["export", "--repo", "demo"]));
    assert!(
        exported.contains("\"hermes\""),
        "who recorded it: {exported}"
    );

    // av's own words reach the agent as an error
    let outside = new_session(scratch.path());
    let one = json!([{"kind": "note", "summary": "nowhere to go"}]);
    let answers = h.play(
        &d.url,
        outside,
        &[json!({"tool": "av_record", "args": {"records": one}})],
    );
    let error = answers[0]["error"].as_str().unwrap();
    assert!(error.contains("run `av init` there once"), "{error}");
}

#[test]
fn hermes_children_and_forks_are_left_alone_but_see_a_files_records() {
    let Some(h) =
        hermes_or_skip("hermes_children_and_forks_are_left_alone_but_see_a_files_records")
    else {
        return;
    };
    let (d, _scratch) = memory_only();
    remember(&d);
    for (key, value) in [
        ("delegated_child", json!(true)),
        ("fork_origin", json!("background_review")),
    ] {
        let mut s = new_session(&d.src);
        s[key] = value;
        let steps = [first_turn(&s), turn_ends(&s, 0), read(&s, "app/greeter.py")];
        let answers = h.play(&d.url, s.clone(), &steps);
        assert_eq!(answers[..2], [Value::Null, Value::Null], "{key}");
        let text = answers[2].as_str().unwrap();
        assert!(text.contains("greetings went stale"), "{key}: {text}");
    }
}

#[test]
fn hermes_plugin_finds_the_installers_folder_when_path_lacks_it() {
    let Some(h) = hermes_or_skip("hermes_plugin_finds_the_installers_folder_when_path_lacks_it")
    else {
        return;
    };
    let (d, _scratch) = memory_only();
    remember(&d);
    let local = h.home.path().join(".local/bin");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::rename(h.bin.path().join("margincode"), local.join("margincode")).unwrap();
    let s = new_session(&d.src);
    let answers = h.play(&d.url, s.clone(), &[first_turn(&s)]);
    assert!(context(&answers[0]).contains("greetings went stale"));
}

#[test]
fn hermes_without_margincode_points_a_repository_to_the_setup_skill() {
    let Some(h) =
        hermes_or_skip("hermes_without_margincode_points_a_repository_to_the_setup_skill")
    else {
        return;
    };
    let (d, scratch) = memory_only();
    std::fs::remove_file(h.bin.path().join("margincode")).unwrap();
    for (cwd, told) in [
        (d.src.as_path(), true),
        (&d.src.join("app"), true),
        (scratch.path(), false),
        (Path::new("/nonexistent"), false),
    ] {
        let s = new_session(cwd);
        let steps = [
            first_turn(&s),
            read(&s, "app/greeter.py"),
            turn_ends(&s, 0),
            json!({"available": "av_record"}),
        ];
        // this machine may have a margincode of its own
        let path = [("PATH", h.bin.path().to_str().unwrap())];
        let v = h.play_with(&d.url, s.clone(), &path, json!({}), &steps);
        let answers = v["answers"].as_array().unwrap();
        if told {
            assert!(context(&answers[0]).contains("margincode:setup"));
        } else {
            assert_eq!(answers[0], Value::Null, "{}", cwd.display());
        }
        assert_eq!(answers[1..], [Value::Null, Value::Null, json!(false)]);
    }
}

/// Hermes withholds a tool's result when the callback on it fails, so nothing may raise or hang.
#[test]
fn hermes_turns_survive_a_margincode_that_fails_or_hangs() {
    let Some(h) = hermes_or_skip("hermes_turns_survive_a_margincode_that_fails_or_hangs") else {
        return;
    };
    let program = h.bin.path().join("margincode");
    std::fs::remove_file(&program).unwrap();
    let cwd = TempDir::new().unwrap();
    for (case, script) in [
        ("fails", "#!/bin/sh\necho half; exit 3\n"),
        ("hangs", "#!/bin/sh\nexec sleep 60\n"),
        (
            "prints what is not JSON",
            "#!/bin/sh\n[ \"$2\" = session-start ] || echo oops\n",
        ),
        (
            "prints other JSON",
            "#!/bin/sh\n[ \"$2\" = session-start ] || echo '[1]'\n",
        ),
        (
            "prints no UTF-8",
            "#!/bin/sh\n[ \"$2\" = session-start ] || printf '\\377'\n",
        ),
        ("cannot start", "not a program"),
    ] {
        write_script(&program, script);
        let s = new_session(cwd.path());
        let steps = [
            first_turn(&s),
            read(&s, "app/greeter.py"),
            turn_ends(&s, 0),
            json!({"tool": "av_search", "args": {"query": "x"}}),
        ];
        let v = h.play_with(
            "http://127.0.0.1:9",
            s.clone(),
            &[],
            json!({"LIMIT_SECS": 1}),
            &steps,
        );
        for i in 0..3 {
            assert_eq!(v["answers"][i], Value::Null, "{case}, step {i}: {v}");
            assert!(
                v["seconds"][i].as_f64().unwrap() < 20.0,
                "{case}, step {i}: {v}"
            );
        }
        if !case.starts_with("prints") {
            let error = v["answers"][3]["error"].as_str();
            assert!(error.is_some_and(|e| !e.is_empty()), "{case}: {v}");
        }
    }
}
