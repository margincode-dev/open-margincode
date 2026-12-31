//! Work on a workspace's files, kept to a few directories by the kernel (Landlock, Linux 5.19).
//!
//! Whoever works in a workspace can swap a file or a directory for a symlink between jj's look at
//! it and its open, and the daemon would read or write what the link names. jj goes by path, so
//! nothing it checks first closes that; the kernel checks the file that was opened.

#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(not(target_os = "linux"))]
use other as imp;

/// Whether the kernel can confine the daemon's work on workspaces.
pub use imp::available;
/// Runs `f` on threads that open files beneath `write` and, to read, beneath `read` only (one
/// that is missing is left out). Without Landlock `f` runs unconfined: see [`available`].
pub(crate) use imp::within;

#[cfg(not(target_os = "linux"))]
mod other {
    use std::path::Path;

    use margincode_core::Result;

    pub fn available() -> bool {
        false
    }

    pub(crate) fn within<T: Send>(
        _write: &[&Path],
        _read: &[&Path],
        f: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        f()
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;
    use std::sync::LazyLock;

    use landlock::{
        ABI, Access as _, AccessFs, CompatLevel, Compatible as _, Ruleset, RulesetAttr as _,
        RulesetCreatedAttr as _, RulesetError, RulesetStatus, path_beneath_rules,
    };
    use margincode_core::{AvError, Result};

    /// Threads for jj's walk of a workspace, which mostly waits for the disk.
    const WALKERS: usize = 4;

    /// The machine's time zone, which jj writes into a commit.
    const TIME_ZONE: &[&str] = &[
        "/etc/localtime",
        "/etc/timezone",
        "/etc/zoneinfo",
        "/usr/share/zoneinfo",
        "/usr/share/lib/zoneinfo",
        "/share/zoneinfo",
    ];

    static AVAILABLE: LazyLock<bool> =
        LazyLock::new(|| on_a_thread(|| restrict(&[], &[])).unwrap_or(false));

    pub fn available() -> bool {
        *AVAILABLE
    }

    pub(crate) fn within<T: Send>(
        write: &[&Path],
        read: &[&Path],
        f: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        if !available() {
            return f();
        }
        on_a_thread(|| {
            if !restrict(write, read).map_err(failed)? {
                return Err(failed("the kernel did not take the rules"));
            }
            // jj walks a workspace on rayon's threads: a pool started from the confined thread
            // inherits its limits, and the process's own pool never gets them
            rayon::ThreadPoolBuilder::new()
                .num_threads(WALKERS)
                .build()
                .map_err(failed)?
                .install(f)
        })
    }

    fn on_a_thread<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|s| {
            s.spawn(f)
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    /// Confines the calling thread, for good; false when the kernel cannot. It has to know
    /// `Refer` (ABI 2): under a ruleset of ABI 1 every rename between directories is refused, and
    /// git's object store needs those.
    fn restrict(write: &[&Path], read: &[&Path]) -> std::result::Result<bool, RulesetError> {
        let all = AccessFs::from_all(ABI::V3);
        let look = AccessFs::ReadFile | AccessFs::ReadDir;
        let status = Ruleset::default()
            .set_compatibility(CompatLevel::SoftRequirement)
            .handle_access(AccessFs::Refer)?
            .set_compatibility(CompatLevel::BestEffort)
            .handle_access(all)?
            .create()?
            .add_rules(path_beneath_rules(write, all))?
            .add_rules(path_beneath_rules(read, look))?
            .add_rules(path_beneath_rules(TIME_ZONE, look))?
            .restrict_self()?;
        Ok(status.ruleset != RulesetStatus::NotEnforced)
    }

    fn failed(e: impl std::fmt::Display) -> AvError {
        AvError::Vcs(format!("confining work on a workspace: {e}"))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn work_reaches_the_directories_given_and_nothing_else() {
        if !available() {
            eprintln!("skipped: no Landlock here");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        for name in ["write", "read", "other"] {
            std::fs::create_dir(at(name)).unwrap();
            std::fs::write(at(name).join("f"), name).unwrap();
        }
        std::fs::create_dir(at("write/sub")).unwrap();
        let zone = std::fs::read("/etc/localtime").is_ok();
        within(&[&at("write"), &at("missing")], &[&at("read")], || {
            // on the pool's threads too
            rayon::join(
                || std::fs::read(at("other/f")).unwrap_err(),
                || std::fs::read(at("other/f")).unwrap_err(),
            );
            std::fs::read(at("read/f")).unwrap();
            std::fs::write(at("read/f"), "x").unwrap_err();
            std::fs::write(at("read/new"), "x").unwrap_err();
            std::fs::write(at("write/new"), "x").unwrap();
            std::fs::rename(at("write/new"), at("write/sub/new")).unwrap();
            assert_eq!(std::fs::read("/etc/localtime").is_ok(), zone);
            Ok(())
        })
        .unwrap();
        std::fs::read(at("other/f")).unwrap();
    }
}
