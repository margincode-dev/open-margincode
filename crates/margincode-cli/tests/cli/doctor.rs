//! `av doctor`: whether this folder's agents get its project's notes, and the way out when not.

use super::*;

/// A project a signed-in person has at a daemon that wants a token, and their home.
fn connected() -> (Daemon, TempDir, TempDir, PathBuf) {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let home = TempDir::new().unwrap();
    let (dir, repo) = git_repo_named("shop");
    signed_in(home.path(), &d.url, &[&repo]);
    let add = ["repo", "add", "shop", repo.to_str().unwrap()];
    ok(av_signed(home.path(), &repo, &[], &add));
    (d, home, dir, repo)
}

/// Wires `agent` to `d` as `av login` does for a daemon that wants a token.
fn wire(d: &Daemon, home: &Path, repo: &Path, agent: &str) {
    let env = [
        ("AV_URL", d.url.as_str()),
        ("AV_TOKEN", FAKE_LOGIN_TOKEN),
        ("PATH", "/usr/bin:/bin"),
    ];
    let init = ["init", "--no-claude", "--no-seed", "--mine-history", "0"];
    let args = [&init[..], &["--for", agent]].concat();
    ok(av_signed(home, repo, &env, &args));
}

fn doctor(home: &Path, repo: &Path) -> Output {
    doctor_with(home, repo, &[])
}

fn doctor_with(home: &Path, repo: &Path, env: &[(&str, &str)]) -> Output {
    // no `claude` of this machine
    let env = [&[("PATH", "/usr/bin:/bin")], env].concat();
    let o = av_signed(home, repo, &env, &["doctor"]);
    let said = format!("{}{}", out(&o), err(&o));
    assert!(!said.contains(FAKE_LOGIN_TOKEN), "a key is shown: {said}");
    o
}

/// The line of `said` about `what`, with the repair under it when there is one.
fn about(said: &str, what: &str) -> String {
    let lines: Vec<&str> = said.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains(what))
        .unwrap_or_else(|| panic!("nothing about {what}: {said}"));
    let mut found = lines[at].to_owned();
    for l in lines[at + 1..].iter().take_while(|l| l.starts_with("    ")) {
        found += "\n";
        found += l;
    }
    found
}

#[test]
fn a_working_setup_is_all_ok_and_says_when_each_tool_last_got_notes() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "cursor");
    let record = [
        "record",
        "--kind",
        "note",
        "--summary",
        "prices are in cents",
    ];
    ok(av_signed(home.path(), &repo, &[], &record));

    let before = doctor(home.path(), &repo);
    let said = ok(before);
    let project = about(&said, "project shop");
    assert!(
        project.starts_with("ok") && project.contains("1 note"),
        "{said}"
    );
    let cursor = about(&said, "Cursor");
    assert!(cursor.starts_with("--"), "{said}");
    assert!(cursor.contains("no session"), "{said}");

    let start = serde_json::json!({"cursor_version": "2.1", "conversation_id": "c-1",
        "hook_event_name": "sessionStart", "workspace_roots": [repo]});
    let hook = signed_hook(home.path(), &repo, &[], "session-start", start);
    assert!(out(&hook).contains("prices are in cents"), "{}", out(&hook));

    let said = ok(doctor(home.path(), &repo));
    let cursor = about(&said, "Cursor");
    assert!(cursor.starts_with("ok"), "{said}");
    assert!(
        cursor.contains("last got notes less than a minute ago"),
        "{said}"
    );
}

#[test]
fn a_codex_start_which_does_not_name_itself_counts_as_codex() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "codex");
    let said = ok(doctor(home.path(), &repo));
    let codex = about(&said, "Codex");
    assert!(
        codex.starts_with("--") && codex.contains("/hooks"),
        "{said}"
    );

    let start = serde_json::json!({"session_id": "x-1", "hook_event_name": "SessionStart",
        "source": "startup", "model": "gpt-5", "cwd": repo});
    signed_hook(home.path(), &repo, &[], "session-start", start);
    let said = ok(doctor(home.path(), &repo));
    assert!(about(&said, "Codex").contains("last got notes"), "{said}");
}

/// Hermes gets av from its own plugin, which `av init` neither writes nor names.
#[test]
fn hermes_with_its_plugin_is_an_agent_that_is_connected() {
    let (_d, home, _dir, repo) = connected();
    let none = "no agent on this computer is connected";
    std::fs::create_dir_all(home.path().join(".hermes/plugins")).unwrap();
    let said = out(&doctor(home.path(), &repo));
    assert!(said.contains(none), "{said}");
    let hermes = about(&said, "Hermes Agent");
    assert!(
        hermes.starts_with("--") && hermes.contains("hermes plugins install"),
        "{said}"
    );

    let plugin = home.path().join(".hermes/plugins/margincode");
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(plugin.join("plugin.yaml"), "name: margincode\n").unwrap();
    let said = ok(doctor(home.path(), &repo));
    assert!(!said.contains(none), "{said}");
    let hermes = about(&said, "Hermes Agent");
    assert!(
        hermes.starts_with("--") && hermes.contains("hermes plugins enable margincode"),
        "{said}"
    );

    let start = serde_json::json!({"session_id": "h-1", "source": "startup", "cwd": repo});
    let env = [("AV_HOOK_TOOL", "hermes")];
    signed_hook(home.path(), &repo, &env, "session-start", start);
    let said = ok(doctor(home.path(), &repo));
    let hermes = about(&said, "Hermes Agent");
    assert!(
        hermes.starts_with("ok") && hermes.contains("last got notes"),
        "{said}"
    );
}

/// What `av login` wrote for Codex up to 0.0.14: a login sets no `AV_TOKEN`.
#[test]
fn an_entry_which_reads_its_key_from_av_token_is_written_again_by_a_login() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "codex");
    let file = home.path().join(".codex/config.toml");
    let entry = format!(
        "[mcp_servers.av]\nurl = \"{}/mcp\"\nbearer_token_env_var = \"AV_TOKEN\"\n",
        d.url
    );
    std::fs::write(&file, entry).unwrap();

    let o = doctor(home.path(), &repo);
    assert!(!o.status.success(), "{}", out(&o));
    let codex = about(&out(&o), "Codex");
    assert!(codex.contains("AV_TOKEN, which is not set"), "{codex}");
    let repair = format!("av login {FAKE_ISSUER} --for codex");
    assert!(codex.contains(&repair), "{codex}");

    let key = [("AV_TOKEN", FAKE_LOGIN_TOKEN)];
    ok(doctor_with(home.path(), &repo, &key));
}

#[test]
fn no_daemon_on_this_computer_says_av_up_and_fails() {
    let home = TempDir::new().unwrap();
    let repo = git_repo();
    let url = refused_url();
    let o = av_signed(home.path(), repo.path(), &[("AV_URL", &url)], &["doctor"]);
    assert!(!o.status.success(), "{}", out(&o));
    let line = about(&out(&o), "not running");
    assert!(line.starts_with("!!") && line.contains("av up"), "{line}");
}

#[test]
fn a_refused_login_says_to_sign_in_again() {
    let home = TempDir::new().unwrap();
    let repo = git_repo();
    let d = start_daemon_with(Some("another-token"));
    signed_in(home.path(), &d.url, &[repo.path()]);
    let o = doctor(home.path(), repo.path());
    assert!(!o.status.success(), "{}", out(&o));
    let line = about(&out(&o), "refused");
    assert!(line.starts_with("!!"), "{line}");
    assert!(line.contains(&format!("av login {FAKE_ISSUER}")), "{line}");
}

#[test]
fn a_folder_the_daemon_has_no_project_of_says_how_to_add_it() {
    let (_d, home, _dir, _repo) = connected();
    let (_other, repo) = git_repo_named("pantry");
    signed_in(home.path(), &_d.url, &[&repo]);
    let o = doctor(home.path(), &repo);
    assert!(!o.status.success(), "{}", out(&o));
    let line = about(&out(&o), "no project named pantry");
    assert!(line.starts_with("!!") && line.contains("av send"), "{line}");
    assert!(line.contains("--name"), "{line}");

    let nowhere = TempDir::new().unwrap();
    let o = doctor(home.path(), nowhere.path());
    assert!(!o.status.success(), "{}", out(&o));
    assert!(about(&out(&o), "git").starts_with("!!"), "{}", out(&o));
}

/// A package manager moves `av` with every new Node.js: the hooks then find nothing, silently.
#[cfg(unix)]
#[test]
fn hooks_that_look_for_av_where_it_no_longer_is_are_named() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "codex");
    let file = home.path().join(".codex/hooks.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let at = Path::new(env!("CARGO_BIN_EXE_av")).parent().unwrap();
    let moved = text.replace(at.to_str().unwrap(), "/gone/v20/bin");
    assert_ne!(moved, text, "{text}");
    std::fs::write(&file, moved).unwrap();

    let o = doctor(home.path(), &repo);
    assert!(!o.status.success(), "{}", out(&o));
    let line = about(&out(&o), "Codex");
    assert!(
        line.starts_with("!!") && line.contains("/gone/v20/bin"),
        "{line}"
    );
    let repair = format!("av login {FAKE_ISSUER} --for codex");
    assert!(line.contains(&repair), "{line}");
}

#[test]
fn an_entry_for_another_address_or_with_an_old_key_is_named() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "cursor");
    let file = home.path().join(".cursor/mcp.json");
    let wired = std::fs::read_to_string(&file).unwrap();

    std::fs::write(&file, wired.replace(FAKE_LOGIN_TOKEN, "an-older-key")).unwrap();
    let o = doctor(home.path(), &repo);
    assert!(!o.status.success(), "{}", out(&o));
    let line = about(&out(&o), "Cursor");
    assert!(line.starts_with("!!") && line.contains("old key"), "{line}");
    assert!(!line.contains("an-older-key"), "{line}");

    std::fs::write(&file, wired.replace(&d.url, "http://127.0.0.1:7")).unwrap();
    let line = about(&out(&doctor(home.path(), &repo)), "Cursor");
    assert!(line.contains("http://127.0.0.1:7/mcp"), "{line}");
}

#[test]
fn half_a_setup_a_tool_never_connected_and_a_config_it_cannot_read_are_told_apart() {
    let (d, home, _dir, repo) = connected();
    for agent in ["cursor", "antigravity", "gemini"] {
        wire(&d, home.path(), &repo, agent);
    }
    std::fs::remove_file(home.path().join(".cursor/hooks.json")).unwrap();
    std::fs::write(home.path().join(".gemini/config/mcp_config.json"), "{ nope").unwrap();
    std::fs::create_dir_all(home.path().join(".grok")).unwrap();
    // as an av before 0.0.18 left it: the av tools and no hooks
    let gemini = home.path().join(".gemini/settings.json");
    let mut settings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&gemini).unwrap()).unwrap();
    settings.as_object_mut().unwrap().remove("hooks").unwrap();
    std::fs::write(&gemini, settings.to_string()).unwrap();

    let o = doctor(home.path(), &repo);
    assert!(!o.status.success(), "{}", out(&o));
    let said = out(&o);
    let cursor = about(&said, "Cursor");
    assert!(
        cursor.starts_with("!!") && cursor.contains("hooks"),
        "{said}"
    );
    let antigravity = about(&said, "Antigravity");
    assert!(antigravity.contains("mcp_config.json"), "{said}");
    let gemini = about(&said, "Gemini CLI");
    assert!(
        gemini.starts_with("!!") && gemini.contains("hooks"),
        "{said}"
    );
    let grok = about(&said, "Grok Build");
    assert!(
        grok.starts_with("--") && grok.contains("--for grok"),
        "{said}"
    );
    assert!(
        !said.contains("OpenCode"),
        "it is not on this computer: {said}"
    );
    assert!(err(&o).contains("to repair"), "{}", err(&o));
}

/// Right after `av init`: the notes it made count, and a tool nobody has is no fault.
#[test]
fn a_new_project_counts_its_imported_notes_and_is_quiet_about_tools_that_are_not_here() {
    let d = start_daemon_with(None);
    let home = TempDir::new().unwrap();
    let (_dir, repo) = git_repo_named("shop");
    std::fs::write(
        repo.join("CLAUDE.md"),
        "# Shop\n\n## Prices\n\nPrices are kept in cents, never in floats.\n",
    )
    .unwrap();
    git(&repo, &["add", "-A"]);
    let why = "Keep prices in cents\n\nFloats lost a cent in one order of a hundred.";
    git(&repo, &["commit", "-q", "-m", why]);
    let env = [("AV_URL", d.url.as_str()), ("PATH", "/usr/bin:/bin")];
    ok(av_signed(home.path(), &repo, &env, &["init"]));
    assert!(home.path().join(".claude/settings.json").exists());

    let said = ok(doctor_with(home.path(), &repo, &env[..1]));
    let project = about(&said, "project shop");
    assert!(
        project.contains("2 notes (1 from git history)"),
        "{project}"
    );
    assert!(!said.contains("Grok"), "nobody has it here: {said}");
    let claude = about(&said, "Claude Code");
    assert!(
        claude.starts_with("--") && claude.contains("not on this computer"),
        "{said}"
    );

    // once it is here, half a set-up is a fault again
    std::fs::write(home.path().join(".claude.json"), "{}").unwrap();
    std::fs::create_dir_all(home.path().join(".grok")).unwrap();
    let o = doctor_with(home.path(), &repo, &env[..1]);
    assert!(!o.status.success(), "{}", out(&o));
    for tool in ["Claude Code", "Grok Build"] {
        let line = about(&out(&o), tool);
        assert!(line.starts_with("!!") && line.contains("tools"), "{line}");
    }
}

/// The hooks sign in by themselves, so notes arrive while the tool's own av tools are refused.
#[test]
fn a_session_says_once_a_day_that_the_tools_key_was_refused() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "cursor");
    let said = |conversation: &str, env: &[(&str, &str)]| {
        let start = serde_json::json!({"cursor_version": "2.1", "conversation_id": conversation,
            "hook_event_name": "sessionStart", "workspace_roots": [repo]});
        let o = signed_hook(home.path(), &repo, env, "session-start", start);
        assert!(out(&o).contains("Memory"), "{}", out(&o));
        let said = out(&o);
        assert!(!said.contains("an-older-key"), "a key is shown: {said}");
        said
    };
    assert!(!said("c-1", &[]).contains("refused"), "all is well");

    let file = home.path().join(".cursor/mcp.json");
    let wired = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, wired.replace(FAKE_LOGIN_TOKEN, "an-older-key")).unwrap();
    assert!(!said("c-2", &[("AV_AGENT", "runner-1")]).contains("refused"));
    let told = said("c-3", &[]);
    let told = told.lines().find(|l| l.contains("refused")).unwrap();
    assert!(told.contains("Cursor Agent's key was refused"), "{told}");
    let repair = format!("av login {FAKE_ISSUER} --for cursor");
    assert!(told.contains(&repair), "{told}");
    assert!(!said("c-4", &[]).contains("refused"), "once a day");
}

/// Another key that works is asked about once a day, not at every start.
#[test]
fn a_key_that_was_taken_is_not_asked_about_again_that_day() {
    let (d, home, _dir, repo) = connected();
    wire(&d, home.path(), &repo, "cursor");
    let said = |conversation: &str| {
        let start = serde_json::json!({"cursor_version": "2.1", "conversation_id": conversation,
            "hook_event_name": "sessionStart", "workspace_roots": [repo]});
        let said = out(&signed_hook(
            home.path(),
            &repo,
            &[],
            "session-start",
            start,
        ));
        assert!(said.contains("Memory"), "{said}");
        said
    };
    let file = home.path().join(".cursor/mcp.json");
    let wired = std::fs::read_to_string(&file).unwrap();
    // HTTP drops the space at the end: another key to av, the same one to the daemon
    let spaced = wired.replace(FAKE_LOGIN_TOKEN, &format!("{FAKE_LOGIN_TOKEN} "));
    std::fs::write(&file, spaced).unwrap();
    assert!(!said("c-1").contains("refused"));

    // with a refused key in its place, a new question would be heard
    std::fs::write(&file, wired.replace(FAKE_LOGIN_TOKEN, "an-older-key")).unwrap();
    assert!(!said("c-2").contains("refused"), "asked twice in a day");
    std::fs::remove_file(home.path().join("av/key-asked.json")).unwrap();
    assert!(said("c-3").contains("refused"));
}

#[test]
fn claude_code_shows_its_person_the_refused_key() {
    let (d, home, _dir, repo) = connected();
    let claude = |key: &str| {
        let av = serde_json::json!({"type": "http", "url": format!("{}/mcp", d.url),
            "headers": {"Authorization": key}});
        serde_json::json!({"mcpServers": {"av": av}})
    };
    let file = home.path().join(".claude.json");
    let env = [("CLAUDE_PROJECT_DIR", repo.to_str().unwrap())];
    let start = |session: &str| {
        let mut input = claude_start(&repo);
        input["session_id"] = session.into();
        out(&signed_hook(
            home.path(),
            &repo,
            &env,
            "session-start",
            input,
        ))
    };
    let key = format!("Bearer {FAKE_LOGIN_TOKEN}");
    std::fs::write(&file, claude(&key).to_string()).unwrap();
    assert!(!start("cc-1").contains("refused"));

    // the project's own entry is the one Claude Code uses
    std::fs::write(&file, claude("Bearer an-older-key").to_string()).unwrap();
    std::fs::write(repo.join(".mcp.json"), claude(&key).to_string()).unwrap();
    assert!(!start("cc-2").contains("refused"));
    std::fs::remove_file(repo.join(".mcp.json")).unwrap();

    let said: serde_json::Value = serde_json::from_str(&start("cc-3")).unwrap();
    let person = said["systemMessage"].as_str().unwrap();
    assert!(
        person.contains("Claude Code's key was refused") && person.contains("--for claude"),
        "{said}"
    );
    let agent = &said["hookSpecificOutput"]["additionalContext"];
    assert!(agent.as_str().unwrap().contains("av record"), "{said}");
}
