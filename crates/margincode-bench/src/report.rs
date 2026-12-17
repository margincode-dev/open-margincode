use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::metrics::SessionMetrics;
use crate::stats::{bootstrap_median_ci, median, relative_change};

pub const ARMS: [&str; 5] = ["cold", "baseline", "notes", "av_no_packs", "av"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Ran and counts.
    Ok,
    /// Ran but does not count (setup failed, hooks never fired, workspace mismatch, …).
    Invalid,
    SkippedBudget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub task: String,
    pub arm: String,
    pub rep: u32,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default)]
    pub success: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<SessionMetrics>,
    /// The `claude` process's wall time, hooks and packer included.
    #[serde(default)]
    pub wall_secs: f64,
    /// Money spent, whether or not the session counts.
    #[serde(default)]
    pub cost_usd: f64,
    /// cl100k tokens handed over before the agent starts: `NOTES.md` in `notes`, the start pack (`pack.md`) in the av arms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_tokens: Option<u64>,
    /// Claude Code's own `total_cost_usd` from the session's result event (at Claude's prices,
    /// whatever the model). `None` when the stream had no result event, and in rows written
    /// before it was kept; `run --hard-cap-usd` counts both as the session cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_cost_usd: Option<f64>,
    /// The git arms: the files the session left changed against the base tree
    /// (`RunOutcome::changed_files`). `None` in the av arms and in older rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_files: Option<Vec<String>>,
    /// Set when the session did not end on its own: killed (the session timeout), no result
    /// event, or an error result that is not a turn or budget limit (an API error). `None` in
    /// older rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Meta {
    pub date: String,
    pub claude_version: String,
    /// The commit the harness was built from: `run --av-rev`, else `git rev-parse` in the
    /// source tree it was built in, else `unknown`; `run --confirm` refuses to start unless it
    /// is a commit id (`rev_known`).
    pub av_rev: String,
    pub models: Vec<String>,
    pub seed: u64,
    /// Whether the av arms had the av MCP server besides the hooks; `None` in older results.
    #[serde(default)]
    pub av_mcp: Option<bool>,
    /// Arguments the session-start hook ran with beyond its budget; empty = its defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hook_args: Vec<String>,
    /// Irrelevant notes `run --noise N` added to every relay task; `None` when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise_seed: Option<u64>,
    /// The user the agent CLI ran as under `run --agent-user`, or `none`; absent in older results (reads as `none`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_isolation: Option<String>,
    /// The store the av arms started from: `raw`, or `wrong-reverted` and `dreamed sha256:<hex>` joined by `, `; absent in older results (reads as `raw`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
    /// Whether the daemon served plain records (`AV_PLAIN_RECORDS`): no correction lines, no
    /// origin standing. `None` when no av arm ran, and in older results; both read as off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain_records: Option<bool>,
    /// `run --hard-cap-usd`: the run launched no session that could take its worst-case cost
    /// above this. `None` when not given, and in older results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hard_cap_usd: Option<f64>,
}

impl Meta {
    /// Whether `av_rev` is a commit id (7 to 40 lowercase hex digits, as `git rev-parse`
    /// prints): a paid run does not start without one.
    pub fn rev_known(&self) -> bool {
        (7..=40).contains(&self.av_rev.len())
            && self
                .av_rev
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    pub fn isolation(&self) -> &str {
        self.agent_isolation.as_deref().unwrap_or("none")
    }

    pub fn memory(&self) -> &str {
        self.memory.as_deref().unwrap_or("raw")
    }

    pub fn plain(&self) -> bool {
        self.plain_records == Some(true)
    }
}

fn valid<'a>(rows: &'a [Row], arm: &str) -> Vec<&'a Row> {
    rows.iter()
        .filter(|r| r.arm == arm && r.status == Status::Ok)
        .collect()
}

fn usd(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("${v:.3}"))
}

fn int(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("{}", v.round() as i64))
}

fn pct(v: Option<f64>) -> String {
    v.map_or("n/a".into(), |v| format!("{:+.1}%", v * 100.0))
}

fn ci(values: &[f64], fmt: fn(Option<f64>) -> String, seed: u64) -> String {
    let m = fmt(median(values));
    match bootstrap_median_ci(values, seed) {
        Some((lo, hi)) => format!("{m} ({}–{})", fmt(Some(lo)), fmt(Some(hi))),
        None => m,
    }
}

struct ArmStats {
    n: usize,
    accepted: usize,
    cost_per_accepted: Option<f64>,
    wall_per_accepted: Option<f64>,
    costs: Vec<f64>,
    totals: Vec<f64>,
    first_edits: Vec<f64>,
    no_first_edit: usize,
    dead_ends: u32,
}

fn arm_stats(rows: &[Row], arm: &str) -> ArmStats {
    let v = valid(rows, arm);
    let accepted = v.iter().filter(|r| r.success).count();
    let metrics: Vec<&SessionMetrics> = v.iter().filter_map(|r| r.metrics.as_ref()).collect();
    let spent: f64 = v.iter().map(|r| r.cost_usd).sum();
    let wall: f64 = v.iter().map(|r| r.wall_secs).sum();
    ArmStats {
        n: v.len(),
        accepted,
        cost_per_accepted: (accepted > 0).then(|| spent / accepted as f64),
        wall_per_accepted: (accepted > 0).then(|| wall / accepted as f64),
        costs: v.iter().map(|r| r.cost_usd).collect(),
        totals: metrics.iter().map(|m| m.tokens_total as f64).collect(),
        first_edits: metrics
            .iter()
            .filter_map(|m| m.tokens_to_first_edit.map(|t| t as f64))
            .collect(),
        no_first_edit: metrics
            .iter()
            .filter(|m| m.tokens_to_first_edit.is_none())
            .count(),
        dead_ends: metrics.iter().map(|m| m.repeated_dead_ends).sum(),
    }
}

fn success_rate(s: &ArmStats) -> Option<f64> {
    (s.n > 0).then(|| s.accepted as f64 / s.n as f64)
}

pub fn render_report(rows: &[Row], meta: &Meta) -> String {
    let arms: Vec<&str> = ARMS
        .iter()
        .copied()
        .filter(|a| rows.iter().any(|r| r.arm == *a))
        .collect();
    let stats: Vec<(&str, ArmStats)> = arms.iter().map(|a| (*a, arm_stats(rows, a))).collect();
    let mut out = String::new();
    let _ = writeln!(out, "# margincode-bench report\n");
    let _ = writeln!(
        out,
        "Date {} · claude {} · av {} · model {} · seed {}{}{}{}{}{}{} · {} sessions launched, {} spent\n",
        meta.date,
        meta.claude_version,
        meta.av_rev,
        meta.models.join(", "),
        meta.seed,
        match meta.av_mcp {
            Some(true) => " · av arms: hooks + MCP",
            Some(false) => " · av arms: hooks only",
            None => "",
        },
        if meta.hook_args.is_empty() {
            String::new()
        } else {
            format!(" · hook: {}", meta.hook_args.join(" "))
        },
        meta.noise
            .map(|n| format!(" · noise {n}"))
            .unwrap_or_default(),
        match meta.agent_isolation.as_deref() {
            Some("none") => " · agent isolation: none".to_owned(),
            Some(user) => format!(" · agent isolation: user {user}"),
            None => String::new(),
        },
        match meta.memory() {
            "raw" => String::new(),
            m => format!(" · memory: {m}"),
        },
        if meta.plain() {
            " · plain records"
        } else {
            ""
        },
        rows.iter()
            .filter(|r| r.status != Status::SkippedBudget)
            .count(),
        usd(Some(rows.iter().map(|r| r.cost_usd).sum())),
    );
    let ns: Vec<String> = stats.iter().map(|(a, s)| format!("{a} {}", s.n)).collect();
    let _ = writeln!(out, "Valid sessions per arm: {}.", ns.join(", "));
    if stats.iter().any(|(_, s)| s.n < 30) {
        let _ = writeln!(
            out,
            "**No significance claim**: fewer than 30 valid sessions in at least one arm; the \
             intervals below are bootstrap 95% CIs of the median and are wide at this n."
        );
    }
    let relay = arms.contains(&"notes") || arms.contains(&"cold");
    let method = if relay {
        "Every arm starts from the same tree with what an earlier agent learned on top, one note \
         per task (the one it needs and the others as noise): as commit messages in every arm but \
         `cold` (which gets none of it and is the control; a note the task set marks `no_commit` \
         is in no commit message, only in the two channels that follow), plus a NOTES.md that CLAUDE.md points at in `notes`, plus anchored records of an \
         earlier task in the av arms. Only the channel differs. The notes were written for the \
         benchmark, so this measures whether recorded knowledge reaches the next agent, not \
         whether agents write it. Repeated dead ends count edits that write the approach the \
         task's note warns about; a decision ignored shows as a failed hidden test."
    } else {
        "Every arm starts from the same single-commit \
         tree with no history (the av arms have no `.git` at all); a real git checkout would also \
         have history, so this comparison is conservative for av. Dead ends are seeded as \
         `attempt` records in the av arms only: the dead-end column measures whether existing \
         records stop repeats, not whether agents write them."
    };
    let _ = writeln!(
        out,
        "\nToken counts exclude cache reads in every arm, so per-turn re-reads of the same context \
         are not counted. `tokens_to_first_edit` counts output tokens as each message reports \
         them, which can lag the session totals. {method}\n"
    );

    let _ = writeln!(out, "## Cost and wall time per accepted task\n");
    let _ = writeln!(
        out,
        "| arm | accepted | cost / accepted | wall / accepted | median cost (95% CI) | median tokens_total (95% CI) | median tokens_to_first_edit (no edit) | repeated dead ends |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|");
    for (arm, s) in &stats {
        let _ = writeln!(
            out,
            "| {arm} | {}/{} | {} | {} | {} | {} | {} ({}) | {} |",
            s.accepted,
            s.n,
            usd(s.cost_per_accepted),
            s.wall_per_accepted
                .map_or("n/a".into(), |w| format!("{w:.0} s")),
            ci(&s.costs, usd, meta.seed),
            ci(&s.totals, int, meta.seed),
            int(median(&s.first_edits)),
            s.no_first_edit,
            s.dead_ends,
        );
    }

    let get = |a: &str| stats.iter().find(|(x, _)| *x == a).map(|(_, s)| s);
    let pairs = [
        ("engine: av_no_packs vs baseline", "baseline", "av_no_packs"),
        ("context compiler: av vs av_no_packs", "av_no_packs", "av"),
        ("total: av vs baseline", "baseline", "av"),
        ("relay: notes vs baseline", "baseline", "notes"),
        ("relay: av vs notes", "notes", "av"),
        ("relay: baseline vs cold", "cold", "baseline"),
        ("relay: notes vs cold", "cold", "notes"),
        ("relay: av vs cold", "cold", "av"),
    ];
    let present: Vec<_> = pairs
        .iter()
        .filter_map(|(label, b, n)| Some((label, get(b)?, get(n)?)))
        .collect();
    if !present.is_empty() {
        let _ = writeln!(out, "\n## Attribution (relative change)\n");
        let _ = writeln!(
            out,
            "| comparison | cost / accepted | median tokens_total | median tokens_to_first_edit | success rate |"
        );
        let _ = writeln!(out, "|---|---|---|---|---|");
        for (label, b, n) in present {
            let _ = writeln!(
                out,
                "| {label} | {} | {} | {} | {} |",
                pct(relative_change(b.cost_per_accepted, n.cost_per_accepted)),
                pct(relative_change(median(&b.totals), median(&n.totals))),
                pct(relative_change(
                    median(&b.first_edits),
                    median(&n.first_edits)
                )),
                pct(relative_change(success_rate(b), success_rate(n))),
            );
        }
    }

    if let Some(noise) = meta.noise {
        memory_section(&mut out, rows, &arms, noise);
    }

    let tasks: BTreeSet<&str> = rows.iter().map(|r| r.task.as_str()).collect();
    let _ = writeln!(out, "\n## Per task\n");
    let _ = writeln!(
        out,
        "| task | arm | n | accepted | median tokens_to_first_edit | median tokens_total | repeated dead ends | median cost |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|");
    for task in &tasks {
        for arm in &arms {
            let only: Vec<Row> = rows.iter().filter(|r| r.task == *task).cloned().collect();
            let s = arm_stats(&only, arm);
            if s.n == 0 {
                continue;
            }
            let _ = writeln!(
                out,
                "| {task} | {arm} | {} | {} | {} | {} | {} | {} |",
                s.n,
                s.accepted,
                int(median(&s.first_edits)),
                int(median(&s.totals)),
                s.dead_ends,
                usd(median(&s.costs)),
            );
        }
    }

    let listed = |status: Status| -> Vec<String> {
        rows.iter()
            .filter(|r| r.status == status)
            .map(|r| match &r.reason {
                Some(why) => format!("- {} · {} · rep {}: {why}", r.task, r.arm, r.rep),
                None => format!("- {} · {} · rep {}", r.task, r.arm, r.rep),
            })
            .collect()
    };
    for (title, status) in [
        ("Skipped (budget)", Status::SkippedBudget),
        ("Invalid", Status::Invalid),
    ] {
        let items = listed(status);
        if !items.is_empty() {
            let _ = writeln!(out, "\n## {title}\n\n{}", items.join("\n"));
        }
    }
    out
}

fn memory_section(out: &mut String, rows: &[Row], arms: &[&str], noise: usize) {
    let _ = writeln!(out, "\n## Memory at scale (noise {noise})\n");
    let _ = writeln!(
        out,
        "Every relay task's pool had {noise} irrelevant notes added, the same ones in `notes` \
         (`NOTES.md`) and the av arms (records anchored to the base tree's files). Input tokens \
         include cache reads: the whole context the model read, turn after turn. Memory tokens \
         (cl100k) are what the channel hands over before the agent starts: `NOTES.md` in `notes`, \
         the pack the av task starts with in the av arms (what the pre-read hook adds later is in \
         the input tokens).\n"
    );
    let _ = writeln!(
        out,
        "| arm | n | solved | median input tokens | median memory tokens | median turns |"
    );
    let _ = writeln!(out, "|---|---|---|---|---|---|");
    for arm in arms {
        let v = valid(rows, arm);
        let metrics: Vec<&SessionMetrics> = v.iter().filter_map(|r| r.metrics.as_ref()).collect();
        let input: Vec<f64> = metrics.iter().map(|m| m.input_tokens as f64).collect();
        let memory: Vec<f64> = v
            .iter()
            .filter_map(|r| r.memory_tokens.map(|t| t as f64))
            .collect();
        let turns: Vec<f64> = metrics.iter().map(|m| m.turns as f64).collect();
        let _ = writeln!(
            out,
            "| {arm} | {} | {}/{} | {} | {} | {} |",
            v.len(),
            v.iter().filter(|r| r.success).count(),
            v.len(),
            int(median(&input)),
            int(median(&memory)),
            int(median(&turns)),
        );
    }
}

pub fn read_rows(path: &std::path::Path) -> crate::Result<Vec<Row>> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
        .collect()
}
