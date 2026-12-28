use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::events::ParsedSession;
use crate::metrics::compute_priced;
use crate::report::{Meta, Row, Status, read_rows, render_report};
use crate::runner::{Arm, Daemon, RunConfig, Vendor, parse_session, run_session};
use crate::spec::TaskSpec;
use crate::stats::{Rng, median};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Planned {
    pub rep: u32,
    pub task: usize,
    pub arm: Arm,
}

/// Rep-major, then task; arms in a seeded random order so drift over the run hits every arm equally.
pub fn plan(n_tasks: usize, arms: &[Arm], reps: u32, seed: u64) -> Vec<Planned> {
    let mut rng = Rng::new(seed);
    let mut out = vec![];
    for rep in 1..=reps {
        for task in 0..n_tasks {
            let mut order = arms.to_vec();
            rng.shuffle(&mut order);
            out.extend(order.into_iter().map(|arm| Planned { rep, task, arm }));
        }
    }
    out
}

pub struct RunArgs {
    pub out: PathBuf,
    pub arms: Vec<Arm>,
    pub reps: u32,
    pub budget_usd: f64,
    pub seed: u64,
    /// Without it nothing is launched (as `dry_run`).
    pub confirm: bool,
    pub dry_run: bool,
    pub est_session_usd: Option<f64>,
    pub pilot: Option<PathBuf>,
    pub meta: Meta,
}

pub struct RunReport {
    pub rows: Vec<Row>,
    pub plan_text: String,
    /// 0: everything ran; 2: sessions were skipped for budget (or the hard cap); 3: dry run.
    pub exit_code: i32,
    /// Set when `--hard-cap-usd` stopped the run.
    pub hard_cap_stop: Option<HardCapStop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardCapStop {
    pub hard_cap_usd: f64,
    pub not_started: usize,
    pub worst_case_usd: f64,
}

impl HardCapStop {
    pub fn line(&self) -> String {
        format!(
            "the hard cap of ${:.2} stopped the run: {} sessions not started; worst-case real \
             cost of the sessions run ${:.2}",
            self.hard_cap_usd, self.not_started, self.worst_case_usd
        )
    }
}

/// What a row's session may have cost at most: the larger of Claude Code's reported cost and
/// the harness's estimate. Without a usable figure from Claude Code (no result event: killed,
/// timed out, crashed; a cost missing, not a number, zero, negative or not finite; or a row
/// from before it was kept) it is at least the session cap.
fn worst_case_usd(r: &Row, session_cap_usd: f64) -> f64 {
    if r.status == Status::SkippedBudget {
        return 0.0;
    }
    let reported = r.claude_cost_usd.filter(|c| c.is_finite() && *c > 0.0);
    r.cost_usd.max(reported.unwrap_or(session_cap_usd))
}

fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

/// `--hard-cap-usd` is only a bound if no one session and no budget can go past it, and if the
/// agent CLI takes Claude Code's per-session limit. Every limit is a finite amount above zero.
fn check_hard_cap(args: &RunArgs, cfg: &RunConfig) -> Result<()> {
    if !positive(cfg.session_cap_usd) {
        return Err(format!(
            "--session-cap-usd must be a finite amount above 0, not {}",
            cfg.session_cap_usd
        ));
    }
    let Some(cap) = cfg.hard_cap_usd else {
        return Ok(());
    };
    if !positive(cap) {
        return Err(format!(
            "--hard-cap-usd must be a finite amount above 0, not {cap}"
        ));
    }
    if cfg.vendor != Vendor::Claude {
        return Err(format!(
            "--hard-cap-usd relies on Claude Code's --max-budget-usd, which {} does not take",
            cfg.vendor.as_str()
        ));
    }
    if cfg.session_cap_usd > cap + 1e-9 {
        return Err(format!(
            "--session-cap-usd {:.2} is above --hard-cap-usd {cap:.2}: one session could pass it",
            cfg.session_cap_usd
        ));
    }
    if args.budget_usd > cap + 1e-9 {
        return Err(format!(
            "--budget-usd {:.2} is above --hard-cap-usd {cap:.2}: the budget must be at most the \
             hard cap",
            args.budget_usd
        ));
    }
    Ok(())
}

fn arm_estimates(pilot: Option<&Path>) -> Vec<(Arm, f64)> {
    let Some(p) = pilot else {
        return vec![];
    };
    let Ok(rows) = read_rows(&p.join("rows.jsonl")) else {
        return vec![];
    };
    Arm::KNOWN
        .into_iter()
        .filter_map(|a| {
            let costs: Vec<f64> = rows
                .iter()
                .filter(|r| r.arm == a.as_str() && r.status != Status::SkippedBudget)
                .map(|r| r.cost_usd)
                .collect();
            Some((a, median(&costs)?))
        })
        .collect()
}

pub fn plan_text(
    specs: &[TaskSpec],
    args: &RunArgs,
    cfg: &RunConfig,
    sessions: &[Planned],
) -> String {
    let mut t = String::new();
    let _ = writeln!(
        t,
        "plan: {} tasks × {} arms × {} reps = {} sessions (seed {})",
        specs.len(),
        args.arms.len(),
        args.reps,
        sessions.len(),
        args.seed
    );
    let mut models: Vec<&str> = specs.iter().map(|s| s.model.as_str()).collect();
    models.sort();
    models.dedup();
    let _ = writeln!(t, "model: {}", models.join(", "));
    if let Some(n) = args.meta.noise {
        let _ = writeln!(
            t,
            "noise: {n} irrelevant notes per relay task (seed {}), in NOTES.md and as av records",
            args.meta.noise_seed.unwrap_or_default()
        );
    }
    for arm in &args.arms {
        let n = sessions.iter().filter(|p| p.arm == *arm).count();
        let warn = if n < 30 {
            " (below 30: no significance claim)"
        } else {
            ""
        };
        let _ = writeln!(t, "  {}: {n} sessions{warn}", arm.as_str());
    }
    let pilot = arm_estimates(args.pilot.as_deref());
    let est: Option<f64> = if !pilot.is_empty() {
        Some(
            sessions
                .iter()
                .map(|p| {
                    pilot
                        .iter()
                        .find(|(a, _)| *a == p.arm)
                        .map_or(cfg.session_cap_usd, |(_, c)| *c)
                })
                .sum(),
        )
    } else {
        args.est_session_usd.map(|e| e * sessions.len() as f64)
    };
    let worst = cfg.session_cap_usd * sessions.len() as f64;
    match est {
        Some(e) => {
            let _ = writeln!(
                t,
                "estimated cost: ${e:.2}{} (worst case ${worst:.2} at the ${:.2} per-session cap)",
                if pilot.is_empty() {
                    ""
                } else {
                    " from the pilot's medians"
                },
                cfg.session_cap_usd
            );
        }
        None => {
            let _ = writeln!(
                t,
                "estimated cost: unknown (run a pilot or pass --est-session-usd); worst case ${worst:.2} at the ${:.2} per-session cap",
                cfg.session_cap_usd
            );
        }
    }
    let _ = writeln!(
        t,
        "budget: ${:.2}; sessions stop launching once spent + one session's cap would exceed it",
        args.budget_usd
    );
    if let Some(cap) = cfg.hard_cap_usd {
        let _ = writeln!(
            t,
            "hard cap: ${cap:.2}; every session gets claude --max-budget-usd {:.2}, and sessions \
             stop launching once the worst-case real cost so far (per session the larger of Claude \
             Code's reported cost and the estimate, or the cap without a result) + one session's \
             cap would exceed it",
            cfg.session_cap_usd
        );
    }
    if let Some(u) = &cfg.agent_user {
        let _ = writeln!(
            t,
            "agent isolation: the agent runs as user {} (uid {}); what that user can read is \
             checked before the first session",
            u.name, u.uid
        );
    }
    t
}

/// Opens a results file to write it whole, or with `append` to add to it. With an agent user
/// (`private`) it is the harness's alone (mode 600) before its first byte, whatever the mode of
/// the directory it is in: rows and reports say what earlier sessions did.
fn open_result(path: &Path, append: bool, private: bool) -> Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true);
    if append {
        options.append(true);
    } else {
        options.write(true).truncate(true);
    }
    if private {
        return crate::isolate::open_private(options, path);
    }
    options
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub(crate) fn write_result(path: &Path, bytes: impl AsRef<[u8]>, private: bool) -> Result<()> {
    open_result(path, false, private)?
        .write_all(bytes.as_ref())
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn append_row(path: &Path, row: &Row, private: bool) -> Result<()> {
    let mut f = open_result(path, true, private)?;
    writeln!(f, "{}", serde_json::to_string(row).expect("json")).map_err(|e| e.to_string())
}

/// Rows do not record the noise level (and seed), so a results directory holds one: resuming into another level is refused.
fn check_noise_level(out: &Path, meta: &Meta) -> Result<()> {
    let Ok(bytes) = std::fs::read(out.join("meta.json")) else {
        return Ok(());
    };
    let Ok(old) = serde_json::from_slice::<Meta>(&bytes) else {
        return Ok(());
    };
    if (old.noise, old.noise_seed) == (meta.noise, meta.noise_seed)
        || !out.join("rows.jsonl").exists()
    {
        return Ok(());
    }
    let level = |m: &Meta| match (m.noise, m.noise_seed) {
        (Some(n), Some(s)) => format!("noise {n} (seed {s})"),
        (Some(n), None) => format!("noise {n}"),
        (None, _) => "no noise".to_owned(),
    };
    Err(format!(
        "{} holds results at {}, this run is at {}: use one --out per noise level",
        out.display(),
        level(&old),
        level(meta)
    ))
}

/// Rows do not record isolation (`--agent-user`), so a results directory holds one setting; older results count as not isolated.
fn check_isolation(out: &Path, meta: &Meta) -> Result<()> {
    let Ok(bytes) = std::fs::read(out.join("meta.json")) else {
        return Ok(());
    };
    let Ok(old) = serde_json::from_slice::<Meta>(&bytes) else {
        return Ok(());
    };
    if old.isolation() == meta.isolation() || !out.join("rows.jsonl").exists() {
        return Ok(());
    }
    Err(format!(
        "{} holds results with agent isolation `{}`, this run is `{}`: use one --out per setting",
        out.display(),
        old.isolation(),
        meta.isolation()
    ))
}

/// Rows do not record the starting store, so a results directory holds one; older results count as `raw`.
fn check_memory(out: &Path, meta: &Meta) -> Result<()> {
    let Ok(bytes) = std::fs::read(out.join("meta.json")) else {
        return Ok(());
    };
    let Ok(old) = serde_json::from_slice::<Meta>(&bytes) else {
        return Ok(());
    };
    if old.memory() == meta.memory() || !out.join("rows.jsonl").exists() {
        return Ok(());
    }
    Err(format!(
        "{} holds results whose av arms started from `{}`, this run's from `{}`: use one --out \
         per memory",
        out.display(),
        old.memory(),
        meta.memory()
    ))
}

/// Rows do not record whether the daemon served plain records, so a results directory holds one setting.
fn check_plain_records(out: &Path, meta: &Meta) -> Result<()> {
    let Ok(bytes) = std::fs::read(out.join("meta.json")) else {
        return Ok(());
    };
    let Ok(old) = serde_json::from_slice::<Meta>(&bytes) else {
        return Ok(());
    };
    if old.plain() == meta.plain() || !out.join("rows.jsonl").exists() {
        return Ok(());
    }
    let setting = |m: &Meta| if m.plain() { "on" } else { "off" };
    Err(format!(
        "{} holds results with plain records {}, this run has them {}: use one --out per setting",
        out.display(),
        setting(&old),
        setting(meta)
    ))
}

/// Sessions already in `out/rows.jsonl` (an interrupted run) are not repeated and their cost counts toward the budget.
pub fn run(specs: &[TaskSpec], args: &RunArgs, cfg: &RunConfig) -> Result<RunReport> {
    check_hard_cap(args, cfg)?;
    let sessions = plan(specs.len(), &args.arms, args.reps, args.seed);
    let text = plan_text(specs, args, cfg, &sessions);
    if args.dry_run || !args.confirm {
        return Ok(RunReport {
            rows: vec![],
            plan_text: text,
            exit_code: 3,
            hard_cap_stop: None,
        });
    }
    if !positive(args.budget_usd) {
        return Err(format!(
            "--budget-usd must be a finite amount above 0, not {}",
            args.budget_usd
        ));
    }
    if !args.meta.rev_known() {
        return Err(format!(
            "the build's commit is {:?}, not a commit id (7 to 40 of 0-9a-f), so meta.json \
             could not record it: pass --av-rev (or set AV_BENCH_REV) to the commit this \
             harness was built from",
            args.meta.av_rev
        ));
    }
    let plain_records = match args.arms.iter().any(|a| a.uses_av()) {
        true => {
            let url = cfg.av_url.as_deref().ok_or("the av arms need --av-url")?;
            let daemon = Daemon::new(url, cfg.av_token.as_deref());
            daemon.preflight()?;
            Some(daemon.plain_records()?)
        }
        false => None,
    };
    let run_id = args
        .out
        .file_name()
        .map(|n| {
            n.to_string_lossy()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "")
        })
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "run".into())
        .to_lowercase();
    // with --agent-user: nothing is launched while that user can read what it must not
    crate::isolate::preflight(specs, &args.arms, cfg, &run_id, &args.out)?;
    let ran = run_sessions(specs, args, cfg, &run_id, &sessions, text, plain_records);
    if cfg.agent_user.is_none() {
        return ran;
    }
    // open to the agent user while the run goes (its sessions are under it); closed after, so the next run's preflight finds no way into this one
    let run_dir = cfg.work_root.join("runs").join(&run_id);
    let closed = crate::isolate::set_mode(&run_dir, 0o700).map_err(|e| {
        format!(
            "the run's directory could not be closed ({e}): `chmod 700 {}`",
            run_dir.display()
        )
    });
    match (ran, closed) {
        (Ok(report), Ok(())) => Ok(report),
        (Err(e), Ok(())) | (Ok(_), Err(e)) => Err(e),
        (Err(e), Err(c)) => Err(format!("{e}\nand {c}")),
    }
}

fn run_sessions(
    specs: &[TaskSpec],
    args: &RunArgs,
    cfg: &RunConfig,
    run_id: &str,
    sessions: &[Planned],
    text: String,
    plain_records: Option<bool>,
) -> Result<RunReport> {
    let private = cfg.agent_user.is_some();
    std::fs::create_dir_all(&args.out).map_err(|e| format!("{}: {e}", args.out.display()))?;
    let rows_path = args.out.join("rows.jsonl");
    let mut rows = if rows_path.exists() {
        read_rows(&rows_path)?
    } else {
        vec![]
    };
    if private && rows_path.exists() {
        // a resume may add no row: the rows are still the harness's alone
        crate::isolate::set_mode(&rows_path, 0o600)?;
    }
    // sessions an earlier run skipped for budget are tried again (with this run's budget)
    if rows.iter().any(|r| r.status == Status::SkippedBudget) {
        rows.retain(|r| r.status != Status::SkippedBudget);
        let kept: String = rows
            .iter()
            .map(|r| serde_json::to_string(r).expect("json") + "\n")
            .collect();
        write_result(&rows_path, kept, private)?;
    }
    let mut spent: f64 = rows.iter().map(|r| r.cost_usd).sum();
    let mut worst: f64 = rows
        .iter()
        .map(|r| worst_case_usd(r, cfg.session_cap_usd))
        .sum();
    // from the configuration, not the caller: a result must not be labelled by hand
    let meta = Meta {
        agent_isolation: Some(
            cfg.agent_user
                .as_ref()
                .map_or_else(|| "none".to_owned(), |u| u.name.clone()),
        ),
        memory: Some(crate::dreamed::memory_of(cfg)?),
        plain_records,
        hard_cap_usd: cfg.hard_cap_usd,
        ..args.meta.clone()
    };
    check_noise_level(&args.out, &meta)?;
    check_isolation(&args.out, &meta)?;
    check_memory(&args.out, &meta)?;
    check_plain_records(&args.out, &meta)?;
    write_result(
        &args.out.join("meta.json"),
        serde_json::to_vec_pretty(&meta).expect("json"),
        private,
    )?;
    let mut over_budget = false;
    // the first limit reached stops every later session; `Some(reason)` is the hard cap's
    let mut hard_cap_reason: Option<String> = None;
    let mut hard_capped = 0;
    for p in sessions {
        let spec = &specs[p.task];
        let done = rows
            .iter()
            .any(|r| r.task == spec.name && r.arm == p.arm.as_str() && r.rep == p.rep);
        if done {
            continue;
        }
        if !over_budget && hard_cap_reason.is_none() {
            if spent + cfg.session_cap_usd > args.budget_usd + 1e-9 {
                over_budget = true;
            } else if let Some(cap) = cfg.hard_cap_usd
                && worst + cfg.session_cap_usd > cap + 1e-9
            {
                hard_cap_reason = Some(format!(
                    "hard cap: worst case ${worst:.2} + the ${:.2} session cap would exceed \
                     ${cap:.2}",
                    cfg.session_cap_usd
                ));
            }
        }
        let row = if over_budget || hard_cap_reason.is_some() {
            hard_capped += usize::from(hard_cap_reason.is_some());
            Row {
                task: spec.name.clone(),
                arm: p.arm.as_str().into(),
                rep: p.rep,
                status: Status::SkippedBudget,
                reason: hard_cap_reason.clone(),
                success: false,
                metrics: None,
                wall_secs: 0.0,
                cost_usd: 0.0,
                memory_tokens: None,
                claude_cost_usd: None,
                changed_files: None,
                failure: None,
            }
        } else {
            let worst_text = cfg.hard_cap_usd.map_or_else(String::new, |cap| {
                format!("; worst case ${worst:.2} of ${cap:.2}")
            });
            eprintln!(
                "margincode-bench: {} · {} · rep {} (spent ${spent:.2} of ${:.2}{worst_text})",
                spec.name,
                p.arm.as_str(),
                p.rep,
                args.budget_usd
            );
            let o = run_session(spec, p.arm, p.rep, run_id, cfg)?;
            let events = std::fs::read_to_string(&o.events_path).unwrap_or_default();
            let parsed = parse_session(cfg.vendor, &events);
            let m = compute_priced(spec, &parsed, cfg.session_cap_usd, cfg.prices.as_ref());
            spent += m.cost_usd;
            let reason = o.invalid_reason.clone().or_else(|| {
                o.verify_timed_out
                    .then(|| "verify_cmd timed out".to_owned())
            });
            Row {
                task: spec.name.clone(),
                arm: p.arm.as_str().into(),
                rep: p.rep,
                status: if o.valid { Status::Ok } else { Status::Invalid },
                reason,
                success: o.success(),
                cost_usd: m.cost_usd,
                metrics: Some(m),
                wall_secs: o.wall_secs,
                memory_tokens: o.memory_tokens,
                claude_cost_usd: parsed.result.as_ref().and_then(|r| r.cost_usd),
                changed_files: o.changed_files.clone(),
                failure: session_failure(o.claude_killed, &parsed, &events),
            }
        };
        worst += worst_case_usd(&row, cfg.session_cap_usd);
        append_row(&rows_path, &row, private)?;
        rows.push(row);
    }
    write_result(
        &args.out.join("report.md"),
        render_report(&rows, &meta),
        private,
    )?;
    Ok(RunReport {
        rows,
        plan_text: text,
        exit_code: if over_budget || hard_capped > 0 { 2 } else { 0 },
        hard_cap_stop: cfg
            .hard_cap_usd
            .filter(|_| hard_capped > 0)
            .map(|cap| HardCapStop {
                hard_cap_usd: cap,
                not_started: hard_capped,
                worst_case_usd: worst,
            }),
    })
}

/// Why a session did not end on its own, or `None`. Running out of turns or of the session's
/// budget (`error_max_turns`, `error_max_budget_usd`) is the model's own result, not a failure.
fn session_failure(killed: bool, parsed: &ParsedSession, events: &str) -> Option<String> {
    if killed {
        return Some("killed: the session timeout".into());
    }
    let result = match &parsed.result {
        None => return Some("no result event".into()),
        Some(r) => r,
    };
    if !result.is_error {
        return None;
    }
    let subtype = events
        .lines()
        .rev()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|e| e["type"] == "result")
        .and_then(|e| e["subtype"].as_str().map(str::to_owned));
    match subtype.as_deref() {
        Some("error_max_turns" | "error_max_budget_usd") => None,
        Some(s) => Some(format!("error result ({s})")),
        None => Some("error result".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reported_cost_that_is_not_finite_counts_as_the_session_cap() {
        let row = |reported: Option<f64>| Row {
            task: "t".into(),
            arm: "baseline".into(),
            rep: 1,
            status: Status::Ok,
            reason: None,
            success: true,
            metrics: None,
            wall_secs: 1.0,
            cost_usd: 0.01,
            memory_tokens: None,
            claude_cost_usd: reported,
            changed_files: None,
            failure: None,
        };
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(worst_case_usd(&row(Some(bad)), 0.11), 0.11, "{bad}");
        }
        assert_eq!(worst_case_usd(&row(Some(0.05)), 0.11), 0.05);
    }
}
