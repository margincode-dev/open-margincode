//! Tasks that wait for an agent, as a session's hooks tell of them.

use std::io::Write as _;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::*;

/// One computer: a project with a task on its list, and its own av home.
pub struct Computer {
    pub d: Daemon,
    project: TempDir,
    pub home: TempDir,
}

impl Computer {
    pub fn new() -> Computer {
        let (d, project) = project_elsewhere();
        let home = TempDir::new().unwrap();
        Computer { d, project, home }
    }

    pub fn here(&self) -> PathBuf {
        self.project.path().join("demo")
    }

    fn post(&self, title: &str) {
        let args = ["post", "--repo", "demo", "--title", title, "--goal", "g"];
        ok(av(&self.d, &self.here(), &args));
    }

    pub fn av(&self, args: &[&str], env: &[(&str, &str)]) -> Command {
        let mut cmd = av_command(&self.d.url, &self.here());
        cmd.args(args)
            .env("AV_HOME", self.home.path())
            .envs(env.iter().copied());
        cmd
    }

    /// `av hook SUB` as an open Claude Code window runs it.
    pub fn hook(&self, sub: &str, input: &Value, env: &[(&str, &str)]) -> Child {
        let mut child = self
            .av(&["hook", sub], &CLAUDE)
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        child
    }

    pub fn start(&self, session: &str, env: &[(&str, &str)]) -> String {
        let input = json!({"hook_event_name": "SessionStart", "session_id": session,
                           "source": "startup", "cwd": self.here()});
        let hook = self.hook("session-start", &input, env);
        ok(hook.wait_with_output().unwrap())
    }

    /// A turn of `session` ended with `said`.
    fn stopped(&self, session: &str, said: &str, continued: bool) -> Value {
        let conversation = self.home.path().join(format!("{session}.jsonl"));
        std::fs::write(&conversation, said).unwrap();
        json!({"hook_event_name": "Stop", "session_id": session, "cwd": self.here(),
               "stop_hook_active": continued, "last_assistant_message": said,
               "transcript_path": conversation})
    }

    fn idle(&self, input: &Value) -> Child {
        self.hook("idle", input, &[])
    }
}

const CLAUDE: [(&str, &str); 3] = [
    ("CLAUDE_PROJECT_DIR", "/project"),
    ("CLAUDE_CODE_SESSION_ATTENDED", "1"),
    ("AV_HOOK_IDLE_EVERY_SECS", "1"),
];
const WOKEN: Option<i32> = Some(10);

/// Its output once it ends, which it must.
fn ended(mut child: Child) -> Output {
    let by = Instant::now() + HANG;
    while child.try_wait().unwrap().is_none() {
        assert!(Instant::now() < by, "still looking");
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

fn looks_on(child: &mut Child) {
    std::thread::sleep(Duration::from_secs(4));
    assert!(child.try_wait().unwrap().is_none(), "it stopped looking");
}

#[test]
fn a_new_session_tells_its_person_what_waits_and_its_agent_not_to_start_it() {
    let c = Computer::new();
    let told: Value = serde_json::from_str(&c.start("a", &[])).unwrap();
    assert_eq!(
        told["systemMessage"],
        "1 task is waiting in demo: \"Improve greeting\". Say \"take the next task\" to have it \
         done here."
    );
    let agent = told["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(agent.contains("Do not start it by yourself"), "{agent}");
    let id = agent.split("--item ").nth(1).unwrap();
    let id = id.split(['.', ' ']).next().unwrap();

    assert!(!c.start("b", &[]).contains("waiting"), "told this morning");
    let took = ok(c.av(&["next", "--item", id], &[]).output().unwrap());
    assert!(took.contains(".av/tasks/improve-greeting"), "{took}");
    let gone = ok(c.av(&["next", "--item", id], &[]).output().unwrap());
    assert!(gone.contains("is not waiting: "), "{gone}");
}

#[test]
fn a_session_whose_person_is_shown_nothing_has_its_agent_say_what_waits() {
    let c = Computer::new();
    for quiet in [
        ("AV_AGENT", "claude"),
        ("CLAUDE_CODE_SESSION_ATTENDED", "0"),
        ("AV_HOOK_WAITING", "0"),
    ] {
        assert!(!c.start("q", &[quiet]).contains("waiting"), "{quiet:?}");
    }
    let said = c.start("g", &[("GROK_SESSION_ID", "g")]);
    assert!(
        said.contains("Say so to the user in one line with your first answer and ask"),
        "{said}"
    );
}

#[test]
fn an_idle_window_wakes_its_agent_to_ask_about_a_task_that_was_added() {
    let c = Computer::new();
    c.start("a", &[]);
    let mut idle = c.idle(&c.stopped("a", "Hello.", false));
    let mut other = c.idle(&c.stopped("b", "Hello.", false));
    looks_on(&mut idle);
    c.post("Add a footer");
    let by = Instant::now() + HANG;
    let (woken, mut quiet) = loop {
        assert!(Instant::now() < by, "nobody asked");
        if idle.try_wait().unwrap().is_some() {
            break (idle, other);
        }
        if other.try_wait().unwrap().is_some() {
            break (other, idle);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let woken = ended(woken);
    assert_eq!(woken.status.code(), WOKEN, "{}", err(&woken));
    let asks = err(&woken);
    assert!(asks.starts_with("av: A task now waits"), "{asks}");
    assert!(asks.contains("\"Add a footer\" --item "), "{asks}");
    assert!(!asks.contains("Improve"), "told at the start: {asks}");
    looks_on(&mut quiet);
    quiet.kill().unwrap();
    quiet.wait().unwrap();
}

#[test]
fn an_idle_window_stops_looking_when_it_is_used() {
    let c = Computer::new();
    let mut idle = c.idle(&c.stopped("a", "Hello.", false));
    // the task that waited since before is not told yet: this window asks about it
    assert_eq!(ended(idle).status.code(), WOKEN);

    let answer = c.stopped("a", "Shall I?", true);
    let o = ended(c.idle(&answer));
    assert_eq!(
        o.status.code(),
        Some(0),
        "asked, and its person said nothing"
    );

    idle = c.idle(&c.stopped("a", "Fine.", false));
    looks_on(&mut idle);
    c.stopped("a", "Fine. And now this:", false);
    assert_eq!(ended(idle).status.code(), Some(0));
    c.post("Add a footer");
    let nudged = c.idle(&c.stopped("a", "Nothing to record.", true));
    assert_eq!(ended(nudged).status.code(), WOKEN, "another hook's stop");
}

#[test]
fn only_an_open_claude_code_window_without_a_task_looks() {
    let c = Computer::new();
    let stop = c.stopped("a", "Hello.", false);
    for env in [
        ("CLAUDE_CODE_SESSION_ATTENDED", ""),
        ("CLAUDE_CODE_SESSION_ATTENDED", "0"),
        ("GROK_SESSION_ID", "g"),
        ("AV_AGENT", "claude"),
        ("AV_HOOK_IDLE_SECS", "0"),
        ("AV_HOOK_WAITING", "0"),
    ] {
        let o = ended(c.hook("idle", &stop, &[env]));
        assert_eq!(o.status.code(), Some(0), "{env:?}");
    }
    let mut in_no_project = stop.clone();
    in_no_project["cwd"] = json!(c.home.path());
    assert_eq!(ended(c.idle(&in_no_project)).status.code(), Some(0));

    let stop = c.stopped("a", "Off.", false);
    let off = ok(c.av(&["hook", "idle", "--off"], &[]).output().unwrap());
    assert!(off.contains("no longer asks"), "{off}");
    assert_eq!(ended(c.idle(&stop)).status.code(), Some(0));
    ok(c.av(&["hook", "idle", "--on"], &[]).output().unwrap());

    let took = ok(c.av(&["next"], &[]).output().unwrap());
    let dir = took.lines().next().unwrap().replace("workspace: ", "");
    c.post("Add a footer");
    let mut in_a_task = stop.clone();
    in_a_task["cwd"] = json!(dir);
    in_a_task["last_assistant_message"] = json!("In a task.");
    assert_eq!(ended(c.idle(&in_a_task)).status.code(), Some(0));
    // (a stop with other words: the copies of one hook on one stop take turns)
    let stop = c.stopped("a", "Hello again.", false);
    assert_eq!(ended(c.idle(&stop)).status.code(), WOKEN);
}
