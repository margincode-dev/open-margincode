//! One test binary for the crate (`cargo test -p margincode-daemon --test it MODULE::NAME`): each
//! file here is a module, so the workspace links one executable per crate instead of one per
//! file (Plan 12: build output is the disk agents spend).

mod api;
mod caller;
mod common;
mod constitution;
mod disk;
mod drafts;
mod dream;
mod embedded_pg;
mod export;
mod follow;
mod history;
mod hosts;
mod import_bundle;
mod import_notes;
mod import_records;
mod import_removed;
mod live;
mod mcp;
mod memory;
mod memory_graph;
mod office;
mod outcomes;
mod outdated;
mod private;
mod provenance;
mod questions;
mod reindex;
mod remote;
mod remove;
mod repo_rules;
mod routing;
mod secrets;
mod seed;
mod serve;
mod sessions;
mod swarm;
mod worker;
