mod apart;
mod bundle;
pub mod clash;
mod confined;
mod jj;
pub mod patch;
/// `.av/sparse`'s rules, public so another `Vcs` (Margincode Cloud's engine) leaves the same
/// paths off disk.
pub mod sparse;

pub use bundle::{bundle_ref, bundle_since, init_bare, unbundle};
pub use confined::available as confinement_available;
pub use jj::{ExecBit, JjVcs, valid_component};
