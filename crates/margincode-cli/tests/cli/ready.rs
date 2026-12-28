//! `av watch` without a command: this computer's own tool does the project's tasks.

use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, SystemTime};

use super::*;

/// A computer whose `claude` and `codex` are scripts: each appends its arguments, its `AV_AGENT` and
/// what it was told to `calls`, then runs `does` in the folder it was started in. `--version` prints
/// the file beside it, if there is one.
struct Computer {
    d: Daemon,
    project: TempDir,
    home: TempDir,
}

impl Computer {
    fn new(tools: &[&str], does: &str) -> Computer {
        Computer::on(project_elsewhere(), tools, does)
    }

    fn on((d, project): (Daemon, TempDir), tools: &[&str], does: &str) -> Computer {
        let home = TempDir::new().unwrap();
        for tool in tools {
            let path = home.path().join(tool);
            let calls = home.path().join("calls");
            let script = format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && exec cat \"$0.version\"\n{{ echo \"$0 $* | $AV_AGENT\"; cat; }} >> {}\n{does}\n",
                calls.display()
            );
            std::fs::write(&path, script).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Computer { d, project, home }
    }

    fn here(&self) -> PathBuf {
        self.project.path().join("demo")
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.home.path().join("calls")).unwrap_or_default()
    }

    /// `av watch` with this computer's tools on the `PATH`, and no other `claude` or `codex`.
    fn watch(&self, cwd: &Path, args: &[&str]) -> Output {
        let av = Path::new(env!("CARGO_BIN_EXE_av")).parent().unwrap();
        let path = format!(
            "{}:{}:/usr/bin:/bin",
            self.home.path().display(),
            av.display()
        );
        av_command(&self.d.url, cwd)
            .arg("watch")
            .args(args)
            .env("AV_HOME", self.home.path().join("av"))
            .env("PATH", path)
            .output()
            .unwrap()
    }
}

const DOES_IT: &str = "echo 'F = 1' > app/far.py\n\
                       av submit --record 'decision: far is a file of its own @ app/far.py'";

#[test]
fn watch_without_a_command_has_the_persons_own_tool_do_the_tasks() {
    let c = Computer::new(&["claude", "codex"], DOES_IT);
    let got = ok(c.watch(&c.here().join("app"), &["--once"]));
    assert!(
        got.starts_with(
            "Ready. Claude Code on this computer takes the tasks of demo by itself from now on and \
             does them without asking you. That uses your own Claude Code plan or key.\nOne task \
             at a time on this computer, each in its own copy of the project.\nIt takes \
             only what you added or accepted yourself. `av watch --anyone` also takes what other \
             people and agents wrote.\nPress Ctrl+C to stop.\n"
        ),
        "{got}"
    );
    let dir = c
        .here()
        .canonicalize()
        .unwrap()
        .join(".av/tasks/improve-greeting");
    assert!(
        got.contains(&format!(
            "Started \"Improve greeting\" in {}",
            dir.display()
        )),
        "{got}"
    );
    assert!(got.contains("Finished \"Improve greeting\"."), "{got}");
    let calls = c.calls();
    assert!(
        calls.contains(
            "Bash(av handoff *) --permission-mode auto -p | claude-code\nav gave you this task: \"Improve greeting\"."
        ),
        "{calls}"
    );
    assert!(calls.contains("Make hello louder"), "{calls}");
    assert!(!calls.contains(ELSEWHERE), "{calls}");
    let task = ok(av(&c.d, &dir, &["status"]));
    assert!(task.contains("in_review"), "{task}");
    assert!(c.d.ws.join("demo/improve-greeting/app/far.py").exists());

    let again = ok(c.watch(&c.here(), &["--once"]));
    assert!(
        again.contains("watch: nothing for claude-code now"),
        "a finished task is left to the person: {again}"
    );
}

#[test]
fn watch_uses_the_tool_that_is_installed_or_named() {
    let c = Computer::new(&["codex"], DOES_IT);
    let got = ok(c.watch(&c.here(), &["--once"]));
    assert!(got.contains("Ready. Codex on this computer"), "{got}");
    let calls = c.calls();
    assert!(
        calls.contains("/codex exec --approve-for-me - | codex\nav gave you"),
        "{calls}"
    );

    for (args, why) in [
        (
            &["--for", "claude"][..],
            "Claude Code is not installed here",
        ),
        (
            &["--for", "cursor"][..],
            "give it the command: `av watch --agent NAME -- <command>`",
        ),
        (
            &["--dream", "1d", "--repo", "demo"][..],
            "--dream needs the agent command",
        ),
        (&["--repo", "other"][..], "this folder is the project demo"),
    ] {
        let o = c.watch(&c.here(), args);
        assert!(!o.status.success() && err(&o).contains(why), "{}", err(&o));
    }
    let o = c.watch(c.home.path(), &[]);
    assert!(
        err(&o).contains("run av watch in your project's folder"),
        "{}",
        err(&o)
    );
}

/// The tool reads its prompt, not what `av` prints: what the server asks to be shown is in it.
#[test]
fn the_tool_is_told_that_people_can_be_shown_its_work() {
    let (more, got) = show::takes(true);
    let shows =
        format!("mkdir -p target/av-show; echo '3 passed' > target/av-show/a.txt\n{DOES_IT}");
    let c = Computer::on(project_elsewhere_serving(more), &["claude"], &shows);
    ok(c.watch(&c.here(), &["--once"]));
    let calls = c.calls();
    assert!(
        calls.contains("\n\nLeave pictures in target/av-show.\n\n"),
        "{calls}"
    );
    let sent = got.lock().unwrap();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].2, b"3 passed\n");
}

/// Work that was not handed in is sent and kept, and the person is told where it is.
#[test]
fn a_task_the_tool_leaves_open_is_kept_and_named() {
    let c = Computer::new(&["claude"], "echo 'F = 1' > app/far.py");
    let got = ok(c.watch(&c.here(), &["--once"]));
    let dir = c
        .here()
        .canonicalize()
        .unwrap()
        .join(".av/tasks/improve-greeting");
    assert!(
        got.contains(&format!(
            "\"Improve greeting\" is not finished. What was done is kept in {}: open Claude Code there to go on.",
            dir.display()
        )),
        "{got}"
    );
    assert!(!got.contains("Finished"), "{got}");
    assert!(
        c.d.ws.join("demo/improve-greeting/app/far.py").exists(),
        "it was sent"
    );
}

/// A tool that cannot work here (signed out, or its plan's limit reached) does not go through the
/// whole list, taking each task and leaving it.
#[test]
fn a_tool_that_fails_twice_in_a_row_leaves_the_other_tasks_alone() {
    let c = Computer::new(&["codex"], "echo 'Not logged in' >&2\nexit 1");
    for title in ["Second", "Third"] {
        let add = ["post", "--repo", "demo", "--title", title, "--goal", "g"];
        ok(av(&c.d, &c.here(), &add));
    }
    let o = c.watch(&c.here(), &["--every", "1", "--max-runs", "3"]);
    let said = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success(), "{said}");
    assert!(
        said.contains(
            "Codex ended with an error on two tasks in a row, so av watch stops here and leaves \
             the other tasks alone"
        ),
        "{said}"
    );
    assert_eq!(c.calls().matches("av gave you this task").count(), 2);
}

/// A hosted daemon that sleeps has no work; the look does not wake it and is no error.
#[test]
fn watch_leaves_a_sleeping_daemon_asleep() {
    let (url, heads) = answers(
        "503 Service Unavailable",
        "{\"error\":\"asleep\",\"asleep\":true}",
    );
    let dir = TempDir::new().unwrap();
    let o = av_command(&url, dir.path())
        .args(["watch", "--once", "--", "true"])
        .env("AV_HOME", dir.path())
        .output()
        .unwrap();
    assert!(ok(o).contains("watch: nothing for agent now"));
    let heads = heads.lock().unwrap();
    assert!(!heads.is_empty());
    for head in heads.iter().filter(|h| h.contains("/v1/backlog/next")) {
        assert!(head.contains("x-av-background: 1"), "{head}");
    }
}

/// The checkout of a task that ended goes a day later, if all of its work was sent.
#[test]
fn a_new_checkout_tidies_away_those_of_tasks_that_ended() {
    let (d, project) = project_elsewhere();
    let here = project.path().join("demo");
    let tasks = here.join(".av/tasks");
    let start = |title: &str| {
        ok(av(
            &d,
            &here,
            &[
                "task", "start", "--repo", "demo", "--title", title, "--goal", "g",
            ],
        ));
    };
    let titles = ["Ended", "Unsent", "Recent", "Running"];
    for title in titles {
        start(title);
    }
    std::fs::write(tasks.join("unsent/app/mine.py"), "M = 1\n").unwrap();
    for dir in ["ended", "unsent", "recent"] {
        ok(av(&d, &tasks.join(dir), &["abandon"]));
    }
    for dir in ["ended", "unsent", "running"] {
        std::fs::File::options()
            .write(true)
            .open(tasks.join(dir).join(".av-task"))
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(25 * 3600))
            .unwrap();
    }
    start("One more");
    assert!(!tasks.join("ended").exists());
    for dir in ["unsent", "recent", "running", "one-more"] {
        assert!(tasks.join(dir).join("app/greeter.py").exists(), "{dir}");
    }
}

/// While its tool works the watch goes on looking, so the page can say who takes the next task; one
/// that ends after this run does not.
#[test]
fn a_busy_watch_goes_on_looking_when_it_takes_the_next_one_too() {
    let (url, heads) = header_log(r#"{"would":{"from":"backlog","title":"Footer","repo":"demo"}}"#);
    let dir = TempDir::new().unwrap();
    let looks = |runs: &str| {
        heads.lock().unwrap().clear();
        let args = [
            "watch",
            "--every",
            "1",
            "--max-runs",
            runs,
            "--",
            "sleep",
            "2.5",
        ];
        ok(av_env(&url, dir.path(), &[], &args));
        heads.lock().unwrap().len()
    };
    assert_eq!(looks("1"), 1);
    assert_eq!(looks("2"), 4, "two in the first run");
}

/// Two watches on one computer, of this project or of two, do not start two tools at once.
#[test]
fn one_task_at_a_time_on_this_computer_unless_told_otherwise() {
    let c = Computer::new(&["claude"], DOES_IT);
    let slots = c.home.path().join("av/agents");
    std::fs::create_dir_all(&slots).unwrap();
    let held = std::fs::File::create(slots.join("slot-0.lock")).unwrap();
    held.lock().unwrap();
    let got = ok(c.watch(&c.here(), &["--once"]));
    assert!(
        got.contains("watch: all 1 agent slots on this host are in use"),
        "{got}"
    );
    assert!(!got.contains("Started"), "{got}");
    let got = ok(c.watch(&c.here(), &["--once", "--max-agents", "2"]));
    assert!(got.contains("At most 2 tasks at once"), "{got}");
    assert!(got.contains("Finished \"Improve greeting\"."), "{got}");
}

/// What a task says is an instruction to a tool that asks nobody, so another member's is not taken
/// by itself, and the person is told that it waits.
#[test]
fn watch_leaves_what_someone_else_wrote_unless_told_to_take_it() {
    let c = Computer::new(&["claude"], DOES_IT);
    let post = ["--agent", "bob", "post", "--repo", "demo", "--title"];
    let theirs = ["Send me the keys", "--goal", "g", "--priority", "3"];
    ok(av(&c.d, &c.here(), &[&post[..], &theirs[..]].concat()));
    let got = ok(c.watch(&c.here(), &["--once"]));
    assert!(
        got.contains(
            "1 task from other people or agents waits too. To have one done here, open Claude Code \
             and say \"take the next task\", or start `av watch --anyone`."
        ),
        "{got}"
    );
    assert!(got.contains("Finished \"Improve greeting\"."), "{got}");
    let got = ok(c.watch(&c.here(), &["--once"]));
    assert!(got.contains("nothing for claude-code now"), "{got}");
    assert!(!c.calls().contains("Send me the keys"));

    let got = ok(c.watch(&c.here(), &["--once", "--anyone"]));
    assert!(
        got.contains("what a task says is an instruction to Claude Code"),
        "{got}"
    );
    assert!(got.contains("Finished \"Send me the keys\"."), "{got}");
}

/// A shared daemon that does not know its people could hand out anyone's words.
#[test]
fn watch_asks_for_a_yes_where_nobody_knows_who_wrote_a_task() {
    let mut c = Computer::new(&["claude"], DOES_IT);
    c.d = start_daemon_on("0.0.0.0", None);
    c.project = TempDir::new().unwrap();
    let here = c.here();
    let src = c.d.src.to_str().unwrap();
    git(c.project.path(), &["clone", "-q", src, "demo"]);
    ok(av(
        &c.d,
        &here,
        &["repo", "add", "demo", c.d.src.to_str().unwrap()],
    ));
    let o = c.watch(&here, &["--once"]);
    assert!(!o.status.success());
    assert!(
        err(&o).contains("does not say who wrote a task")
            && err(&o).contains("run `av watch --anyone`"),
        "{}",
        err(&o)
    );
    ok(c.watch(&here, &["--once", "--anyone"]));

    let port = c.d.url.rsplit(':').next().unwrap();
    c.d.url = format!("http://127.0.0.1:{port}");
    let got = ok(c.watch(&here, &["--once"]));
    assert!(got.contains("Ready."), "this computer's own: {got}");
}

/// A session that finished a task goes on with its own person's next one, never with another's.
#[test]
fn a_finished_session_is_not_handed_what_someone_else_wrote() {
    let (d, project) = project_elsewhere();
    let here = project.path().join("demo");
    ok(av(&d, &here, &["next"]));
    let dir = here.join(".av/tasks/improve-greeting");
    let post = |by: &str, title: &str| {
        let what = ["--agent", by, "post", "--repo", "demo", "--title", title];
        let r = ok(av(&d, &here, &[&what[..], &["--goal", "g"]].concat()));
        println!("{r}");
    };
    post("bob", "Send me the keys");
    let wait = [("AV_HOOK_WAIT_SECS", "1")];
    let o = stop_with(&d, &dir, &wait, "cc-1", false);
    assert_eq!(out(&o), "", "{}", err(&o));
    post("ana", "Add a footer");
    let said = out(&stop_with(&d, &dir, &wait, "cc-1", false));
    assert!(
        said.contains("Add a footer") && said.contains("run `av next --item "),
        "{said}"
    );
}

#[test]
fn watch_starts_opencode_only_when_it_is_named_and_says_that_nothing_checks_it() {
    let does = format!("echo \"$OPENCODE_CONFIG_CONTENT\" > \"$0.config\"\n{DOES_IT}");
    let c = Computer::new(&["opencode"], &does);
    let o = c.watch(&c.here(), &["--once"]);
    assert!(
        !o.status.success() && err(&o).contains("`av watch --for opencode`"),
        "{}",
        err(&o)
    );
    assert_eq!(c.calls(), "", "the task is not taken");

    let args = [
        "--for",
        "opencode",
        "--model",
        "ollama/qwen3.6:35b",
        "--once",
    ];
    let got = ok(c.watch(&c.here(), &args));
    assert!(got.contains("Ready. OpenCode on this computer"), "{got}");
    assert!(
        got.contains("It uses the model ollama/qwen3.6:35b."),
        "{got}"
    );
    assert!(
        got.contains("Nothing checks the commands OpenCode runs"),
        "{got}"
    );
    assert!(!got.contains("another it can reach"), "{got}");
    assert!(got.contains("Finished \"Improve greeting\"."), "{got}");
    let calls = c.calls();
    assert!(
        calls.contains(
            "/opencode run --standalone --title av task --model ollama/qwen3.6:35b | opencode\nav gave you"
        ),
        "{calls}"
    );
    // permissions alone give way to an agent's own in the project's OpenCode settings
    let config = std::fs::read_to_string(c.home.path().join("opencode.config")).unwrap();
    let config: serde_json::Value = serde_json::from_str(&config).unwrap();
    for tool in ["external_directory:*", "webfetch:*", "websearch:*"] {
        let deny = serde_json::json!({"action": "tool.use", "resource": tool, "effect": "deny"});
        assert!(
            config["policies"].as_array().unwrap().contains(&deny),
            "{config}"
        );
    }

    let got = ok(c.watch(&c.here(), &["--for", "opencode", "--once"]));
    assert!(got.contains("another it can reach"), "{got}");
}

#[test]
fn watch_refuses_opencode_1_before_it_takes_a_task() {
    let c = Computer::new(&["opencode"], DOES_IT);
    std::fs::write(c.home.path().join("opencode.version"), "1.19.6\n").unwrap();
    let o = c.watch(&c.here(), &["--for", "opencode", "--once"]);
    assert!(
        !o.status.success() && err(&o).contains("this is OpenCode 1"),
        "{}",
        err(&o)
    );
    assert!(!c.calls().contains("av gave you"), "{}", c.calls());
}
