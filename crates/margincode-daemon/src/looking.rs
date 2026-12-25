//! Which agents look for work right now (`next`, waiting or asked over and over), so an extension
//! can tell a person who will take a queued task (`AppState::looking`). In memory only: they ask
//! again within a minute.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::AppState;
use crate::ext::{Caller, current_caller};

/// The session names `av` asks a dry run under: `av watch` and a task's Stop hook, which take what
/// they find, and `av hook idle`, which has the agent ask its person first.
const TAKE: [&str; 2] = ["av-watch", "av-hook"];
const ASK: &str = "av-idle";

/// Longer than `av hook idle` waits between two looks.
const KEPT_FOR: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Looking {
    pub agent: String,
    /// The one project it looks in; `None` looks in all.
    pub repo: Option<String>,
    /// Takes what it finds; else it asks its person first.
    pub takes: bool,
    /// Takes only its own person's work (`own` of `next`).
    pub own: bool,
    #[serde(skip)]
    pub caller: Option<Caller>,
}

pub(crate) type Seen = Arc<Mutex<HashMap<Looking, Instant>>>;

/// What a `next` call of `agent` says about it: `None` for a single look.
pub(crate) fn of(
    agent: &str,
    repo: Option<&str>,
    session: &str,
    waits: bool,
    own: bool,
) -> Option<Looking> {
    let takes = waits || TAKE.contains(&session);
    (takes || session == ASK).then(|| Looking {
        agent: agent.to_owned(),
        repo: repo.map(str::to_owned),
        takes,
        own,
        caller: current_caller(),
    })
}

impl AppState {
    /// The agents that look for work now, by name.
    pub fn looking(&self) -> Vec<Looking> {
        let mut seen = self.seen_looking.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, at| at.elapsed() < KEPT_FOR);
        let mut all: Vec<Looking> = seen.keys().cloned().collect();
        all.sort_by(|a, b| (&a.agent, &a.repo, a.takes).cmp(&(&b.agent, &b.repo, b.takes)));
        all
    }

    pub(crate) fn saw_looking(&self, who: Looking) {
        let mut seen = self.seen_looking.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, at| at.elapsed() < KEPT_FOR);
        seen.insert(who, Instant::now());
    }

    /// It found work and is busy with it.
    pub(crate) fn stopped_looking(&self, who: &Looking) {
        let mut seen = self.seen_looking.lock().unwrap_or_else(|e| e.into_inner());
        seen.remove(who);
    }
}
