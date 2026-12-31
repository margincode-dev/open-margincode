//! Routing: which agent should take which waiting task (Plan 8). Pure and deterministic, no LLM.
//!
//! An agent *can do* an item when every tag the item needs is in its profile's `best` or `can`.
//! Candidates are ranked by the item's `prefer` pin, then by score (2 per need in `best`, 1 per
//! need in `can`), then by cost (cheapest first), then by name. For `reserve_secs` after an item
//! is posted only its top-ranked agent may take it; afterwards any agent that can do it may.
//! A paused profile is left out of all of it, as an item's `prefer` too.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub best: Vec<String>,
    #[serde(default)]
    pub can: Vec<String>,
    /// 1 is the cheapest.
    pub cost_rank: i32,
    /// Other names the agent introduces itself with (MCP `clientInfo.name`).
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The most open tasks it may hold at once; `None`: no limit.
    #[serde(default)]
    pub max_open: Option<i32>,
    /// Who writes this profile: `None` for the user (`av agent set`), else the name of the
    /// extension that manages it, and `PUT /v1/agents/{name}` refuses to overwrite it.
    #[serde(default)]
    pub managed_by: Option<String>,
    /// Takes no work and holds no reserve window; what it already has stays.
    #[serde(default)]
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacklogItem {
    pub id: Uuid,
    pub repo: String,
    pub title: String,
    pub goal: String,
    #[serde(default)]
    pub needs: Vec<String>,
    pub prefer: Option<String>,
    pub priority: i32,
    pub reserve_secs: i64,
    pub created_at: DateTime<Utc>,
    /// Backlog items that must be merged before `next` offers this one.
    #[serde(default)]
    pub after: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewBacklogItem {
    pub repo: String,
    pub title: String,
    pub goal: String,
    #[serde(default)]
    pub needs: Vec<String>,
    pub prefer: Option<String>,
    #[serde(default)]
    pub priority: i32,
    pub reserve_secs: i64,
    pub posted_by: String,
    /// Items this one starts after, each a backlog item id or the slug of its title (same repo).
    #[serde(default)]
    pub after: Vec<String>,
    /// The target it counts toward: a target id or the slug of its title (same repo, active).
    #[serde(default)]
    pub target: Option<String>,
    /// Post it as `proposed`: it waits for a human to accept it before `next` offers it.
    #[serde(default)]
    pub propose: bool,
    /// Why the poster is unsure of it (at most `WHY_MAX` characters).
    #[serde(default)]
    pub why: Option<String>,
}

/// Longest `why` of a backlog item (the same bound as the column's check).
pub const WHY_MAX: usize = 300;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPosts {
    #[default]
    Queue,
    Propose,
}

impl AgentPosts {
    pub fn as_str(self) -> &'static str {
        match self {
            AgentPosts::Queue => "queue",
            AgentPosts::Propose => "propose",
        }
    }
}

impl std::str::FromStr for AgentPosts {
    type Err = crate::AvError;
    fn from_str(s: &str) -> crate::Result<Self> {
        match s {
            "queue" => Ok(AgentPosts::Queue),
            "propose" => Ok(AgentPosts::Propose),
            other => Err(crate::AvError::Invalid(format!(
                "unknown agent_posts {other:?} (queue or propose)"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BacklogState {
    /// Posted, waiting for a human to accept it; `next` never offers it.
    Proposed,
    Queued,
    Taken,
    Dropped,
}

impl BacklogState {
    pub fn as_str(self) -> &'static str {
        match self {
            BacklogState::Proposed => "proposed",
            BacklogState::Queued => "queued",
            BacklogState::Taken => "taken",
            BacklogState::Dropped => "dropped",
        }
    }
}

impl std::str::FromStr for BacklogState {
    type Err = crate::AvError;
    fn from_str(s: &str) -> crate::Result<Self> {
        match s {
            "proposed" => Ok(BacklogState::Proposed),
            "queued" => Ok(BacklogState::Queued),
            "taken" => Ok(BacklogState::Taken),
            "dropped" => Ok(BacklogState::Dropped),
            other => Err(crate::AvError::Invalid(format!(
                "unknown backlog state {other:?} (proposed, queued, taken or dropped)"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacklogEntry {
    #[serde(flatten)]
    pub item: BacklogItem,
    pub state: BacklogState,
    pub task_id: Option<crate::TaskId>,
    pub taken_by: Option<String>,
    pub taken_at: Option<DateTime<Utc>>,
    pub posted_by: String,
    /// Titles of the items in `after` that are not merged yet; empty: nothing to wait for.
    #[serde(default)]
    pub waiting_on: Vec<String>,
    #[serde(default)]
    pub target_id: Option<Uuid>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    #[serde(default)]
    pub accepted_by: Option<String>,
    #[serde(default)]
    pub accepted_at: Option<DateTime<Utc>>,
}

/// Backlog items count toward at most one target. A target is never deleted: it is done or
/// dropped, and can be made active again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub id: Uuid,
    pub repo: String,
    pub title: String,
    /// The slug of the title: how `--target` and the API name it besides its id.
    pub slug: String,
    pub detail: String,
    pub status: TargetStatus,
    pub due: Option<chrono::NaiveDate>,
    pub created_by: String,
    pub created_at: DateTime<Utc>,
    /// Backlog items that count toward it, dropped and proposed ones left out.
    pub items: i64,
    pub queued: i64,
    /// Taken, and their task is not merged yet.
    pub working: i64,
    /// Taken, and their task merged.
    pub merged: i64,
    /// Proposed items that would count toward it once accepted (not in `items`).
    #[serde(default)]
    pub proposed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewTarget {
    pub repo: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    pub due: Option<chrono::NaiveDate>,
    pub created_by: String,
}

/// Longest target title (the same bound as the column's check).
pub const TARGET_TITLE_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetStatus {
    Active,
    Done,
    Dropped,
}

impl TargetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TargetStatus::Active => "active",
            TargetStatus::Done => "done",
            TargetStatus::Dropped => "dropped",
        }
    }
}

impl std::str::FromStr for TargetStatus {
    type Err = crate::AvError;
    fn from_str(s: &str) -> crate::Result<Self> {
        match s {
            "active" => Ok(TargetStatus::Active),
            "done" => Ok(TargetStatus::Done),
            "dropped" => Ok(TargetStatus::Dropped),
            other => Err(crate::AvError::Invalid(format!(
                "unknown target status {other:?} (active, done or dropped)"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HandedOff {
    pub task: crate::Task,
    pub needs: Vec<String>,
    pub prefer: Option<String>,
    /// When the tags were set: the start of the reserve window.
    pub since: DateTime<Utc>,
}

/// An open task whose owner went quiet: its lease expired, or it never had one and is older than
/// a lease. `since` is when it became free to take: the start of its reserve window.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stale {
    pub task: crate::Task,
    pub since: DateTime<Utc>,
}

pub fn clean_tag(tag: &str) -> crate::Result<String> {
    let t = tag.trim().to_lowercase();
    if t.is_empty() {
        return Err(crate::AvError::Invalid("a tag must not be blank".into()));
    }
    Ok(t)
}

pub const DEFAULT_RESERVE_SECS: i64 = 600;

impl Profile {
    pub fn can_do(&self, needs: &[String]) -> bool {
        needs
            .iter()
            .all(|n| self.best.contains(n) || self.can.contains(n))
    }

    pub fn score(&self, needs: &[String]) -> u32 {
        needs
            .iter()
            .map(|n| {
                if self.best.contains(n) {
                    2
                } else {
                    u32::from(self.can.contains(n))
                }
            })
            .sum()
    }
}

pub fn resolve<'a>(profiles: &'a [Profile], name: &str) -> Option<&'a Profile> {
    profiles.iter().find(|p| p.name == name).or_else(|| {
        profiles
            .iter()
            .find(|p| p.aliases.iter().any(|a| a == name))
    })
}

pub fn is_paused(profiles: &[Profile], name: &str) -> bool {
    resolve(profiles, name).is_some_and(|p| p.paused)
}

pub fn rank(item: &BacklogItem, profiles: &[Profile]) -> Vec<String> {
    let mut able: Vec<&Profile> = profiles
        .iter()
        .filter(|p| !p.paused && p.can_do(&item.needs))
        .collect();
    able.sort_by(|a, b| {
        b.score(&item.needs)
            .cmp(&a.score(&item.needs))
            .then(a.cost_rank.cmp(&b.cost_rank))
            .then(a.name.cmp(&b.name))
    });
    let mut out: Vec<String> = Vec::new();
    if let Some(p) = &item.prefer
        && !is_paused(profiles, p)
    {
        out.push(p.clone());
    }
    for p in able {
        if !out.contains(&p.name) {
            out.push(p.name.clone());
        }
    }
    out
}

fn reserved_for(item: &BacklogItem, ranked: &[String], now: DateTime<Utc>) -> Option<String> {
    // a reserve of more seconds than a date holds never ends
    let open = Duration::try_seconds(item.reserve_secs.max(0))
        .and_then(|reserve| item.created_at.checked_add_signed(reserve));
    if open.is_some_and(|open| now >= open) {
        return None;
    }
    ranked.first().cloned()
}

/// May `agent` (a profile name; unknown names have no profile) take `item` at `now`?
pub fn eligible(agent: &str, item: &BacklogItem, profiles: &[Profile], now: DateTime<Utc>) -> bool {
    if is_paused(profiles, agent) {
        return false;
    }
    let ranked = rank(item, profiles);
    match reserved_for(item, &ranked, now) {
        // Inside the reserve window only the top-ranked agent may take it. With no candidate at
        // all (no profiles) nobody holds it, so anyone may.
        Some(holder) => holder == agent,
        None if ranked.is_empty() => item.needs.is_empty(),
        None => {
            item.needs.is_empty() && resolve(profiles, agent).is_none()
                || ranked.iter().any(|r| r == agent)
        }
    }
}

/// The items `agent` may take now, best first: those it ranks first on, then higher priority,
/// then older, then by id. The first one is the item to hand out.
pub fn order_for<'a>(
    agent: &str,
    items: &'a [BacklogItem],
    profiles: &[Profile],
    now: DateTime<Utc>,
) -> Vec<&'a BacklogItem> {
    order_for_excluding(agent, items, profiles, now, &HashMap::new())
}

/// `order_for`, where `excluded` names an agent per item (by item id) that may not take it: the
/// agent that handed a task off. It neither takes the item nor holds its reserve window, so the
/// window goes to the best of the others.
pub fn order_for_excluding<'a>(
    agent: &str,
    items: &'a [BacklogItem],
    profiles: &[Profile],
    now: DateTime<Utc>,
    excluded: &HashMap<Uuid, String>,
) -> Vec<&'a BacklogItem> {
    let mut out: Vec<(bool, &BacklogItem)> = Vec::new();
    for i in items {
        let others: Vec<Profile>;
        let profiles = match excluded.get(&i.id) {
            Some(ex) if ex == agent => continue,
            Some(ex) => {
                others = profiles.iter().filter(|p| &p.name != ex).cloned().collect();
                &others[..]
            }
            None => profiles,
        };
        if eligible(agent, i, profiles, now) {
            out.push((rank(i, profiles).first().is_some_and(|r| r == agent), i));
        }
    }
    out.sort_by(|(af, a), (bf, b)| {
        bf.cmp(af)
            .then(b.priority.cmp(&a.priority))
            .then(a.created_at.cmp(&b.created_at))
            .then(a.id.cmp(&b.id))
    });
    out.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }

    fn profile(name: &str, best: &[&str], can: &[&str], cost: i32) -> Profile {
        Profile {
            name: name.into(),
            best: tags(best),
            can: tags(can),
            cost_rank: cost,
            aliases: vec![],
            max_open: None,
            managed_by: None,
            paused: false,
        }
    }

    fn profiles() -> Vec<Profile> {
        vec![
            profile("grok", &["image"], &["ui"], 2),
            profile("claude", &["code", "tests"], &["docs", "ui"], 4),
            profile("muse", &[], &["code", "docs"], 1),
            profile("codex", &["math"], &["code"], 3),
        ]
    }

    fn t0() -> DateTime<Utc> {
        "2026-10-31T12:00:00Z".parse().unwrap()
    }

    fn item(n: u128, needs: &[&str]) -> BacklogItem {
        BacklogItem {
            id: Uuid::from_u128(n),
            repo: "r".into(),
            title: format!("t{n}"),
            goal: "g".into(),
            needs: tags(needs),
            prefer: None,
            priority: 0,
            reserve_secs: DEFAULT_RESERVE_SECS,
            created_at: t0(),
            after: vec![],
        }
    }

    #[test]
    fn untagged_work_goes_to_the_cheapest_agent() {
        assert_eq!(rank(&item(1, &[]), &profiles())[0], "muse");
    }

    #[test]
    fn tags_pick_the_best_agent_then_the_cheaper_one() {
        let p = profiles();
        assert_eq!(rank(&item(1, &["image"]), &p), ["grok"]);
        assert_eq!(rank(&item(1, &["math"]), &p), ["codex"]);
        assert_eq!(rank(&item(1, &["code"]), &p), ["claude", "muse", "codex"]);
    }

    #[test]
    fn a_reserve_longer_than_a_date_holds_never_ends() {
        let p = profiles();
        let mut it = item(1, &["code"]);
        for reserve_secs in [i64::MAX, i64::MAX / 1000, 10_000_000_000_000] {
            it.reserve_secs = reserve_secs;
            assert!(eligible("claude", &it, &p, t0()));
            assert!(!eligible("codex", &it, &p, t0() + Duration::days(1000)));
        }
    }

    #[test]
    fn an_agent_must_have_every_need() {
        let p = profiles();
        assert_eq!(rank(&item(1, &["code", "ui"]), &p), ["claude"]);
        assert!(rank(&item(1, &["image", "math"]), &p).is_empty());
    }

    #[test]
    fn prefer_ranks_first_even_without_the_tags() {
        let mut i = item(1, &["image"]);
        i.prefer = Some("claude".into());
        assert_eq!(rank(&i, &profiles()), ["claude", "grok"]);
    }

    #[test]
    fn only_the_top_agent_may_take_an_item_inside_its_reserve_window() {
        let p = profiles();
        let i = item(1, &["code"]);
        let now = t0() + Duration::seconds(10);
        assert!(eligible("claude", &i, &p, now));
        assert!(!eligible("muse", &i, &p, now));
        assert!(!eligible("grok", &i, &p, now));
    }

    #[test]
    fn after_the_reserve_window_any_agent_that_can_do_it_may() {
        let p = profiles();
        let i = item(1, &["code"]);
        let later = t0() + Duration::seconds(DEFAULT_RESERVE_SECS);
        assert!(eligible("claude", &i, &p, later));
        assert!(eligible("muse", &i, &p, later));
        assert!(eligible("codex", &i, &p, later));
        assert!(!eligible("grok", &i, &p, later));
    }

    #[test]
    fn an_agent_without_a_profile_takes_only_untagged_work_after_the_window() {
        let p = profiles();
        let later = t0() + Duration::seconds(DEFAULT_RESERVE_SECS + 1);
        assert!(eligible("stranger", &item(1, &[]), &p, later));
        assert!(!eligible("stranger", &item(2, &["code"]), &p, later));
        let early = t0() + Duration::seconds(1);
        assert!(!eligible("stranger", &item(1, &[]), &p, early));
    }

    #[test]
    fn with_no_profiles_anyone_takes_untagged_work_and_nobody_tagged_work() {
        let now = t0() + Duration::seconds(1);
        assert!(eligible("anyone", &item(1, &[]), &[], now));
        assert!(!eligible("anyone", &item(2, &["code"]), &[], now));
    }

    #[test]
    fn a_zero_reserve_opens_the_item_at_once() {
        let mut i = item(1, &["code"]);
        i.reserve_secs = 0;
        assert!(eligible("muse", &i, &profiles(), t0()));
    }

    #[test]
    fn order_prefers_items_the_agent_ranks_first_then_priority_then_age() {
        let p = profiles();
        let later = t0() + Duration::seconds(DEFAULT_RESERVE_SECS + 1);
        let mut urgent = item(1, &["docs"]); // claude can, muse can: muse ranks first
        urgent.priority = 9;
        let mut code = item(2, &["code"]); // claude ranks first
        code.created_at = t0() + Duration::seconds(5);
        let old_code = item(3, &["code"]);
        let items = vec![urgent.clone(), code.clone(), old_code.clone()];
        let ids: Vec<Uuid> = order_for("claude", &items, &p, later)
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(ids, [old_code.id, code.id, urgent.id]);
    }

    #[test]
    fn order_is_deterministic_for_equal_items() {
        let p = profiles();
        let a = item(7, &[]);
        let b = item(3, &[]);
        let now = t0() + Duration::seconds(1);
        let one: Vec<Uuid> = order_for("muse", &[a.clone(), b.clone()], &p, now)
            .iter()
            .map(|i| i.id)
            .collect();
        let two: Vec<Uuid> = order_for("muse", &[b, a], &p, now)
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(one, two);
        assert_eq!(one[0], Uuid::from_u128(3));
    }

    #[test]
    fn aliases_resolve_to_the_profile() {
        let mut p = profiles();
        p[3].aliases = tags(&["codex-mcp-client"]);
        assert_eq!(resolve(&p, "codex-mcp-client").unwrap().name, "codex");
        assert_eq!(resolve(&p, "grok").unwrap().name, "grok");
        assert!(resolve(&p, "nobody").is_none());
    }

    #[test]
    fn an_excluded_agent_neither_takes_an_item_nor_holds_its_window() {
        // claude hands off code work: claude would rank first, but it may not take its own task
        let it = item(1, &["code"]);
        let ex: HashMap<Uuid, String> = [(it.id, "claude".to_string())].into();
        let items = [it];
        let now = t0(); // inside the reserve window
        assert!(order_for_excluding("claude", &items, &profiles(), now, &ex).is_empty());
        // of the others, muse (can code, cost 1) beats codex (can code, cost 3): muse holds it
        assert_eq!(
            order_for_excluding("muse", &items, &profiles(), now, &ex).len(),
            1
        );
        assert!(order_for_excluding("codex", &items, &profiles(), now, &ex).is_empty());
        // without the exclusion claude holds the window and muse waits
        assert!(order_for("muse", &items, &profiles(), now).is_empty());
    }

    #[test]
    fn a_paused_profile_ranks_nowhere_and_holds_no_reserve() {
        let mut p = profiles();
        p[1].paused = true;
        let it = item(1, &["code"]);
        assert_eq!(rank(&it, &p), ["muse", "codex"]);
        let now = t0();
        assert!(eligible("muse", &it, &p, now));
        assert!(!eligible("claude", &it, &p, now));
        assert!(!eligible("claude", &it, &p, now + Duration::seconds(601)));

        p[1].paused = false;
        assert_eq!(rank(&it, &p), ["claude", "muse", "codex"]);
        assert!(eligible("claude", &it, &p, now));
        assert!(!eligible("muse", &it, &p, now));
    }

    #[test]
    fn a_paused_prefer_is_treated_as_absent() {
        let mut p = profiles();
        p[0].paused = true;
        let mut it = item(1, &["code"]);
        it.prefer = Some("grok".into());
        assert_eq!(rank(&it, &p), ["claude", "muse", "codex"]);
        assert!(eligible("claude", &it, &p, t0()));
    }

    #[test]
    fn a_paused_agent_takes_nothing_even_when_every_profile_is_paused() {
        let mut p = profiles();
        for x in &mut p {
            x.paused = true;
        }
        let it = item(1, &[]);
        assert!(rank(&it, &p).is_empty());
        assert!(!eligible("muse", &it, &p, t0()));
        assert!(eligible("stranger", &it, &p, t0()));
    }

    #[test]
    fn a_profile_without_paused_reads_as_not_paused() {
        let p: Profile = serde_json::from_str(r#"{"name":"muse","cost_rank":1}"#).unwrap();
        assert!(!p.paused);
    }
}
