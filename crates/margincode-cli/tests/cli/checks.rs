//! `av checks`: the person's own agent checks new notes by itself, after a yes and within a number
//! a day.

use std::io::Write as _;
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::waiting::Computer;
use super::*;

/// Claude Code's stand-in: says every note it is handed is wrong, and agrees with every verdict.
const FAKE_CLAUDE: &str = r#"#!/bin/sh
echo "$AV_DREAM_MODE as $AV_AGENT key=$ANTHROPIC_API_KEY inside=$CLAUDECODE $*" >> "$AV_HOME/looks"
entries() {
  sep=''
  for it in $(grep -o "$1:[0-9a-f]*" index.json | sort -u); do
    printf '%s{"%s": "%s", %s, "evidence": [{"code": "app/greeter.py", "quote": "def hello(self, name):"}]}' \
      "$sep" "$2" "$it" "$3"
    sep=,
  done
}
if [ "$AV_DREAM_MODE" = verify ]; then
  printf '{"reviews": [%s]}' "$(entries vd verdict '"agree": true')" > reviews.json
else
  printf '{"verdicts": [%s]}' \
    "$(entries rec record '"verdict": "disputed", "reason": "hello returns the name as given"')" > verdicts.json
fi
echo '{"result": "done", "usage": {"input_tokens": 100, "output_tokens": 500, "cache_read_input_tokens": 9000}}'
"#;

struct Checked {
    c: Computer,
    bin: TempDir,
}

impl Checked {
    fn with_notes(n: usize, agent: &str) -> Checked {
        let c = Computer::new();
        let bin = TempDir::new().unwrap();
        let program = bin.path().join("claude");
        std::fs::write(&program, agent).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let it = Checked { c, bin };
        (0..n).for_each(|i| it.note(&format!("hello shouts, reason {i}")));
        it
    }

    fn note(&self, summary: &str) {
        let args = [
            "record",
            "--kind",
            "decision",
            "--summary",
            summary,
            "--anchor",
            "app/greeter.py",
        ];
        ok(self.av(&args).output().unwrap());
    }

    fn path(&self) -> String {
        let path = std::env::var("PATH").unwrap();
        format!("{}:{path}", self.bin.path().display())
    }

    fn av(&self, args: &[&str]) -> Command {
        let mut cmd = self.c.av(args, &[]);
        cmd.env("PATH", self.path())
            .env("ANTHROPIC_API_KEY", "")
            .env_remove("CLAUDECODE");
        cmd
    }

    /// What the yes at the terminal leaves.
    fn said_yes(&self, limit: u32) {
        let all = json!({(format!("{} demo", self.c.d.url)):
            {"on": true, "limit": limit, "model": "sonnet"}});
        std::fs::write(self.file("checks.json"), all.to_string()).unwrap();
    }

    fn file(&self, name: &str) -> PathBuf {
        self.c.home.path().join(name)
    }

    fn looks(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.file("looks")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    fn start(&self, session: &str) -> Value {
        let said = self
            .c
            .start(session, &[("PATH", &self.path()), ("AV_HOOK_WAITING", "0")]);
        serde_json::from_str(&said).unwrap_or_default()
    }

    /// A Claude Code session in the project ends, in a shell with an API key.
    fn session_ends(&self) {
        let input = json!({"hook_event_name": "SessionEnd", "session_id": "s",
                           "cwd": self.c.here()});
        let key = ("ANTHROPIC_API_KEY", "a-key");
        let env = [("PATH", &*self.path()), key, ("CLAUDECODE", "1")];
        let hook = self.c.hook("session-end", &input, &env);
        ok(hook.wait_with_output().unwrap());
    }

    /// `av checks`, once it says `what`.
    fn says(&self, what: &str) -> String {
        let by = Instant::now() + HANG;
        loop {
            let said = ok(self.av(&["checks"]).output().unwrap());
            if said.contains(what) {
                return said;
            }
            let log = std::fs::read_to_string(self.file("checks.log")).unwrap_or_default();
            assert!(Instant::now() < by, "no {what:?} in {said}\nthe log: {log}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[test]
fn a_person_is_told_once_what_the_checks_cost_and_nothing_runs_before_their_yes() {
    let c = Checked::with_notes(2, FAKE_CLAUDE);
    assert!(c.start("a")["systemMessage"].is_null(), "two notes are few");
    c.note("hello shouts, reason 2");
    let told = c.start("b");
    let person = told["systemMessage"].as_str().unwrap();
    for said in [
        "3 notes",
        "about 11,000 tokens",
        "until you say yes",
        "av checks on",
    ] {
        assert!(person.contains(said), "{said}: {person}");
    }
    let agent = told["hookSpecificOutput"]["additionalContext"].as_str();
    assert!(!agent.unwrap().contains("av checks"), "{agent:?}");
    assert!(c.start("c")["systemMessage"].is_null(), "said once");

    c.session_ends();
    let o = c.av(&[
        "--url",
        "http://av.example.com:7420",
        "checks",
        "--repo",
        "demo",
        "on",
    ]);
    let o = { o }.output().unwrap();
    assert!(err(&o).contains("only with a server on this computer"));
    // an agent's shell is no terminal
    let o = c.av(&["checks", "on"]).output().unwrap();
    assert!(!o.status.success() && err(&o).contains("only you can turn them on"));
    let o = c.av(&["checks", "run"]).output().unwrap();
    assert!(ok(o).contains("off for demo"));
    assert!(c.says("off for demo").contains("3 notes nobody checked"));
    assert!(c.looks().is_empty() && !c.file("checks.log").exists());
}

#[test]
fn after_a_yes_a_sessions_end_has_new_notes_looked_at_twice_and_only_once() {
    let c = Checked::with_notes(2, FAKE_CLAUDE);
    c.said_yes(10);
    c.session_ends();
    let said = c.says("0 found right, 2 not");
    assert!(said.contains("2 of at most 10 notes today"), "{said}");
    assert!(
        said.contains("1,200 tokens used, and 18,000 read again"),
        "{said}"
    );
    assert!(
        said.contains("0 notes nobody checked, 0 to check again, 0 waiting"),
        "{said}"
    );
    let looks = c.looks();
    assert_eq!(looks.len(), 2, "{looks:?}");
    assert!(
        looks[0].starts_with("review as av-checker key= inside= -p"),
        "{looks:?}"
    );
    assert!(
        looks[0].contains("--output-format json --restricted --model sonnet --tools"),
        "{looks:?}"
    );
    assert!(
        looks[1].starts_with("verify as av-second-look key= "),
        "{looks:?}"
    );

    let told = c.start("a");
    let person = told["systemMessage"].as_str().unwrap();
    assert!(person.contains("checked 2 notes"), "{person}");
    assert!(c.start("b")["systemMessage"].is_null());
    ok(c.av(&["checks", "run"]).output().unwrap());
    assert_eq!(c.looks().len(), 2, "nothing is new");
}

#[test]
fn the_checks_stop_at_the_days_number_and_when_they_are_turned_off() {
    let c = Checked::with_notes(3, FAKE_CLAUDE);
    c.said_yes(2);
    ok(c.av(&["checks", "run"]).output().unwrap());
    let said = c.says("2 of at most 2 notes today");
    assert!(said.contains("1 notes nobody checked"), "{said}");
    ok(c.av(&["checks", "run"]).output().unwrap());
    c.session_ends();
    assert_eq!(c.looks().len(), 2);

    c.said_yes(10);
    ok(c.av(&["checks", "off"]).output().unwrap());
    c.session_ends();
    ok(c.av(&["checks", "run"]).output().unwrap());
    assert_eq!(c.looks().len(), 2);
}

#[test]
fn an_agent_that_keeps_failing_is_not_started_for_ever() {
    let c = Checked::with_notes(3, "#!/bin/sh\necho look >> \"$AV_HOME/looks\"\nexit 1\n");
    c.said_yes(50);
    for _ in 0..5 {
        c.av(&["checks", "run"]).output().unwrap();
    }
    assert_eq!(c.looks().len(), 3);
    c.says("off for demo");
    let told = c.start("a");
    let person = told["systemMessage"].as_str().unwrap();
    assert!(
        person.contains("stopped checking") && person.contains("checks.log"),
        "{person}"
    );
}

/// util-linux's `script` gives the command a terminal.
#[cfg(target_os = "linux")]
#[test]
fn at_a_terminal_the_cost_is_shown_and_enter_alone_is_a_no() {
    let c = Checked::with_notes(1, FAKE_CLAUDE);
    let answer_in = |line: &str, shell: &str| {
        let mut av = c.av(&[]);
        av.env(shell, "1").env("AV_DREAM_TOOL_LIMITS", "off");
        let mut cmd = Command::new("script");
        cmd.args([
            "-qec",
            &format!("{} checks on --limit 5", env!("CARGO_BIN_EXE_av")),
            "/dev/null",
        ])
        .current_dir(c.c.here())
        // whoever runs the tests may be an agent
        .env_clear()
        .envs(av.get_envs().filter_map(|(k, v)| Some((k, v?))))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
        let mut child = cmd.spawn().expect("script (util-linux)");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(line.as_bytes())
            .unwrap();
        out(&child.wait_with_output().unwrap())
    };
    let answer = |line: &str| answer_in(line, "ANY_SHELL");
    // some tools give their agent a terminal
    let said = answer_in("y\n", "CODEX_THREAD_ID");
    assert!(said.contains("only you can turn them on"), "{said}");
    let said = answer("\n");
    assert!(
        said.contains("at most a day  5 notes of this project, about 55,000 tokens"),
        "{said}"
    );
    assert!(
        said.contains("your Claude plan") && said.contains("Nothing was turned on"),
        "{said}"
    );
    c.says("off for demo");
    let said = answer("y\n");
    assert!(said.contains("On for demo"), "{said}");
    c.says("on for demo: 0 of at most 5");
    assert!(c.looks().is_empty());

    (0..6).for_each(|i| c.note(&format!("hello whispers, reason {i}")));
    let said = answer("y\n\n");
    assert!(
        said.contains("7 notes wait already") && said.contains("about 77,000 tokens"),
        "{said}"
    );
    let said = answer("y\ny\n");
    assert!(said.contains("On for demo"), "{said}");
    ok(c.av(&["checks", "run"]).output().unwrap());
    let said = c.says("5 of at most 5 notes today, 7 in all");
    assert!(said.contains("0 notes nobody checked"), "{said}");
}
