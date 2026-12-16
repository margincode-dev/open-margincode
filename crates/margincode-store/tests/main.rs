//! One test binary for the crate (`cargo test -p margincode-store --test it MODULE::NAME`): each
//! file here is a module, so the workspace links one executable per crate instead of one per
//! file (Plan 12: build output is the disk agents spend).

mod constitution;
mod extension;
mod migrations_frozen;
mod outbox;
mod outcomes;
mod private;
mod repos;
mod routing;
mod secrets;
mod sessions;
mod store;
mod targets;
mod verdicts;
