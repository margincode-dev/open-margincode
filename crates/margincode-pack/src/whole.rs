//! A session start shows the project's notes whole while there is room, not a few chosen ones:
//! nobody knows yet what will be asked, and agents given all notes settled more of what a request
//! left open than agents given the best few.

use margincode_core::{AgentFamily, Tier};

use crate::assemble::UNMERGED;
use crate::budget::{Item, Section, with_margin};
use crate::ledger::sent_line;
use crate::render::Shown;
use crate::tokens::estimate_tokens;

/// Claude Code puts at most 10,000 characters of a hook's output before the agent, and of a longer
/// one only the first 2,000. The rest is for what comes below the pack: an extension's paragraph
/// (`margincode_daemon::BESIDE_MEMORY_MAX`) and the hook's own lines.
pub(crate) const MAX_CHARS: usize = 8_400;
/// Most characters of notes, and of the constitution, which comes first.
const NOTES_CHARS: usize = 6_900;
/// More notes than this never fit `NOTES_CHARS`.
pub(crate) const MAX_NOTES: usize = 80;
/// So many of the notes on work not merged yet are sure of their place before older ones.
const UNMERGED_FIRST: usize = 8;
/// Tokens for everything else: the task's line, conventions, live work, the footer.
const REST_TOKENS: u32 = 300;

/// The budget a session start has when nobody set one.
const DEFAULT_BUDGET: u32 = 800;

/// Whether a session start asked for with this budget shows the notes whole: only at the default,
/// since any other is how much a person wants.
pub(crate) fn wanted(budget: u32) -> bool {
    budget == DEFAULT_BUDGET
}

pub(crate) struct Whole {
    pub(crate) shown: Shown,
    /// The id and the texts of each note to show.
    kept: Vec<(String, [String; 3])>,
}

/// Marks the notes to show: those on work not merged yet, then newest first, each with its summary,
/// and the newest of them in full while the others still fit. `None` when there is none that the
/// session was not sent before.
pub(crate) fn take(items: &mut [Item]) -> Option<Whole> {
    let constitution: usize = (items.iter())
        .filter(|i| i.section == Section::Constitution)
        .map(|i| i.text(Tier::Full).chars().count())
        .sum();
    let mut left = NOTES_CHARS.saturating_sub(constitution);
    let mut notes: Vec<&mut Item> = (items.iter_mut())
        .filter(|i| {
            matches!(i.reason, "newest" | UNMERGED) && i.text(Tier::Full) != sent_line(&i.id)
        })
        .collect();
    notes.sort_by(|a, b| a.tie_key().cmp(&b.tie_key()));
    // what no search finds goes first, and leaves room for the rest
    let (mut first, rest): (Vec<_>, Vec<_>) = notes.into_iter().partition(|i| i.reason == UNMERGED);
    let late = first.split_off(first.len().min(UNMERGED_FIRST));
    let mut notes: Vec<&mut Item> = first.into_iter().chain(rest).chain(late).collect();
    let all = notes.len();
    let chars = |i: &Item, t: Tier| i.text(t).chars().count() + 1;
    let fits = (notes.iter())
        .take_while(|i| {
            let fits = chars(i, Tier::Summary) <= left;
            left = left.saturating_sub(chars(i, Tier::Summary));
            fits
        })
        .count();
    notes.truncate(fits);
    let mut kept = vec![];
    for i in &mut notes {
        let more = chars(i, Tier::Full).saturating_sub(chars(i, Tier::Summary));
        if more <= left {
            left -= more;
        } else {
            i.tiers[Tier::Full as usize] = i.tiers[Tier::Summary as usize].clone();
        }
        kept.push((i.id.clone(), i.tiers.clone()));
        // at every tier, so that the allocator keeps room for this text and never cuts the note
        i.tiers = std::array::from_fn(|_| i.text(Tier::Full).to_owned());
        i.required = true;
    }
    let shown = if fits == all {
        Shown::All
    } else {
        Shown::Newest
    };
    (!kept.is_empty()).then_some(Whole { shown, kept })
}

impl Whole {
    /// The budget that holds these notes, the constitution and a little more.
    pub(crate) fn room(&self, items: &[Item], family: AgentFamily) -> u32 {
        let kept: u32 = (items.iter())
            .filter(|i| {
                i.section == Section::Constitution || self.kept.iter().any(|(id, _)| *id == i.id)
            })
            .map(|i| estimate_tokens(i.text(Tier::Full), family))
            .sum();
        with_margin(kept + REST_TOKENS)
    }

    /// Gives the chosen notes their own texts back: the session ledger reads them.
    pub(crate) fn restore(self, chosen: &mut [(Item, Tier)]) {
        for (id, tiers) in self.kept {
            if let Some((item, tier)) = chosen.iter_mut().find(|(i, _)| i.id == id) {
                (item.tiers, *tier) = (tiers, Tier::Full);
            }
        }
    }
}
