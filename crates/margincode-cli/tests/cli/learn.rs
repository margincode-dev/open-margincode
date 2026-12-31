//! The `learn` skill's reader of old Claude Code conversations
//! (`integrations/claude-code/plugin/skills/learn/conversations.py`), on made-up ones.

use super::*;
use serde_json::{Value, json};

struct Past {
    dir: TempDir,
}

/// `None` after a `SKIPPED` line when there is no Python to run the script.
fn past_or_skip(test: &str) -> Option<Past> {
    let runs = Command::new("python3")
        .args(["-c", "import sys; sys.exit(sys.version_info < (3, 9))"])
        .status()
        .is_ok_and(|s| s.success());
    if !runs {
        use std::io::Write as _;
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED {test}: no python3 3.9 or later on PATH, so the learn skill's script was NOT tested"
        );
        return None;
    }
    let past = Past {
        dir: TempDir::new().unwrap(),
    };
    git_init(&past.project());
    Some(past)
}

fn git_init(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let git = Command::new("git").args(["init", "-q"]).arg(dir).status();
    assert!(git.unwrap().success());
}

fn person(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

fn agent(text: &str) -> Value {
    json!({"type": "assistant", "message": {"role": "assistant",
        "content": [{"type": "text", "text": text}]}})
}

fn tool_result(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user",
        "content": [{"type": "tool_result", "tool_use_id": "t1", "content": text}]}})
}

fn with(mut line: Value, key: &str, value: Value) -> Value {
    line[key] = value;
    line
}

impl Past {
    fn project(&self) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join("shop")
    }

    /// One conversation of `day` December, held in `cwd`, as Claude Code keeps it.
    fn conversation(&self, cwd: &Path, id: &str, day: u32, lines: &[Value]) -> PathBuf {
        let slug: String = cwd
            .to_str()
            .unwrap()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let folder = self.dir.path().join("claude/projects").join(slug);
        std::fs::create_dir_all(&folder).unwrap();
        let mut text = String::new();
        for (i, line) in lines.iter().enumerate() {
            let mut line = line.clone();
            line["cwd"] = json!(cwd);
            line["timestamp"] = json!(format!(
                "2026-12-{day:02}T10:{:02}:{:02}.000Z",
                i / 60,
                i % 60
            ));
            text += &format!("{line}\n");
        }
        let file = folder.join(format!("{id}.jsonl"));
        std::fs::write(&file, text).unwrap();
        file
    }

    fn read(&self, args: &[&str]) -> String {
        let o = self.run(&self.project(), args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        out(&o)
    }

    fn run(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        let script =
            repo_root().join("integrations/claude-code/plugin/skills/learn/conversations.py");
        Command::new("python3")
            .arg("-I")
            .arg(script)
            .args(args)
            .current_dir(dir)
            .env("CLAUDE_CONFIG_DIR", self.dir.path().join("claude"))
            .env("CLAUDE_CODE_SESSION_ID", "now")
            .output()
            .unwrap()
    }
}

#[test]
fn learn_counts_first_and_prints_no_words_of_a_conversation() {
    let Some(past) = past_or_skip("learn_counts_first") else {
        return;
    };
    let shop = past.project();
    past.conversation(
        &shop,
        "a",
        3,
        &[person("add a cart"), agent("Added the cart.")],
    );
    past.conversation(&shop, "b", 9, &[person("no, use pnpm here")]);
    let count = past.read(&[]);
    assert!(count.contains("2 conversations"), "{count}");
    assert!(count.contains("2026-12-03 to 2026-12-09"), "{count}");
    assert!(count.contains("tokens"), "{count}");
    assert!(
        !count.contains("pnpm") && !count.contains("cart"),
        "{count}"
    );
}

#[test]
fn learn_reads_what_was_said_and_not_what_tools_printed() {
    let Some(past) = past_or_skip("learn_reads_what_was_said") else {
        return;
    };
    past.conversation(
        &past.project(),
        "a",
        3,
        &[
            person("add a cart"),
            agent("Looking around first."),
            tool_result("TOOL OUTPUT"),
            agent("I added it with npm."),
            person("<system-reminder>REMINDER</system-reminder>no, use pnpm here"),
            tool_result(
                "The user doesn't want to proceed with this tool use. To tell you how to proceed, \
                 the user said:\nkeep the old column",
            ),
            tool_result("a page: the user said:\nFROM A PAGE"),
            person("Stop hook feedback:\nHOOK"),
            tool_result("Your questions have been answered: \"Which store?\"=\"Postgres\""),
            with(person("META"), "isMeta", json!(true)),
            with(person("SUMMARY"), "isCompactSummary", json!(true)),
            with(person("SUBAGENT"), "isSidechain", json!(true)),
            agent("Done: pnpm, and the old column stays."),
        ],
    );
    let page = past.read(&["--page", "1"]);
    for said in [
        "person: add a cart",
        "agent: I added it with npm.",
        "person: no, use pnpm here",
        "person: keep the old column",
        "\"Which store?\"=\"Postgres\"",
        "agent: Done: pnpm, and the old column stays.",
    ] {
        assert!(page.contains(said), "{said}: {page}");
    }
    for not in [
        "TOOL OUTPUT",
        "FROM A PAGE",
        "HOOK",
        "REMINDER",
        "META",
        "SUMMARY",
        "SUBAGENT",
        "Looking around",
    ] {
        assert!(!page.contains(not), "{not}: {page}");
    }
}

#[test]
fn learn_reads_this_project_only_and_not_the_conversation_it_runs_in() {
    let Some(past) = past_or_skip("learn_reads_this_project_only") else {
        return;
    };
    let shop = past.project();
    past.conversation(&shop, "a", 3, &[person("MINE")]);
    past.conversation(&shop.join("web"), "b", 4, &[person("SUBFOLDER")]);
    // Claude Code gives `shop-old` a folder that starts like the one of `shop/old`
    past.conversation(&shop.with_file_name("shop-old"), "c", 5, &[person("OTHER")]);
    past.conversation(&shop, "now", 6, &[person("CURRENT")]);
    git_init(&shop.join("lib"));
    past.conversation(&shop.join("lib"), "d", 7, &[person("NESTED")]);
    // begun in the folder above, then moved here
    let above = past.conversation(shop.parent().unwrap(), "e", 8, &[person("ABOVE")]);
    let moved = with(
        with(person("MOVED"), "cwd", json!(shop)),
        "timestamp",
        json!("2026-12-08"),
    );
    let text = std::fs::read_to_string(&above).unwrap();
    std::fs::write(&above, format!("{text}{moved}\n")).unwrap();
    let page = past.read(&["--page", "1"]);
    assert!(
        page.contains("MINE") && page.contains("SUBFOLDER"),
        "{page}"
    );
    assert!(page.contains("MOVED"), "{page}");
    for not in ["OTHER", "CURRENT", "NESTED", "ABOVE"] {
        assert!(!page.contains(not), "{not}: {page}");
    }

    let outside = past.run(shop.parent().unwrap(), &["--page", "1"]);
    assert!(!outside.status.success() && outside.stdout.is_empty());
}

#[test]
fn learn_takes_out_keys_passwords_addresses_and_private_text() {
    let Some(past) = past_or_skip("learn_takes_out_keys") else {
        return;
    };
    let key = format!("sk-ant-{}", "aB3dE6gH9jK2mN5pQ8sT1vW4");
    let block = format!(
        "-----BEGIN {0}-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASC\n-----END {0}-----",
        "PRIVATE KEY"
    );
    let aws = format!("wJalrXUtnFEMI/K7MDENG/{}", "bPxRfiCYzzzzzzzKEY");
    let slack = format!("https://hooks.slack.com/{}/T000/B000/abcdefgh", "services");
    let gone = [
        aws.as_str(),
        "T000",
        "9f8e7d6c5b4a39281706f5e4d3c2b1a0",
        "0b0e7c1e-5a57-4c1b-9d0e-3f4a5b6c7d8e",
        "correcthorsebattery",
        "w0rd",
        key.as_str(),
        "hunter2hunter2",
        "tr0ub4dor",
        "correct-horse",
        "s3cr3tpw",
        "ann@example.com",
        "MIIEvQIBADANBgkqhkiG9w0BAQEFAASC",
        "Zx81Qw7RtY3uIo9PaSdF5gHjK2lM4nBv",
        "SALARIES",
    ];
    past.conversation(
        &past.project(),
        "a",
        3,
        &[
            person(&format!("use {key} and DB_PASSWORD=hunter2hunter2")),
            person("the password is tr0ub4dor, and \"api_key\": \"correct-horse\""),
            person("postgres://app:s3cr3tpw@db/shop, ask ann@example.com"),
            person(&format!("{block} Zx81Qw7RtY3uIo9PaSdF5gHjK2lM4nBv")),
            person(&format!("aws {aws} and {slack}")),
            person(
                "Bearer 9f8e7d6c5b4a39281706f5e4d3c2b1a0 for 0b0e7c1e-5a57-4c1b-9d0e-3f4a5b6c7d8e",
            ),
            person("the db password is correcthorsebattery, postgres://app:p@ss/w0rd@db/shop"),
            person(
                "the password is hashed with argon2 in src/Components/Page2/UserProfile/index.ts",
            ),
            person("<private>SALARIES</private> keep token refresh in src/auth.ts"),
        ],
    );
    let page = past.read(&["--page", "1"]);
    for secret in gone {
        assert!(!page.contains(secret), "{secret}: {page}");
    }
    assert!(page.contains("keep token refresh in src/auth.ts"), "{page}");
    assert!(
        page.contains("hashed with argon2 in src/Components/Page2/UserProfile/index.ts"),
        "{page}"
    );
}

#[test]
fn learn_stays_within_its_limit_and_says_what_it_left_out() {
    let Some(past) = past_or_skip("learn_stays_within_its_limit") else {
        return;
    };
    let long: Vec<Value> = (0..200)
        .map(|i| person(&format!("LONG{i} {}", "word ".repeat(300))))
        .collect();
    past.conversation(&past.project(), "z", 20, &long);
    for day in 1..=12 {
        let id = format!("s{day}");
        past.conversation(
            &past.project(),
            &id,
            day,
            &[person(&format!("SHORT{day}."))],
        );
    }
    let count = past.read(&[]);
    assert!(count.contains("13 conversations"), "{count}");
    assert!(count.contains("newest 10"), "{count}");
    assert!(count.contains("Left out of these: "), "{count}");

    let pages: usize = count
        .split(" page")
        .next()
        .and_then(|s| s.rsplit(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no number of pages: {count}"));
    let all: Vec<String> = (1..=pages)
        .map(|n| past.read(&["--page", &n.to_string()]))
        .collect();
    // Claude Code cuts a command's output at 30,000 characters
    assert!(all.iter().all(|p| p.chars().count() < 30_000));
    let all = all.concat();
    assert!(all.chars().count() < 66_000, "{}", all.chars().count());
    // one long conversation does not crowd out the others, and its end is what is kept
    assert!(all.contains("SHORT12.") && all.contains("SHORT4."), "{all}");
    assert!(!all.contains("SHORT3."), "only the newest 10");
    assert!(all.contains("LONG199 ") && !all.contains("LONG0 "));

    let more = past.read(&["--conversations", "13", "--characters", "400000"]);
    assert!(more.contains("newest 13"), "{more}");
}

#[test]
fn learn_is_not_held_up_by_a_blob_and_counts_other_scripts_in_full() {
    let Some(past) = past_or_skip("learn_is_not_held_up") else {
        return;
    };
    let blobs = ["ab-".repeat(100_000), "aB3".repeat(100_000)];
    past.conversation(&past.project(), "a", 3, &blobs.map(|b| person(&b)));
    let start = std::time::Instant::now();
    past.read(&[]);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());

    let words: Vec<Value> = (0..9)
        .map(|i| person(&"\u{8a9e}".repeat(990 + i)))
        .collect();
    past.conversation(&past.project(), "b", 4, &words);
    let count = past.read(&[]);
    assert!(count.contains("about 9,"), "{count}");
}

#[test]
fn learn_says_so_when_there_is_nothing_to_read() {
    let Some(past) = past_or_skip("learn_says_so") else {
        return;
    };
    let none = past.read(&[]);
    assert!(none.contains("No old conversations"), "{none}");
}
