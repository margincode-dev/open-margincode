//! Whether two unmerged versions of one file will merge, found out in memory while both are still
//! being written. Pure, like `patch.rs`: the same line diff and the same rule for a hunk that jj
//! uses when it merges files (`jj_lib::files`), so the answer is the merge's own.

use std::ops::RangeInclusive;

use jj_lib::diff::{ContentDiff, DiffHunkKind};
use jj_lib::merge::{SameChange, trivial_merge};

/// One side: the file where the work started from and as it is now. An absent file is empty.
#[derive(Clone, Copy, Debug)]
pub struct Side<'a> {
    pub base: &'a [u8],
    pub head: &'a [u8],
}

/// The 1-based lines of `ours.head` that do not merge once `theirs` is on `main` too. Lines that
/// already do not merge with `main` alone are left out: for those ask with `main` as `theirs`.
/// Where `ours` only deleted lines, the range is the line before them.
pub fn clashes(main: &[u8], ours: Side, theirs: Side) -> Vec<RangeInclusive<usize>> {
    // the first input is what the others are aligned to
    let diff = ContentDiff::by_line([ours.base, theirs.base, main, ours.head, theirs.head]);
    let mut found = vec![];
    let mut line = 0; // lines of `ours.head` before this hunk
    for hunk in diff.hunks() {
        let [our_base, their_base, main, our_head, their_head] = hunk.contents[..] else {
            unreachable!("five inputs");
        };
        let lines = our_head.split_inclusive(|b| *b == b'\n').count();
        let merges = |terms: &[_]| trivial_merge(terms, SameChange::Accept).is_some();
        if hunk.kind == DiffHunkKind::Different
            && merges(&[main, our_base, our_head])
            && merges(&[main, their_base, their_head])
            && !merges(&[main, our_base, our_head, their_base, their_head])
        {
            found.push(match lines {
                0 => line.max(1)..=line.max(1),
                n => line + 1..=line + n,
            });
        }
        line += lines;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "a\nb\nc\nd\ne\nf\ng\n";

    fn at(main: &str, ours: (&str, &str), theirs: (&str, &str)) -> Vec<RangeInclusive<usize>> {
        let ours = Side {
            base: ours.0.as_bytes(),
            head: ours.1.as_bytes(),
        };
        let theirs = Side {
            base: theirs.0.as_bytes(),
            head: theirs.1.as_bytes(),
        };
        clashes(main.as_bytes(), ours, theirs)
    }

    #[test]
    fn the_same_line_changed_two_ways_clashes() {
        let ours = "new\na\nb\nc\nOURS\ne\nf\ng\n";
        let theirs = "a\nb\nc\nTHEIRS\ne\nf\ng\n";
        assert_eq!(at(BASE, (BASE, ours), (BASE, theirs)), [5..=5]);
        assert_eq!(at(BASE, (BASE, theirs), (BASE, ours)), [4..=4]);
    }

    #[test]
    fn lines_apart_and_the_same_edit_merge() {
        let ours = "a\nB\nc\nd\ne\nf\ng\n";
        let theirs = "a\nb\nc\nd\ne\nF\ng\n";
        assert!(at(BASE, (BASE, ours), (BASE, theirs)).is_empty());
        assert!(at(BASE, (BASE, ours), (BASE, ours)).is_empty());
        assert!(at(BASE, (BASE, BASE), (BASE, theirs)).is_empty());
    }

    #[test]
    fn a_deletion_against_an_edit_clashes_at_the_line_before_it() {
        let ours = "a\nb\nc\ne\nf\ng\n";
        let theirs = "a\nb\nc\nD\ne\nf\ng\n";
        assert_eq!(at(BASE, (BASE, ours), (BASE, theirs)), [3..=3]);
        assert_eq!(at(BASE, (BASE, ""), (BASE, theirs)), [1..=1]);
    }

    #[test]
    fn two_new_files_of_one_name_clash() {
        assert_eq!(at("", ("", "x\ny\n"), ("", "z\n")), [1..=2]);
    }

    #[test]
    fn tasks_started_from_different_mains_compare_what_they_changed() {
        // main got a line on top after `theirs` started: that is neither side's work
        let main = "top\na\nb\nc\nd\ne\nf\ng\n";
        let ours = "top\na\nb\nc\nd\ne\nF\ng\n";
        let theirs = "a\nB\nc\nd\ne\nf\ng\n";
        assert!(at(main, (main, ours), (BASE, theirs)).is_empty());
        let same_line = "a\nb\nc\nd\ne\nTHEIRS\ng\n";
        assert_eq!(at(main, (main, ours), (BASE, same_line)), [7..=7]);
    }

    #[test]
    fn main_as_the_other_side_shows_what_a_sync_would_conflict_on() {
        let main = "a\nb\nc\nMAIN\ne\nf\ng\n";
        let ours = "a\nb\nc\nOURS\ne\nf\ng\n";
        assert_eq!(at(BASE, (BASE, ours), (BASE, main)), [4..=4]);
        // and with a third task, that clash is main's, not the task's
        let theirs = "a\nb\nc\nTHEIRS\ne\nf\ng\n";
        assert!(at(main, (BASE, ours), (BASE, theirs)).is_empty());
    }

    /// A file of a few distinct lines, and an edit of it: some lines replaced, dropped or added.
    fn edited() -> impl proptest::strategy::Strategy<Value = Vec<u8>> {
        use proptest::prelude::*;
        proptest::collection::vec(0u8..12, 8).prop_map(|ops| {
            let mut out = vec![];
            for (i, op) in ops.into_iter().enumerate() {
                match op {
                    0 => {}
                    1 | 2 => out.extend(format!("edit {op} of {i}\n").bytes()),
                    3 => out.extend(format!("line {i}\nadded after {i}\n").bytes()),
                    _ => out.extend(format!("line {i}\n").bytes()),
                }
            }
            out
        })
    }

    proptest::proptest! {
        #[test]
        fn it_answers_as_the_two_merges_would(ours in edited(), theirs in edited()) {
            use jj_lib::files::{FileMergeHunkLevel, try_merge};
            use jj_lib::merge::Merge;
            use jj_lib::tree_merge::MergeOptions;
            let base: Vec<u8> = (0..8).flat_map(|i| format!("line {i}\n").into_bytes()).collect();
            let options = MergeOptions {
                hunk_level: FileMergeHunkLevel::Line,
                same_change: SameChange::Accept,
            };
            let merges = try_merge(
                &Merge::from_vec(vec![theirs.clone(), base.clone(), ours.clone()]),
                &options,
            )
            .is_some();
            let side = |head| Side { base: &base, head };
            let found = clashes(&base, side(&ours), side(&theirs));
            proptest::prop_assert_eq!(found.is_empty(), merges, "{:?}", found);
        }
    }
}
