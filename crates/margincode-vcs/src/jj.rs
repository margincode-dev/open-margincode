//! jj-lib backed `Vcs`. Pinned to `jj-lib =0.46.0` (docs: https://docs.rs/jj-lib/0.46.0).
//! This is the only module allowed to import `jj_lib`.
//!
//! Layout under `store_root/<repo>/`:
//!   git/    bare clone of the imported git repo (backend of the jj repo)
//!   main/   the jj "default" workspace that owns `.jj/repo`
//!   trunk   name of the trunk bookmark (e.g. `main`)
//! Task workspaces live at `ws_root/<repo>/<slug>`.
//!
//! Concurrency: every repo has one `RepoLoader` (so one `Store`) shared by all reads and by every
//! workspace this process opens; writes therefore keep that store's cached commit metadata
//! current. Mutations (import, new workspace, snapshot) hold a per-repo mutex. Reads address
//! immutable commits by id and take no lock, so packs and indexing never wait behind a snapshot.
//!
//! `ChangeId` carries the jj *commit id* hex in v1 (immutable reads); stable
//! change-id semantics are deferred to Plan 3.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures::{AsyncReadExt as _, StreamExt as _};
use jj_lib::backend::{CommitId, CopyId, MergedTreeValue, MergedTreeValueExt as _, TreeValue};
use jj_lib::commit::Commit;
use jj_lib::config::{ConfigLayer, ConfigSource, StackedConfig};
use jj_lib::conflict_labels::ConflictLabels;
use jj_lib::conflicts::{
    ConflictMarkerStyle, ConflictMaterializeOptions, MaterializedTreeValue,
    choose_materialized_conflict_marker_len, materialize_merge_result_to_bytes,
    materialize_tree_value,
};
use jj_lib::default_backend_factories::{default_backend_factories, default_working_copy_factory};
use jj_lib::git::{self, GitImportOptions};
use jj_lib::gitignore::GitIgnoreFile;
use jj_lib::matchers::{EverythingMatcher, Matcher, NothingMatcher, Visit};
use jj_lib::merge::Merge;
use jj_lib::merged_tree::MergedTree;
use jj_lib::merged_tree_builder::MergedTreeBuilder;
use jj_lib::object_id::{HexPrefix, ObjectId as _, PrefixResolution};
use jj_lib::op_store::RefTarget;
use jj_lib::ref_name::{RefName, WorkspaceName, WorkspaceNameBuf};
use jj_lib::repo::{ReadonlyRepo, Repo as _, RepoLoader};
use jj_lib::repo_path::{RepoPath, RepoPathBuf};
use jj_lib::rewrite::rebase_commit;
use jj_lib::settings::UserSettings;
use jj_lib::store::Store;
use jj_lib::working_copy::{LockedWorkingCopy, SnapshotOptions};
use jj_lib::workspace::Workspace;
use margincode_core::taskfile::AGENT_IGNORES;
use margincode_core::{
    Advance, AvError, ChangeId, LogEntry, MergeOutcome, RebaseOutcome, RemoteKind, Result, Vcs,
    WorkspaceInfo, without_credentials,
};
use pollster::block_on;

use crate::apart::{self, in_store};
use crate::confined;
use crate::patch::{self, Blob, EXECUTABLE, FILE, FileDiff, SYMLINK};
use crate::sparse;

/// Largest new file the working copy will snapshot (jj's own default is 1 MiB; agents write bigger).
const MAX_NEW_FILE_SIZE: u64 = 256 * 1024 * 1024;

/// Where a new workspace's working-copy commit goes relative to the commit it is created at.
enum WcAt {
    /// A new empty commit on top of it (a new task).
    ChildOf,
    /// The commit itself (a restored task: its head).
    Is,
}

/// Whether a snapshot records a file's executable bit as the workspace has it (jj's
/// `working-copy.exec-bit-change`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExecBit {
    /// Respect it, unless the workspace's filesystem cannot hold it.
    #[default]
    Auto,
    Respect,
    /// Keep each file's mode from the repo (a new file is not executable), and check files out
    /// without the bit. For workspaces edited from Windows through a Docker Desktop bind mount,
    /// where every file the host creates reads as executable.
    Ignore,
}

impl ExecBit {
    fn as_jj(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Respect => "respect",
            Self::Ignore => "ignore",
        }
    }
}

impl std::str::FromStr for ExecBit {
    type Err = AvError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "respect" => Ok(Self::Respect),
            "ignore" => Ok(Self::Ignore),
            v => Err(AvError::Invalid(format!(
                "exec bit must be auto, respect or ignore, got {v}"
            ))),
        }
    }
}

fn verr<E: std::fmt::Display>(e: E) -> AvError {
    AvError::Vcs(e.to_string())
}

struct Inner {
    store_root: PathBuf,
    ws_root: PathBuf,
    exec_bit: ExecBit,
    /// `(name, email)` of every commit; `None` = `Margincode <margincode@localhost>`.
    author: Option<(String, String)>,
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    loaders: Mutex<HashMap<String, RepoLoader>>,
    write_hook: Option<WriteHook>,
}

type WriteHook = Arc<dyn Fn(&str) + Send + Sync>;

/// A workspace the repo knows, with its files not yet written (`Inner::write_files`).
struct Unwritten {
    ws: Workspace,
    op: jj_lib::op_store::OperationId,
    wc: Commit,
    dir: PathBuf,
    slug: String,
}

#[derive(Clone)]
pub struct JjVcs {
    inner: Arc<Inner>,
}

impl JjVcs {
    pub fn new(store_root: PathBuf, ws_root: PathBuf) -> Self {
        Self {
            inner: Arc::new(Inner {
                store_root,
                ws_root,
                exec_bit: ExecBit::default(),
                author: None,
                locks: Mutex::new(HashMap::new()),
                loaders: Mutex::new(HashMap::new()),
                write_hook: None,
            }),
        }
    }

    /// Set before the `JjVcs` is cloned or used.
    pub fn with_exec_bit(mut self, exec_bit: ExecBit) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("with_exec_bit on a JjVcs already cloned")
            .exec_bit = exec_bit;
        self
    }

    /// The author and committer of every commit the daemon writes. Neither may hold `"`, `\`,
    /// `<`, `>` or a control character (`AV_COMMIT_AUTHOR` is checked at start). Set before the
    /// `JjVcs` is cloned or used.
    pub fn with_author(mut self, name: &str, email: &str) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("with_author on a JjVcs already cloned")
            .author = Some((name.to_owned(), email.to_owned()));
        self
    }

    /// Tests only: `hook(slug)` runs just before a create, restore or widen writes that
    /// workspace's files, and half way through a snapshot of a replaced folder. Set before the `JjVcs` is cloned or used.
    #[doc(hidden)]
    pub fn with_write_hook(mut self, hook: impl Fn(&str) + Send + Sync + 'static) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("with_write_hook on a JjVcs already cloned")
            .write_hook = Some(Arc::new(hook));
        self
    }

    /// Runs `f` on a blocking thread holding the per-repo lock (jj-lib futures are driven with `pollster`).
    async fn run<T: Send + 'static>(
        &self,
        repo: &str,
        f: impl FnOnce(&Inner) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.run_then(repo, f, |_, t| Ok(t)).await
    }

    /// Runs `locked` holding the per-repo lock, then `after` on the same thread without it.
    /// `after` may only write the files of one task workspace and commit no operation: the
    /// daemon's `lock_task` keeps other work off that workspace.
    async fn run_then<A: 'static, T: Send + 'static>(
        &self,
        repo: &str,
        locked: impl FnOnce(&Inner) -> Result<A> + Send + 'static,
        after: impl FnOnce(&Inner, A) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        valid_component("repo", repo)?;
        let inner = self.inner.clone();
        let lock = {
            let mut map = inner.locks.lock().unwrap_or_else(|e| e.into_inner());
            map.entry(repo.to_owned()).or_default().clone()
        };
        tokio::task::spawn_blocking(move || {
            let a = {
                let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
                locked(&inner)?
            };
            after(&inner, a)
        })
        .await
        .map_err(verr)?
    }

    /// Runs on a blocking thread without the per-repo lock: a read of immutable data (addressed
    /// by commit id), or work like `run_then`'s `after`.
    async fn read<T: Send + 'static>(
        &self,
        repo: &str,
        f: impl FnOnce(&Inner) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        valid_component("repo", repo)?;
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || f(&inner))
            .await
            .map_err(verr)?
    }
}

fn settings(exec_bit: ExecBit, author: Option<&(String, String)>) -> Result<UserSettings> {
    let (name, email) = author.map_or(("Margincode", "margincode@localhost"), |(n, e)| {
        (n.as_str(), e.as_str())
    });
    let mut config = StackedConfig::with_defaults();
    let layer = ConfigLayer::parse(
        ConfigSource::User,
        &format!(
            "user.name = \"{name}\"\nuser.email = \"{email}\"\n\
             working-copy.exec-bit-change = \"{}\"\n",
            exec_bit.as_jj()
        ),
    )
    .map_err(verr)?;
    config.add_layer(layer);
    UserSettings::from_config_and_home_dir(config, None).map_err(verr)
}

/// What a git child keeps of the daemon's environment: what git, ssh, a credential helper and
/// a proxy need. The rest (an embedding product's secrets among it) never reaches git or a
/// program it starts.
const GIT_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "TMPDIR",
    "XDG_CONFIG_HOME",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "GIT_SSH_VARIANT",
    "SSH_AUTH_SOCK",
    "GIT_SSL_CAINFO",
    "GIT_SSL_CAPATH",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "no_proxy",
];

/// Settings that keep git from running a program a repository's hooks or config names. Given to
/// the local git and, for a path remote, to the receive-pack or upload-pack git starts in the
/// remote repository: a `-c` of the local git does not reach that one.
const NO_PROGRAMS: &str = "-c core.hooksPath=/dev/null -c core.fsmonitor=false \
                           -c core.alternateRefsCommand=true -c receive.denyCurrentBranch=refuse";

/// `git` in `dir` with `GIT_ENV` only, no prompts, no hooks, and only the protocols a backup
/// remote may use.
fn git_command(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir).env_clear();
    for key in GIT_ENV {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "file:git:http:https:ssh")
        .args(NO_PROGRAMS.split_whitespace());
    cmd
}

/// `--receive-pack=...` or `--upload-pack=...` (`program`) for a path remote; nothing for a
/// network one, whose server picks its own program.
fn remote_program(kind: RemoteKind, program: &str) -> Option<String> {
    (kind == RemoteKind::Path).then(|| format!("--{program}=git {NO_PROGRAMS} {program}"))
}

pub(crate) fn git_cmd(dir: &Path, args: &[&str]) -> Result<String> {
    let out = git_command(dir).args(args).output().map_err(verr)?;
    if !out.status.success() {
        return Err(AvError::Vcs(without_credentials(&format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Longest a backup push may take before its git process is killed.
const PUSH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
/// Longest the fetch of `advance_trunk` may take before its git process is killed.
const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

fn remote_arg(remote_url: &str) -> Result<(&str, RemoteKind)> {
    let url = remote_url.trim();
    Ok((url, margincode_core::check_backup_remote(url)?))
}

pub(crate) fn branch_ref(git_dir: &Path, branch: &str) -> Result<String> {
    margincode_core::check_backup_branch(branch)?;
    let full = format!("refs/heads/{branch}");
    // git has the last word on what a branch name is
    git_cmd(git_dir, &["check-ref-format", &full])
        .map_err(|_| AvError::Invalid(format!("branch {branch:?} is not a git branch name")))?;
    Ok(full)
}

/// Whether `dir` is what an import leaves when the daemon stops in it: `trunk`, without which
/// nothing works on a repo, is written last.
fn half_imported(dir: &Path) -> bool {
    !dir.join("trunk").exists()
        && std::fs::read_dir(dir).is_ok_and(|mut entries| {
            entries.all(|e| e.is_ok_and(|e| e.file_name() == "main" || e.file_name() == "git"))
        })
}

/// The ref of a repo's git dir that keeps, for `branch` of the remote `url`, the last commit
/// both that branch and trunk were known to have (`seen`).
fn seen_ref(url: &str, branch: &str) -> String {
    use sha1::{Digest, Sha1};
    let url = without_credentials(url.trim());
    let url = margincode_core::local_remote(&url).unwrap_or(&url);
    let key = Sha1::digest(format!("{url}\n{branch}"));
    format!("refs/av/seen/{key:x}")
}

fn seen(git_dir: &Path, url: &str, branch: &str) -> Option<String> {
    let name = seen_ref(url, branch);
    git_cmd(git_dir, &["rev-parse", "--verify", "--quiet", &name]).ok()
}

fn set_seen(git_dir: &Path, url: &str, branch: &str, commit: &str) -> Result<()> {
    git_cmd(git_dir, &["update-ref", &seen_ref(url, branch), commit]).map(drop)
}

/// `git_cmd` for network operations, killed after `timeout`.
pub(crate) fn git_cmd_timeout(
    dir: &Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Result<String> {
    let mut child = git_command(dir)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(verr)?;
    let deadline = std::time::Instant::now() + timeout;
    while child.try_wait().map_err(verr)?.is_none() {
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AvError::Vcs(without_credentials(&format!(
                "git {args:?} timed out after {}s",
                timeout.as_secs()
            ))));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = child.wait_with_output().map_err(verr)?;
    if !out.status.success() {
        return Err(AvError::Vcs(without_credentials(&format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The most a list of paths may take in memory: about a million files.
const MAX_PATHS_BYTES: usize = 128 << 20;
/// What one path takes beside its own bytes.
const PATH_COST: usize = 64;

/// Matches every path until those seen, files and directories, take [`MAX_PATHS_BYTES`]; then
/// none, so that a walk ends. Any commit of a history can be listed, not only a checked one.
#[derive(Debug, Default)]
struct Bounded(AtomicUsize);

impl Bounded {
    fn add(&self, path: &RepoPath) -> bool {
        let cost = path.as_internal_file_string().len() + PATH_COST;
        self.0.fetch_add(cost, Ordering::Relaxed) + cost <= MAX_PATHS_BYTES
    }

    /// Refuses a walk that ended early.
    fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Relaxed) <= MAX_PATHS_BYTES {
            return Ok(());
        }
        Err(AvError::Invalid(
            "more files than a project may have (about a million)".into(),
        ))
    }
}

impl Matcher for Bounded {
    fn matches(&self, file: &RepoPath) -> bool {
        self.add(file)
    }

    fn visit(&self, dir: &RepoPath) -> Visit {
        if self.add(dir) {
            Visit::AllRecursively
        } else {
            Visit::Nothing
        }
    }
}

/// Refuses a commit of `git_dir` with more files than a project may have.
fn check_size(git_dir: &Path, commit: &str) -> Result<()> {
    let mut git = git_command(git_dir)
        .args(["ls-tree", "-r", "-t", "-z", "--name-only", commit])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(verr)?;
    let mut paths = git
        .stdout
        .take()
        .ok_or_else(|| AvError::Vcs("git ls-tree has no output".into()))?;
    let (mut buf, mut size) = (vec![0; 1 << 16], 0);
    while size <= MAX_PATHS_BYTES {
        let n = paths.read(&mut buf).map_err(verr)?;
        if n == 0 {
            break;
        }
        size += n + PATH_COST * buf[..n].iter().filter(|b| **b == 0).count();
    }
    if size > MAX_PATHS_BYTES {
        let _ = git.kill();
        let _ = git.wait();
        return Err(AvError::Invalid(format!(
            "{commit} has more files than a project may have (about a million)"
        )));
    }
    if !git.wait().map_err(verr)?.success() {
        return Err(AvError::Invalid(format!(
            "the files of {commit} cannot be listed"
        )));
    }
    Ok(())
}

/// Repo names and workspace slugs become directory names under the store / workspace roots, so they
/// must be a single plain path component. Unicode is fine (slugs derive from task titles).
pub fn valid_component(kind: &str, s: &str) -> Result<()> {
    let bad = s.is_empty()
        || s.len() > 100
        || s.starts_with('.')
        || s.chars().any(|c| c == '/' || c == '\\' || c.is_control());
    if bad {
        return Err(AvError::Invalid(format!("invalid {kind} name {s:?}")));
    }
    Ok(())
}

impl Inner {
    fn repo_dir(&self, repo: &str) -> PathBuf {
        self.store_root.join(repo)
    }

    /// `.jj/repo` of the repo's default workspace; every task workspace points at it.
    fn jj_repo_path(&self, repo: &str) -> PathBuf {
        self.repo_dir(repo).join("main").join(".jj").join("repo")
    }

    fn loader(&self, repo: &str) -> Result<RepoLoader> {
        let mut map = self.loaders.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = map.get(repo) {
            return Ok(l.clone());
        }
        let path = self.jj_repo_path(repo);
        if !path.is_dir() {
            return Err(AvError::NotFound(format!("repo {repo}")));
        }
        let loader = RepoLoader::init_from_file_system(
            &settings(self.exec_bit, self.author.as_ref())?,
            &path,
            &default_backend_factories(),
        )
        .map_err(verr)?;
        map.insert(repo.to_owned(), loader.clone());
        Ok(loader)
    }

    fn store(&self, repo: &str) -> Result<Arc<Store>> {
        Ok(self.loader(repo)?.store().clone())
    }

    /// The repo at its latest operation (needed for the view: bookmarks, working-copy commits).
    fn head(&self, repo: &str) -> Result<Arc<ReadonlyRepo>> {
        block_on(self.loader(repo)?.load_at_head()).map_err(verr)
    }

    fn load_main(&self, repo: &str) -> Result<(Workspace, Arc<ReadonlyRepo>)> {
        self.load_workspace(repo, &self.repo_dir(repo).join("main"))
    }

    /// Opens a task workspace on the shared loader (as `Workspace::load` would, minus a new store).
    fn load_workspace(&self, repo: &str, root: &Path) -> Result<(Workspace, Arc<ReadonlyRepo>)> {
        let store = self.store(repo)?;
        self.load_workspace_on(repo, root, store)
    }

    /// As [`Inner::load_workspace`], with its files read into and written from `store`.
    fn load_workspace_on(
        &self,
        repo: &str,
        root: &Path,
        store: Arc<Store>,
    ) -> Result<(Workspace, Arc<ReadonlyRepo>)> {
        let loader = self.loader(repo)?;
        let working_copy = default_working_copy_factory()
            .load_working_copy(
                store,
                root.to_path_buf(),
                root.join(".jj").join("working_copy"),
                &settings(self.exec_bit, self.author.as_ref())?,
            )
            .map_err(verr)?;
        let ws = Workspace::new(root, self.jj_repo_path(repo), working_copy, loader.clone())
            .map_err(verr)?;
        let ro = block_on(loader.load_at_head()).map_err(verr)?;
        Ok((ws, ro))
    }

    fn commit(&self, store: &Arc<Store>, change: &ChangeId) -> Result<Commit> {
        let id = CommitId::try_from_hex(&change.0)
            .ok_or_else(|| AvError::Invalid(format!("bad change id {}", change.0)))?;
        store.get_commit(&id).map_err(verr)
    }

    fn commit_in_repo(&self, ro: &Arc<ReadonlyRepo>, change: &ChangeId) -> Result<Commit> {
        self.commit(ro.store(), change)
    }

    fn resolve_commit(&self, repo: &str, id: &str) -> Result<ChangeId> {
        let given = id.trim().to_ascii_lowercase();
        let prefix = Some(&given)
            .filter(|g| !g.is_empty())
            .and_then(HexPrefix::try_from_hex)
            .ok_or_else(|| {
                AvError::Invalid(format!(
                    "{id:?} is not a commit id: a commit id is hex digits"
                ))
            })?;
        let ro = self.head(repo)?;
        match block_on(ro.index().resolve_commit_id_prefix(&prefix)).map_err(verr)? {
            PrefixResolution::SingleMatch(c) => Ok(ChangeId(c.hex())),
            PrefixResolution::NoMatch => Err(AvError::Invalid(format!(
                "no commit of repo {repo} starts with {given}"
            ))),
            PrefixResolution::AmbiguousMatch => Err(AvError::Invalid(format!(
                "{given} is the start of more than one commit of repo {repo}; give more of its digits"
            ))),
        }
    }

    fn init_repo(&self, repo: &str, git_source: &Path) -> Result<ChangeId> {
        // Only an existing local directory is accepted: no URLs, no `ext::` transports, and once
        // canonicalised the path is absolute, so git can never mistake it for an option.
        let source = git_source
            .canonicalize()
            .ok()
            .filter(|p| p.is_dir())
            .ok_or_else(|| {
                AvError::Invalid(format!(
                    "git_source must be an existing local directory: {git_source:?}"
                ))
            })?;
        let dir = self.repo_dir(repo);
        if dir.exists() {
            if !half_imported(&dir) {
                return Err(AvError::Invalid(format!("repo {repo} already exists")));
            }
            std::fs::remove_dir_all(&dir).map_err(verr)?;
        }
        let result = self.init_repo_in(&dir, repo, &source);
        // the import wrote through its own store; open the shared loader fresh afterwards
        self.loaders
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(repo);
        if result.is_err() {
            // leave nothing behind, so a corrected retry is not blocked by "already exists"
            let _ = std::fs::remove_dir_all(&dir);
        }
        result
    }

    fn init_repo_in(&self, dir: &Path, repo: &str, source: &Path) -> Result<ChangeId> {
        std::fs::create_dir_all(dir.join("main")).map_err(verr)?;
        let git_dir = dir.join("git");
        let upload_pack = format!("--upload-pack=git {NO_PROGRAMS} upload-pack");
        git_cmd(
            dir,
            &[
                "clone",
                "--bare",
                "--quiet",
                &upload_pack,
                "--",
                &source.to_string_lossy(),
                &git_dir.to_string_lossy(),
            ],
        )?;
        // not `--short`: beside a tag of the same name git answers `heads/main`
        let head = git_cmd(&git_dir, &["symbolic-ref", "HEAD"])?;
        let trunk = head.strip_prefix("refs/heads/").unwrap_or(&head).to_owned();
        check_size(&git_dir, "HEAD")?;

        let (_ws, repo_ro) = block_on(Workspace::init_external_git(
            &settings(self.exec_bit, self.author.as_ref())?,
            &dir.join("main"),
            &git_dir,
        ))
        .map_err(verr)?;
        let mut tx = repo_ro.start_transaction();
        let opts = GitImportOptions {
            abandon_unreachable_commits: false,
            record_synthetic_predecessors: false,
            remote_auto_track_bookmarks: HashMap::new(),
        };
        block_on(git::import_refs(tx.repo_mut(), &opts)).map_err(verr)?;
        block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
        let repo_ro = block_on(tx.commit("import git refs")).map_err(verr)?;
        std::fs::write(dir.join("trunk"), &trunk).map_err(verr)?;
        let head = self.trunk_commit(repo, &repo_ro)?.id().hex();
        set_seen(&git_dir, &source.to_string_lossy(), &trunk, &head)?;
        Ok(ChangeId(head))
    }

    fn trunk_name(&self, repo: &str) -> Result<String> {
        let name = std::fs::read_to_string(self.repo_dir(repo).join("trunk")).map_err(verr)?;
        Ok(name.trim().to_owned())
    }

    fn trunk_commit(&self, repo: &str, ro: &Arc<ReadonlyRepo>) -> Result<Commit> {
        let name = self.trunk_name(repo)?;
        let target = ro.view().get_local_bookmark(RefName::new(&name));
        let id = target.as_normal().ok_or_else(|| {
            AvError::Vcs(format!("trunk bookmark {name} is missing or conflicted"))
        })?;
        ro.store().get_commit(id).map_err(verr)
    }

    fn ws_dir(&self, repo: &str, slug: &str) -> PathBuf {
        self.ws_root.join(repo).join(slug)
    }

    fn before_write(&self, slug: &str) {
        if let Some(hook) = &self.write_hook {
            hook(slug);
        }
    }

    fn create_workspace(&self, repo: &str, slug: &str) -> Result<(Unwritten, ChangeId)> {
        valid_component("workspace", slug)?;
        let ro = self.head(repo)?;
        let trunk = self.trunk_commit(repo, &ro)?;
        let made = self.create_workspace_at(repo, slug, &ro, &trunk, WcAt::ChildOf)?;
        Ok((made, ChangeId(trunk.id().hex())))
    }

    /// Adds workspace `slug` to the repo; its files are written by `write_files`, which needs no
    /// per-repo lock.
    fn create_workspace_at(
        &self,
        repo: &str,
        slug: &str,
        ro: &Arc<ReadonlyRepo>,
        commit: &Commit,
        at: WcAt,
    ) -> Result<Unwritten> {
        let dir = self.ws_dir(repo, slug);
        if dir.exists() {
            return Err(AvError::Invalid(format!("workspace {slug} already exists")));
        }
        std::fs::create_dir_all(&dir).map_err(verr)?;
        let name = WorkspaceNameBuf::from(slug);
        let (ws, ro) = block_on(Workspace::init_workspace_with_existing_repo(
            &dir,
            &self.jj_repo_path(repo),
            ro,
            &*default_working_copy_factory(),
            name.clone(),
        ))
        .map_err(verr)?;
        let mut tx = ro.start_transaction();
        let (wc, op) = match at {
            WcAt::ChildOf => (
                block_on(tx.repo_mut().check_out(name, commit)).map_err(verr)?,
                format!("create workspace {slug}"),
            ),
            WcAt::Is => {
                block_on(tx.repo_mut().edit(name, commit)).map_err(verr)?;
                (commit.clone(), format!("restore workspace {slug}"))
            }
        };
        block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
        let ro = block_on(tx.commit(op)).map_err(verr)?;
        Ok(Unwritten {
            ws,
            op: ro.op_id().clone(),
            wc,
            dir,
            slug: slug.to_owned(),
        })
    }

    /// Writes the files of a workspace `create_workspace_at` made. It reads only the store and
    /// writes only that workspace, whose working-copy lock it takes.
    fn write_files(&self, u: Unwritten) -> Result<PathBuf> {
        let Unwritten {
            mut ws,
            op,
            wc,
            dir,
            slug,
        } = u;
        self.before_write(&slug);
        if Self::task_workspace(&slug).is_ok() {
            let mut locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
            refresh_sparse(locked.locked_wc(), &wc.tree(), &dir, false)?;
            block_on(locked.finish(op.clone())).map_err(verr)?;
        }
        block_on(ws.check_out(op, None, &wc)).map_err(verr)?;
        Ok(dir)
    }

    /// Task workspaces only: `main` is where the store's own workspace lives and `default` is
    /// its name in jj; forgetting either would break the repo.
    fn task_workspace(slug: &str) -> Result<()> {
        valid_component("workspace", slug)?;
        if slug == "main" || slug == "default" {
            return Err(AvError::Invalid(format!(
                "workspace {slug} belongs to the repo, not a task"
            )));
        }
        Ok(())
    }

    /// Removes the workspace `slug` from jj's view and workspace list; `false` when jj did not
    /// know it. Its working-copy commit stays in the store (jj abandons it only when empty).
    fn forget_workspace(&self, repo: &str, slug: &str) -> Result<bool> {
        let ro = self.head(repo)?;
        let name = WorkspaceNameBuf::from(slug);
        if ro.view().get_wc_commit_id(&name).is_none() {
            return Ok(false);
        }
        let mut tx = ro.start_transaction();
        block_on(tx.repo_mut().remove_workspace(&name)).map_err(verr)?;
        block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
        block_on(tx.commit(format!("forget workspace {slug}"))).map_err(verr)?;
        self.loader(repo)?
            .workspace_store()
            .forget(&[&*name])
            .map_err(verr)?;
        Ok(true)
    }

    fn remove_workspace(&self, repo: &str, slug: &str) -> Result<bool> {
        Self::task_workspace(slug)?;
        // no `Workspace` is held open here, so nothing has the directory loaded while it goes
        let forgot = self.forget_workspace(repo, slug)?;
        let dir = self.ws_dir(repo, slug);
        let had_dir = std::fs::symlink_metadata(&dir).is_ok();
        if had_dir {
            std::fs::remove_dir_all(&dir).map_err(verr)?;
        }
        Ok(forgot || had_dir)
    }

    fn restore_workspace(
        &self,
        repo: &str,
        slug: &str,
        head: &ChangeId,
    ) -> Result<(Unwritten, ChangeId)> {
        Self::task_workspace(slug)?;
        if std::fs::symlink_metadata(self.ws_dir(repo, slug)).is_ok() {
            return Err(AvError::Invalid(format!("workspace {slug} already exists")));
        }
        // the directory was deleted by hand while jj still knows the name: forget it first
        self.forget_workspace(repo, slug)?;
        let ro = self.head(repo)?;
        let commit = self.commit_in_repo(&ro, head)?;
        let made = self.create_workspace_at(repo, slug, &ro, &commit, WcAt::Is)?;
        // A task's head is a child of its base: `create_workspace` checks out a new commit on
        // trunk, snapshots rewrite that commit in place and a rebase keeps its single parent. So
        // the first parent is the base; a commit without parents is its own base.
        let base = commit.parent_ids().first().unwrap_or(commit.id());
        Ok((made, ChangeId(base.hex())))
    }

    /// `f`, which writes to the repo's store and works on the workspace, kept to those two.
    fn confined<T: Send>(
        &self,
        repo: &str,
        slug: &str,
        f: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        confined::within(&[&self.repo_dir(repo), &self.ws_dir(repo, slug)], &[], f)
    }

    /// `f`, which writes the workspace's files, kept to it: the repo's store is for reading.
    fn writing_files<T: Send>(
        &self,
        repo: &str,
        slug: &str,
        f: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        // jj completes its operation log and index on the first look, which writes to the store
        self.head(repo)?;
        confined::within(&[&self.ws_dir(repo, slug)], &[&self.repo_dir(repo)], f)
    }

    /// `f`, which reads the workspace's files, kept to it: the repo's store, where the other
    /// tasks' work is, is reached only through a store of [`Inner::with_store_apart`].
    fn reading_files<T: Send>(
        &self,
        repo: &str,
        slug: &str,
        f: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        confined::within(&[&self.ws_dir(repo, slug)], &[], f)
    }

    fn with_store_apart<T>(
        &self,
        repo: &str,
        f: impl FnOnce(&Arc<Store>) -> Result<T>,
    ) -> Result<T> {
        apart::with_store(&self.store(repo)?, f)
    }

    fn snapshot(&self, repo: &str, slug: &str) -> Result<ChangeId> {
        valid_component("workspace", slug)?;
        self.confined(repo, slug, || {
            self.with_store_apart(repo, |apart| self.take_snapshot(repo, slug, apart))
        })
    }

    /// The working copy's trees are of the store `apart`, the repository's of its own.
    fn take_snapshot(&self, repo: &str, slug: &str, apart: &Arc<Store>) -> Result<ChangeId> {
        let dir = self.ws_dir(repo, slug);
        if !dir.exists() {
            return Err(AvError::NotFound(format!("workspace {slug}")));
        }
        let (mut ws, mut ro) = self.load_workspace_on(repo, &dir, apart.clone())?;
        let name = ws.workspace_name().to_owned();
        let on_disk_as = |c: &Commit| apart.get_commit(c.id()).map_err(verr);
        let wc_id = ro
            .view()
            .get_wc_commit_id(&name)
            .ok_or_else(|| AvError::Vcs(format!("workspace {slug} has no working-copy commit")))?
            .clone();
        let mut wc_commit = ro.store().get_commit(&wc_id).map_err(verr)?;
        let none = ro.store().empty_merged_tree();
        let on_disk = ws.working_copy().tree().map_err(verr)?.clone();
        if on_disk.tree_ids() == none.tree_ids() && wc_commit.tree().tree_ids() != none.tree_ids() {
            // `write_files` stopped half way: what it did not write is not deleted
            self.writing_files(repo, slug, || {
                let commit = on_disk_as(&wc_commit)?;
                block_on(ws.check_out(ro.op_id().clone(), None, &commit)).map_err(verr)
            })?;
        }
        let mut locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
        // the tree the files are from: a daemon killed before `finish` below finds it again
        if let Some(tree) = without_replaced_folders(&on_disk, &dir)? {
            let tree = in_store(ro.store(), &tree);
            (ro, wc_commit) = set_wc_tree(&ro, &name, &wc_commit, tree)?;
            self.before_write(slug);
            block_on(locked.locked_wc().reset(&on_disk_as(&wc_commit)?)).map_err(verr)?;
        }
        if Self::task_workspace(slug).is_ok() {
            self.writing_files(repo, slug, || {
                refresh_sparse(locked.locked_wc(), &wc_commit.tree(), &dir, true)
            })?;
        }
        let options = SnapshotOptions {
            base_ignores: GitIgnoreFile::empty()
                .chain(RepoPath::root(), Path::new(""), AGENT_IGNORES.as_bytes())
                .map_err(verr)?,
            progress: None,
            start_tracking_matcher: &EverythingMatcher,
            force_tracking_matcher: &NothingMatcher,
            max_new_file_size: MAX_NEW_FILE_SIZE,
        };
        let (snapshot, settled) = self.reading_files(repo, slug, || {
            let (tree, _stats) = block_on(locked.locked_wc().snapshot(&options)).map_err(verr)?;
            let settled = settled_by_a_file(&tree, &dir)?;
            Ok((tree, settled))
        })?;
        let by_hand = settled.is_some();
        let new_tree = in_store(ro.store(), &settled.unwrap_or(snapshot));
        if new_tree.tree_ids() != wc_commit.tree().tree_ids() {
            (ro, wc_commit) = set_wc_tree(&ro, &name, &wc_commit, new_tree)?;
            if by_hand {
                block_on(locked.locked_wc().reset(&on_disk_as(&wc_commit)?)).map_err(verr)?;
            }
        }
        block_on(locked.finish(ro.op_id().clone())).map_err(verr)?;
        let head = ro
            .view()
            .get_wc_commit_id(&name)
            .ok_or_else(|| AvError::Vcs("wc commit vanished".into()))?;
        Ok(ChangeId(head.hex()))
    }

    /// Writes what `patch` does into the workspace's files (deletions first). Every file of the
    /// patch is worked out against the files on disk before any is written.
    fn apply_patch(&self, repo: &str, slug: &str, patch: &[u8]) -> Result<Vec<String>> {
        Self::task_workspace(slug)?;
        let dir = self.ws_dir(repo, slug);
        if !dir.is_dir() {
            return Err(AvError::NotFound(format!("workspace {slug}")));
        }
        let mut off_disk = self.off_disk(repo, &dir)?;
        let deleted = patch::deleted(patch)?;
        let applied = self.with_store_apart(repo, |apart| {
            if let Some(o) = &mut off_disk {
                o.tree = in_store(apart, &o.tree);
            }
            self.reading_files(repo, slug, || {
                patch::apply(patch, |path| match read_ws_file(&dir, path, &deleted)? {
                    None => match &off_disk {
                        Some(o) if !o.covers(path) => o.blob(path),
                        _ => Ok(None),
                    },
                    on_disk => Ok(on_disk),
                })
            })
        })?;
        let gone: Vec<RepoPathBuf> = applied
            .iter()
            .filter(|a| a.after.is_none() && !dir.join(&a.path).exists())
            .map(|a| RepoPathBuf::from_internal_string(a.path.as_str()).map_err(verr))
            .collect::<Result<_>>()?;
        if !gone.is_empty() {
            let (mut ws, ro) = self.load_workspace(repo, &dir)?;
            let mut locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
            let mut want = locked.locked_wc().sparse_patterns().map_err(verr)?.to_vec();
            want.extend(gone);
            block_on(locked.locked_wc().set_sparse_patterns(want)).map_err(verr)?;
            block_on(locked.finish(ro.op_id().clone())).map_err(verr)?;
        }
        for a in applied.iter().filter(|a| a.after.is_none()) {
            let file = dir.join(&a.path);
            std::fs::remove_file(&file).map_err(verr)?;
            prune_empty_dirs(&dir, &file);
        }
        for a in &applied {
            let Some(b) = &a.after else { continue };
            let file = dir.join(&a.path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).map_err(verr)?;
            }
            std::fs::write(&file, &b.bytes).map_err(verr)?;
            set_executable(&file, b.mode == EXECUTABLE)?;
        }
        Ok(applied.into_iter().map(|a| a.path).collect())
    }

    fn diff_patch(&self, repo: &str, from: Option<&ChangeId>, to: &ChangeId) -> Result<Vec<u8>> {
        let store = self.store(repo)?;
        let to_tree = self.commit(&store, to)?.tree();
        let from_tree = match from {
            Some(c) => self.commit(&store, c)?.tree(),
            None => store.empty_merged_tree(),
        };
        // the style the working copy writes conflicts in, so a patch shows what a workspace has
        let style: ConflictMarkerStyle = settings(self.exec_bit, self.author.as_ref())?
            .get("ui.conflict-marker-style")
            .map_err(verr)?;
        block_on(async {
            let bounded = Bounded::default();
            let mut stream = from_tree.diff_stream(&to_tree, &bounded);
            let mut out = vec![];
            while let Some(entry) = stream.next().await {
                // what the walk still holds is not read
                bounded.check()?;
                let values = entry.values.map_err(verr)?;
                let path = entry.path.as_ref();
                let before =
                    blob_of(&store, path, values.before, from_tree.labels(), style).await?;
                let after = blob_of(&store, path, values.after, to_tree.labels(), style).await?;
                // written file by file: a first checkout is the whole project
                let diff = FileDiff {
                    path: path.as_internal_file_string().to_owned(),
                    before,
                    after,
                };
                patch::render_one(&mut out, &diff);
            }
            bounded.check()?;
            Ok(out)
        })
    }

    fn tree_id(&self, repo: &str, change: &ChangeId) -> Result<String> {
        let store = self.store(repo)?;
        let commit = self.commit(&store, change)?;
        let ids = commit.tree_ids();
        Ok(match ids.as_resolved() {
            Some(id) => id.hex(),
            None => ids.iter().map(|id| id.hex()).collect::<Vec<_>>().join("+"),
        })
    }

    fn changed_paths(&self, repo: &str, base: &ChangeId, head: &ChangeId) -> Result<Vec<String>> {
        let store = self.store(repo)?;
        let (b, h) = (self.commit(&store, base)?, self.commit(&store, head)?);
        block_on(async {
            let bounded = Bounded::default();
            let mut stream = b.tree().diff_stream(&h.tree(), &bounded);
            let mut paths = vec![];
            while let Some(entry) = stream.next().await {
                entry.values.map_err(verr)?;
                paths.push(entry.path.as_internal_file_string().to_owned());
            }
            bounded.check()?;
            Ok(paths)
        })
    }

    /// jj's copy records (git's rename detection, at least half the same) whose source is gone.
    fn renames(
        &self,
        repo: &str,
        base: &ChangeId,
        head: &ChangeId,
    ) -> Result<Vec<(String, String)>> {
        let store = self.store(repo)?;
        let (b, h) = (self.commit(&store, base)?, self.commit(&store, head)?);
        block_on(async {
            let bounded = Bounded::default();
            let mut stream = b.tree().diff_stream(&h.tree(), &bounded);
            let mut gone = HashSet::new();
            while let Some(entry) = stream.next().await {
                if entry.values.map_err(verr)?.after.is_absent() {
                    gone.insert(entry.path);
                }
            }
            bounded.check()?;
            if gone.is_empty() {
                return Ok(vec![]);
            }
            let mut copies = store.get_copy_records(None, b.id(), h.id()).map_err(verr)?;
            let name = |p: &RepoPath| p.as_internal_file_string().to_owned();
            let mut moved = vec![];
            while let Some(c) = copies.next().await {
                let c = c.map_err(verr)?;
                if gone.contains(&c.source) {
                    moved.push((name(&c.source), name(&c.target)));
                }
            }
            Ok(moved)
        })
    }

    fn list_files(&self, repo: &str, change: &ChangeId) -> Result<Vec<String>> {
        let store = self.store(repo)?;
        tree_files(&self.commit(&store, change)?.tree())
    }

    fn read_files(
        &self,
        repo: &str,
        change: &ChangeId,
        paths: &[String],
    ) -> Result<Vec<(String, Result<Vec<u8>>)>> {
        let store = self.store(repo)?;
        let tree = self.commit(&store, change)?.tree();
        let style: ConflictMarkerStyle = settings(self.exec_bit, self.author.as_ref())?
            .get("ui.conflict-marker-style")
            .map_err(verr)?;
        let read_one = |path: &str| -> Result<Vec<u8>> {
            let repo_path = RepoPath::from_internal_string(path).map_err(verr)?;
            let missing = || AvError::NotFound(format!("file {path} at {}", change.0));
            block_on(async {
                let value = tree.path_value(repo_path).await.map_err(verr)?;
                match value.as_resolved() {
                    Some(Some(TreeValue::File { id, .. })) => {
                        let mut reader = store.read_file(repo_path, id).await.map_err(verr)?;
                        let mut buf = Vec::new();
                        reader.read_to_end(&mut buf).await.map_err(verr)?;
                        Ok(buf)
                    }
                    Some(_) => Err(missing()),
                    None => blob_of(&store, repo_path, value, tree.labels(), style)
                        .await?
                        .map(|b| b.bytes)
                        .ok_or_else(missing),
                }
            })
        };
        Ok(paths.iter().map(|p| (p.clone(), read_one(p))).collect())
    }
}

/// A path's side as a workspace holds it: conflicts with markers, a symlink as its target.
async fn blob_of(
    store: &Arc<Store>,
    path: &RepoPath,
    value: MergedTreeValue,
    labels: &ConflictLabels,
    style: ConflictMarkerStyle,
) -> Result<Option<Blob>> {
    let value = materialize_tree_value(store, path, value, labels)
        .await
        .map_err(verr)?;
    Ok(match value {
        MaterializedTreeValue::Absent
        | MaterializedTreeValue::GitSubmodule(_)
        | MaterializedTreeValue::Tree(_) => None,
        MaterializedTreeValue::AccessDenied(e) => return Err(verr(e)),
        MaterializedTreeValue::File(mut f) => Some(Blob {
            mode: if f.executable { EXECUTABLE } else { FILE },
            bytes: f.read_all(path).await.map_err(verr)?,
        }),
        MaterializedTreeValue::Symlink { target, .. } => Some(Blob {
            mode: SYMLINK,
            bytes: target.into_bytes(),
        }),
        MaterializedTreeValue::FileConflict(f) => {
            let options = ConflictMaterializeOptions {
                marker_style: style,
                marker_len: Some(choose_materialized_conflict_marker_len(&f.contents)),
                merge: store.merge_options().clone(),
            };
            let bytes = materialize_merge_result_to_bytes(&f.contents, &f.labels, &options);
            Some(Blob {
                mode: if f.executable.unwrap_or(false) {
                    EXECUTABLE
                } else {
                    FILE
                },
                bytes: bytes.to_vec(),
            })
        }
        MaterializedTreeValue::OtherConflict { id, labels } => Some(Blob {
            mode: FILE,
            bytes: id.describe(&labels).into_bytes(),
        }),
    })
}

/// The file `path` of the workspace at `dir` for `patch::apply`: `None` when absent. A symlink,
/// a directory, or a parent that is not a plain directory is refused, so a patch never writes
/// outside the workspace; but a file, or a directory of files, that the patch deletes (`deleted`)
/// makes room for what the patch puts there.
fn read_ws_file(dir: &Path, path: &str, deleted: &HashSet<String>) -> Result<Option<Blob>> {
    let refuse = |why: String| AvError::Invalid(format!("patch: {path}: {why}"));
    let parts: Vec<&str> = path.split('/').collect();
    let mut at = dir.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        at.push(part);
        let meta = match std::fs::symlink_metadata(&at) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(verr(e)),
            Ok(m) => m,
        };
        if meta.file_type().is_symlink() {
            return Err(refuse(format!("{} is a symlink", parts[..=i].join("/"))));
        }
        if i + 1 < parts.len() {
            let parent = parts[..=i].join("/");
            if meta.is_file() && deleted.contains(&parent) {
                return Ok(None);
            }
            if !meta.is_dir() {
                return Err(refuse(format!("{parent} is not a directory")));
            }
            continue;
        }
        if meta.is_dir() && emptied(&at, path, deleted) {
            return Ok(None);
        }
        if !meta.is_file() {
            return Err(refuse("is not a file".into()));
        }
        return Ok(Some(Blob {
            mode: if is_executable(&meta) {
                EXECUTABLE
            } else {
                FILE
            },
            bytes: std::fs::read(&at).map_err(verr)?,
        }));
    }
    Ok(None)
}

/// Whether nothing is left of the directory `path` (at `dir`) once the files of `deleted` are gone
/// and `prune_empty_dirs` ran for each.
fn emptied(dir: &Path, path: &str, deleted: &HashSet<String>) -> bool {
    let Ok(entries) = std::fs::read_dir(dir).and_then(|d| d.collect::<std::io::Result<Vec<_>>>())
    else {
        return false;
    };
    !entries.is_empty()
        && entries.iter().all(|e| {
            let Some(inner) = e.file_name().to_str().map(|n| format!("{path}/{n}")) else {
                return false;
            };
            match e.file_type() {
                Ok(t) if t.is_dir() => emptied(&e.path(), &inner, deleted),
                Ok(_) => deleted.contains(&inner),
                Err(_) => false,
            }
        })
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &std::fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn set_executable(file: &Path, exec: bool) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = std::fs::metadata(file).map_err(verr)?.permissions().mode();
    let want = if exec { mode | 0o111 } else { mode & !0o111 };
    if want != mode {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(want)).map_err(verr)?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_file: &Path, _exec: bool) -> Result<()> {
    Ok(())
}

fn prune_empty_dirs(root: &Path, file: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir {
        if d == root || !d.starts_with(root) || std::fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

/// The paths a workspace leaves off disk, for reading them from its commit instead.
struct OffDisk {
    patterns: Vec<RepoPathBuf>,
    tree: MergedTree,
    style: ConflictMarkerStyle,
}

impl OffDisk {
    fn covers(&self, path: &str) -> bool {
        self.patterns
            .iter()
            .any(|p| sparse::under(path, p.as_internal_file_string()))
    }

    fn blob(&self, path: &str) -> Result<Option<Blob>> {
        let repo_path = RepoPath::from_internal_string(path).map_err(verr)?;
        block_on(async {
            let value = self.tree.path_value(repo_path).await.map_err(verr)?;
            blob_of(
                self.tree.store(),
                repo_path,
                value,
                self.tree.labels(),
                self.style,
            )
            .await
        })
    }
}

/// The prefixes `.av/sparse` in `tree` lists: `None` with no list, or an empty or invalid one.
fn listed(tree: &MergedTree) -> Result<Option<Vec<String>>> {
    let list = RepoPath::from_internal_string(sparse::FILE).map_err(verr)?;
    let text = block_on(async {
        let value = tree.path_value(list).await.map_err(verr)?;
        match value.as_resolved() {
            Some(Some(TreeValue::File { id, .. })) => {
                let mut reader = tree.store().read_file(list, id).await.map_err(verr)?;
                let mut buf = Vec::new();
                reader.read_to_end(&mut buf).await.map_err(verr)?;
                Ok(Some(buf))
            }
            _ => Ok::<_, AvError>(None),
        }
    })?;
    let Some(text) = text else {
        return Ok(None);
    };
    match sparse::parse(&String::from_utf8_lossy(&text)) {
        Ok(excludes) if !excludes.is_empty() => Ok(Some(excludes)),
        _ => Ok(None),
    }
}

fn tree_files(tree: &MergedTree) -> Result<Vec<String>> {
    let bounded = Bounded::default();
    let mut files = vec![];
    for (path, value) in tree.entries_matching(&bounded) {
        if value.map_err(verr)?.is_present() {
            files.push(path.as_internal_file_string().to_owned());
        }
    }
    bounded.check()?;
    Ok(files)
}

/// The include patterns `.av/sparse` in `tree` asks for: every path when the tree has no list,
/// or an empty or invalid one, so nothing is ever left unsnapshotted by a bad list.
fn sparse_patterns(tree: &MergedTree, dir: &Path) -> Result<Vec<RepoPathBuf>> {
    let Some(excludes) = listed(tree)? else {
        return Ok(vec![RepoPathBuf::root()]);
    };
    sparse::includes(&excludes, tree_files(tree)?, conflict_paths(tree), dir)?
        .into_iter()
        .map(|p| RepoPathBuf::from_internal_string(p).map_err(verr))
        .collect()
}

/// `grow`: before a snapshot no pattern is dropped, or a file deleted from disk since the last
/// snapshot would fall outside them and its deletion go unrecorded. Otherwise a pattern under a
/// listed prefix is kept too: only a widen or the agent's own files put one there.
fn refresh_sparse(
    locked: &mut dyn LockedWorkingCopy,
    tree: &MergedTree,
    dir: &Path,
    grow: bool,
) -> Result<()> {
    let current = locked.sparse_patterns().map_err(verr)?.to_vec();
    let mut want = sparse_patterns(tree, dir)?;
    if !want.contains(&RepoPathBuf::root()) {
        if grow && current.contains(&RepoPathBuf::root()) {
            return Ok(());
        }
        let excludes = listed(tree)?.unwrap_or_default();
        want.extend(
            current
                .iter()
                .filter(|p| {
                    grow || excludes
                        .iter()
                        .any(|e| sparse::under(p.as_internal_file_string(), e))
                })
                .cloned(),
        );
        want.sort();
        want.dedup();
    }
    if current != want {
        block_on(locked.set_sparse_patterns(want)).map_err(verr)?;
    }
    Ok(())
}

/// The workspace's commit `old` with `tree` in its place, and the repository after that.
fn set_wc_tree(
    ro: &Arc<ReadonlyRepo>,
    name: &WorkspaceName,
    old: &Commit,
    tree: MergedTree,
) -> Result<(Arc<ReadonlyRepo>, Commit)> {
    let mut tx = ro.start_transaction();
    let new = block_on(tx.repo_mut().rewrite_commit(old).set_tree(tree).write()).map_err(verr)?;
    tx.repo_mut()
        .set_wc_commit(name.to_owned(), new.id().clone())
        .map_err(verr)?;
    block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
    let ro = block_on(tx.commit("snapshot working copy")).map_err(verr)?;
    Ok((ro, new))
}

/// `tree` without the folders that have a conflict and are a file or a link on disk now; `None`
/// when there is none. jj's snapshot loses what is there: it takes the folder's conflict for it.
fn without_replaced_folders(tree: &MergedTree, dir: &Path) -> Result<Option<MergedTree>> {
    let replaced: BTreeSet<RepoPathBuf> = tree
        .conflicts()
        .flat_map(|(path, _)| {
            path.ancestors()
                .skip(1)
                .map(|p| p.to_owned())
                .collect::<Vec<_>>()
        })
        .filter(|folder| {
            std::fs::symlink_metadata(dir.join(folder.as_internal_file_string()))
                .is_ok_and(|m| !m.is_dir())
        })
        .collect();
    if replaced.is_empty() {
        return Ok(None);
    }
    let mut rest = MergedTreeBuilder::new(tree.clone());
    for folder in replaced {
        rest.set_or_remove(folder, Merge::absent());
    }
    block_on(rest.write_tree()).map(Some).map_err(verr)
}

/// `tree` with each conflict that is not between plain files (a file against a folder or a
/// symlink) settled by the file written at its path; `None` when there is none. jj keeps such a
/// conflict whatever the file says: it has no markers to read back.
fn settled_by_a_file(tree: &MergedTree, dir: &Path) -> Result<Option<MergedTree>> {
    let mut settled = MergedTreeBuilder::new(tree.clone());
    let mut any = false;
    for (path, value) in tree.conflicts() {
        let value = value.map_err(verr)?;
        let file = dir.join(path.as_internal_file_string());
        let meta = match std::fs::symlink_metadata(&file) {
            Ok(m) if m.is_file() && value.to_file_merge().is_none() => m,
            _ => continue,
        };
        let bytes = std::fs::read(&file).map_err(verr)?;
        // jj's own description of the conflict (`Merge::describe`), so nobody wrote here yet
        if bytes.starts_with(b"Conflict:\n") {
            continue;
        }
        let id = block_on(tree.store().write_file(&path, &mut bytes.as_slice())).map_err(verr)?;
        let value = TreeValue::File {
            id,
            executable: is_executable(&meta),
            copy_id: CopyId::placeholder(),
        };
        settled.set_or_remove(path, Merge::normal(value));
        any = true;
    }
    if !any {
        return Ok(None);
    }
    block_on(settled.write_tree()).map(Some).map_err(verr)
}

fn conflict_paths(tree: &MergedTree) -> Vec<String> {
    let mut paths: Vec<String> = tree
        .conflicts()
        .map(|(path, _)| path.as_internal_file_string().to_owned())
        .collect();
    paths.sort();
    paths
}

impl Inner {
    fn off_disk(&self, repo: &str, dir: &Path) -> Result<Option<OffDisk>> {
        let (ws, ro) = self.load_workspace(repo, dir)?;
        let patterns = ws.working_copy().sparse_patterns().map_err(verr)?.to_vec();
        if patterns == [RepoPathBuf::root()] {
            return Ok(None);
        }
        let wc_id = ro
            .view()
            .get_wc_commit_id(ws.workspace_name())
            .ok_or_else(|| AvError::Vcs("workspace has no working-copy commit".into()))?;
        let tree = ro.store().get_commit(wc_id).map_err(verr)?.tree();
        let style: ConflictMarkerStyle = settings(self.exec_bit, self.author.as_ref())?
            .get("ui.conflict-marker-style")
            .map_err(verr)?;
        Ok(Some(OffDisk {
            patterns,
            tree,
            style,
        }))
    }

    fn off_disk_prefixes(&self, repo: &str, slug: &str) -> Result<Vec<String>> {
        let Some(off) = self.off_disk(repo, &self.ws_dir(repo, slug))? else {
            return Ok(vec![]);
        };
        let Some(excludes) = listed(&off.tree)? else {
            return Ok(vec![]);
        };
        let files = tree_files(&off.tree)?;
        Ok(excludes
            .into_iter()
            .filter(|e| files.iter().any(|f| sparse::under(f, e) && !off.covers(f)))
            .map(|e| format!("{e}/"))
            .collect())
    }

    fn widen(&self, repo: &str, slug: &str, paths: &[String]) -> Result<Vec<String>> {
        let mut wanted = vec![];
        for p in paths {
            let one = sparse::parse(p)
                .ok()
                .filter(|v| v.len() == 1)
                .ok_or_else(|| {
                    AvError::Invalid(format!(
                        "{p:?} is not a path in the repo (.av, .jj and .git are never left out)"
                    ))
                })?;
            wanted.extend(one);
        }
        let dir = self.ws_dir(repo, slug);
        let Some(off) = self.off_disk(repo, &dir)? else {
            return Ok(vec![]);
        };
        let files = tree_files(&off.tree)?;
        let mut written = vec![];
        for p in &wanted {
            let here: Vec<&String> = files.iter().filter(|f| sparse::under(f, p)).collect();
            if here.is_empty() {
                return Err(AvError::Invalid(format!(
                    "{p}: not in the task's last checkpoint"
                )));
            }
            written.extend(
                here.into_iter()
                    .filter(|f| !off.covers(f) && !dir.join(f).exists())
                    .cloned(),
            );
        }
        let (mut ws, ro) = self.load_workspace(repo, &dir)?;
        let mut locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
        let before = locked.locked_wc().sparse_patterns().map_err(verr)?.to_vec();
        let mut want = before.clone();
        for p in &wanted {
            want.push(RepoPathBuf::from_internal_string(p.as_str()).map_err(verr)?);
        }
        want.sort();
        want.dedup();
        self.before_write(slug);
        if want != before {
            block_on(locked.locked_wc().set_sparse_patterns(want)).map_err(verr)?;
        }
        block_on(locked.finish(ro.op_id().clone())).map_err(verr)?;
        written.sort();
        written.dedup();
        Ok(written)
    }

    fn trunk(&self, repo: &str) -> Result<ChangeId> {
        let (_ws, ro) = self.load_main(repo)?;
        Ok(ChangeId(self.trunk_commit(repo, &ro)?.id().hex()))
    }

    /// Pushes `main`, jj's trunk: git's own ref can be a merge ahead (`settle_git_main`).
    fn push_backup(
        &self,
        repo: &str,
        remote_url: &str,
        branch: Option<&str>,
        main: ChangeId,
    ) -> Result<ChangeId> {
        let (url, kind) = remote_arg(remote_url)?;
        let name = self.trunk_name(repo)?;
        let git_dir = self.repo_dir(repo).join("git");
        let target = match branch {
            Some(b) => branch_ref(&git_dir, b)?,
            None => format!("refs/heads/{name}"),
        };
        // no `+` and no --force: a remote that moved elsewhere rejects the push
        let program = remote_program(kind, "receive-pack");
        let refspec = format!("{}:{target}", main.0);
        let push = |lease: Option<&str>| {
            let mut args = vec!["push", "--porcelain"];
            args.extend(program.as_deref());
            args.extend(lease);
            args.extend(["--", url, &refspec]);
            git_cmd_timeout(&git_dir, &args, PUSH_TIMEOUT)
        };
        let branch = branch.unwrap_or(&name);
        if let Err(e) = push(None) {
            // a branch of the backup's own that still is what was pushed last, and trunk has
            // left that commit: trunk followed a rewritten history, or a merge was undone
            let seen = seen(&git_dir, url, branch).filter(|seen| {
                let on_trunk = ["merge-base", "--is-ancestor", seen, &main.0];
                branch != name && git_cmd(&git_dir, &on_trunk).is_err()
            });
            let Some(seen) = seen else { return Err(e) };
            push(Some(&format!("--force-with-lease={target}:{seen}")))?;
        }
        set_seen(&git_dir, url, branch, &main.0)?;
        Ok(main)
    }

    /// Fetches `branch` of `remote_url` into `refs/av/advance/<branch>` of the repo's git dir and
    /// returns the commit fetched and what was last seen of the branch (`seen`) before that: a
    /// push that lands while the fetch runs makes the fetched commit old, not the branch
    /// rewritten. Touches no jj state (only that private ref), so it runs without the per-repo
    /// lock: a slow remote never holds up snapshots.
    fn fetch_advance(
        &self,
        repo: &str,
        remote_url: &str,
        branch: &str,
    ) -> Result<(ChangeId, Option<String>)> {
        let (url, kind) = remote_arg(remote_url)?;
        // an unknown repo is NotFound before any git runs
        self.loader(repo)?;
        let git_dir = self.repo_dir(repo).join("git");
        let source = branch_ref(&git_dir, branch)?;
        let last_seen = seen(&git_dir, remote_url, branch);
        let local = format!("refs/av/advance/{branch}");
        // a private ref (forced: it only ever mirrors the remote), never a local branch
        let program = remote_program(kind, "upload-pack");
        let refspec = format!("+{source}:{local}");
        let mut args = vec!["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
        args.extend(program.as_deref());
        args.extend(["--", url, &refspec]);
        git_cmd_timeout(&git_dir, &args, FETCH_TIMEOUT)?;
        let fetched = git_cmd(
            &git_dir,
            &["rev-parse", "--verify", &format!("{local}^{{commit}}")],
        )?;
        check_size(&git_dir, &fetched)?;
        Ok((ChangeId(fetched), last_seen))
    }

    /// Moves trunk to `to` (a commit `fetch_advance` brought into the git dir) when it descends
    /// from trunk, or when all of trunk was on the remote branch when that was `last_seen` (as
    /// `fetch_advance` answers both): the branch was rewritten since, and trunk has no work of its own to lose. The
    /// commit enters jj as jj's git import brings a new head in (`import_head_commits`, then
    /// `add_head`); no operation is committed unless trunk moves. Commits trunk leaves stay in
    /// the store (jj keeps a ref to each head), so tasks based on them and records naming them
    /// go on.
    fn advance_to(
        &self,
        repo: &str,
        url: &str,
        branch: &str,
        (to, last_seen): (ChangeId, Option<String>),
    ) -> Result<Advance> {
        let outcome = self.advance_from(repo, branch, last_seen.as_deref(), to)?;
        let (Advance::FastForwarded { to: on_trunk, .. }
        | Advance::Rewritten { to: on_trunk, .. }
        | Advance::UpToDate { head: on_trunk }
        | Advance::Ahead {
            remote: on_trunk, ..
        }) = &outcome
        else {
            return Ok(outcome);
        };
        // a bundle is a file read once: it has no branch to follow
        if last_seen.as_ref() != Some(&on_trunk.0) && !Path::new(url).is_file() {
            set_seen(&self.repo_dir(repo).join("git"), url, branch, &on_trunk.0)?;
        }
        Ok(outcome)
    }

    /// `advance_to`, which leaves what was seen of the branch as it is.
    fn advance_from(
        &self,
        repo: &str,
        branch: &str,
        last_seen: Option<&str>,
        to: ChangeId,
    ) -> Result<Advance> {
        let (_ws, ro) = self.load_main(repo)?;
        let trunk = self.trunk_commit(repo, &ro)?;
        let from = ChangeId(trunk.id().hex());
        if from == to {
            return Ok(Advance::UpToDate { head: from });
        }
        let id = CommitId::try_from_hex(&to.0)
            .ok_or_else(|| AvError::Vcs(format!("git gave a bad commit id {}", to.0)))?;
        git::get_git_backend(ro.store())
            .map_err(verr)?
            .import_head_commits([&id])
            .map_err(verr)?;
        let remote = ro.store().get_commit(&id).map_err(verr)?;
        let mut tx = ro.start_transaction();
        block_on(tx.repo_mut().add_head(&remote)).map_err(verr)?;
        let index = tx.repo().index();
        let on = |a: &CommitId, b: &CommitId| block_on(index.is_ancestor(a, b)).map_err(verr);
        let forward = on(trunk.id(), remote.id())?;
        let was_seen = match last_seen.and_then(CommitId::try_from_hex) {
            Some(seen) => block_on(index.has_id(&seen)).map_err(verr)? && on(trunk.id(), &seen)?,
            None => false,
        };
        if !forward && !was_seen {
            let behind = on(remote.id(), trunk.id())?;
            let (trunk, remote) = (from, to);
            return Ok(if behind {
                Advance::Ahead { trunk, remote }
            } else {
                Advance::Diverged { trunk, remote }
            });
        }
        let ro = block_on(tx.commit(format!("av advance: import {branch}"))).map_err(verr)?;
        self.move_trunk(repo, &ro, &remote, &format!("av advance from {branch}"))?;
        Ok(if forward {
            Advance::FastForwarded { from, to }
        } else {
            Advance::Rewritten { from, to }
        })
    }

    fn trunk_log(&self, repo: &str, limit: usize) -> Result<Vec<LogEntry>> {
        let (_ws, ro) = self.load_main(repo)?;
        let mut commit = self.trunk_commit(repo, &ro)?;
        let root = ro.store().root_commit_id().clone();
        let mut out = vec![];
        while out.len() < limit && commit.id() != &root {
            out.push(LogEntry {
                change: ChangeId(commit.id().hex()),
                parents: commit
                    .parent_ids()
                    .iter()
                    .map(|p| ChangeId(p.hex()))
                    .collect(),
                description: commit.description().to_owned(),
            });
            let Some(first) = commit.parent_ids().first().cloned() else {
                break;
            };
            commit = ro.store().get_commit(&first).map_err(verr)?;
        }
        Ok(out)
    }

    /// All ancestors of trunk, newest committer time first (ties by id), at most `limit`.
    fn history(&self, repo: &str, limit: usize) -> Result<Vec<LogEntry>> {
        let (_ws, ro) = self.load_main(repo)?;
        let root = ro.store().root_commit_id().clone();
        let key = |c: &Commit| (c.committer().timestamp.timestamp.0, c.id().hex());
        let mut seen = HashSet::new();
        let mut heap = std::collections::BinaryHeap::new();
        let trunk = self.trunk_commit(repo, &ro)?;
        seen.insert(trunk.id().clone());
        heap.push((key(&trunk), trunk));
        let mut out = vec![];
        while out.len() < limit {
            let Some((_, commit)) = heap.pop() else {
                break;
            };
            if commit.id() == &root {
                continue;
            }
            out.push(LogEntry {
                change: ChangeId(commit.id().hex()),
                parents: commit
                    .parent_ids()
                    .iter()
                    .map(|p| ChangeId(p.hex()))
                    .collect(),
                description: commit.description().to_owned(),
            });
            for p in commit.parent_ids() {
                if p != &root && seen.insert(p.clone()) {
                    let parent = ro.store().get_commit(p).map_err(verr)?;
                    heap.push((key(&parent), parent));
                }
            }
        }
        Ok(out)
    }

    /// Puts git's main back where jj's is. A daemon killed inside `move_trunk` leaves it at a
    /// commit of jj's own that jj has no operation for, and jj exports over no ref it did not
    /// write itself: no merge would pass again. A commit jj does not know was put there by
    /// somebody else, and stays.
    fn settle_git_main(&self, repo: &str, ro: &Arc<ReadonlyRepo>, target: &Commit) -> Result<()> {
        let git_dir = self.repo_dir(repo).join("git");
        let refname = format!("refs/heads/{}", self.trunk_name(repo)?);
        let main = self.trunk_commit(repo, ro)?.id().hex();
        let at = git_cmd(&git_dir, &["rev-parse", "--verify", &refname])?;
        let Some(id) = CommitId::try_from_hex(&at) else {
            return Ok(());
        };
        if at != main && &id != target.id() && block_on(ro.index().has_id(&id)).map_err(verr)? {
            git_cmd(&git_dir, &["update-ref", &refname, &main, &at])?;
        }
        Ok(())
    }

    fn move_trunk(
        &self,
        repo: &str,
        ro: &Arc<ReadonlyRepo>,
        target: &Commit,
        op: &str,
    ) -> Result<()> {
        let name = self.trunk_name(repo)?;
        self.settle_git_main(repo, ro, target)?;
        let mut tx = ro.start_transaction();
        tx.repo_mut()
            .set_local_bookmark_target(RefName::new(&name), RefTarget::normal(target.id().clone()));
        let stats = git::export_refs(tx.repo_mut()).map_err(verr)?;
        if !stats.failed_bookmarks.is_empty() {
            return Err(AvError::Vcs(format!(
                "could not export {name} to git: {:?}",
                stats.failed_bookmarks
            )));
        }
        block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
        block_on(tx.commit(op)).map_err(verr)?;
        Ok(())
    }

    fn merge_task(
        &self,
        repo: &str,
        slug: &str,
        expected_head: &ChangeId,
        message: &str,
    ) -> Result<MergeOutcome> {
        let head = self.snapshot(repo, slug)?;
        if &head != expected_head {
            return Err(AvError::IllegalState(format!(
                "workspace {slug} changed since it was approved (head {} is not {}); submit again",
                short(&head.0),
                short(&expected_head.0)
            )));
        }
        let (_ws, ro) = self.load_main(repo)?;
        let task = self.commit_in_repo(&ro, &head)?;
        let trunk = self.trunk_commit(repo, &ro)?;
        let base_tree = block_on(task.parent_tree(ro.as_ref())).map_err(verr)?;
        let merged = block_on(MergedTree::merge(Merge::from_vec(vec![
            (trunk.tree(), "main".to_owned()),
            (base_tree, "task base".to_owned()),
            (task.tree(), format!("task {slug}")),
        ])))
        .map_err(verr)?;
        if merged.has_conflict() {
            return Ok(MergeOutcome::Conflicted {
                paths: conflict_paths(&merged),
            });
        }
        let mut tx = ro.start_transaction();
        let commit = block_on(
            tx.repo_mut()
                .new_commit(vec![trunk.id().clone()], merged)
                .set_description(message)
                .write(),
        )
        .map_err(verr)?;
        let ro = block_on(tx.commit(format!("av merge {slug}: write commit"))).map_err(verr)?;
        self.move_trunk(repo, &ro, &commit, &format!("av merge {slug}"))?;
        Ok(MergeOutcome::Merged {
            pre_merge: ChangeId(trunk.id().hex()),
            main: ChangeId(commit.id().hex()),
        })
    }

    /// Onto trunk, or onto a copy of `on`. A child of `on` itself would be rewritten with it when
    /// its task goes on (`rebase_descendants`), under the feet of this workspace.
    fn rebase_workspace(
        &self,
        repo: &str,
        slug: &str,
        on: Option<&ChangeId>,
    ) -> Result<RebaseOutcome> {
        let head = self.snapshot(repo, slug)?;
        let (mut ws, ro) = self.load_workspace(repo, &self.ws_dir(repo, slug))?;
        let name = ws.workspace_name().to_owned();
        let wc = self.commit_in_repo(&ro, &head)?;
        let mut tx = ro.start_transaction();
        let target = match on {
            None => self.trunk_commit(repo, &ro)?,
            Some(on) => {
                let on = self.commit_in_repo(&ro, on)?;
                let under = block_on(wc.parents()).map_err(verr)?;
                match under.first() {
                    // still on a copy of it: another one would only move this task's head
                    Some(p)
                        if p.parent_ids() == on.parent_ids() && p.tree_ids() == on.tree_ids() =>
                    {
                        p.clone()
                    }
                    _ => block_on(
                        tx.repo_mut()
                            .new_commit(on.parent_ids().to_vec(), on.tree())
                            .set_description(on.description())
                            .write(),
                    )
                    .map_err(verr)?,
                }
            }
        };
        let base = ChangeId(target.id().hex());
        if wc.parent_ids() == [target.id().clone()] {
            return Ok(RebaseOutcome {
                conflicts: conflict_paths(&wc.tree()),
                head,
                base,
            });
        }
        let rebased = block_on(rebase_commit(
            tx.repo_mut(),
            wc.clone(),
            vec![target.id().clone()],
        ))
        .map_err(verr)?;
        // The files before the operation: stopped in between, the task is still on its old base,
        // and main's new files are what main holds. The other way round, the next snapshot takes
        // the old base's files for the task's change and puts main back.
        self.before_write(slug);
        self.writing_files(repo, slug, || {
            let mut locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
            block_on(locked.locked_wc().check_out(&rebased)).map_err(verr)?;
            refresh_sparse(
                locked.locked_wc(),
                &rebased.tree(),
                &self.ws_dir(repo, slug),
                false,
            )?;
            block_on(locked.finish(ro.op_id().clone())).map_err(verr)?;
            Ok(())
        })?;
        tx.repo_mut()
            .set_wc_commit(name, rebased.id().clone())
            .map_err(verr)?;
        block_on(tx.repo_mut().rebase_descendants()).map_err(verr)?;
        let ro = block_on(tx.commit(format!("av sync {slug}"))).map_err(verr)?;
        let locked = block_on(ws.start_working_copy_mutation()).map_err(verr)?;
        block_on(locked.finish(ro.op_id().clone())).map_err(verr)?;
        Ok(RebaseOutcome {
            head: ChangeId(rebased.id().hex()),
            base,
            conflicts: conflict_paths(&rebased.tree()),
        })
    }

    fn revert_merge(
        &self,
        repo: &str,
        merge_commit: &ChangeId,
        message: &str,
    ) -> Result<MergeOutcome> {
        let (_ws, ro) = self.load_main(repo)?;
        let merge = self.commit_in_repo(&ro, merge_commit)?;
        if merge.parent_ids().len() != 1 {
            return Err(AvError::IllegalState(format!(
                "{} has {} parents; only a single-parent merge commit can be reverted",
                short(&merge_commit.0),
                merge.parent_ids().len()
            )));
        }
        let trunk = self.trunk_commit(repo, &ro)?;
        let before = block_on(merge.parent_tree(ro.as_ref())).map_err(verr)?;
        // trunk + (before - merge): the merge's own change, inverted, on top of later work
        let reverted = block_on(MergedTree::merge(Merge::from_vec(vec![
            (trunk.tree(), "main".to_owned()),
            (merge.tree(), format!("merge {}", short(&merge_commit.0))),
            (before, "before the merge".to_owned()),
        ])))
        .map_err(verr)?;
        if reverted.has_conflict() {
            return Ok(MergeOutcome::Conflicted {
                paths: conflict_paths(&reverted),
            });
        }
        let mut tx = ro.start_transaction();
        let commit = block_on(
            tx.repo_mut()
                .new_commit(vec![trunk.id().clone()], reverted)
                .set_description(message)
                .write(),
        )
        .map_err(verr)?;
        let op = format!("av revert {}", short(&merge_commit.0));
        let ro = block_on(tx.commit(format!("{op}: write commit"))).map_err(verr)?;
        self.move_trunk(repo, &ro, &commit, &op)?;
        Ok(MergeOutcome::Merged {
            pre_merge: ChangeId(trunk.id().hex()),
            main: ChangeId(commit.id().hex()),
        })
    }

    fn undo_merge(&self, repo: &str, pre_merge: &ChangeId, merge_commit: &ChangeId) -> Result<()> {
        let (_ws, ro) = self.load_main(repo)?;
        let trunk = self.trunk_commit(repo, &ro)?;
        if trunk.id().hex() != merge_commit.0 {
            return Err(AvError::IllegalState(format!(
                "main moved since the merge (now {}); undo the later merges first",
                short(&trunk.id().hex())
            )));
        }
        let pre = self.commit_in_repo(&ro, pre_merge)?;
        self.move_trunk(
            repo,
            &ro,
            &pre,
            &format!("av undo merge {}", short(&merge_commit.0)),
        )
    }
}

fn short(hex: &str) -> &str {
    &hex[..hex.len().min(12)]
}

#[async_trait]
impl Vcs for JjVcs {
    async fn init_repo(&self, repo: &str, git_source: &Path) -> Result<ChangeId> {
        let (name, src) = (repo.to_owned(), git_source.to_owned());
        self.run(repo, move |i| i.init_repo(&name, &src)).await
    }

    async fn create_workspace(&self, repo: &str, slug: &str) -> Result<WorkspaceInfo> {
        let (name, slug) = (repo.to_owned(), slug.to_owned());
        self.run_then(
            repo,
            move |i| i.create_workspace(&name, &slug),
            |i, (made, base_change)| {
                Ok(WorkspaceInfo {
                    path: i.write_files(made)?,
                    base_change,
                })
            },
        )
        .await
    }

    async fn snapshot(&self, repo: &str, slug: &str) -> Result<ChangeId> {
        let (name, slug) = (repo.to_owned(), slug.to_owned());
        self.run(repo, move |i| i.snapshot(&name, &slug)).await
    }

    async fn changed_paths(
        &self,
        repo: &str,
        base: &ChangeId,
        head: &ChangeId,
    ) -> Result<Vec<String>> {
        let (name, b, h) = (repo.to_owned(), base.clone(), head.clone());
        self.read(repo, move |i| i.changed_paths(&name, &b, &h))
            .await
    }

    async fn renames(
        &self,
        repo: &str,
        base: &ChangeId,
        head: &ChangeId,
    ) -> Result<Vec<(String, String)>> {
        let (name, b, h) = (repo.to_owned(), base.clone(), head.clone());
        self.read(repo, move |i| i.renames(&name, &b, &h)).await
    }

    async fn list_files(&self, repo: &str, change: &ChangeId) -> Result<Vec<String>> {
        let (name, c) = (repo.to_owned(), change.clone());
        self.read(repo, move |i| i.list_files(&name, &c)).await
    }

    async fn read_file(&self, repo: &str, change: &ChangeId, path: &str) -> Result<Vec<u8>> {
        let (name, c, p) = (repo.to_owned(), change.clone(), vec![path.to_owned()]);
        let mut out = self
            .read(repo, move |i| i.read_files(&name, &c, &p))
            .await?;
        out.pop().map_or_else(
            || Err(AvError::Vcs("read_files returned nothing".into())),
            |(_, r)| r,
        )
    }

    async fn read_files(
        &self,
        repo: &str,
        change: &ChangeId,
        paths: &[String],
    ) -> Result<Vec<(String, Result<Vec<u8>>)>> {
        let (name, c, p) = (repo.to_owned(), change.clone(), paths.to_vec());
        self.read(repo, move |i| i.read_files(&name, &c, &p)).await
    }

    async fn list_repos(&self) -> Result<Vec<String>> {
        let root = self.inner.store_root.clone();
        tokio::task::spawn_blocking(move || {
            let mut names = Vec::new();
            for entry in std::fs::read_dir(&root).map_err(verr)? {
                let entry = entry.map_err(verr)?;
                if entry.path().join("main/.jj/repo").is_dir()
                    && let Some(n) = entry.file_name().to_str()
                {
                    names.push(n.to_owned());
                }
            }
            names.sort();
            Ok(names)
        })
        .await
        .map_err(verr)?
    }

    async fn trunk(&self, repo: &str) -> Result<ChangeId> {
        let name = repo.to_owned();
        self.run(repo, move |i| i.trunk(&name)).await
    }

    async fn trunk_branch(&self, repo: &str) -> Result<String> {
        let name = repo.to_owned();
        self.read(repo, move |i| i.trunk_name(&name)).await
    }

    async fn merge_task(
        &self,
        repo: &str,
        slug: &str,
        expected_head: &ChangeId,
        message: &str,
    ) -> Result<MergeOutcome> {
        let (name, slug, head, msg) = (
            repo.to_owned(),
            slug.to_owned(),
            expected_head.clone(),
            message.to_owned(),
        );
        self.run(repo, move |i| i.merge_task(&name, &slug, &head, &msg))
            .await
    }

    async fn push_backup(
        &self,
        repo: &str,
        remote_url: &str,
        branch: Option<&str>,
    ) -> Result<ChangeId> {
        let (name, url, branch) = (
            repo.to_owned(),
            remote_url.to_owned(),
            branch.map(str::to_owned),
        );
        let main = self.trunk(repo).await?;
        // the network part without the per-repo lock: a slow remote never holds up snapshots
        self.read(repo, move |i| {
            i.push_backup(&name, &url, branch.as_deref(), main)
        })
        .await
    }

    async fn advance_trunk(&self, repo: &str, remote_url: &str, branch: &str) -> Result<Advance> {
        let (name, url, b) = (repo.to_owned(), remote_url.to_owned(), branch.to_owned());
        // the network part without the per-repo lock, as `push_backup`
        let fetched = self
            .read(repo, move |i| i.fetch_advance(&name, &url, &b))
            .await?;
        let (name, url, b) = (repo.to_owned(), remote_url.to_owned(), branch.to_owned());
        self.run(repo, move |i| i.advance_to(&name, &url, &b, fetched))
            .await
    }

    async fn trunk_log(&self, repo: &str, limit: usize) -> Result<Vec<LogEntry>> {
        let name = repo.to_owned();
        self.run(repo, move |i| i.trunk_log(&name, limit)).await
    }

    async fn history(&self, repo: &str, limit: usize) -> Result<Vec<LogEntry>> {
        let name = repo.to_owned();
        self.run(repo, move |i| i.history(&name, limit)).await
    }

    async fn rebase_workspace(&self, repo: &str, slug: &str) -> Result<RebaseOutcome> {
        let (name, slug) = (repo.to_owned(), slug.to_owned());
        self.run(repo, move |i| {
            i.confined(&name, &slug, || i.rebase_workspace(&name, &slug, None))
        })
        .await
    }

    async fn rebase_workspace_onto(
        &self,
        repo: &str,
        slug: &str,
        head: &ChangeId,
    ) -> Result<RebaseOutcome> {
        let (name, slug, head) = (repo.to_owned(), slug.to_owned(), head.clone());
        self.run(repo, move |i| {
            i.confined(&name, &slug, || {
                i.rebase_workspace(&name, &slug, Some(&head))
            })
        })
        .await
    }

    async fn revert_merge(
        &self,
        repo: &str,
        merge_commit: &ChangeId,
        message: &str,
    ) -> Result<MergeOutcome> {
        let (name, commit, msg) = (repo.to_owned(), merge_commit.clone(), message.to_owned());
        self.run(repo, move |i| i.revert_merge(&name, &commit, &msg))
            .await
    }

    async fn undo_merge(
        &self,
        repo: &str,
        pre_merge: &ChangeId,
        merge_commit: &ChangeId,
    ) -> Result<()> {
        let (name, pre, merged) = (repo.to_owned(), pre_merge.clone(), merge_commit.clone());
        self.run(repo, move |i| i.undo_merge(&name, &pre, &merged))
            .await
    }

    async fn remove_workspace(&self, repo: &str, slug: &str) -> Result<bool> {
        let (name, slug) = (repo.to_owned(), slug.to_owned());
        self.run(repo, move |i| i.remove_workspace(&name, &slug))
            .await
    }

    async fn restore_workspace(
        &self,
        repo: &str,
        slug: &str,
        head: &ChangeId,
    ) -> Result<WorkspaceInfo> {
        let (name, slug, head) = (repo.to_owned(), slug.to_owned(), head.clone());
        self.run_then(
            repo,
            move |i| i.restore_workspace(&name, &slug, &head),
            |i, (made, base_change)| {
                Ok(WorkspaceInfo {
                    path: i.write_files(made)?,
                    base_change,
                })
            },
        )
        .await
    }

    async fn off_disk(&self, repo: &str, slug: &str) -> Result<Vec<String>> {
        let (name, slug) = (repo.to_owned(), slug.to_owned());
        self.run(repo, move |i| {
            i.writing_files(&name, &slug, || i.off_disk_prefixes(&name, &slug))
        })
        .await
    }

    async fn widen_workspace(
        &self,
        repo: &str,
        slug: &str,
        paths: &[String],
    ) -> Result<Vec<String>> {
        let (name, slug, paths) = (repo.to_owned(), slug.to_owned(), paths.to_vec());
        self.read(repo, move |i| {
            i.writing_files(&name, &slug, || i.widen(&name, &slug, &paths))
        })
        .await
    }

    async fn apply_patch(&self, repo: &str, slug: &str, patch: &[u8]) -> Result<Vec<String>> {
        let (name, slug, patch) = (repo.to_owned(), slug.to_owned(), patch.to_vec());
        self.run(repo, move |i| {
            i.writing_files(&name, &slug, || i.apply_patch(&name, &slug, &patch))
        })
        .await
    }

    async fn diff_patch(
        &self,
        repo: &str,
        from: Option<&ChangeId>,
        to: &ChangeId,
    ) -> Result<Vec<u8>> {
        let (name, from, to) = (repo.to_owned(), from.cloned(), to.clone());
        self.read(repo, move |i| i.diff_patch(&name, from.as_ref(), &to))
            .await
    }

    async fn tree_id(&self, repo: &str, change: &ChangeId) -> Result<String> {
        let (name, change) = (repo.to_owned(), change.clone());
        self.read(repo, move |i| i.tree_id(&name, &change)).await
    }

    async fn resolve_commit(&self, repo: &str, id: &str) -> Result<ChangeId> {
        let (name, id) = (repo.to_owned(), id.to_owned());
        self.read(repo, move |i| i.resolve_commit(&name, &id)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_paths_has_a_limit() {
        let path = |s: &str| RepoPathBuf::from_internal_string(s).unwrap();
        let list = Bounded::default();
        assert!(list.matches(&path("a.py")) && !list.visit(&path("src")).is_nothing());
        list.check().unwrap();
        assert!(!list.matches(&path(&"x".repeat(MAX_PATHS_BYTES))));
        assert!(list.visit(&path("src")).is_nothing(), "the walk ends");
        assert!(matches!(list.check(), Err(AvError::Invalid(_))));
    }

    /// A merge's push lands between the fetch of an advance and the rest of it.
    #[tokio::test]
    async fn a_push_that_lands_during_a_fetch_does_not_take_trunk_back() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let git = |args: &[&str]| git_cmd(dir.path(), args).unwrap();
        git(&["init", "-q", "-b", "main", "src"]);
        std::fs::write(at("src/a.py"), "a = 1\n").unwrap();
        git(&["-C", "src", "add", "-A"]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
        git(&[&["-C", "src"], &who[..], &["commit", "-qm", "init"]].concat());
        git(&["clone", "-q", "--bare", "src", "remote.git"]);
        let url = at("remote.git").to_str().unwrap().to_owned();

        let vcs = JjVcs::new(at("store"), at("ws"));
        let first = vcs.init_repo("demo", &at("src")).await.unwrap();
        vcs.push_backup("demo", &url, None).await.unwrap();
        let fetched = vcs.inner.fetch_advance("demo", &url, "main").unwrap();
        assert_eq!(fetched.0, first);

        vcs.create_workspace("demo", "t1").await.unwrap();
        std::fs::write(at("ws/demo/t1/b.py"), "b = 1\n").unwrap();
        let head = vcs.snapshot("demo", "t1").await.unwrap();
        vcs.merge_task("demo", "t1", &head, "t1").await.unwrap();
        let merged = vcs.push_backup("demo", &url, None).await.unwrap();
        assert_ne!(merged, first);

        let outcome = vcs.inner.advance_to("demo", &url, "main", fetched);
        let (trunk, remote) = (merged.clone(), first);
        assert_eq!(outcome.unwrap(), Advance::Ahead { trunk, remote });
        assert_eq!(vcs.trunk("demo").await.unwrap(), merged);
    }
}
