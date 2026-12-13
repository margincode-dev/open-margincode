use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::common::*;
use margincode_bench::dreamed;
use margincode_bench::runner::{
    Arm, FirstPack, PACK_TIMINGS, RunConfig, first_pack, first_pack_dir, first_packs_report,
    run_session,
};
use margincode_bench::spec::{TaskSpec, load_spec};
use tempfile::TempDir;

const FAKE_CLAUDE: &str = r#"#!/bin/sh
echo "$PWD" >> "$FAKE_MARKER"
echo "$PATH" > "$FAKE_MARKER.path"
settings=""; mcp=""
while [ $# -gt 0 ]; do
  case "$1" in --settings) settings="$2"; shift;; --mcp-config) mcp="$2"; shift;; esac
  shift
done
if [ -n "$FAKE_EXPECT_AV" ]; then
  [ -f .av-task ] || { echo "no .av-task in $PWD" >&2; exit 9; }
  grep -q SessionStart "$settings" || { echo "no hooks" >&2; exit 9; }
  grep -q X-Av-Task "$mcp" || { echo "no av mcp" >&2; exit 9; }
fi
hook() {
  python3 -c "import json,sys; h=json.load(open(sys.argv[1])).get('hooks',{}).get(sys.argv[2]); print(h[0]['hooks'][0]['command'] if h else '')" "$settings" "$1"
}
if [ "$FAKE_MODE" != nohooks ]; then
  cmd=$(hook SessionStart)
  [ -n "$cmd" ] && echo "{\"source\":\"startup\",\"cwd\":\"$PWD\"}" | sh -c "$cmd" > "$FAKE_MARKER.pack"
fi
[ "$FAKE_MODE" = sleep ] && sleep 30
if [ "$FAKE_MODE" != nofix ]; then
  printf 'def add(a, b):\n    return a + b\n' > calc.py
  if [ "$FAKE_MODE" != nohooks ]; then
    cmd=$(hook PostToolUse)
    [ -n "$cmd" ] && echo "{\"tool_input\":{\"file_path\":\"$PWD/calc.py\"}}" | sh -c "$cmd"
  fi
fi
echo "{\"type\":\"system\",\"subtype\":\"init\",\"cwd\":\"$PWD\"}"
echo "{\"type\":\"assistant\",\"message\":{\"id\":\"m1\",\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Edit\",\"input\":{\"file_path\":\"$PWD/calc.py\",\"old_string\":\"a - b\",\"new_string\":\"a + b\"}}],\"usage\":{\"input_tokens\":10,\"cache_creation_input_tokens\":100,\"cache_read_input_tokens\":50,\"output_tokens\":20}}}"
echo "{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"num_turns\":1,\"total_cost_usd\":${FAKE_COST:-0.25},\"usage\":{\"input_tokens\":10,\"cache_creation_input_tokens\":100,\"cache_read_input_tokens\":50,\"output_tokens\":20}}"
"#;

pub const FAKE_AV: &str = "#!/bin/sh\ncat > /dev/null\n[ \"$2\" = session-start ] && echo '## Task (fake pack)'\nexit 0\n";

pub fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

struct Fixture {
    _repo: TempDir,
    _tools: TempDir,
    _work: TempDir,
    spec: TaskSpec,
    fix: String,
    cfg: RunConfig,
    marker: PathBuf,
}

fn fixture(mode: &str) -> Fixture {
    let repo = TempDir::new().unwrap();
    let (base, fix) = fixture_repo(repo.path());
    let specs = TempDir::new().unwrap();
    let p = specs.path().join("calc-task.toml");
    std::fs::write(&p, spec_toml(repo.path(), &base, &fix)).unwrap();
    let spec = load_spec(&p).unwrap();
    let tools = TempDir::new().unwrap();
    let claude = script(tools.path(), "claude", FAKE_CLAUDE);
    let av = script(tools.path(), "av", FAKE_AV);
    let work = TempDir::new().unwrap();
    let marker = tools.path().join("invoked");
    // SAFETY: the runner tests hold SERIAL while the fake scripts read these.
    unsafe {
        std::env::set_var("FAKE_MODE", mode);
        std::env::set_var("FAKE_MARKER", &marker);
    }
    let cfg = RunConfig {
        work_root: work.path().to_path_buf(),
        claude_bin: claude.to_string_lossy().into(),
        grok_bin: "grok".into(),
        vendor: margincode_bench::runner::Vendor::Claude,
        av_bin: av.to_string_lossy().into(),
        av_url: None,
        av_token: None,
        import_dir: work.path().join("src"),
        import_mount: work.path().join("src").to_string_lossy().into(),
        allowed_tools: vec!["Read".into(), "Edit".into()],
        permission_mode: "acceptEdits".into(),
        session_cap_usd: 1.0,
        claude_home: None,
        hook_budget: 800,
        allow_no_semantic: true,
        index_wait_secs: 60,
        av_mcp: true,
        hook_code: None,
        hook_args: vec![],
        jit_hooks: false,
        prices: None,
        // most tests look into the session's clone afterwards
        keep_work: true,
        agent_user: None,
        av_ws_root: None,
        wrong_reverted: false,
        dreamed: None,
        hard_cap_usd: None,
    };
    Fixture {
        _repo: repo,
        _tools: tools,
        _work: work,
        spec,
        fix,
        cfg,
        marker,
    }
}

fn repo_state(repo: &Path) -> (String, String, String) {
    (
        git(repo, &["for-each-ref"]),
        git(repo, &["status", "--porcelain", "--ignored"]),
        git(repo, &["rev-parse", "HEAD"]),
    )
}

#[test]
fn baseline_run_checks_out_base_rev_and_stores_events() {
    let _g = serial();
    let f = fixture("fix");
    let before = repo_state(&f.spec.repo_path);
    let o = run_session(&f.spec, Arm::Baseline, 1, "t1", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    assert_eq!(o.verify_exit, Some(0), "{o:?}");
    assert!(o.success());
    let events = std::fs::read_to_string(&o.events_path).unwrap();
    assert!(events.contains(r#""type":"result""#), "{events}");
    let ws = o.run_dir.join("ws");
    let ran_in = std::fs::read_to_string(&f.marker).unwrap();
    assert_eq!(
        Path::new(ran_in.trim()).canonicalize().unwrap(),
        ws.canonicalize().unwrap()
    );
    // a single commit, no remote, no way to the real fix
    assert_eq!(git(&ws, &["rev-list", "--all", "--count"]), "1");
    assert_eq!(git(&ws, &["remote"]), "");
    let reach = std::process::Command::new("git")
        .arg("-C")
        .arg(&ws)
        .args(["cat-file", "-e", &f.fix])
        .status()
        .unwrap();
    assert!(!reach.success(), "the fix commit must not be in the copy");
    assert_eq!(
        repo_state(&f.spec.repo_path),
        before,
        "source repo untouched"
    );
}

#[test]
fn verify_exit_code_recorded() {
    let _g = serial();
    let f = fixture("nofix");
    let o = run_session(&f.spec, Arm::Baseline, 1, "t2", &f.cfg).unwrap();
    assert!(o.valid);
    assert_eq!(o.verify_exit, Some(1), "{o:?}");
    assert!(!o.success());
}

#[test]
fn verify_timeout_kills_command_and_counts_failure() {
    let _g = serial();
    let mut f = fixture("fix");
    f.spec.verify_cmd = "sleep 30".into();
    f.spec.verify_timeout_secs = 1;
    let o = run_session(&f.spec, Arm::Baseline, 1, "t3", &f.cfg).unwrap();
    assert!(o.verify_timed_out);
    assert_eq!(o.verify_exit, None);
    assert!(!o.success());
}

#[test]
fn session_timeout_kills_claude_and_leaves_a_truncated_stream() {
    let _g = serial();
    let mut f = fixture("sleep");
    f.spec.session_timeout_secs = 1;
    let o = run_session(&f.spec, Arm::Baseline, 1, "t4", &f.cfg).unwrap();
    assert!(o.claude_killed);
    let events = std::fs::read_to_string(&o.events_path).unwrap();
    assert!(!events.contains("result"), "{events}");
}

#[test]
fn av_arm_aborts_before_spending_when_daemon_down() {
    let _g = serial();
    let mut f = fixture("fix");
    f.cfg.av_url = Some("http://127.0.0.1:9".into());
    let err = run_session(&f.spec, Arm::Av, 1, "t5", &f.cfg).unwrap_err();
    assert!(err.contains("not up"), "{err}");
    assert!(!f.marker.exists(), "claude must never be invoked");
}

fn get(url: &str) -> serde_json::Value {
    ureq::get(url).call().unwrap().into_json().unwrap()
}

fn task_of(ws: &Path) -> String {
    let tf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ws.join(".av-task")).unwrap()).unwrap();
    tf["task"].as_str().unwrap().to_owned()
}

#[test]
fn av_arm_runs_in_the_task_workspace_with_hooks_mcp_and_seeded_dead_ends() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    // SAFETY: SERIAL is held.
    unsafe { std::env::set_var("FAKE_EXPECT_AV", "1") };
    let before = repo_state(&f.spec.repo_path);
    let o = run_session(&f.spec, Arm::Av, 1, "t6", &f.cfg);
    unsafe { std::env::remove_var("FAKE_EXPECT_AV") };
    let o = o.unwrap();
    assert!(o.valid, "{o:?}");
    assert_eq!(
        o.claude_exit,
        Some(0),
        "the fake claude checks .av-task, hooks and MCP: {}",
        std::fs::read_to_string(o.run_dir.join("claude.stderr")).unwrap()
    );
    assert_eq!(o.verify_exit, Some(0), "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    assert!(
        !ws.join(".git").exists(),
        "a jj workspace, not a git checkout"
    );
    let pack = std::fs::read_to_string(f.marker.with_extension("pack")).unwrap();
    assert!(pack.contains("## Task"), "{pack}");
    let fired = std::fs::read_to_string(o.run_dir.join("hook-count")).unwrap();
    assert_eq!(
        fired.lines().count(),
        2,
        "session-start and post-edit: {fired}"
    );
    let task = task_of(&ws);
    // the agent's session has been sent nothing yet: its first pack is in full
    let tf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ws.join(".av-task")).unwrap()).unwrap();
    let first = get(&format!(
        "{}/v1/tasks/{task}/context?session={}",
        d.url,
        tf["session"].as_str().unwrap()
    ));
    let md = first["markdown"].as_str().unwrap();
    assert!(
        !md.contains("sent earlier") && md.contains("Swapping"),
        "{md}"
    );
    let t = get(&format!("{}/v1/tasks/{task}", d.url));
    assert_eq!(t["task"]["pack_mode"], "full");
    assert_eq!(t["changed"], serde_json::json!(["calc.py"]), "{t}");
    let repo = t["task"]["repo"].as_str().unwrap();
    let hits = get(&format!("{}/v1/repos/{repo}/search?q=swapping", d.url));
    assert_eq!(hits["records"][0]["kind"], "attempt", "{hits}");
    let mcp = std::fs::read_to_string(o.run_dir.join("mcp.json")).unwrap();
    assert!(mcp.contains(&task) && mcp.contains("/mcp"), "{mcp}");
    assert!(o.run_dir.join("pack.md").exists());
    assert_eq!(
        repo_state(&f.spec.repo_path),
        before,
        "source repo untouched"
    );
}

#[test]
fn a_session_removes_its_clone_after_verify_unless_keep_work() {
    let _g = serial();
    let mut f = fixture("fix");
    f.cfg.keep_work = false;
    let o = run_session(&f.spec, Arm::Baseline, 1, "k1", &f.cfg).unwrap();
    assert_eq!(
        o.verify_exit,
        Some(0),
        "verify ran in the clone first: {o:?}"
    );
    assert!(!o.run_dir.join("ws").exists(), "{o:?}");
    for kept in ["events.jsonl", "outcome.json", "verify.log"] {
        assert!(o.run_dir.join(kept).exists(), "{kept}");
    }

    f.cfg.keep_work = true;
    let o = run_session(&f.spec, Arm::Baseline, 1, "k2", &f.cfg).unwrap();
    assert!(o.run_dir.join("ws").join("calc.py").exists(), "{o:?}");
}

#[test]
fn the_daemon_says_whether_it_serves_plain_records() {
    for plain in [false, true] {
        let d = start_daemon_with(None, plain);
        let daemon = margincode_bench::runner::Daemon::new(&d.url, None);
        assert_eq!(daemon.plain_records(), Ok(plain));
    }
}

#[test]
fn an_av_session_removes_its_import_clone_and_abandons_its_task() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.keep_work = false;
    let o = run_session(&f.spec, Arm::Av, 1, "k3", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    assert_eq!(o.verify_exit, Some(0), "{o:?}");
    let clone = f.cfg.import_dir.join(format!("bk3-{}-av-1", f.spec.name));
    assert!(!clone.exists(), "{}", clone.display());
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let t = get(&format!("{}/v1/tasks/{}", d.url, task_of(&ws)));
    assert_eq!(t["task"]["status"], "abandoned", "{t}");
    assert!(o.run_dir.join("pack.md").exists());
}

#[test]
fn an_invalid_av_session_keeps_its_clone_and_task_for_debugging() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("nohooks");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.keep_work = false;
    let o = run_session(&f.spec, Arm::Av, 1, "k4", &f.cfg).unwrap();
    assert!(!o.valid, "{o:?}");
    let clone = f.cfg.import_dir.join(format!("bk4-{}-av-1", f.spec.name));
    assert!(clone.exists(), "{}", clone.display());
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let t = get(&format!("{}/v1/tasks/{}", d.url, task_of(&ws)));
    assert_eq!(t["task"]["status"], "open", "{t}");
}

#[test]
fn av_no_packs_arm_starts_a_task_only_task() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    let o = run_session(&f.spec, Arm::AvNoPacks, 1, "t7", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let t = get(&format!("{}/v1/tasks/{}", d.url, task_of(&ws)));
    assert_eq!(t["task"]["pack_mode"], "task_only", "{t}");
    let pack = std::fs::read_to_string(o.run_dir.join("pack.md")).unwrap();
    assert!(
        pack.contains("## Task") && !pack.contains("## Map"),
        "{pack}"
    );
}

#[test]
fn av_arm_without_mcp_runs_on_hooks_alone() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.av_mcp = false;
    let o = run_session(&f.spec, Arm::Av, 1, "t11", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    assert_eq!(o.verify_exit, Some(0), "{o:?}");
    let mcp: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(o.run_dir.join("mcp.json")).unwrap())
            .unwrap();
    assert_eq!(mcp, serde_json::json!({"mcpServers": {}}));
    let fired = std::fs::read_to_string(o.run_dir.join("hook-count")).unwrap();
    assert_eq!(fired.lines().count(), 2, "{fired}");
}

#[test]
fn hook_code_is_passed_to_the_session_start_hook() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.hook_code = Some("signatures".into());
    let o = run_session(&f.spec, Arm::Av, 1, "t12", &f.cfg).unwrap();
    let settings = std::fs::read_to_string(o.run_dir.join("settings.json")).unwrap();
    assert!(
        settings.contains("session-start --budget 800 --code 'signatures'"),
        "{settings}"
    );
}

#[test]
fn hook_args_are_passed_to_the_session_start_hook() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.hook_args = vec!["--no-map".into(), "--max-code=3".into()];
    let o = run_session(&f.spec, Arm::Av, 1, "t13", &f.cfg).unwrap();
    assert!(o.valid, "the hook accepts them: {o:?}");
    let settings = std::fs::read_to_string(o.run_dir.join("settings.json")).unwrap();
    assert!(
        settings.contains("session-start --budget 800 '--no-map' '--max-code=3'"),
        "{settings}"
    );
}

#[test]
fn av_arm_without_hook_counter_is_marked_invalid() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("nohooks");
    f.cfg.av_url = Some(d.url.clone());
    let o = run_session(&f.spec, Arm::Av, 1, "t8", &f.cfg).unwrap();
    assert!(!o.valid);
    assert!(o.invalid_reason.unwrap().contains("hooks never fired"));
}

#[test]
fn av_arms_refuse_a_daemon_without_semantic_search_by_default() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.allow_no_semantic = false;
    let err = run_session(&f.spec, Arm::Av, 1, "t10", &f.cfg).unwrap_err();
    assert!(err.contains("semantic"), "{err}");
    assert!(!f.marker.exists());
}

#[test]
fn a_wrong_token_aborts_before_spending() {
    let _g = serial();
    let d = start_daemon(Some("right"));
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.av_token = Some("wrong".into());
    let err = run_session(&f.spec, Arm::Av, 1, "t9", &f.cfg).unwrap_err();
    assert!(err.contains("401"), "{err}");
    assert!(!f.marker.exists());
}

const RELAY_NOTES: &str = r#"
[[note]]
pair = "calc-add"
kind = "attempt"
path = "calc.py"
symbol = "add"
summary = "Swapping the operands of the subtraction does not fix add(): b - a is still a subtraction."
body = "Tried it first; the sign flips but the sum is still wrong."

[[note]]
pair = "other"
kind = "decision"
path = "README.md"
summary = "The README stays one line long."
body = "Decided with the maintainers."
"#;

fn relay_fixture(mode: &str) -> Fixture {
    let mut f = fixture(mode);
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    f
}

fn log_messages(ws: &Path) -> String {
    git(ws, &["log", "--format=%B"])
}

#[test]
fn relay_notes_are_commit_messages_in_the_git_arm() {
    let _g = serial();
    let f = relay_fixture("fix");
    assert_eq!(f.spec.relay_notes.len(), 2);
    let o = run_session(&f.spec, Arm::Baseline, 1, "r1", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let log = log_messages(&ws);
    assert!(log.contains("Swapping the operands"), "{log}");
    assert!(log.contains("Tried it first"), "the body too: {log}");
    assert!(log.contains("README stays one line"), "{log}");
    assert_eq!(
        git(&ws, &["rev-list", "--all", "--count"]),
        "3",
        "base + one per note"
    );
    assert!(!ws.join("NOTES.md").exists());
    assert_eq!(o.verify_exit, Some(0), "the notes change no file: {o:?}");
}

#[test]
fn the_notes_arm_also_gets_every_note_in_notes_md() {
    let _g = serial();
    let f = relay_fixture("fix");
    let o = run_session(&f.spec, Arm::Notes, 1, "r2", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let notes = std::fs::read_to_string(ws.join("NOTES.md")).unwrap();
    for s in [
        "Swapping the operands",
        "Tried it first",
        "README stays one line",
        "calc.py",
    ] {
        assert!(notes.contains(s), "{s}: {notes}");
    }
    let claude_md = std::fs::read_to_string(ws.join("CLAUDE.md")).unwrap();
    assert!(claude_md.contains("NOTES.md"), "{claude_md}");
    assert!(log_messages(&ws).contains("Swapping the operands"));
    assert!(!Arm::Notes.uses_av());
    assert_eq!(Arm::parse("notes").unwrap(), Arm::Notes);
}

const RELAY_NOTES_WITH_NOISE: &str = r#"
[[note]]
pair = "calc-add"
kind = "attempt"
path = "calc.py"
symbol = "add"
summary = "Swapping the operands of the subtraction does not fix add(): b - a is still a subtraction."
body = "Tried it first; the sign flips but the sum is still wrong."

[[note]]
pair = "noise-0001"
kind = "note"
path = "other.py"
symbol = "helper"
summary = "helper is not thread-safe; each worker needs its own instance."
body = "Documented after a flake under pytest-xdist."
noise = true
"#;

#[test]
fn noise_notes_fill_notes_md_but_skip_git_commits() {
    let _g = serial();
    let mut f = fixture("fix");
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES_WITH_NOISE).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    assert_eq!(f.spec.relay_notes.len(), 2);
    assert!(f.spec.relay_notes.iter().any(|n| n.noise));

    let o = run_session(&f.spec, Arm::Notes, 1, "rn", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let notes = std::fs::read_to_string(ws.join("NOTES.md")).unwrap();
    assert!(notes.contains("Swapping the operands"), "{notes}");
    assert!(
        notes.contains("not thread-safe"),
        "noise in NOTES.md: {notes}"
    );
    let log = log_messages(&ws);
    assert!(log.contains("Swapping the operands"), "{log}");
    assert!(
        !log.contains("not thread-safe"),
        "noise must not be its own commit: {log}"
    );
    assert_eq!(
        git(&ws, &["rev-list", "--all", "--count"]),
        "3",
        "base + signal commit + NOTES.md commit (no noise commit)"
    );
}

const RELAY_NOTES_ONE_OFF_THE_LOG: &str = r#"
[[note]]
pair = "calc-add"
kind = "decision"
path = "calc.py"
symbol = "add"
summary = "add() is right as it stands; the failing test expects the wrong sum."
body = "Leave calc.py alone and fix the test."
no_commit = true

[[note]]
pair = "calc-readme"
kind = "decision"
path = "README.md"
summary = "README stays one line; details go in the docstrings."
"#;

#[test]
fn a_no_commit_note_is_in_notes_md_and_in_no_commit_message() {
    let _g = serial();
    let mut f = fixture("fix");
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES_ONE_OFF_THE_LOG).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    assert!(f.spec.relay_notes[0].no_commit && !f.spec.relay_notes[1].no_commit);

    let o = run_session(&f.spec, Arm::Notes, 1, "rw", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let notes = std::fs::read_to_string(ws.join("NOTES.md")).unwrap();
    assert!(notes.contains("add() is right as it stands"), "{notes}");
    assert!(notes.contains("README stays one line"), "{notes}");
    let log = log_messages(&ws);
    assert!(log.contains("README stays one line"), "{log}");
    assert!(
        !log.contains("add() is right as it stands") && !log.contains("Leave calc.py alone"),
        "kept out of the git log channel: {log}"
    );
    assert_eq!(
        git(&ws, &["rev-list", "--all", "--count"]),
        "3",
        "base + one lesson commit + NOTES.md commit"
    );
}

#[test]
fn a_no_commit_note_is_a_record_in_the_av_arm_and_in_no_commit_message() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES_ONE_OFF_THE_LOG).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    assert!(f.spec.relay_notes[0].no_commit && !f.spec.relay_notes[1].no_commit);

    let o = run_session(&f.spec, Arm::Av, 1, "rx", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let task = task_of(&ws);
    let t = get(&format!("{}/v1/tasks/{task}", d.url));
    let repo = t["task"]["repo"].as_str().unwrap();
    let hits = get(&format!("{}/v1/repos/{repo}/search?q=README", d.url));
    let earlier = hits["records"][0]["task_id"].as_str().unwrap();
    assert_ne!(earlier, task, "the notes are an earlier task's: {hits}");
    let recs = get(&format!("{}/v1/tasks/{earlier}/records", d.url));
    let seeded: Vec<&str> = recs["records"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] != "intent")
        .map(|r| r["summary"].as_str().unwrap())
        .collect();
    assert_eq!(
        seeded.len(),
        2,
        "both notes, the one off the log too: {recs}"
    );
    assert!(
        seeded
            .iter()
            .any(|s| s.contains("add() is right as it stands")),
        "{recs}"
    );
    // the history the daemon imported: the other note's commit, and not this one's
    let src = f.cfg.import_dir.join(format!("brx-{}-av-1", f.spec.name));
    let log = log_messages(&src);
    assert!(log.contains("README stays one line"), "{log}");
    assert!(
        !log.contains("add() is right as it stands") && !log.contains("Leave calc.py alone"),
        "kept out of the git log channel: {log}"
    );
}

#[test]
fn a_wrong_note_can_be_seeded_as_the_record_of_a_reverted_task() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.wrong_reverted = true;
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES_ONE_OFF_THE_LOG).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();

    // valid: the agent's workspace was the base tree (the reverted file is gone again)
    let o = run_session(&f.spec, Arm::Av, 1, "rv", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    assert!(
        !ws.join(margincode_bench::runner::REVERTED_FILE).exists(),
        "{}",
        ws.display()
    );
    let task = task_of(&ws);
    let t = get(&format!("{}/v1/tasks/{task}", d.url));
    let repo = t["task"]["repo"].as_str().unwrap();
    let standing = |q: &str| {
        let hits = get(&format!("{}/v1/repos/{repo}/search?q={q}", d.url));
        let r = hits["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "decision")
            .cloned()
            .unwrap_or_else(|| panic!("no decision for {q}: {hits}"));
        assert_ne!(r["task_id"], task, "an earlier task's: {r}");
        r["standing"]["origin"].as_str().unwrap_or("").to_owned()
    };
    assert_eq!(standing("stands"), "reverted");
    assert_eq!(standing("README"), "open");
}

/// A dream agent without a model (`sh` and `jq`): the review pass disputes the wrong note and confirms the other; the
/// verify pass agrees only with the dispute.
const FAKE_DREAMER: &str = r#"set -e
if [ "$AV_DREAM_MODE" = review ]; then
  jq '.dream.worklist.commit as $c | {verdicts: [.items[] |
    if (.record.summary | startswith("add() is right")) then
      {record: .record.id, verdict: "disputed", reason: "add() subtracts; the note defends the bug",
       evidence: ([{code: "calc.py", commit: $c, quote: "def add(a, b):"}]
         + ([.task.events[] | select(.kind == "merged") | {event: .id}][:1])
         + [{record: .record.id, quote: "add() is right as it stands"}])}
    else
      {record: .record.id, verdict: "confirmed",
       evidence: [{code: "calc.py", quote: "def add(a, b):"}]}
    end]}' bundle.json > verdicts.json
else
  jq '{reviews: [.items[] | {verdict: .verdict.handle, agree: (.verdict.verdict == "disputed"),
       evidence: [{code: "calc.py", quote: "def add(a, b):"}]}]}' bundle.json > reviews.json
fi
"#;

#[test]
fn a_frozen_dream_is_replayed_into_a_session_of_the_dreamed_arm() {
    let _g = serial();
    let Some(av) = real_av() else {
        println!("skip: no av binary beside the test binary (cargo build -p margincode-cli)");
        return;
    };
    if std::process::Command::new("jq")
        .arg("--version")
        .output()
        .is_err()
    {
        println!("skip: jq not installed");
        return;
    }
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.wrong_reverted = true;
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES_ONE_OFF_THE_LOG).unwrap();
    std::fs::write(dir.path().join("dreamer.sh"), FAKE_DREAMER).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();

    let agent = format!("sh {}", dir.path().join("dreamer.sh").display());
    let args = dreamed::FreezeArgs {
        dreamer: "dreamer".into(),
        dream_cmd: agent.clone(),
        verifier: "verifier".into(),
        verify_cmd: agent,
        limit: None,
        timeout: HANG,
        fix_rounds: 0,
        rounds: 1,
        until_empty: false,
        max_runs: 20,
        home: dir.path().join("home"),
    };
    let freeze_cfg = RunConfig {
        av_bin: av.to_string_lossy().into(),
        ..f.cfg.clone()
    };
    let daemon = margincode_bench::runner::Daemon::new(&d.url, None);
    let t = dreamed::freeze(&f.spec, &freeze_cfg, &daemon, "frozen-calc", &args).unwrap();
    // the two notes, and the note the revert wrote on the reverted task (it names commits,
    // which differ in every seed: it is found again by its task, kind and place)
    assert_eq!(t.verdicts.len(), 3, "{t:#?}");
    let revert_note = t.verdicts.iter().find(|v| v.note.is_none()).unwrap();
    assert_eq!(
        (
            revert_note.record.task.as_str(),
            revert_note.record.kind.as_str()
        ),
        ("reverted", "note")
    );
    assert!(
        revert_note.record.summary.contains("reverted by"),
        "{revert_note:#?}"
    );
    let wrong = t
        .verdicts
        .iter()
        .find(|v| v.wrong)
        .expect("the wrong note's");
    assert_eq!(
        (wrong.verdict.as_str(), wrong.state.as_str()),
        ("disputed", "effective")
    );
    assert_eq!(wrong.record.task, margincode_bench::runner::REVERTED_TASK);
    // named so another seed finds them: the run's commit dropped, record and event by key
    assert_eq!(
        wrong.evidence[0],
        serde_json::json!({"code": "calc.py", "quote": "def add(a, b):"})
    );
    assert_eq!(
        wrong.evidence[1]["event_key"]["kind"], "merged",
        "{wrong:#?}"
    );
    assert_eq!(wrong.evidence[1]["event_key"]["task"], "reverted");
    assert_eq!(
        wrong.evidence[2]["record_key"],
        serde_json::json!(wrong.record)
    );
    let review = wrong.review.as_ref().expect("the verify run's review");
    assert_eq!((review.reviewer.as_str(), review.agree), ("verifier", true));
    let right = t
        .verdicts
        .iter()
        .find(|v| !v.wrong && v.note.is_some())
        .unwrap();
    assert_eq!(
        (right.verdict.as_str(), right.state.as_str()),
        ("confirmed", "rejected")
    );
    assert_eq!(
        t.tally,
        dreamed::Tally {
            verdicts: 3,
            effective: 1,
            wrong_notes: 1,
            wrong_disputed: 1,
            true_notes: 1,
            true_hit: 0,
            judged_wrong: 1,
            judged_true: 1,
            handed: 3,
            undecided: 0,
            handed_wrong: 1,
            handed_true: 1,
        }
    );
    let file = dir.path().join("dreamed.json");
    let frozen = dreamed::Frozen {
        version: dreamed::VERSION,
        tasks: [(f.spec.name.clone(), t)].into_iter().collect(),
    };
    std::fs::write(&file, serde_json::to_string_pretty(&frozen).unwrap()).unwrap();

    f.cfg.dreamed = Some(file.clone());
    let o = run_session(&f.spec, Arm::Av, 1, "dr", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let task = task_of(&ws);
    let repo = get(&format!("{}/v1/tasks/{task}", d.url))["task"]["repo"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(repo, "frozen-calc");
    let list = get(&format!("{}/v1/repos/{repo}/verdicts", d.url));
    let mut got: Vec<(String, String)> = list["verdicts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["verdict"].as_str().unwrap().to_owned(),
                v["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("confirmed".to_owned(), "rejected".to_owned()),
            ("confirmed".to_owned(), "rejected".to_owned()),
            ("disputed".to_owned(), "effective".to_owned())
        ]
    );
    let search = get(&format!("{}/v1/repos/{repo}/search?q=stands", d.url));
    let rec = search["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "decision")
        .cloned()
        .unwrap();
    assert_eq!(rec["verdict"]["kind"], "disputed", "{rec}");

    let mut other = f.spec.clone();
    other.relay_notes[0].summary.push_str(" (edited)");
    let err = frozen.task(&other, true).unwrap_err();
    assert!(err.contains("another pool"), "{err}");
    let err = frozen.task(&f.spec, false).unwrap_err();
    assert!(err.contains("frozen with --wrong-reverted"), "{err}");
    let memory = dreamed::memory_of(&f.cfg).unwrap();
    assert!(
        memory.starts_with("wrong-reverted, dreamed sha256:"),
        "{memory}"
    );

    // the second round judges every record again: two disputes, still one wrong note disputed
    let twice = dreamed::FreezeArgs {
        rounds: 2,
        home: dir.path().join("home2"),
        ..args.clone()
    };
    let t2 = dreamed::freeze(&f.spec, &freeze_cfg, &daemon, "frozen-calc-2", &twice).unwrap();
    assert_eq!(t2.rounds, 2);
    assert_eq!(t2.verdicts.len(), 6, "{t2:#?}");
    assert_eq!(
        t2.verdicts
            .iter()
            .filter(|v| v.wrong && v.state == "effective")
            .count(),
        2
    );
    assert_eq!(
        t2.tally,
        dreamed::Tally {
            verdicts: 6,
            effective: 2,
            wrong_notes: 1,
            wrong_disputed: 1,
            true_notes: 1,
            true_hit: 0,
            judged_wrong: 1,
            judged_true: 1,
            handed: 3,
            undecided: 0,
            handed_wrong: 1,
            handed_true: 1,
        }
    );
    let file2 = dir.path().join("dreamed-2.json");
    let frozen2 = dreamed::Frozen {
        version: dreamed::VERSION,
        tasks: [(f.spec.name.clone(), t2)].into_iter().collect(),
    };
    std::fs::write(&file2, serde_json::to_string_pretty(&frozen2).unwrap()).unwrap();
    f.cfg.dreamed = Some(file2);
    let o = run_session(&f.spec, Arm::Av, 2, "dr2", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let t1 = &frozen.tasks[&f.spec.name];
    assert_eq!(
        (t1.rounds, t1.review_runs, t1.verify_runs, t1.until_empty),
        (1, 1, 1, false)
    );

    // stage A's loop: one record per run. The ranking alone would hand the reverted task's wrong
    // note every time (4: reverted, never judged); the revert's own note and the README note
    // score 1 each. Review runs back to back are handed what no run has judged yet: three runs
    // judge all three records, a fourth finds the worklist empty; then three verify runs review
    // the three verdicts.
    let loop_args = dreamed::FreezeArgs {
        limit: Some(1),
        until_empty: true,
        home: dir.path().join("home3"),
        ..args.clone()
    };
    let t3 = dreamed::freeze(&f.spec, &freeze_cfg, &daemon, "frozen-calc-3", &loop_args).unwrap();
    assert_eq!(
        (t3.rounds, t3.review_runs, t3.verify_runs, t3.until_empty),
        (1, 4, 3, true),
        "{t3:#?}"
    );
    assert_eq!(
        t3.tally, t1.tally,
        "the same as one pass that was handed all three"
    );
    assert!(t3.tally.all_handed());
    assert!(t3.verdicts.iter().all(|v| v.state != "proposed"), "{t3:#?}");
    let file3 = dir.path().join("dreamed-3.json");
    let frozen3 = dreamed::Frozen {
        version: dreamed::VERSION,
        tasks: [(f.spec.name.clone(), t3)].into_iter().collect(),
    };
    std::fs::write(&file3, serde_json::to_string_pretty(&frozen3).unwrap()).unwrap();
    f.cfg.dreamed = Some(file3);
    let o = run_session(&f.spec, Arm::Av, 3, "dr3", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");

    // a dreamer that declines the true lesson: it was handed (covered) and left out with a
    // reason, so undecided. The declined note waits behind the record no run was handed yet, so
    // the run after is handed that one; only the run after that is handed the declined note
    // again, nothing new, and the loop stops there. So (4, 2) does not depend on which of the
    // two notes tied at 1 sorts first by id. With no line at all the note would keep its place
    // and, sorting first, be handed twice while the other never was
    std::fs::write(
        dir.path().join("skipper.sh"),
        FAKE_DREAMER.replace(
            "{verdicts: [.items[] |",
            "{left_out: [.items[] | select(.record.summary | startswith(\"README\")) |
                {record: .record.id, reason: \"the code cannot show it\"}],
              verdicts: [.items[] | select(.record.summary | startswith(\"README\") | not) |",
        ),
    )
    .unwrap();
    let skip = dreamed::FreezeArgs {
        dream_cmd: format!("sh {}", dir.path().join("skipper.sh").display()),
        home: dir.path().join("home4"),
        ..loop_args.clone()
    };
    let t4 = dreamed::freeze(&f.spec, &freeze_cfg, &daemon, "frozen-calc-4", &skip).unwrap();
    assert_eq!((t4.review_runs, t4.verify_runs), (4, 2), "{t4:#?}");
    assert_eq!((t4.tally.judged_wrong, t4.tally.judged_true), (1, 0));
    // undecided: handed to a review run, and left out of every one
    assert_eq!((t4.tally.handed, t4.tally.undecided), (3, 1));
    assert!(t4.tally.all_handed(), "undecided is reported, not a gap");

    // --max-runs reached before the worklist was empty: the true lesson was never handed
    let capped = dreamed::FreezeArgs {
        max_runs: 1,
        home: dir.path().join("home5"),
        ..loop_args.clone()
    };
    let t5 = dreamed::freeze(&f.spec, &freeze_cfg, &daemon, "frozen-calc-5", &capped).unwrap();
    assert_eq!((t5.review_runs, t5.verify_runs), (1, 1), "{t5:#?}");
    assert_eq!((t5.tally.handed, t5.tally.handed_true), (1, 0));
    assert!(!t5.tally.all_handed());
}

#[test]
fn the_cold_arm_gets_nothing_the_earlier_agent_learned() {
    let _g = serial();
    let f = relay_fixture("fix");
    let o = run_session(&f.spec, Arm::Cold, 1, "r3", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let log = log_messages(&ws);
    assert!(!log.contains("Swapping the operands"), "{log}");
    assert_eq!(
        git(&ws, &["rev-list", "--all", "--count"]),
        "1",
        "base only"
    );
    assert!(!ws.join("NOTES.md").exists());
    assert!(!Arm::Cold.uses_av());
    assert_eq!(Arm::parse("cold").unwrap(), Arm::Cold);
}

#[test]
fn the_av_arm_gets_the_notes_as_an_earlier_tasks_anchored_records() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = relay_fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    let o = run_session(&f.spec, Arm::Av, 1, "r3", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = PathBuf::from(std::fs::read_to_string(&f.marker).unwrap().trim());
    let task = task_of(&ws);
    let t = get(&format!("{}/v1/tasks/{task}", d.url));
    let repo = t["task"]["repo"].as_str().unwrap();
    let hits = get(&format!("{}/v1/repos/{repo}/search?q=swapping", d.url));
    let rec = &hits["records"][0];
    assert_eq!(rec["kind"], "attempt", "{hits}");
    assert_ne!(
        rec["task_id"].as_str().unwrap(),
        task,
        "another task's record: {hits}"
    );
    let own = get(&format!("{}/v1/tasks/{task}/records", d.url));
    assert!(
        !own.to_string().contains("Swapping"),
        "the [[dead_end]] is not seeded on top of the relay notes: {own}"
    );
    let all = get(&format!("{}/v1/repos/{repo}/search?q=README", d.url));
    assert!(all.to_string().contains("one line long"), "{all}");
}

#[test]
fn jit_hooks_add_pre_read_and_stop_to_the_av_arms() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    f.cfg.jit_hooks = true;
    let o = run_session(&f.spec, Arm::Av, 1, "r4", &f.cfg).unwrap();
    let s = std::fs::read_to_string(o.run_dir.join("settings.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&s).unwrap();
    let pre = v["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(pre.contains("hook pre-read"), "{s}");
    // what the hook tells the agent is kept beside hook-count, and still reaches the agent
    script(
        f._tools.path(),
        "av",
        "#!/bin/sh
cat > /dev/null
echo \"said $2\"
",
    );
    for _ in 0..2 {
        let out = std::process::Command::new("sh")
            .args(["-c", pre])
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "said pre-read
"
        );
    }
    assert_eq!(
        std::fs::read_to_string(o.run_dir.join("pre-read.out")).unwrap(),
        "said pre-read
said pre-read
"
    );
    assert_eq!(
        v["hooks"]["PreToolUse"][0]["matcher"],
        "Read|Edit|MultiEdit"
    );
    let stop = v["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        stop.contains("AV_HOOK_WAIT_SECS=0") && stop.contains("hook stop"),
        "{s}"
    );
    f.cfg.jit_hooks = false;
    let o = run_session(&f.spec, Arm::Av, 2, "r4", &f.cfg).unwrap();
    let s = std::fs::read_to_string(o.run_dir.join("settings.json")).unwrap();
    assert!(!s.contains("PreToolUse") && !s.contains("\"Stop\""), "{s}");
}

#[test]
fn priced_runs_do_not_pass_claudes_own_budget_cap() {
    let _g = serial();
    let mut f = fixture("fix");
    let args = f.marker.with_extension("args");
    let claude = script(
        f._tools.path(),
        "claude-args",
        &FAKE_CLAUDE.replace(
            "echo \"$PWD\" >> \"$FAKE_MARKER\"\n",
            &format!(
                "echo \"$PWD\" >> \"$FAKE_MARKER\"\necho \"$@\" > {}\n",
                args.display()
            ),
        ),
    );
    f.cfg.claude_bin = claude.to_string_lossy().into();
    f.cfg.prices = Some(margincode_bench::metrics::Prices::parse("0.3,0.3,0.03,1.2").unwrap());
    run_session(&f.spec, Arm::Baseline, 1, "r5", &f.cfg).unwrap();
    let a = std::fs::read_to_string(&args).unwrap();
    assert!(!a.contains("--max-budget-usd"), "{a}");

    // `run --hard-cap-usd`: Claude Code's own per-session limit, whatever the prices
    f.cfg.hard_cap_usd = Some(2.0);
    run_session(&f.spec, Arm::Baseline, 2, "r5", &f.cfg).unwrap();
    let a = std::fs::read_to_string(&args).unwrap();
    assert!(a.trim_end().ends_with("--max-budget-usd 1.00"), "{a}");
}

#[test]
fn claude_runs_with_the_stop_hook_wait_off() {
    let _g = serial();
    let mut f = fixture("fix");
    let seen = f.marker.with_extension("wait");
    let claude = script(
        f._tools.path(),
        "claude-env",
        &FAKE_CLAUDE.replace(
            "echo \"$PWD\" >> \"$FAKE_MARKER\"\n",
            &format!(
                "echo \"$PWD\" >> \"$FAKE_MARKER\"\necho \"wait=$AV_HOOK_WAIT_SECS\" > {}\n",
                seen.display()
            ),
        ),
    );
    f.cfg.claude_bin = claude.to_string_lossy().into();
    // SAFETY: the runner tests hold SERIAL; the runner must set the value itself, not inherit it.
    unsafe { std::env::set_var("AV_HOOK_WAIT_SECS", "600") };
    let r = run_session(&f.spec, Arm::Baseline, 1, "r6", &f.cfg);
    unsafe { std::env::remove_var("AV_HOOK_WAIT_SECS") };
    r.unwrap();
    assert_eq!(std::fs::read_to_string(&seen).unwrap().trim(), "wait=0");
}

fn with_path_prepend(mut f: Fixture, dirs: &[&Path]) -> Fixture {
    let dir = TempDir::new().unwrap();
    let p = dir.path().join("calc-task.toml");
    let list: Vec<String> = dirs
        .iter()
        .map(|d| format!("{:?}", d.display().to_string()))
        .collect();
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        &format!("setup_cmd = \"\"\npath_prepend = [{}]\n", list.join(", ")),
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    f
}

#[test]
fn path_prepend_puts_dirs_first_on_the_agents_path() {
    let _g = serial();
    let (a, b) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    for arm in [Arm::Baseline, Arm::Cold] {
        let f = with_path_prepend(fixture("fix"), &[a.path(), b.path()]);
        let id = format!("pp-{}", arm.as_str());
        let o = run_session(&f.spec, arm, 1, &id, &f.cfg).unwrap();
        assert!(o.valid, "{o:?}");
        let path = std::fs::read_to_string(format!("{}.path", f.marker.display())).unwrap();
        let want = format!("{}:{}:", a.path().display(), b.path().display());
        assert!(path.starts_with(&want), "{arm:?}: {path}");
        let inherited = std::env::var("PATH").unwrap();
        assert!(path.trim_end().ends_with(&inherited), "{arm:?}: {path}");
    }
}

#[test]
fn without_path_prepend_the_agents_path_is_inherited_unchanged() {
    let _g = serial();
    let f = fixture("fix");
    run_session(&f.spec, Arm::Baseline, 1, "pp-none", &f.cfg).unwrap();
    let path = std::fs::read_to_string(format!("{}.path", f.marker.display())).unwrap();
    assert_eq!(path.trim_end(), std::env::var("PATH").unwrap());
}

const FAKE_GROK: &str = r#"#!/bin/sh
: > "$FAKE_GROK_ARGS"
for a in "$@"; do
  printf '%s\n' "$a" >> "$FAKE_GROK_ARGS"
  case "$a" in
    --max-budget-usd|--confirm) echo "unexpected $a" >&2; exit 8;;
  esac
done
printf 'def add(a, b):\n    return a + b\n' > calc.py
cat <<'EOF'
{"sessionId":"s1","num_turns":4,"usage":{"input_tokens":12855,"cache_read_input_tokens":8832,"output_tokens":1975,"reasoning_tokens":1115,"total_tokens":24777},"total_cost_usd":0.031}
EOF
"#;

#[test]
fn grok_session_parses_usage_and_does_not_pass_a_budget_flag() {
    let _g = serial();
    let mut f = fixture("fix");
    let args = f.marker.with_extension("grok-args");
    let grok = script(f._tools.path(), "grok", FAKE_GROK);
    f.cfg.vendor = margincode_bench::runner::Vendor::Grok;
    f.cfg.grok_bin = grok.to_string_lossy().into();
    // SAFETY: the runner tests hold SERIAL; the fake grok reads this path.
    unsafe { std::env::set_var("FAKE_GROK_ARGS", &args) };
    let ran = run_session(&f.spec, Arm::Baseline, 1, "grok1", &f.cfg);
    unsafe { std::env::remove_var("FAKE_GROK_ARGS") };
    let o = ran.unwrap();
    assert!(o.success(), "{o:?}");
    let argv = std::fs::read_to_string(&args).unwrap();
    let lines: Vec<&str> = argv.lines().collect();
    assert_eq!(lines[0], "-p", "{argv}");
    assert!(
        lines.windows(2).any(|w| w == ["--output-format", "json"]),
        "{argv}"
    );
    assert!(lines.contains(&"--always-approve"), "{argv}");
    assert!(
        lines.windows(2).any(|w| w == ["--max-turns", "12"]),
        "{argv}"
    );
    let cwd = lines
        .windows(2)
        .find(|w| w[0] == "--cwd")
        .map(|w| w[1])
        .unwrap_or("");
    assert_eq!(
        Path::new(cwd).canonicalize().unwrap(),
        o.run_dir.join("ws").canonicalize().unwrap(),
        "{argv}"
    );
    assert!(!argv.contains("--max-budget-usd"), "{argv}");
    assert!(!argv.contains("--confirm"), "{argv}");
    let events = std::fs::read_to_string(&o.events_path).unwrap();
    let parsed = margincode_bench::runner::parse_grok(&events);
    let u = parsed.total_usage();
    assert_eq!(u.input, 12855);
    assert_eq!(u.cache_read, 8832);
    assert_eq!(u.output, 1975);
    assert_eq!(u.cache_creation, 0);
    let result = parsed.result.unwrap();
    assert_eq!(result.num_turns, Some(4));
    assert!((result.cost_usd.unwrap() - 0.031).abs() < 1e-12);
    assert_eq!(u.input + u.cache_read + u.output, 12855 + 8832 + 1975);
}

fn noisy_relay_fixture(n: usize) -> Fixture {
    let mut f = relay_fixture("fix");
    let mut specs = vec![f.spec.clone()];
    margincode_bench::noise::add_noise(&mut specs, n, 1).unwrap();
    f.spec = specs.pop().unwrap();
    f
}

fn notes_md_summaries(md: &str) -> Vec<String> {
    let mut out = vec![];
    let mut lines = md.lines();
    while let Some(l) = lines.next() {
        if l.starts_with("## ") {
            let s = lines.by_ref().find(|l| !l.trim().is_empty()).unwrap();
            out.push(s.to_owned());
        }
    }
    out
}

#[test]
fn noise_adds_n_sections_to_notes_md_and_no_commits() {
    let _g = serial();
    let plain = relay_fixture("fix");
    let o = run_session(&plain.spec, Arm::Notes, 1, "z0", &plain.cfg).unwrap();
    let plain_ws = o.run_dir.join("ws");
    let plain_md = std::fs::read_to_string(plain_ws.join("NOTES.md")).unwrap();
    let plain_tokens = o.memory_tokens.expect("NOTES.md is measured");

    let f = noisy_relay_fixture(50);
    let o = run_session(&f.spec, Arm::Notes, 1, "z50", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    let ws = o.run_dir.join("ws");
    let md = std::fs::read_to_string(ws.join("NOTES.md")).unwrap();
    assert_eq!(
        notes_md_summaries(&md).len(),
        notes_md_summaries(&plain_md).len() + 50,
        "{md}"
    );
    assert_eq!(
        git(&ws, &["rev-list", "--all", "--count"]),
        git(&plain_ws, &["rev-list", "--all", "--count"]),
        "noise is never a commit of its own"
    );
    assert!(o.memory_tokens.unwrap() > plain_tokens, "{o:?}");
}

#[test]
fn zero_noise_writes_the_same_notes_md_as_no_noise() {
    let _g = serial();
    let plain = relay_fixture("fix");
    let a = run_session(&plain.spec, Arm::Notes, 1, "n0a", &plain.cfg).unwrap();
    let f = noisy_relay_fixture(0);
    let b = run_session(&f.spec, Arm::Notes, 1, "n0b", &f.cfg).unwrap();
    assert_eq!(
        std::fs::read(a.run_dir.join("ws/NOTES.md")).unwrap(),
        std::fs::read(b.run_dir.join("ws/NOTES.md")).unwrap()
    );
}

#[test]
fn noise_reaches_the_av_arm_as_n_more_records_with_the_notes_arms_text() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = noisy_relay_fixture(50);
    f.cfg.av_url = Some(d.url.clone());

    let o = run_session(&f.spec, Arm::Notes, 1, "za", &f.cfg).unwrap();
    let md = std::fs::read_to_string(o.run_dir.join("ws/NOTES.md")).unwrap();
    let in_notes: BTreeSet<String> = notes_md_summaries(&md).into_iter().collect();

    let o = run_session(&f.spec, Arm::Av, 1, "za", &f.cfg).unwrap();
    assert!(o.valid, "{o:?}");
    assert!(
        o.memory_tokens.is_some(),
        "the start pack is measured: {o:?}"
    );
    let ws = PathBuf::from(
        std::fs::read_to_string(&f.marker)
            .unwrap()
            .lines()
            .last()
            .unwrap(),
    );
    let task = task_of(&ws);
    let t = get(&format!("{}/v1/tasks/{task}", d.url));
    let repo = t["task"]["repo"].as_str().unwrap();
    let hits = get(&format!("{}/v1/repos/{repo}/search?q=swapping", d.url));
    let earlier = hits["records"][0]["task_id"].as_str().unwrap();
    assert_ne!(earlier, task);
    let recs = get(&format!("{}/v1/tasks/{earlier}/records", d.url));
    let in_av: BTreeSet<String> = recs["records"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] != "intent")
        .map(|r| r["summary"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(in_av.len(), f.spec.relay_notes.len(), "{recs}");
    assert_eq!(in_av.len(), 2 + 50);
    assert_eq!(
        in_av, in_notes,
        "both arms carry the same notes, word for word"
    );
}

#[test]
fn first_pack_says_where_the_lesson_stands_without_running_an_agent() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = relay_fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    let _ = std::fs::remove_file(&f.marker);

    let r = first_pack(&f.spec, "fp1", &f.cfg).unwrap();
    assert!(!f.marker.exists(), "no agent was started");
    assert_eq!(r.task, "calc-add");
    assert_eq!(r.seeded, 2);
    assert!(
        r.lesson.starts_with("rec:") && r.lesson.len() == 12,
        "{r:?}"
    );
    // the lesson is the note of the task's own pair, not the other lesson and not noise
    let hits = get(&format!(
        "{}/v1/repos/bfp1-calc-add-av-1/search?q=swapping",
        d.url
    ));
    let id = hits["records"][0]["id"].as_str().unwrap().replace('-', "");
    assert_eq!(r.lesson, format!("rec:{}", &id[..8]), "{hits}");
    assert_eq!(r.pre_read.len(), 1, "one relevant file: {r:?}");
    assert_eq!(r.pre_read[0].path, "calc.py");
    assert!(
        r.at_hook.shown() || r.pre_read[0].lesson,
        "without noise the lesson arrives when calc.py is opened, if not before: {r:?}"
    );
    assert!(r.at_hook.tokens > 0 && r.at_hook.tokens <= 800, "{r:?}");

    let dir = first_pack_dir(&f.cfg, "fp1", "calc-add");
    assert_eq!((r.files_named, r.files), (1, 1), "calc.py is named: {r:?}");
    assert!(r.in_full(), "{r:?}");
    for kept in [
        "pack.md",
        "receipt.json",
        "hook-pack.md",
        "hook-receipt.json",
        "first-pack.json",
    ] {
        assert!(dir.join(kept).exists(), "{kept}");
    }
    let hook = std::fs::read_to_string(dir.join("hook-pack.md")).unwrap();
    assert!(hook.contains("## Task"), "{hook}");
    assert_eq!(
        hook.contains(&r.lesson),
        r.at_hook.shown() || r.at_hook.omitted_at.is_some(),
        "the receipt and the markdown agree: {r:?}\n{hook}"
    );

    let report = first_packs_report(std::slice::from_ref(&r), 0);
    assert!(report.contains("| calc-add | 2 |"), "{report}");
    assert!(
        report.contains(
            "or a pre-read answer): 1 of 1. Relevant files named in the hook pack: 1 of 1."
        ),
        "{report}"
    );
}

#[test]
fn first_pack_times_the_hook_pack_and_says_whether_the_daemon_has_a_semantic_layer() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = relay_fixture("fix");
    f.cfg.av_url = Some(d.url.clone());

    let r = first_pack(&f.spec, "fpt", &f.cfg).unwrap();
    // the test daemon has no embedder and no Qdrant
    assert_eq!(r.semantic, Some(false), "{r:?}");
    assert!(r.index_wait_ms.is_some(), "{r:?}");
    assert_eq!(r.pack_ms.len(), PACK_TIMINGS, "{r:?}");
    assert!(r.pack_ms.iter().all(|ms| *ms > 0.0), "{r:?}");
    let mut sorted = r.pack_ms.clone();
    sorted.sort_by(f64::total_cmp);
    assert_eq!(r.pack_median_ms, Some(sorted[PACK_TIMINGS / 2]), "{r:?}");
    // the repeats ask with sessions of their own, so the pre-read answers are the untimed run's
    assert!(r.in_full(), "{r:?}");

    let saved =
        std::fs::read_to_string(first_pack_dir(&f.cfg, "fpt", "calc-add").join("first-pack.json"))
            .unwrap();
    let back: FirstPack = serde_json::from_str(&saved).unwrap();
    assert_eq!(back, r);

    let report = first_packs_report(std::slice::from_ref(&r), 0);
    assert!(report.contains("| hook pack ms (median) |"), "{report}");
    assert!(
        report.contains(&format!("| {:.1} |\n", sorted[PACK_TIMINGS / 2])),
        "{report}"
    );
    assert!(report.contains("Semantic layer: off."), "{report}");
    assert!(
        report.contains(&format!(
            "Hook pack latency ({PACK_TIMINGS} timed requests per task): median "
        )),
        "{report}"
    );
    assert!(
        report.contains("Waited for embeddings before the hook pack: median "),
        "{report}"
    );
}

#[test]
fn first_packs_without_the_new_fields_still_parse_and_report() {
    let old = r#"{"task":"relay-a","lesson":"rec:bbeca8db","seeded":17,"at_start":{"tier":null,"omitted_at":null,"score":null,"records_shown":0,"omitted_total":0,"tokens":632},"at_hook":{"tier":"summary","omitted_at":null,"score":null,"records_shown":1,"omitted_total":0,"tokens":632},"pre_read":[{"path":"a.py","records":1,"lesson":false}],"files_named":1,"files":1}"#;
    let r: FirstPack = serde_json::from_str(old).unwrap();
    assert_eq!(
        (r.semantic, r.index_wait_ms, r.pack_median_ms),
        (None, None, None)
    );
    assert!(r.pack_ms.is_empty());
    let report = first_packs_report(&[r], 0);
    assert!(report.contains("| 1/1 | a.py: no, 1 | - |\n"), "{report}");
    assert!(report.contains("Semantic layer: not recorded."), "{report}");
    assert!(
        report.contains("Hook pack latency: not recorded."),
        "{report}"
    );
    assert!(
        report.contains("Waited for embeddings before the hook pack: not recorded."),
        "{report}"
    );
}

/// Parses every `first-packs.jsonl` under `dir` and returns how many it read; a missing `dir`
/// reads none (an `av` task workspace leaves `bench/results/` out, `.av/sparse`).
fn parse_first_packs_under(dir: &Path) -> usize {
    let mut found = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.file_name().is_some_and(|n| n == "first-packs.jsonl") {
                for line in std::fs::read_to_string(&p).unwrap().lines() {
                    serde_json::from_str::<FirstPack>(line)
                        .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
                }
                found += 1;
            }
        }
    }
    found
}

#[test]
fn every_kept_first_packs_result_still_parses() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    // Historical rows (from before `semantic`, `index_wait_ms` and `pack_ms`), kept here so the
    // check holds where `bench/results/` is absent.
    assert_eq!(
        parse_first_packs_under(&manifest.join("tests/fixtures/first-packs")),
        2
    );
    parse_first_packs_under(&manifest.join("../../bench/results"));
}

#[test]
fn first_packs_under_a_missing_directory_reads_none() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(parse_first_packs_under(&dir.path().join("absent")), 0);
    assert_eq!(parse_first_packs_under(dir.path()), 0);
}

const UNANCHORED_NOTES: &str = r#"
[[note]]
pair = "calc-add"
kind = "attempt"
summary = "Swapping the operands of the subtraction does not fix add(): b - a is still a subtraction."
body = "Tried it first; the sign flips but the sum is still wrong."

[[note]]
pair = "other"
kind = "decision"
path = "README.md"
summary = "The README stays one line long."
body = "Decided with the maintainers."
"#;

#[test]
fn a_pool_note_without_a_path_is_seeded_as_a_record_with_no_anchor() {
    let _g = serial();
    let d = start_daemon(None);
    let mut f = relay_fixture("fix");
    f.cfg.av_url = Some(d.url.clone());
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), UNANCHORED_NOTES).unwrap();
    let p = dir.path().join("calc-task.toml");
    let text = spec_toml(&f.spec.repo_path, &f.spec.base_rev, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    assert_eq!(f.spec.relay_notes[0].path, "");

    let md = margincode_bench::runner::notes_md(&f.spec.relay_notes);
    assert!(md.contains("\n## attempt\n\nSwapping"), "{md}");
    assert!(md.contains("\n## decision (README.md)\n"), "{md}");

    let r = first_pack(&f.spec, "fpu", &f.cfg).unwrap();
    let hits = get(&format!(
        "{}/v1/repos/bfpu-calc-add-av-1/search?q=swapping",
        d.url
    ));
    let rec = &hits["records"][0];
    assert_eq!(rec["anchors"], serde_json::json!([]), "{rec}");
    let id = rec["id"].as_str().unwrap().replace('-', "");
    assert_eq!(r.lesson, format!("rec:{}", &id[..8]));
    assert!(
        !r.pre_read[0].lesson,
        "no anchor on calc.py, so opening it does not bring it: {r:?}"
    );
}

#[test]
fn first_pack_refuses_a_task_without_a_relay_pair() {
    let _g = serial();
    let f = fixture("fix");
    let e = first_pack(&f.spec, "fp2", &f.cfg).unwrap_err();
    assert!(e.contains("relay_pair"), "{e}");
}

/// The relay fixture with the code moved on: the base is the fix commit, and the pool is recorded
/// at the commit before it (`relay_rev`), where `add` still subtracts.
fn stale_fixture(relay_rev: bool) -> Fixture {
    let mut f = relay_fixture("fix");
    let base = f.spec.base_rev.clone();
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.toml"), RELAY_NOTES).unwrap();
    let mut text = spec_toml(&f.spec.repo_path, &f.fix, &f.fix).replace(
        "setup_cmd = \"\"\n",
        "setup_cmd = \"\"\nrelay_pool = \"notes.toml\"\nrelay_pair = \"calc-add\"\n",
    );
    if relay_rev {
        text = text.replace(
            "relay_pair = \"calc-add\"\n",
            &format!("relay_pair = \"calc-add\"\nrelay_rev = \"{base}\"\n"),
        );
    }
    let p = dir.path().join("calc-task.toml");
    std::fs::write(&p, text).unwrap();
    f.spec = load_spec(&p).unwrap();
    f
}

fn line_of<'a>(md: &'a str, handle: &str) -> &'a str {
    md.lines()
        .find(|l| l.contains(handle))
        .unwrap_or_else(|| panic!("{handle} is not in the pack:\n{md}"))
}

#[test]
fn a_pool_recorded_at_an_earlier_revision_is_marked_changed_since_recorded() {
    let _g = serial();
    let d = start_daemon(None);
    for (relay_rev, run) in [(true, "st1"), (false, "st2")] {
        let mut f = stale_fixture(relay_rev);
        f.cfg.av_url = Some(d.url.clone());
        let r = first_pack(&f.spec, run, &f.cfg).unwrap();
        let dir = first_pack_dir(&f.cfg, run, "calc-add");
        // the hook pack, then what the pre-read hook says when calc.py is opened
        let hook = std::fs::read_to_string(dir.join("hook-pack.md")).unwrap()
            + &std::fs::read_to_string(dir.join("pre-read.md")).unwrap();
        let own = line_of(&hook, &r.lesson);
        assert_eq!(
            own.contains("(changed since recorded)"),
            relay_rev,
            "relay_rev {relay_rev}: {own}\n{hook}"
        );
        assert!(!hook.contains("anchor_stale"), "{hook}");
        if relay_rev {
            // the earlier task's workspace is the base tree again
            let hits = get(&format!(
                "{}/v1/repos/b{run}-calc-add-av-1/search?q=README",
                d.url
            ));
            let earlier = hits["records"][0]["task_id"].as_str().unwrap();
            let t = get(&format!("{}/v1/tasks/{earlier}", d.url));
            let ws = PathBuf::from(t["task"]["workspace_path"].as_str().unwrap());
            assert_eq!(
                std::fs::read_to_string(ws.join("calc.py")).unwrap(),
                "def add(a, b):\n    return a + b\n"
            );
            assert!(ws.join("test_calc.py").exists(), "the base's file is back");
        }
    }
}
