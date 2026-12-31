//! One test binary for the crate (`cargo test -p margincode-vcs --test it MODULE::NAME`): each
//! file here is a module, so the workspace links one executable per crate instead of one per
//! file (Plan 12: build output is the disk agents spend).

mod bundle;
mod follow;
mod merge;
mod merge_fuzz;
mod patch;
mod sparse;
#[cfg(unix)]
mod swapped;
mod vcs;
