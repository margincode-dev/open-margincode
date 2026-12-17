//! One test binary for the crate (`cargo test -p margincode-pack --test it MODULE::NAME`): each
//! file here is a module, so the workspace links one executable per crate instead of one per
//! file (Plan 12: build output is the disk agents spend).

mod budget;
mod bundle;
mod common;
mod constitution;
mod determinism;
mod injection;
mod pack;
