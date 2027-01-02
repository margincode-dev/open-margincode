//! A session start shows the project's notes whole while there is room, not a few chosen ones:
//! nobody knows yet what will be asked, and agents given all notes settled more of what a request
//! left open than agents given the best few.

use margincode_core::{AgentFamily, Tier};

use crate::assemble::{UNMERGED, is_marked};
use crate::budget::{Item, Section, with_margin};
use crate::ledger::sent_line;
use crate::render::Shown;
use crate::score::GOAL_LEAD_SCORE;
use crate::tokens::estimate_tokens;

/// Claude Code puts at most 10,000 characters of a hook's output before the agent, and of a longer
/// one only the first 2,000. The rest is for what comes below the pack: an extension's paragraph
/// (`margincode_daemon::BESIDE_MEMORY_MAX`) and the hook's own lines.
pub(crate) const MAX_CHARS: usize = 8_400;
/// Most characters of notes, and of the constitution, which comes first.
const NOTES_CHARS: usize = 6_900;
/// What the line above the notes takes more where it explains the mark (`render::WHOLE_MARKED`).
const MARK_CHARS: usize = 200;
/// And what the section of work not merged yet takes, its heading and `render::UNMERGED_HINT`.
const UNMERGED_CHARS: usize = 510;
/// Of them, most for the answers of a person in all their words before any other note is counted.
const SAID_CHARS: usize = 2_400;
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

/// Marks the notes to show: what a person said first, whatever its age, then those on work not merged
/// yet, then the newest. Each has its summary, an answer all its words, and in the same order the
/// others are shown in full while there is room left. `None` when there is none that the session was
/// not sent before.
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
    let said = |i: &Item| is_marked(i.text(Tier::Full));
    if notes.iter().any(|i| said(i)) {
        left = left.saturating_sub(MARK_CHARS);
    }
    if notes.iter().any(|i| i.reason == UNMERGED) {
        left = left.saturating_sub(UNMERGED_CHARS);
    }
    notes.sort_by(|a, b| a.tie_key().cmp(&b.tie_key()));
    // what no search finds goes first, and leaves room for the rest
    let (answers, notes): (Vec<_>, Vec<_>) = notes.into_iter().partition(|i| said(i));
    let (mut first, rest): (Vec<_>, Vec<_>) = notes.into_iter().partition(|i| i.reason == UNMERGED);
    let late = first.split_off(first.len().min(UNMERGED_FIRST));
    let mut notes: Vec<&mut Item> = (answers.into_iter())
        .chain(first)
        .chain(rest)
        .chain(late)
        .collect();
    let all = notes.len();
    let chars = |i: &Item, t: Tier| i.text(t).chars().count() + 1;
    let mut for_said = SAID_CHARS;
    // the least each note is shown with: what a person said keeps all its words
    let least: Vec<Tier> = (notes.iter())
        .map(|i| match chars(i, Tier::Full) {
            full if said(i) && full <= for_said => {
                for_said -= full;
                Tier::Full
            }
            _ => Tier::Summary,
        })
        .collect();
    let fits = (notes.iter().zip(&least))
        .take_while(|(i, tier)| {
            let fits = chars(i, **tier) <= left;
            left = left.saturating_sub(chars(i, **tier));
            fits
        })
        .count();
    notes.truncate(fits);
    let mut kept = vec![];
    for (i, least) in notes.iter_mut().zip(least) {
        let more = chars(i, Tier::Full).saturating_sub(chars(i, least));
        if more <= left {
            left -= more;
        } else {
            i.tiers[Tier::Full as usize] = i.tiers[Tier::Summary as usize].clone();
        }
        kept.push((i.id.clone(), i.tiers.clone()));
        // at every tier, so that the allocator keeps room for this text and never cuts the note
        i.tiers = std::array::from_fn(|_| i.text(Tier::Full).to_owned());
        i.required = true;
        if said(i) {
            // first in the pack, and so the last that `fit` takes out
            i.score = i.score.max(GOAL_LEAD_SCORE);
            i.order = Some(format!("\0{}", i.tie_key().0));
        }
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
