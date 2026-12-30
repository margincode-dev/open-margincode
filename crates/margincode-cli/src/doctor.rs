//! `av doctor`: whether the agents on this computer get the notes of this folder's project, one
//! line a check, with what repairs each failure. It reads the agents' configs and asks the daemon
//! for its projects; it changes nothing and shows no key.

use std::path::Path;
use std::time::Duration;

use clap::ValueEnum;
use serde_json::Value;

use crate::agents::{self, Agent, Undo};
use crate::client::{CliError, Client, Result, VERSION};
use crate::login::{self, Target};
use crate::{hook, local, start, taskfile, urlencode};

/// For all answers together: a workspace that was asleep takes some seconds to wake.
const ANSWER: Duration = Duration::from_secs(30);

enum Check {
    Fine(String),
    /// Nothing is broken; the second text is what to do next.
    Note(String, String),
    /// The second text is the repair.
    Broken(String, String),
}

pub fn run(target: &Target, caller: Option<String>, cwd: &Path) -> Result<()> {
    println!("av {VERSION} in {}", cwd.display());
    let client = Client::new(&target.url, target.token.clone(), caller).with_budget(ANSWER);
    let project = project(&client, target, cwd);
    let reached = matches!(project, Check::Fine(_));
    let mut checks = vec![project];
    let (connected, others): (Vec<_>, Vec<_>) = Agent::value_variants()
        .iter()
        .filter_map(|&agent| tool(agent, target, cwd, reached))
        .chain(hermes(&target.url))
        .partition(|(connected, _)| *connected);
    if connected.is_empty() {
        checks.push(Check::Broken(
            "no agent on this computer is connected, so none gets these notes".into(),
            connect(target, Agent::Claude),
        ));
    }
    checks.extend(connected.into_iter().chain(others).map(|(_, check)| check));
    let mut broken = 0;
    for check in checks {
        let (mark, what, next) = match check {
            Check::Fine(what) => ("ok", what, None),
            Check::Note(what, next) => ("--", what, Some(next)),
            Check::Broken(what, repair) => {
                broken += 1;
                ("!!", what, Some(repair))
            }
        };
        println!("{mark}  {what}");
        if let Some(next) = next {
            println!("    {next}");
        }
    }
    match broken {
        0 => Ok(()),
        1 => Err(CliError::Local("1 thing to repair, marked !!".into())),
        n => Err(CliError::Local(format!("{n} things to repair, marked !!"))),
    }
}

/// The daemon answers, takes the key, and has the project of this folder.
fn project(client: &Client, target: &Target, cwd: &Path) -> Check {
    let url = &target.url;
    let (found, name) = match (taskfile::find(cwd), local::checkout_root(cwd)) {
        (Some((_, file)), _) => {
            let task = client.get(&format!("/v1/tasks/{}", file.task), &[]);
            let repo = task.map(|t| t["task"]["repo"].as_str().map(str::to_owned));
            (repo, String::new())
        }
        (None, Some(root)) => {
            let repo = local::known_repo(client, cwd).map(|found| found.map(|(_, name)| name));
            (repo, local::project_name(url, root))
        }
        (None, None) => {
            return Check::Broken(
                "this folder is not in a git repository, so it has no project".into(),
                "Go to your project's folder (cd) and run `av doctor` there.".into(),
            );
        }
    };
    match found {
        Ok(Some(repo)) => {
            let notes = notes(client, &repo);
            let signed_in = target.stored.as_ref().map_or_else(String::new, |login| {
                let until = login.expires_at.get(..10).unwrap_or("it is revoked");
                format!(", signed in until {until}")
            });
            Check::Fine(format!("project {repo} at {url}: {notes}{signed_in}"))
        }
        Err(e) => no_answer(target, &e),
        Ok(None) => match (&target.stored, target.not_connected.first()) {
            (Some(login), _) => Check::Broken(
                format!("{url} has no project named {name}"),
                format!(
                    "Send it there with `av send`, or run `av login {} --name NAME` here with the \
                     name it has there.",
                    login.issuer
                ),
            ),
            (None, Some(issuer)) => not_connected(issuer),
            (None, None) => Check::Broken(
                format!("{url} does not have this project"),
                match local::local_port(url) {
                    Some(_) => "av init".into(),
                    None => "av send".into(),
                },
            ),
        },
    }
}

/// How many notes the project has. A daemon before 0.0.17 tells only those written outside a task.
fn notes(client: &Client, repo: &str) -> String {
    let route = format!("/v1/repos/{}/records", urlencode(repo));
    let Ok(said) = client.get(&route, &[]) else {
        return "its notes could not be counted".into();
    };
    let count = said["notes"].as_u64().or_else(|| said["records"].as_u64());
    let notes = match count {
        Some(1) => "1 note".to_owned(),
        Some(n) => format!("{n} notes"),
        None => return "its notes could not be counted".into(),
    };
    match said["from_git"].as_u64() {
        None | Some(0) => notes,
        Some(n) => format!("{notes} ({n} from git history)"),
    }
}

fn not_connected(issuer: &str) -> Check {
    Check::Broken(
        "this folder is not connected to the workspace you are signed in to".into(),
        format!("av login {issuer}"),
    )
}

fn no_answer(target: &Target, e: &CliError) -> Check {
    let url = &target.url;
    match (e, &target.stored, target.not_connected.first()) {
        (CliError::Api { status: 401, .. }, Some(login), _) => Check::Broken(
            format!("the login for {url} was refused (expired or revoked)"),
            format!("av login {}", login.issuer),
        ),
        (CliError::Api { status: 401, .. }, None, _) => Check::Broken(
            format!("{url} did not take the key in AV_TOKEN, or there is none"),
            "Set AV_TOKEN to the key av was started with there.".into(),
        ),
        (CliError::Unreachable { .. }, _, Some(issuer)) => not_connected(issuer),
        (CliError::Unreachable { .. }, ..) if local::local_port(url).is_some() => Check::Broken(
            format!("av is not running on this computer ({url})"),
            "av up".into(),
        ),
        (CliError::Unreachable { .. }, ..) => Check::Broken(
            format!("{url} does not answer"),
            "Check the connection, then run `av doctor` again.".into(),
        ),
        _ => Check::Broken(
            format!("{url} answered: {e}"),
            "Run `av doctor` again in a minute.".into(),
        ),
    }
}

/// `agent` as `--for` takes it.
fn value_name(agent: Agent) -> String {
    let value = agent.to_possible_value().expect("no agent is hidden");
    value.get_name().to_owned()
}

/// The command that wires `agent` to the address this folder uses.
fn connect(target: &Target, agent: Agent) -> String {
    let name = value_name(agent);
    match (&target.stored, target.not_connected.first()) {
        (Some(login), _) => format!("av login {} --for {name}", login.issuer),
        (None, Some(issuer)) => format!("av login {issuer} --for {name}"),
        (None, None) => format!("av init --for {name}"),
    }
}

/// For a starting session whose own hooks got their notes from `client`: `tool` (a name of
/// `hook::last_notes`) and the repair, when the av tools in its config are refused there;
/// `Some(None)` when their key was taken, `None` when nothing was asked or answered. It reads one
/// file, asks the daemon only about a key that is not `client`'s, and starts no process.
pub fn key_refused(
    client: &Client,
    tool: &str,
    dir: &Path,
) -> Option<Option<(&'static str, String)>> {
    let agent = match tool {
        "claude-code" => Agent::Claude,
        _ => Agent::from_str(tool, false).ok()?,
    };
    let home = local::home_dir()?;
    let config = match agent {
        Agent::Claude => home.join(".claude.json"),
        _ => agent.config_path(
            &home,
            local::env_path("CODEX_HOME"),
            local::env_path("XDG_CONFIG_HOME"),
        )?,
    };
    if agent == Agent::Claude && project_has_entry(&config, local::checkout_root(dir)?) {
        return None;
    }
    let entry = entry(agent, &config)?;
    if entry.url != format!("{}/mcp", client.base()) {
        return None;
    }
    let key = match entry.key {
        Some(key) if key.contains("AV_TOKEN") => std::env::var("AV_TOKEN").ok(),
        Some(key) => Some(key.strip_prefix("Bearer ")?.to_owned()),
        None => None,
    };
    if key.as_deref() == client.token() || client.token().is_none() {
        return None;
    }
    match client.with_token(key).get("/v1/repos", &[]) {
        Err(CliError::Api { status: 401, .. }) => {}
        Ok(_) => return Some(None),
        Err(_) => return None,
    }
    let target = Target {
        url: client.base().to_owned(),
        token: None,
        stored: login::stored(client.base()),
        not_connected: Vec::new(),
    };
    Some(Some((agent.name(), connect(&target, agent))))
}

/// Whether Claude Code has an `av` server for the project in `root` alone, which it uses instead of
/// the person's own.
fn project_has_entry(config: &Path, root: &Path) -> bool {
    let has = |servers: &Value| servers.get(agents::SERVER).is_some();
    let read = |file: &Path| agents::read_json_object(file).unwrap_or_default();
    has(&read(&root.join(".mcp.json"))["mcpServers"])
        || has(&read(config)["projects"][root.to_string_lossy().as_ref()]["mcpServers"])
}

/// `agent` on this computer, and whether anything of av's is in its config; `None` when neither.
/// `reached`: the address and key of this folder work, so an entry can be held against them.
fn tool(agent: Agent, target: &Target, cwd: &Path, reached: bool) -> Option<(bool, Check)> {
    let home = local::home_dir()?;
    let config = agent.config_path(
        &home,
        local::env_path("CODEX_HOME"),
        local::env_path("XDG_CONFIG_HOME"),
    )?;
    let name = agent.name();
    let repair = || connect(target, agent);
    let broken = |what: String| Some((true, Check::Broken(format!("{name}: {what}"), repair())));

    let mut steps = local::plan_uninstall(
        &home,
        local::env_path("CODEX_HOME"),
        local::env_path("XDG_CONFIG_HOME"),
        &[agent],
        None,
    );
    if let (Agent::Cursor, Some(root)) = (agent, local::checkout_root(cwd)) {
        steps.push(local::cursor_project_step(root));
    }
    let settings = home.join(".claude/settings.json");
    let plugin = agent == Agent::Claude
        && (local::claude_plugin_enabled(&settings)
            || local::checkout_root(cwd).is_some_and(|root| {
                local::claude_plugin_enabled(&root.join(".claude/settings.json"))
            }));
    // Grok reads Claude Code's hooks, so they say nothing about whether Grok is here
    let mut hooks = plugin
        || (agent == Agent::Grok
            && (config.parent().is_some_and(Path::is_dir) || start::find("grok").is_some())
            && local::claude_settings_have_ours(&settings));
    let mut gone = None;
    for step in &steps {
        match &step.undo {
            Err(e) => {
                let again = format!("Repair that file, then: {}", repair());
                return Some((true, Check::Broken(format!("{name}: {e}"), again)));
            }
            Ok(Undo::Unchanged) => {}
            Ok(_) if step.what == local::MCP_SERVER => {}
            Ok(_) if agent == Agent::Gemini && !local::has_hooks(&step.path) => {}
            Ok(_) => {
                hooks = true;
                gone = gone.or_else(|| av_gone(&step.path));
            }
        }
    }
    let entry = entry(
        agent,
        &if agent == Agent::Claude {
            home.join(".claude.json")
        } else {
            config.clone()
        },
    );
    if !hooks && entry.is_none() {
        let here = match agent {
            // Antigravity keeps its own config in the same folder
            Agent::Gemini => config.exists(),
            _ => config.parent().is_some_and(Path::is_dir),
        };
        let what = format!("{name}: on this computer, not connected");
        return here.then(|| (false, Check::Note(what, repair())));
    }
    // `av init` writes Claude Code's hooks whether it is here or not
    if agent == Agent::Claude
        && !plugin
        && entry.is_none()
        && !home.join(".claude.json").exists()
        && start::find("claude").is_none()
    {
        return Some((
            true,
            Check::Note(
                format!("{name}: not on this computer. Its hooks are ready for when it is"),
                format!("Once it is installed: {}", repair()),
            ),
        ));
    }
    if !hooks {
        return broken("its hooks are missing, so it starts without the notes".into());
    }
    if let Some(dir) = gone {
        return broken(format!(
            "its hooks look for av in {dir}, where it no longer is, so they do nothing"
        ));
    }
    match &entry {
        None if plugin || (agent == Agent::Claude && local::claude_has_server()) => {}
        None => return broken("its av tools are missing".into()),
        Some(entry) if reached => {
            let wanted = format!("{}/mcp", target.url.trim_end_matches('/'));
            if entry.url != wanted {
                return broken(format!(
                    "its av tools use {}, this folder uses {wanted}",
                    entry.url
                ));
            }
            match (&entry.key, &target.token) {
                (_, None) => {}
                (Some(key), _) if key.contains("AV_TOKEN") => {
                    if std::env::var_os("AV_TOKEN").is_none() {
                        return broken(
                            "its av tools read their key from AV_TOKEN, which is not set here, so \
                             they are refused"
                                .into(),
                        );
                    }
                }
                (key, Some(token)) if *key != Some(format!("Bearer {token}")) => {
                    return broken("its av tools hold an old key, so they are refused".into());
                }
                _ => {}
            }
        }
        Some(_) => {}
    }
    if agent == Agent::Grok && !local::grok_gets_brief(&home) {
        return broken("its hooks are an older av's, so it starts without the notes".into());
    }
    let tool = match agent {
        Agent::Claude => "claude-code".to_owned(),
        _ => value_name(agent),
    };
    let check = match hook::last_notes(&tool, &target.url) {
        Some(ago) => Check::Fine(format!("{name}: last got notes {}", said_ago(ago))),
        None => {
            let trust = match agent {
                Agent::Codex => " If Codex asks about hooks, trust av's (or type /hooks).",
                _ => "",
            };
            Check::Note(
                format!("{name}: connected, but no session has got notes yet"),
                format!("Start one in this folder, then run `av doctor` again.{trust}"),
            )
        }
    };
    Some((true, check))
}

/// Hermes Agent, whose plugin (`integrations/hermes`) brings its hooks and av tools: `hermes
/// plugins` puts it there, not `av init`.
fn hermes(url: &str) -> Option<(bool, Check)> {
    let home =
        local::env_path("HERMES_HOME").or_else(|| Some(local::home_dir()?.join(".hermes")))?;
    if home.join("plugins/margincode/plugin.yaml").exists() {
        let check = match hook::last_notes("hermes", url) {
            Some(ago) => Check::Fine(format!("Hermes Agent: last got notes {}", said_ago(ago))),
            None => Check::Note(
                "Hermes Agent: connected, but no session has got notes yet".into(),
                "Start one in this folder, then run `av doctor` again. If it still has none: \
                 hermes plugins enable margincode"
                    .into(),
            ),
        };
        return Some((true, check));
    }
    home.is_dir().then(|| {
        let repair =
            "hermes plugins install margincode-dev/open-margincode/integrations/hermes --enable";
        let what = "Hermes Agent: on this computer, not connected";
        (false, Check::Note(what.into(), repair.into()))
    })
}

/// The directory av's hooks in `file` look in, when there is no `av` there any more: a package
/// manager moves it with each new Node.js, and a hook that finds none says nothing.
fn av_gone(file: &Path) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let av = match text.split_once(r#"\"$PATH\":'"#) {
        Some((_, rest)) => Path::new(rest.split_once("'; ")?.0).join("av"),
        None => {
            let line = text
                .lines()
                .find_map(|l| l.strip_prefix("const AV_BIN = "))?;
            let bin: String = serde_json::from_str(line.trim_end().trim_end_matches(';')).ok()?;
            bin.into()
        }
    };
    let dir = av.parent()?.to_str()?;
    // a quote in the path is escaped there: not worth a wrong alarm
    (av.is_absolute() && !dir.contains('\\') && !av.exists()).then(|| dir.to_owned())
}

/// The `av` MCP server in an agent's config.
struct Entry {
    url: String,
    /// Its `Authorization` header, or the name of the variable that holds the key.
    key: Option<String>,
}

fn entry(agent: Agent, config: &Path) -> Option<Entry> {
    let text = |v: Option<&str>| v.map(str::to_owned);
    if matches!(agent, Agent::Codex | Agent::Grok) {
        let doc: toml_edit::DocumentMut = std::fs::read_to_string(config).ok()?.parse().ok()?;
        let av = doc.get("mcp_servers")?.get(agents::SERVER)?;
        let header = |of: &str| av.get(of)?.get("Authorization")?.as_str();
        return Some(Entry {
            url: av.get("url")?.as_str()?.to_owned(),
            key: text(
                header("headers")
                    .or_else(|| header("http_headers"))
                    .or_else(|| av.get("bearer_token_env_var")?.as_str()),
            ),
        });
    }
    let doc = agents::read_json_object(config).ok()?;
    let servers = match agent {
        Agent::Opencode => &doc["mcp"]["servers"],
        _ => &doc["mcpServers"],
    };
    let av = &servers[agents::SERVER];
    Some(Entry {
        url: text(av["url"].as_str().or_else(|| av["httpUrl"].as_str()))?,
        key: text(av["headers"]["Authorization"].as_str()),
    })
}

fn said_ago(secs: u64) -> String {
    let (n, unit) = match secs {
        0..60 => return "less than a minute ago".into(),
        60..3_600 => (secs / 60, "minute"),
        3_600..86_400 => (secs / 3_600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}
