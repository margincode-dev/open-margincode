//! `av watch` without a command: this computer's own tool does the project's tasks.

use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, SystemTime};

use super::*;

/// A computer whose `claude` and `codex` are scripts: each appends its arguments, its `AV_AGENT` and
/// what it was told to `calls`, then runs `does` in the folder it was started in.
struct Computer {
    d: Daemon,
    project: TempDir,
    home: TempDir,
}

impl Computer {
    fn new(tools: &[&str], does: &str) -> Computer {
        let (d, project) = project_elsewhere();
        let home = TempDir::new().unwrap();
        for tool in tools {
            let path = home.path().join(tool);
            let calls = home.path().join("calls");
            let script = format!(
                "#!/bin/sh\n{{ echo \"$0 $* | $AV_AGENT\"; cat; }} >> {}\n{does}\n",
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
        got.contains("Ready. Claude Code on this computer does the tasks of demo from now on"),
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
