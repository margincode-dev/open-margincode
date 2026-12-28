//! `POST /v1/repos/{name}/seed` (`seed.rs`): the agent rule files on main become unchecked
//! drafts, one per markdown section, on one merged task per repo.

use crate::common::*;
use margincode_core::IntentStore as _;

const CLAUDE_MD: &str = "# Demo\n\nA greeter for the demo.\n\n## Commands\n\nRun `pytest` at the \
root. The greeter is `app/greeter.py`; app/util.py formats names.\n\n## Style\n\nKeep functions \
short.\n\n```sh\n# not a heading\n```\n";

fn commit_files(e: &Env, files: &[(&str, &str)]) {
    for (path, text) in files {
        let p = e.src_path.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    git(&e.src_path, &["add", "-A"]);
    git(&e.src_path, &["commit", "-qm", "Rule files for agents"]);
}

async fn advance(e: &Env) {
    let src = e.src_path.to_str().unwrap();
    let (status, body) = call(
        &e.app,
        "POST",
        "/v1/repos/demo/trunk/advance",
        Some(json!({"remote": src})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

async fn seed(e: &Env, body: Value) -> Value {
    let (status, r) = call(&e.app, "POST", "/v1/repos/demo/seed", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    r
}

async fn seeded(e: &Env) -> Vec<margincode_core::Record> {
    let t = e.store.task_by_slug("demo", "rule-files").await.unwrap();
    assert_eq!(t.owner_agent, "rules");
    assert_eq!(t.title, "Rule files");
    assert_eq!(t.status, margincode_core::TaskStatus::Merged, "never open");
    e.store.task_records(t.id).await.unwrap()
}

fn find<'a>(recs: &'a [margincode_core::Record], summary: &str) -> &'a margincode_core::Record {
    let live: Vec<_> = recs
        .iter()
        .filter(|r| r.summary == summary && r.superseded_by.is_none())
        .collect();
    assert_eq!(live.len(), 1, "{summary}: {recs:#?}");
    live[0]
}

fn paths(r: &margincode_core::Record) -> Vec<&str> {
    r.anchors.iter().map(|a| a.path.as_str()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn sections_become_drafts_anchored_to_the_paths_they_name_and_once_only() {
    let e = env().await;
    commit_files(&e, &[("CLAUDE.md", CLAUDE_MD)]);
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(r["files"], json!(["CLAUDE.md"]), "{r}");
    assert_eq!(r["notes"], 3, "{r}");
    assert_eq!(r["already"], 0, "{r}");
    assert_eq!(r["refused"], json!([]), "{r}");
    assert_eq!(r["skipped"], json!([]), "{r}");
    assert_eq!(r["task"], "demo/rule-files", "{r}");
    assert_eq!(r["mined"], Value::Null, "no mining asked: {r}");

    let recs = seeded(&e).await;
    assert_eq!(recs.len(), 3);
    for rec in &recs {
        assert_eq!(rec.kind, margincode_core::RecordKind::Note);
        assert!(rec.draft, "{rec:?}");
        assert_eq!(rec.author_agent, "rules");
        assert_eq!(rec.source.as_deref(), Some("import:rule-files"));
    }
    let commands = find(&recs, "Commands (CLAUDE.md)");
    assert_eq!(paths(commands), vec!["app/greeter.py", "app/util.py"]);
    assert!(
        commands.body.starts_with("Run `pytest` at the root."),
        "{}",
        commands.body
    );
    let last = commands.body.lines().last().unwrap();
    let hash = last
        .strip_prefix("rule file CLAUDE.md#commands, ")
        .unwrap_or_else(|| panic!("{last}"));
    assert_eq!(hash.len(), 12, "{last}");
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "{last}");
    let top = find(&recs, "Demo (CLAUDE.md)");
    assert_eq!(paths(top), vec!["CLAUDE.md"], "no path named: the file");
    let style = find(&recs, "Style (CLAUDE.md)");
    assert!(
        style.body.contains("# not a heading"),
        "a fence is not split: {}",
        style.body
    );

    let again = seed(&e, json!({})).await;
    assert_eq!(again["notes"], 0, "{again}");
    assert_eq!(again["already"], 3, "{again}");
    assert_eq!(seeded(&e).await.len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edited_section_adds_one_note_beside_the_old() {
    let e = env().await;
    commit_files(&e, &[("CLAUDE.md", CLAUDE_MD)]);
    advance(&e).await;
    seed(&e, json!({})).await;
    let old = find(&seeded(&e).await, "Style (CLAUDE.md)").id;
    commit_files(
        &e,
        &[(
            "CLAUDE.md",
            &CLAUDE_MD.replace("Keep functions short.", "Keep functions under 40 lines."),
        )],
    );
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(r["notes"], 1, "{r}");
    assert_eq!(r["already"], 2, "{r}");
    let recs = seeded(&e).await;
    assert_eq!(recs.len(), 4);
    let styles: Vec<_> = recs
        .iter()
        .filter(|r| r.summary == "Style (CLAUDE.md)")
        .collect();
    assert_eq!(styles.len(), 2, "a draft supersedes nothing: {styles:#?}");
    let new = styles.iter().find(|r| r.id != old).unwrap();
    assert!(new.body.contains("under 40 lines"), "{}", new.body);
    assert!(new.draft);
    assert_eq!(
        seed(&e, json!({})).await["notes"],
        0,
        "seeding again adds nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_section_with_a_key_is_refused_and_private_text_is_stripped() {
    let e = env().await;
    let fake_key = format!("{}_{}", "ghp", "aB3".repeat(12));
    let agents = format!(
        "## Deploy\n\nPush with the token {fake_key}.\n\n## Clients\n\nThe greeter \
         <private>was written for Initech</private> keeps names as given.\n\n## Token \
         {fake_key}\n\nRotate it monthly.\n"
    );
    commit_files(&e, &[("AGENTS.md", &agents)]);
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(r["notes"], 1, "{r}");
    let refused = r["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 2, "{r}");
    assert_eq!(refused[0]["section"], "AGENTS.md#deploy", "{r}");
    assert_eq!(refused[1]["section"], "AGENTS.md, section 3", "{r}");
    assert!(
        !r.to_string()
            .to_lowercase()
            .contains(&"aB3".repeat(12).to_lowercase()),
        "a key in a heading is not echoed, even lowercased: {r}"
    );
    assert!(
        refused[0]["reason"]
            .as_str()
            .unwrap()
            .contains("looks like it holds"),
        "{r}"
    );
    assert!(!r.to_string().contains(&fake_key), "{r}");
    let recs = seeded(&e).await;
    assert_eq!(recs.len(), 1);
    let clients = find(&recs, "Clients (AGENTS.md)");
    assert!(!clients.body.contains("Initech"), "{}", clients.body);
    assert!(
        clients.body.contains("keeps names as given"),
        "{}",
        clients.body
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nested_files_mdc_globs_a_file_with_no_headings_and_a_huge_file() {
    let e = env().await;
    let huge = "word ".repeat(60_000);
    commit_files(
        &e,
        &[
            ("app/AGENTS.md", "## Greeter\n\nNames keep their case.\n"),
            (
                ".cursor/rules/python.mdc",
                "---\ndescription: Python rules\nglobs: app/*.py\nalwaysApply: false\n---\n\nUse \
                 four spaces.\n",
            ),
            (
                "GEMINI.md",
                "Answer briefly.\nPrefer the standard library.\n",
            ),
            (".windsurfrules", &huge),
            ("docs/notes.md", "## Not a rule file\n\nIgnored.\n"),
        ],
    );
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(
        r["files"],
        json!(["GEMINI.md", "app/AGENTS.md", ".cursor/rules/python.mdc"]),
        "{r}"
    );
    assert_eq!(r["notes"], 3, "{r}");
    let skipped = r["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1, "{r}");
    assert_eq!(skipped[0]["path"], ".windsurfrules", "{r}");
    assert!(
        skipped[0]["reason"].as_str().unwrap().contains("KiB"),
        "{r}"
    );
    let recs = seeded(&e).await;
    let nested = find(&recs, "Greeter (app/AGENTS.md)");
    assert_eq!(paths(nested), vec!["app/AGENTS.md"]);
    let mdc = find(&recs, ".cursor/rules/python.mdc");
    assert_eq!(paths(mdc), vec!["app/greeter.py", "app/util.py"], "globs");
    assert!(mdc.body.starts_with("Use four spaces."), "{}", mdc.body);
    assert!(!mdc.body.contains("alwaysApply"), "{}", mdc.body);
    let gemini = find(&recs, "GEMINI.md");
    assert!(gemini.body.contains("Prefer the standard library."));
    assert!(
        gemini
            .body
            .lines()
            .last()
            .unwrap()
            .starts_with("rule file GEMINI.md#intro, "),
        "{}",
        gemini.body
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn mine_also_mines_git_history_and_an_unknown_repo_is_404() {
    let e = env().await;
    std::fs::write(
        e.src_path.join("app/util.py"),
        "def format_name(n):\n    return n.strip().title()\n",
    )
    .unwrap();
    git(
        &e.src_path,
        &[
            "commit",
            "-qam",
            "Trim names before title-casing them\n\nUsers paste names with trailing spaces.",
        ],
    );
    advance(&e).await;
    let r = seed(&e, json!({"mine": 50})).await;
    assert_eq!(r["notes"], 0, "{r}");
    assert_eq!(r["mined"]["records"], 1, "{r}");
    assert_eq!(r["mined"]["task"], "demo/git-history", "{r}");
    let (status, body) = call(&e.app, "POST", "/v1/repos/nope/seed", Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

/// Each sign-in seeds (`av init`, `av login`, `av start`): the second person on a project does not
/// bring the next, older notes of its history.
#[tokio::test(flavor = "multi_thread")]
async fn seeding_again_reaches_no_further_back_into_the_history() {
    let e = env().await;
    for (body, why) in [
        (
            "a",
            "Trim names\n\nUsers paste names with spaces around them.",
        ),
        (
            "b",
            "Title-case names\n\nThe letters are sent out as they are.",
        ),
    ] {
        std::fs::write(e.src_path.join("app/util.py"), body).unwrap();
        git(&e.src_path, &["commit", "-qam", why]);
    }
    advance(&e).await;
    let first = seed(&e, json!({"mine": 1})).await;
    assert_eq!(first["mined"]["records"], 1, "{first}");
    let again = seed(&e, json!({"mine": 1})).await;
    assert_eq!(again["mined"]["records"], 0, "{again}");
    let more = seed(&e, json!({"mine": 2})).await;
    assert_eq!(more["mined"]["records"], 1, "{more}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_repos_memory_pack_shows_seeded_notes_unchecked_and_dreams_check_them() {
    let e = env().await;
    commit_files(&e, &[("CLAUDE.md", CLAUDE_MD)]);
    advance(&e).await;
    seed(&e, json!({})).await;
    let (status, pack) = call(
        &e.app,
        "GET",
        "/v1/repos/demo/context?budget=3000&session=s-seed",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{pack}");
    let md = pack["markdown"].as_str().unwrap();
    let line = md
        .lines()
        .find(|l| l.contains("Commands (CLAUDE.md)"))
        .unwrap_or_else(|| panic!("{md}"));
    assert!(line.contains("(draft, unchecked)"), "{md}");

    let (status, d) = call(
        &e.app,
        "POST",
        "/v1/repos/demo/dreams",
        Some(json!({"agent": "dreamer", "mode": "review"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{d}");
    let on_worklist: Vec<&str> = d["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["record"]["summary"].as_str())
        .collect();
    assert!(
        on_worklist.contains(&"Commands (CLAUDE.md)"),
        "{on_worklist:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn private_text_across_headings_and_in_headings_is_never_stored_or_echoed() {
    let e = env().await;
    let claude = "## Public\n\nKeep it short.\n\n<private>\n## Customer Initech\nInternal staging \
                  topology.\n</private>\n\n## Clients <private>Initech</private>\n\nKeep names as \
                  given.\n\n## <private>Secret Corp</private>\n\nSome text.\n";
    commit_files(&e, &[("CLAUDE.md", claude)]);
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(r["notes"], 2, "{r}");
    let refused = r["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 1, "{r}");
    assert_eq!(refused[0]["section"], "CLAUDE.md#private", "{r}");
    assert!(
        refused[0]["reason"].as_str().unwrap().contains("heading"),
        "{r}"
    );
    let recs = seeded(&e).await;
    let all = format!("{r} {recs:?}").to_lowercase();
    for private in [
        "initech",
        "staging",
        "topology",
        "secret corp",
        "secret-corp",
    ] {
        assert!(!all.contains(private), "{private}: {all}");
    }
    let public = find(&recs, "Public (CLAUDE.md)");
    assert!(public.body.starts_with("Keep it short."), "{}", public.body);
    let clients = find(&recs, "Clients [private] (CLAUDE.md)");
    assert!(
        clients
            .body
            .lines()
            .last()
            .unwrap()
            .starts_with("rule file CLAUDE.md#clients-private, "),
        "{}",
        clients.body
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_symlinked_rule_file_is_skipped_and_the_rest_is_seeded_and_mined() {
    let e = env().await;
    std::os::unix::fs::symlink("CLAUDE.md", e.src_path.join("AGENTS.md")).unwrap();
    commit_files(&e, &[("CLAUDE.md", CLAUDE_MD)]);
    advance(&e).await;
    let r = seed(&e, json!({"mine": 50})).await;
    assert_eq!(r["files"], json!(["CLAUDE.md"]), "{r}");
    assert_eq!(r["notes"], 3, "{r}");
    let skipped = r["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1, "{r}");
    assert_eq!(skipped[0]["path"], "AGENTS.md", "{r}");
    assert!(
        skipped[0]["reason"].as_str().unwrap().contains("symlink"),
        "{r}"
    );
    assert!(r["mined"].is_object(), "{r}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_mdc_with_crlf_and_brace_globs_is_anchored_by_its_globs() {
    let e = env().await;
    commit_files(
        &e,
        &[(
            ".cursor/rules/app.mdc",
            "---\r\ndescription: App\r\nglobs: \"app/{greeter,util}.py\"\r\n---\r\nKeep names.\r\n",
        )],
    );
    advance(&e).await;
    let r = seed(&e, json!({})).await;
    assert_eq!(r["notes"], 1, "{r}");
    let recs = seeded(&e).await;
    let mdc = find(&recs, ".cursor/rules/app.mdc");
    assert_eq!(paths(mdc), vec!["app/greeter.py", "app/util.py"], "globs");
    assert!(mdc.body.starts_with("Keep names."), "{}", mdc.body);
    assert!(!mdc.body.contains("description"), "{}", mdc.body);
}
