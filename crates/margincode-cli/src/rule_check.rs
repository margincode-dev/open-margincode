//! `av check-rules`: reads a checkout's agent rule files and reports each reference the checkout
//! no longer supports (a path, a package script, a make target, a cargo package, a just recipe).
//! Local and deterministic: no daemon, no network. A finding must be one a maintainer would agree
//! is wrong, so every doubt (a template, an example, a generated file, a makefile that can make
//! more than it lists) means no finding.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use margincode_core::rulefile::is_rule_file;
use regex::Regex;
use regex::bytes::{Regex as BytesRegex, RegexBuilder};
use serde::Serialize;

pub const MAX_FILES: usize = 200;
pub const MAX_FILE_BYTES: u64 = 256 << 10;
const MAX_MANIFEST_BYTES: u64 = 4 << 20;
/// A longer `.gitignore` line, more lines or pattern bytes than this in all, or a pattern whose
/// regex is over `MAX_IGNORE_REGEX`, and no path is flagged: a pattern not read might have
/// ignored it. Measured on a release build (regex 1.13.1): before the byte regex and these caps,
/// 500 lines of 1,023 `?` took 519 MiB; under them the worst case found took 71 MiB.
const MAX_IGNORE_PATTERN: usize = 1024;
const MAX_IGNORE_LINES: usize = 5_000;
const MAX_IGNORE_BYTES: usize = 256 << 10;
const MAX_IGNORE_REGEX: usize = 64 << 10;
/// A longer code span or link target is not a path to check.
const MAX_PATH_CLAIM: usize = 1024;
/// A name with more dots than this is not indexed by its dotted prefixes.
const MAX_STEM_DOTS: usize = 8;

/// The work one run may do; every file in the checkout is someone else's input.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Past this many entries the tree is not walked further and nothing is flagged: what looks
    /// missing might be in the part not seen.
    pub entries: usize,
    /// References checked in one rule file, and in all of them.
    pub claims_per_file: usize,
    pub claims: usize,
    /// Index entries and ignore patterns compared, in all; past it no path is flagged.
    pub steps: usize,
}

pub const LIMITS: Limits = Limits {
    entries: 500_000,
    claims_per_file: 2_000,
    claims: 20_000,
    steps: 5_000_000,
};
const SKIP_DIRS: [&str; 8] = [
    ".git",
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    ".venv",
    "venv",
];
const OUTPUT_DIRS: [&str; 14] = [
    "node_modules",
    "target",
    "dist",
    "build",
    "out",
    "coverage",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    "bin",
    "obj",
    "tmp",
    ".git",
];
/// A path on a line with one of these is history, a plan, an example or another repository's,
/// not a claim.
const PATH_LINE_SKIPS: [&str; 36] = [
    "removed",
    "deleted",
    "no longer",
    "formerly",
    "was ",
    "used to",
    "deprecated",
    "legacy",
    "create",
    "add ",
    "new ",
    "generate",
    "will ",
    "should ",
    "e.g.",
    "for example",
    "such as",
    "like ",
    "named",
    "ignored",
    "gitignore",
    "output",
    "not exist",
    "don't",
    "do not",
    "never",
    "if ",
    "when ",
    "optional",
    "copy",
    "rename",
    "move",
    "mv ",
    "upstream",
    "installed",
    "inside that",
];
const COMMAND_LINE_SKIPS: [&str; 6] = [
    "removed",
    "no longer",
    "deprecated",
    "formerly",
    "e.g.",
    "for example",
];
/// Words that make a path segment or a command argument a placeholder wherever they appear.
const PLACEHOLDER_WORDS: [&str; 14] = [
    "your",
    "my",
    "foo",
    "bar",
    "baz",
    "qux",
    "xxx",
    "xxxx",
    "yyy",
    "yyyy",
    "nnn",
    "nnnn",
    "example",
    "placeholder",
];
/// A whole path segment (before its first dot) that is a placeholder.
const PLACEHOLDER_SEGMENTS: [&str; 7] = [
    "path",
    "to",
    "name",
    "something",
    "whatever",
    "filename",
    "dirname",
];
const PLACEHOLDER_ARGS: [&str; 13] = [
    "name", "script", "target", "recipe", "package", "pkg", "crate", "task", "command", "cmd",
    "foo", "bar", "xxx",
];
/// `yarn run X` and `bun run X` also run a dependency's binary; these are common ones whose
/// name is not their package's.
const JS_BINS: [&str; 6] = ["tsc", "tsx", "ts-node", "vue-tsc", "next", "nuxt"];
const SHELL_FENCES: [&str; 9] = [
    "sh",
    "bash",
    "shell",
    "zsh",
    "fish",
    "console",
    "shell-session",
    "shellsession",
    "terminal",
];
/// Fences whose lines are as often prose as commands: `make sure the build passes`.
const PLAIN_FENCES: [&str; 3] = ["", "text", "txt"];
/// A word after `make` or `just` that says the line is prose (`all` is a real target).
const STOP_WORDS: [&str; 22] = [
    "sure", "it", "the", "a", "an", "use", "changes", "your", "this", "that", "any", "to", "of",
    "and", "or", "in", "on", "with", "for", "is", "be", "you",
];
/// Cargo subcommands whose `-p` names a dependency or a crate on crates.io.
const CARGO_DEP_COMMANDS: [&str; 10] = [
    "update",
    "tree",
    "add",
    "remove",
    "install",
    "uninstall",
    "search",
    "info",
    "pkgid",
    "vendor",
];

#[derive(Debug, Serialize)]
pub struct Report {
    pub root: String,
    pub rule_files: usize,
    pub checked: usize,
    pub findings: usize,
    /// A limit stopped the checks early: findings are a floor.
    pub truncated: bool,
    /// False when the walk stopped early or a directory could not be read: nothing is flagged.
    pub walk_complete: bool,
    /// False when a `.gitignore` could not be read in full: no path is flagged.
    pub ignores_complete: bool,
    pub skipped: Vec<Skipped>,
    pub files: Vec<FileReport>,
}

#[derive(Debug, Serialize)]
pub struct Skipped {
    pub path: String,
    pub reason: &'static str,
}

#[derive(Debug, Serialize)]
pub struct FileReport {
    pub path: String,
    pub lines: usize,
    pub checked: usize,
    pub truncated: bool,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub line: usize,
    pub kind: &'static str,
    pub claim: String,
    pub reason: &'static str,
}

/// Checks every rule file under `root` (a directory).
pub fn check(root: &Path) -> io::Result<Report> {
    check_with(root, LIMITS)
}

pub fn check_with(root: &Path, limits: Limits) -> io::Result<Report> {
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a directory", root.display()),
        ));
    }
    let root = root.canonicalize()?;
    let co = Checkout::load(&root, limits);
    let mut files = Vec::new();
    let mut skipped = Vec::new();
    let mut claims_left = limits.claims;
    for rel in &co.rule_files {
        let reason = match fs::symlink_metadata(root.join(rel)) {
            Ok(m) if m.len() > MAX_FILE_BYTES => "over 256 KiB",
            Ok(_) => match fs::read(root.join(rel)).map(String::from_utf8) {
                Ok(Ok(text)) => {
                    files.push(check_file(&co, rel, &text, &mut claims_left));
                    continue;
                }
                Ok(Err(_)) => "not UTF-8",
                Err(_) => "unreadable",
            },
            Err(_) => "unreadable",
        };
        skipped.push(Skipped {
            path: rel.clone(),
            reason,
        });
    }
    Ok(Report {
        root: root.display().to_string(),
        rule_files: files.len(),
        checked: files.iter().map(|f| f.checked).sum(),
        findings: files.iter().map(|f| f.findings.len()).sum(),
        truncated: co.truncated.get() || files.iter().any(|f| f.truncated),
        walk_complete: co.complete,
        ignores_complete: co.ignores_complete,
        skipped,
        files,
    })
}

/// The human report: findings by file, a summary, and one hint.
pub fn render(r: &Report) -> String {
    let mut out = String::new();
    for s in &r.skipped {
        out += &format!("skipped {}: {}\n", escape(&s.path), s.reason);
    }
    if r.rule_files == 0 {
        out += &format!(
            "no agent rule file (CLAUDE.md, AGENTS.md, GEMINI.md, .cursorrules, .windsurfrules, \
             .github/copilot-instructions.md, .cursor/rules/) in {}\n",
            escape(&r.root)
        );
        return out;
    }
    for f in r.files.iter().filter(|f| !f.findings.is_empty()) {
        for x in &f.findings {
            out += &format!(
                "{}:{}  {}  `{}`  {}\n",
                escape(&f.path),
                x.line,
                x.kind.replace('_', " "),
                escape(&x.claim),
                x.reason
            );
        }
        out.push('\n');
    }
    if !r.walk_complete {
        out += "the tree was not read in full (over the entry limit, or a directory could not be \
                read): nothing is flagged\n";
    }
    if !r.ignores_complete {
        out += "a .gitignore was not read in full (unreadable, not UTF-8, a pattern too long or \
                not understood, or past the limits): no path is flagged\n";
    }
    if r.truncated {
        out += "stopped early at a work limit (references per file, in all, or lookups): \
                findings are a floor\n";
    }
    out += &format!(
        "{} rule file{}, {} reference{} checked, {} not supported by the code\n",
        r.rule_files,
        plural(r.rule_files),
        r.checked,
        plural(r.checked),
        r.findings
    );
    if r.findings == 0 && (r.truncated || !r.walk_complete) {
        out += "nothing found, but the check is incomplete (above)\n";
    } else if r.findings == 0 {
        out += "nothing wrong found\n";
    }
    out += "av checks a team's memory against the code like this every night: av init, then av dream --if-due 24h\n";
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Text from the checkout, safe to print: control and bidi characters as `\u{..}`.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            out += &format!("\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

/// What the checkout holds, read once.
struct Checkout {
    root: PathBuf,
    /// Every walked entry, relative and `/`-separated, sorted.
    paths: Vec<String>,
    /// Whether each of `paths` is a directory (never a symlink).
    is_dir: Vec<bool>,
    /// Indices into `paths` by last segment, and by each dotted prefix of it (`x.d.ts`: `x`,
    /// `x.d`), so a suffix lookup reads one list, not the tree.
    by_name: HashMap<String, Vec<usize>>,
    /// Built on first use: most checks never need it.
    by_stem: OnceCell<HashMap<String, Vec<usize>>>,
    /// False when the walk stopped early or a directory could not be read.
    complete: bool,
    rule_files: Vec<String>,
    /// Each `.gitignore` pattern with its directory, as an anchored regex.
    ignores: Vec<(String, BytesRegex)>,
    /// False when a `.gitignore` could not be read, or a line was too long, did not compile or
    /// was past a cap.
    ignores_complete: bool,
    /// Submodule paths: empty in a clone made without them.
    submodules: Vec<String>,
    /// `None`: no package.json, or one did not parse.
    scripts: Option<HashSet<String>>,
    /// Dependencies, and a scoped one's name after its `/`: `yarn run X` may run their binary.
    js_bins: HashSet<String>,
    /// `None`: no root makefile, or a makefile can make targets it does not list.
    make_targets: Option<HashSet<String>>,
    /// Root entries' names up to their first dot: `make hello` builds `hello.c` by itself.
    root_stems: HashSet<String>,
    /// `None`: no root Cargo.toml. Else every name and key in any Cargo.toml or Cargo.lock.
    cargo_names: Option<HashSet<String>>,
    /// `None`: no root justfile, or it imports, has modules or falls back.
    just_recipes: Option<HashSet<String>>,
    /// Work left (`Limits::steps`), and answers already worked out, per path and directory.
    steps: Cell<usize>,
    step_limit: usize,
    claims_per_file: usize,
    memo: RefCell<HashMap<(String, String), bool>>,
    /// A limit was hit outside one rule file's own count.
    truncated: Cell<bool>,
}

/// What is at a path, read without following a symlink at any step.
#[derive(PartialEq)]
enum Probe {
    Missing,
    File,
    Dir,
    /// Through or at a symlink, or unreadable: cannot tell.
    Unknown,
}

impl Checkout {
    fn load(root: &Path, limits: Limits) -> Checkout {
        let (walked, complete) = walk(root, limits.entries);
        let (paths, is_dir): (Vec<String>, Vec<bool>) = walked.into_iter().unzip();
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, p) in paths.iter().enumerate() {
            let name = p.rsplit('/').next().unwrap_or(p);
            by_name.entry(name.to_owned()).or_default().push(i);
        }
        let mut rule_files: Vec<String> = paths
            .iter()
            .filter(|p| is_rule_file(p))
            .filter(|p| fs::symlink_metadata(root.join(p)).is_ok_and(|m| m.is_file()))
            .cloned()
            .collect();
        rule_files.sort_by_key(|p| (p.matches('/').count(), p.clone()));
        let too_many_rule_files = rule_files.len() > MAX_FILES;
        rule_files.truncate(MAX_FILES);
        let named = |names: &[&str]| -> Vec<&String> {
            paths
                .iter()
                .filter(|p| names.contains(&p.rsplit('/').next().unwrap_or(p)))
                .collect()
        };
        let read = |p: &str| -> Option<String> {
            let m = fs::symlink_metadata(root.join(p)).ok()?;
            (m.is_file() && m.len() <= MAX_MANIFEST_BYTES)
                .then(|| fs::read_to_string(root.join(p)).ok())
                .flatten()
        };
        let at_root = |names: &[&str]| paths.iter().any(|p| names.contains(&p.as_str()));

        let (mut scripts, mut js_bins) = (Some(HashSet::new()), HashSet::new());
        let packages = named(&["package.json"]);
        if packages.is_empty() || !named(&["package.yaml", "package.json5"]).is_empty() {
            scripts = None;
        }
        for p in packages {
            let parsed = read(p).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            let Some(v) = parsed.filter(|v| v.is_object()) else {
                scripts = None;
                break;
            };
            if let (Some(s), Some(obj)) = (scripts.as_mut(), v["scripts"].as_object()) {
                s.extend(obj.keys().cloned());
            }
            for k in [
                "dependencies",
                "devDependencies",
                "peerDependencies",
                "optionalDependencies",
            ] {
                for dep in v[k].as_object().into_iter().flat_map(|o| o.keys()) {
                    js_bins.insert(dep.clone());
                    if let Some((_, bin)) = dep.rsplit_once('/') {
                        js_bins.insert(bin.to_owned());
                    }
                }
            }
        }

        let make_targets = at_root(&["Makefile", "makefile", "GNUmakefile"])
            .then(|| {
                let mks: Vec<&String> = paths
                    .iter()
                    .filter(|p| {
                        let base = p.rsplit('/').next().unwrap_or(p);
                        matches!(base, "Makefile" | "makefile" | "GNUmakefile")
                            || base.ends_with(".mk")
                    })
                    .collect();
                let texts: Option<Vec<String>> = mks.iter().map(|p| read(p)).collect();
                make_targets(&texts?)
            })
            .flatten();

        let cargo_names = at_root(&["Cargo.toml"])
            .then(|| {
                let mut names = HashSet::new();
                let mut out_of_walk = false;
                for p in named(&["Cargo.toml", "Cargo.lock"]) {
                    let t = read(p)?;
                    out_of_walk |= p.ends_with("Cargo.toml") && points_out_of_walk(&t);
                    cargo_names_in(&t, &mut names);
                }
                // The lock names every package, members out of the walk included.
                (!out_of_walk || at_root(&["Cargo.lock"])).then_some(names)
            })
            .flatten();

        let justfiles: Vec<&String> = paths
            .iter()
            .filter(|p| matches!(p.to_ascii_lowercase().as_str(), "justfile" | ".justfile"))
            .collect();
        let just_recipes = if justfiles.is_empty() {
            None
        } else {
            let mut all = Some(HashSet::new());
            for p in justfiles {
                match (all.as_mut(), read(p).as_deref().and_then(just_recipes)) {
                    (Some(a), Some(r)) => a.extend(r),
                    _ => all = None,
                }
            }
            all
        };

        let mut ignores = Vec::new();
        let mut ignores_complete = true;
        let mut ignore_bytes = 0;
        'files: for p in named(&[".gitignore"]) {
            // Git reads neither a symlinked `.gitignore` nor a directory of that name.
            if fs::symlink_metadata(root.join(p)).is_ok_and(|m| !m.is_file()) {
                continue;
            }
            let dir = p.rsplit_once('/').map_or("", |(d, _)| d);
            let Some(text) = read(p) else {
                ignores_complete = false;
                break;
            };
            let lines = text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'));
            for l in lines {
                ignore_bytes += l.len();
                let re = (ignores.len() < MAX_IGNORE_LINES && ignore_bytes <= MAX_IGNORE_BYTES)
                    .then(|| ignore_regex(l))
                    .flatten();
                let Some(re) = re else {
                    ignores_complete = false;
                    break 'files;
                };
                ignores.push((dir.to_owned(), re));
            }
        }

        Checkout {
            root: root.to_path_buf(),
            complete,
            rule_files,
            ignores,
            ignores_complete,
            submodules: read(".gitmodules").map_or_else(Vec::new, |t| {
                t.lines()
                    .filter_map(|l| l.trim().strip_prefix("path"))
                    .filter_map(|l| l.trim_start().strip_prefix('='))
                    .map(|p| p.trim().trim_end_matches('/').to_owned())
                    .collect()
            }),
            scripts,
            js_bins,
            make_targets,
            root_stems: paths
                .iter()
                .filter(|p| !p.contains('/'))
                .map(|p| p.split('.').next().unwrap_or(p).to_owned())
                .collect(),
            cargo_names,
            just_recipes,
            paths,
            is_dir,
            by_name,
            by_stem: OnceCell::new(),
            steps: Cell::new(0),
            step_limit: limits.steps,
            claims_per_file: limits.claims_per_file,
            memo: RefCell::new(HashMap::new()),
            truncated: Cell::new(too_many_rule_files || !ignores_complete),
        }
    }

    fn by_stem(&self) -> &HashMap<String, Vec<usize>> {
        self.by_stem.get_or_init(|| {
            let mut by_stem: HashMap<String, Vec<usize>> = HashMap::new();
            for (i, p) in self.paths.iter().enumerate() {
                let name = p.rsplit('/').next().unwrap_or(p);
                for (at, _) in name.match_indices('.').take(MAX_STEM_DOTS) {
                    by_stem.entry(name[..at].to_owned()).or_default().push(i);
                }
            }
            by_stem
        })
    }

    /// Spends one step; false once the budget is gone.
    fn step(&self) -> bool {
        if self.steps.get() >= self.step_limit {
            self.truncated.set(true);
            return false;
        }
        self.steps.set(self.steps.get() + 1);
        true
    }

    /// Whether a walked path listed under `key` in `index` passes `test`; `None` when the
    /// budget ran out first.
    fn any_in(
        &self,
        index: &HashMap<String, Vec<usize>>,
        key: &str,
        test: impl Fn(usize) -> bool,
    ) -> Option<bool> {
        for &i in index.get(key).map_or(&[][..], Vec::as_slice) {
            if !self.step() {
                return None;
            }
            if test(i) {
                return Some(true);
            }
        }
        Some(false)
    }

    fn probe(&self, base: &str, rel: &str) -> Probe {
        let rel = Path::new(base).join(rel);
        let comps: Vec<Component> = rel.components().collect();
        let mut at = self.root.clone();
        let mut kind = Probe::Dir;
        for c in &comps {
            let Component::Normal(name) = c else {
                return Probe::Unknown;
            };
            if kind == Probe::File {
                return Probe::Missing;
            }
            at.push(name);
            kind = match fs::symlink_metadata(&at) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Probe::Missing,
                Err(_) => return Probe::Unknown,
                Ok(m) if m.file_type().is_symlink() => return Probe::Unknown,
                Ok(m) if m.is_dir() => Probe::Dir,
                Ok(_) => Probe::File,
            };
        }
        kind
    }

    /// `cand` passed every skip: is it missing for sure? The same question is answered once.
    fn path_missing(&self, cand: &str, dir: &str) -> bool {
        if !self.complete || !self.ignores_complete {
            return false;
        }
        let key = (cand.to_owned(), dir.to_owned());
        if let Some(&missing) = self.memo.borrow().get(&key) {
            return missing;
        }
        let missing = self.missing(cand, dir).unwrap_or(false);
        self.memo.borrow_mut().insert(key, missing);
        missing
    }

    /// `None`: cannot tell within the budget.
    fn missing(&self, cand: &str, dir: &str) -> Option<bool> {
        let first = cand.split('/').next().unwrap_or(cand);
        let (parent, name) = cand.rsplit_once('/').unwrap_or(("", cand));
        let bases = ["", dir];
        if !bases.iter().any(|b| self.probe(b, first) == Probe::Dir) {
            return Some(false);
        }
        let parent_tail = format!("/{parent}");
        let parent_name = parent.rsplit('/').next().unwrap_or(parent);
        let parent_exists = bases.iter().any(|b| self.probe(b, parent) == Probe::Dir)
            || self.any_in(&self.by_name, parent_name, |i| {
                self.is_dir[i] && self.paths[i].ends_with(&parent_tail)
            })?;
        if !parent_exists {
            return Some(false);
        }
        if bases.iter().any(|b| self.probe(b, cand) != Probe::Missing) {
            return Some(false);
        }
        let tail = format!("/{cand}");
        if self.any_in(&self.by_name, name, |i| self.paths[i].ends_with(&tail))? {
            return Some(false);
        }
        if EXTENSION.is_match(name) {
            return Some(true);
        }
        // `x.rs` or `x.ts` for `x`, in a directory that is or ends with the parent.
        if name.matches('.').count() >= MAX_STEM_DOTS {
            return None;
        }
        let found = self.any_in(self.by_stem(), name, |i| {
            let q_dir = self.paths[i].rsplit_once('/').map_or("", |(d, _)| d);
            q_dir == parent || q_dir.ends_with(&parent_tail)
        })?;
        Some(!found)
    }

    /// Gitignored, or in a submodule: absent from a fresh clone, so not a claim to check.
    /// Past the budget, true: not checked.
    fn ignored(&self, cand: &str) -> bool {
        for m in &self.submodules {
            if !self.step() {
                return true;
            }
            if cand == m
                || cand
                    .strip_prefix(m.as_str())
                    .is_some_and(|r| r.starts_with('/'))
            {
                return true;
            }
        }
        for (dir, re) in &self.ignores {
            let rel = if dir.is_empty() {
                cand
            } else {
                match cand
                    .strip_prefix(dir.as_str())
                    .and_then(|r| r.strip_prefix('/'))
                {
                    Some(r) => r,
                    None => continue,
                }
            };
            if !self.step() || re.is_match(rel.as_bytes()) {
                return true;
            }
        }
        false
    }

    /// Each claim a command makes that can be checked here, and whether it is missing. `plain`:
    /// a code span or a fence without a shell language, where a line is as often prose.
    fn command_claims(
        &self,
        toks: &[&str],
        plain: bool,
        out: &mut Vec<(&'static str, String, bool)>,
    ) {
        let arg_ok = |x: &str, class: &Regex| class.is_match(x) && !placeholder_arg(x);
        // `make sure the build passes`, `just run the tests`.
        let prose = |args: &[&str]| {
            plain
                && (args.len() > 3
                    || args.iter().any(|a| {
                        !PLAIN_ARG.is_match(a)
                            || STOP_WORDS.contains(&a.to_ascii_lowercase().as_str())
                    }))
        };
        match toks {
            [tool @ ("npm" | "pnpm" | "yarn" | "bun"), "run", x, ..]
                if !x.starts_with('-') && arg_ok(x, &SCRIPT) =>
            {
                let Some(scripts) = &self.scripts else { return };
                let may_be_bin = matches!(*tool, "yarn" | "bun")
                    && (self.js_bins.contains(*x) || JS_BINS.contains(x));
                if may_be_bin
                    || (*tool == "npm" && *x == "env")
                    || (*tool == "bun" && x.contains('.'))
                {
                    return;
                }
                out.push(("missing_script", x.to_string(), !scripts.contains(*x)));
            }
            ["make", args @ ..] if !args.iter().any(|a| a.starts_with('-')) && !prose(args) => {
                let Some(targets) = &self.make_targets else {
                    return;
                };
                let wanted = args.iter().filter(|a| !a.contains('=') && arg_ok(a, &MAKE));
                for x in wanted.take(if plain { 1 } else { usize::MAX }) {
                    let missing = !targets.contains(*x) && !self.root_stems.contains(*x);
                    out.push(("missing_make_target", x.to_string(), missing));
                }
            }
            ["cargo", args @ ..] => {
                let Some(names) = &self.cargo_names else {
                    return;
                };
                let sub = args.iter().find(|a| !a.starts_with(['-', '+']));
                if sub.is_some_and(|s| CARGO_DEP_COMMANDS.contains(s)) {
                    return;
                }
                let mut it = args.iter().take_while(|a| **a != "--");
                while let Some(a) = it.next() {
                    let spec = match *a {
                        "-p" | "--package" => it.next().copied(),
                        _ => a.strip_prefix("--package="),
                    };
                    let Some(x) = spec.map(|s| s.split('@').next().unwrap_or(s)) else {
                        continue;
                    };
                    if arg_ok(x, &CRATE) {
                        let missing = !names.contains(x)
                            && !names.contains(&x.replace('-', "_"))
                            && !names.contains(&x.replace('_', "-"));
                        out.push(("missing_cargo_package", x.to_owned(), missing));
                    }
                }
            }
            ["just", x, ..] if !x.starts_with('-') && arg_ok(x, &CRATE) && !prose(&toks[1..]) => {
                let Some(recipes) = &self.just_recipes else {
                    return;
                };
                out.push(("missing_just_recipe", x.to_string(), !recipes.contains(*x)));
            }
            _ => {}
        }
    }
}

static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9:_.-]+$").unwrap());
static PLAIN_ARG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.:=/-]+$").unwrap());
static MAKE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_.-]+$").unwrap());
static CRATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]+$").unwrap());
static PATH_CHARS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._@+/-]+$").unwrap());
static REPO_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\brepo(s|sitory|sitories)?\b").unwrap());
static EXTENSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.[A-Za-z0-9]{1,5}$").unwrap());
static LINE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(:\d+(-\d+)?)+$").unwrap());
static SCHEME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z][A-Za-z0-9+.-]*:").unwrap());
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+["'(][^)]*)?\)"#).unwrap());
static COMMAND_SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&&|\|\||[;|()]").unwrap());
static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").unwrap());
static TOML_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^\s*(?:name\s*=\s*"([^"]+)"|([A-Za-z0-9_-]+)\s*=|\[[^\]]*\.([A-Za-z0-9_-]+)\])"#,
    )
    .unwrap()
});
static JUST_RECIPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@?([A-Za-z0-9_-]+)\b[^:]*:").unwrap());

/// Every entry under `root` but `SKIP_DIRS`, never through a symlink, with whether it is a
/// directory, and whether the walk saw everything.
fn walk(root: &Path, max_entries: usize) -> (Vec<(String, bool)>, bool) {
    let mut paths = Vec::new();
    let mut complete = true;
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            complete = false;
            continue;
        };
        for e in entries {
            let Ok(e) = e else {
                complete = false;
                continue;
            };
            let (Ok(ft), Ok(name)) = (e.file_type(), e.file_name().into_string()) else {
                continue;
            };
            let p = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if ft.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                stack.push((e.path(), p.clone()));
            }
            paths.push((p, ft.is_dir()));
            if paths.len() > max_entries {
                paths.sort();
                return (paths, false);
            }
        }
    }
    paths.sort();
    (paths, complete)
}

/// `claims_left`: references the run may still check, across rule files.
fn check_file(co: &Checkout, rel: &str, text: &str, claims_left: &mut usize) -> FileReport {
    let dir = rel.rsplit_once('/').map_or("", |(d, _)| d);
    let lines: Vec<&str> = text.lines().collect();
    let body_start = front_matter_end(&lines);
    let mut checked = 0;
    let mut truncated = false;
    let mut findings: Vec<Finding> = Vec::new();
    let mut seen: HashSet<(&'static str, String)> = HashSet::new();
    // An open fence, and whether its lines are commands: `Some(plain)`, or `None` for another
    // language.
    let mut fence: Option<(char, usize, Option<bool>)> = None;
    for (i, line) in lines.iter().enumerate().skip(body_start) {
        let room = (co.claims_per_file - checked).min(*claims_left);
        let mut claims: Vec<(&'static str, String, bool)> = Vec::new();
        let (spans, blanked) = code_spans(line);
        // The words around the claims, not inside them: `src/generated/` says nothing.
        let prose = if fence.is_some() {
            line.to_lowercase()
        } else {
            blanked.to_lowercase()
        };
        let command_ok = !COMMAND_LINE_SKIPS.iter().any(|w| prose.contains(w));
        match (fence, fence_of(line)) {
            (None, Some((c, n, info))) => {
                let info = info.split_whitespace().next().unwrap_or("");
                let info = info.to_ascii_lowercase();
                let commands = if PLAIN_FENCES.contains(&info.as_str()) {
                    Some(true)
                } else {
                    SHELL_FENCES.contains(&info.as_str()).then_some(false)
                };
                fence = Some((c, n, commands));
                continue;
            }
            (Some((open, len, _)), Some((c, n, info)))
                if c == open && n >= len && info.trim().is_empty() =>
            {
                fence = None;
                continue;
            }
            (Some((_, _, Some(plain))), _) => {
                if command_ok {
                    for toks in commands(line) {
                        co.command_claims(&toks, plain, &mut claims);
                    }
                }
            }
            (Some((_, _, None)), _) => {}
            (None, None) => {
                let path_ok = !PATH_LINE_SKIPS.iter().any(|w| prose.contains(w))
                    && !REPO_WORD.is_match(&prose);
                // Prettier's `src/main/core.js` is another project's file.
                let raws = spans
                    .iter()
                    .filter(|(at, _)| {
                        !line[..*at].ends_with("'s ") && !line[..*at].ends_with("’s ")
                    })
                    .map(|(_, s)| *s)
                    .chain(
                        LINK.captures_iter(&blanked)
                            .filter_map(|c| c.get(1))
                            .map(|m| m.as_str()),
                    );
                let mut on_line = HashSet::new();
                for raw in raws {
                    let Some(cand) = normalize_path(raw) else {
                        continue;
                    };
                    if claims.len() >= room {
                        truncated = true;
                        break;
                    }
                    if path_ok && !co.ignored(&cand) && on_line.insert(cand.clone()) {
                        let missing = co.path_missing(&cand, dir);
                        claims.push(("missing_path", cand, missing));
                    }
                }
                if command_ok {
                    for (_, span) in &spans {
                        for toks in commands(span) {
                            co.command_claims(&toks, true, &mut claims);
                        }
                    }
                }
            }
        }
        if claims.len() > room {
            truncated = true;
            claims.truncate(room);
        }
        checked += claims.len();
        *claims_left -= claims.len();
        for (kind, claim, missing) in claims {
            // A partial walk: a script, target, package or recipe may be in the part not seen.
            if missing && co.complete && seen.insert((kind, claim.clone())) {
                findings.push(Finding {
                    line: i + 1,
                    kind,
                    reason: reason(kind),
                    claim,
                });
            }
        }
        if truncated {
            break;
        }
    }
    FileReport {
        path: rel.to_owned(),
        lines: lines.len(),
        checked,
        truncated: truncated || co.truncated.get(),
        findings,
    }
}

fn reason(kind: &str) -> &'static str {
    match kind {
        "missing_path" => "no such file or directory in this checkout",
        "missing_script" => "no package.json in this checkout has this script",
        "missing_make_target" => "no makefile in this checkout has this target",
        "missing_cargo_package" => "no Cargo.toml in this checkout names this package",
        _ => "the justfile has no such recipe",
    }
}

/// The index of the first line after a leading `---` front matter block (0 when none).
fn front_matter_end(lines: &[&str]) -> usize {
    if lines.first().map(|l| l.trim_end()) != Some("---") {
        return 0;
    }
    lines
        .iter()
        .skip(1)
        .position(|l| l.trim_end() == "---")
        .map_or(0, |i| i + 2)
}

/// A code fence line's character, length and info string (CommonMark, as `seed.rs` reads them).
fn fence_of(line: &str) -> Option<(char, usize, &str)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|&x| x == c).count();
    let info = &t[n..];
    (n >= 3 && !(c == '`' && info.contains('`'))).then_some((c, n, info))
}

/// The inline code spans of one line with the byte index of each opening backtick (a run of N
/// backticks closes on the next run of exactly N), and the line with them blanked out.
fn code_spans(line: &str) -> (Vec<(usize, &str)>, String) {
    let b = line.as_bytes();
    let run = |i: usize| b[i..].iter().take_while(|&&c| c == b'`').count();
    let (mut spans, mut rest) = (Vec::new(), String::new());
    let (mut i, mut last) = (0, 0);
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let n = run(i);
        let mut j = i + n;
        let mut close = None;
        while j < b.len() {
            if b[j] == b'`' {
                let m = run(j);
                if m == n {
                    close = Some(j);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        let Some(j) = close else {
            i += n;
            continue;
        };
        let inner = &line[i + n..j];
        let inner = match inner.strip_prefix(' ').and_then(|s| s.strip_suffix(' ')) {
            Some(s) if !s.trim().is_empty() => s,
            _ => inner,
        };
        spans.push((i, inner));
        rest.push_str(&line[last..i]);
        rest.push(' ');
        i = j + n;
        last = i;
    }
    rest.push_str(&line[last..]);
    (spans, rest)
}

/// A code span or link target as a repository path to check, or `None` when it is not one for
/// sure: a URL, an absolute or home path, a template, a placeholder, build output, a dot
/// directory (a user's `.claude/`), or two names without an extension (`json/jsonc`, a
/// `module.function`) unless written as a directory (`src/shell/`).
fn normalize_path(raw: &str) -> Option<String> {
    if raw.len() > MAX_PATH_CLAIM {
        return None;
    }
    let mut s = raw.trim();
    while let Some(r) = s.strip_prefix("./") {
        s = r;
    }
    if s.starts_with(['/', '~', '@', '$', '-']) || s.starts_with("..") || SCHEME.is_match(s) {
        return None;
    }
    if s.contains(['<', '>', '{', '}', '*', '$', '[', ']', '|', '\\', ' ', '…'])
        || s.contains("...")
    {
        return None;
    }
    let s = s.split('#').next().unwrap_or(s);
    let s = LINE_SUFFIX.replace(s, "");
    let s = s.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '"', ')']);
    let as_dir = s.ends_with('/');
    let s = s.trim_end_matches('/');
    if !s.contains('/') || !PATH_CHARS.is_match(s) || s.starts_with('.') {
        return None;
    }
    let segs: Vec<&str> = s.split('/').collect();
    if (segs.len() == 2 && !as_dir && !EXTENSION.is_match(segs[1]))
        || segs.iter().any(|g| g.is_empty() || *g == "." || *g == "..")
        || OUTPUT_DIRS.contains(&segs[0])
        || segs.iter().any(|g| placeholder_segment(g))
        || per_machine(segs[segs.len() - 1])
    {
        return None;
    }
    Some(s.to_owned())
}

fn placeholder_segment(seg: &str) -> bool {
    let stem = seg.split('.').next().unwrap_or(seg);
    let screaming = stem.contains('_') && !stem.chars().any(|c| c.is_lowercase());
    screaming
        || PLACEHOLDER_SEGMENTS.contains(&stem.to_ascii_lowercase().as_str())
        || words(seg)
            .iter()
            .any(|w| PLACEHOLDER_WORDS.contains(&w.as_str()))
}

/// `.env.production`, `settings.local.json`: kept on each machine, not in the repository.
fn per_machine(name: &str) -> bool {
    name.starts_with(".env") || name.split('.').any(|part| part == "local")
}

/// A manifest that names a package outside the walked tree: a parent directory or a skipped one.
fn points_out_of_walk(manifest: &str) -> bool {
    manifest.contains("\"../")
        || SKIP_DIRS
            .iter()
            .any(|d| manifest.contains(&format!("\"{d}/")))
}

fn placeholder_arg(x: &str) -> bool {
    PLACEHOLDER_ARGS.contains(&x.to_ascii_lowercase().as_str())
        || words(x)
            .iter()
            .any(|w| PLACEHOLDER_WORDS.contains(&w.as_str()))
}

/// `my-FeatureName.ts` -> `my`, `feature`, `name`, `ts`.
fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if !c.is_alphanumeric() {
            out.push(std::mem::take(&mut cur));
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.extend(c.to_lowercase());
    }
    out.push(cur);
    out.retain(|w| !w.is_empty());
    out
}

/// The shell commands in a code span or a code block line, as tokens: split at `&&`, `||`, `;`,
/// `|` and parentheses, without a prompt or leading `VAR=value`, cut at a comment or a
/// redirection. Nothing after a `cd`: it runs somewhere else.
fn commands(text: &str) -> Vec<Vec<&str>> {
    let t = text.trim_start();
    if t.starts_with('#') || t.starts_with("//") {
        return vec![];
    }
    let mut out = Vec::new();
    for part in COMMAND_SEP.split(text) {
        let mut toks: Vec<&str> = part.split_whitespace().collect();
        if matches!(toks.first(), Some(&("$" | ">" | "%"))) {
            toks.remove(0);
        }
        while toks.first().is_some_and(|t| ASSIGNMENT.is_match(t)) {
            toks.remove(0);
        }
        if matches!(toks.first(), Some(&("cd" | "pushd"))) {
            break;
        }
        if let Some(i) = toks
            .iter()
            .position(|t| t.starts_with('#') || t.contains(['<', '>', '&']))
        {
            toks.truncate(i);
        }
        if !toks.is_empty() {
            out.push(toks);
        }
    }
    out
}

/// The targets the makefiles name, or `None` when one of them can make targets it does not
/// name (an include, a pattern rule, a computed target, `define` or `eval`).
fn make_targets(texts: &[String]) -> Option<HashSet<String>> {
    let mut targets = HashSet::new();
    for text in texts {
        let joined = text.replace("\\\n", " ");
        for line in joined.lines() {
            let t = line.trim_start();
            let first = t.split_whitespace().next().unwrap_or("");
            if matches!(first, "include" | "-include" | "sinclude" | "define")
                || t.contains("$(eval")
                || t.contains("${eval")
            {
                return None;
            }
            if line.starts_with('\t') || t.starts_with('#') {
                continue;
            }
            let Some(idx) = line.find(':') else { continue };
            let (lhs, rhs) = (&line[..idx], &line[idx + 1..]);
            if rhs.starts_with('=') || lhs.contains('=') {
                continue;
            }
            if lhs.contains(['%', '$']) {
                return None;
            }
            targets.extend(lhs.split_whitespace().map(str::to_owned));
            if lhs.trim() == ".PHONY" {
                let rhs = rhs.split('#').next().unwrap_or(rhs);
                targets.extend(rhs.split_whitespace().map(str::to_owned));
            }
        }
    }
    (!targets.contains(".DEFAULT")).then_some(targets)
}

/// Every package name and key in a Cargo.toml or Cargo.lock: members, dependencies, the lock's
/// packages. More than packages, so a dependency named by `-p` is never flagged.
fn cargo_names_in(text: &str, names: &mut HashSet<String>) {
    for c in TOML_NAME.captures_iter(text) {
        if let Some(m) = c.get(1).or_else(|| c.get(2)).or_else(|| c.get(3)) {
            names.insert(m.as_str().to_owned());
        }
    }
}

/// A justfile's recipes and aliases, or `None` when it imports, has modules or falls back.
fn just_recipes(text: &str) -> Option<HashSet<String>> {
    let mut recipes = HashSet::new();
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            continue;
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if matches!(first, "import" | "import?" | "mod" | "mod?")
            || (first == "set" && line.contains("fallback"))
        {
            return None;
        }
        if first == "alias" {
            if let Some(name) = line.split_whitespace().nth(1) {
                recipes.insert(name.to_owned());
            }
            continue;
        }
        if let Some(c) = JUST_RECIPE.captures(line)
            && !line[c.get(0).map_or(0, |m| m.end())..].starts_with('=')
        {
            recipes.insert(c[1].to_owned());
        }
    }
    Some(recipes)
}

/// A `.gitignore` line as a byte regex over a path relative to its directory, read as git's
/// wildmatch reads it, byte by byte: `*`, `?` and `[...]` within a segment, `**` across segments,
/// `\x` for `x`; a leading or inner `/` anchors it, a trailing `/` is dropped. The regex crate
/// matches in linear time, and the size cap bounds each regex's memory. `None`: too long, a
/// pattern git would match nothing with or that is not read here, or over the cap.
fn ignore_regex(line: &str) -> Option<BytesRegex> {
    if line.len() > MAX_IGNORE_PATTERN {
        return None;
    }
    let pat = line.trim_end_matches('/');
    let anchored = pat.contains('/');
    let mut rest = pat.trim_start_matches('/');
    let mut re = String::from(if anchored { "(?s-u)^" } else { "(?s-u)(?:^|/)" });
    while let Some(c) = rest.chars().next() {
        let len = if rest.starts_with("**/") {
            re += "(?:.*/)?";
            3
        } else if rest.starts_with("**") {
            re += if anchored { ".*" } else { "[^/]*" };
            2
        } else if c == '*' {
            re += "[^/]*";
            1
        } else if c == '?' {
            re += "[^/]";
            1
        } else if c == '[' {
            let (class, len) = ignore_class(rest)?;
            re += &class;
            len
        } else if c == '\\' {
            let x = rest[1..].chars().next()?;
            re += &regex::escape(&rest[1..1 + x.len_utf8()]);
            1 + x.len_utf8()
        } else {
            re += &regex::escape(&rest[..c.len_utf8()]);
            c.len_utf8()
        };
        rest = &rest[len..];
    }
    re += "(?:/|$)";
    RegexBuilder::new(&re)
        .size_limit(MAX_IGNORE_REGEX)
        .dfa_size_limit(MAX_IGNORE_REGEX)
        .build()
        .ok()
}

/// The `[...]` that starts `s` as a byte class that never matches `/`, and its length. `None`
/// when unclosed (git then matches nothing), a range runs backwards, or it holds a non-ASCII
/// byte or a `[:name:]` class.
fn ignore_class(s: &str) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let negated = matches!(b.get(1), Some(b'!' | b'^'));
    let mut i = if negated { 2 } else { 1 };
    let mut members = String::new();
    loop {
        let mut lo = *b.get(i)?;
        if lo == b']' && !members.is_empty() {
            let class = if negated {
                format!("[^/{members}]")
            } else {
                format!("[{members}&&[^/]]")
            };
            return Some((class, i + 1));
        }
        if lo == b'[' && b.get(i + 1) == Some(&b':') {
            return None;
        }
        if lo == b'\\' {
            i += 1;
            lo = *b.get(i)?;
        }
        i += 1;
        let mut hi = lo;
        if b.get(i) == Some(&b'-') && b.get(i + 1).is_some_and(|&n| n != b']') {
            hi = b[i + 1];
            i += 2;
            if hi == b'\\' {
                hi = *b.get(i)?;
                i += 1;
            }
        }
        if !lo.is_ascii() || !hi.is_ascii() || hi < lo {
            return None;
        }
        members += &format!("\\x{lo:02X}-\\x{hi:02X}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let p = dir.path().join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        dir
    }

    fn found(files: &[(&str, &str)]) -> Vec<(String, usize, &'static str, String)> {
        let dir = tree(files);
        let r = check(dir.path()).unwrap();
        r.files
            .iter()
            .flat_map(|f| {
                f.findings
                    .iter()
                    .map(|x| (f.path.clone(), x.line, x.kind, x.claim.clone()))
            })
            .collect()
    }

    fn claims(files: &[(&str, &str)]) -> Vec<String> {
        found(files).into_iter().map(|f| f.3).collect()
    }

    #[test]
    fn a_missing_path_under_an_existing_directory_is_found_with_its_line() {
        let got = found(&[
            ("src/lib.rs", ""),
            ("src/parser/lexer.rs", ""),
            (
                "AGENTS.md",
                "# Layout\n\nThe parser is `src/parser/mod.rs`.\nThe lib is `src/lib.rs`.\n",
            ),
        ]);
        assert_eq!(
            got,
            vec![(
                "AGENTS.md".into(),
                3,
                "missing_path",
                "src/parser/mod.rs".into()
            )]
        );
    }

    #[test]
    fn checked_counts_every_candidate_that_passed_the_skips() {
        let dir = tree(&[
            ("src/lib.rs", ""),
            (
                "CLAUDE.md",
                "`src/lib.rs`, `src/gone.rs`, `other/x.rs`, `path/to/x.rs`, `cargo test`\n",
            ),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.rule_files, r.checked, r.findings), (1, 3, 1));
        assert_eq!(r.files[0].lines, 1);
    }

    #[test]
    fn markdown_links_are_relative_to_the_rule_file_and_urls_are_left_alone() {
        let got = claims(&[
            ("docs/a.md", ""),
            (
                "pkg/CLAUDE.md",
                "see [a](../docs/a.md), [b](https://x.dev/docs/b.md), [c](src/c.md), [d](docs/a.md#top)\n",
            ),
            ("pkg/src/x.rs", ""),
        ]);
        assert_eq!(got, vec!["src/c.md".to_string()]);
    }

    #[test]
    fn a_path_relative_to_a_nested_rule_file_or_ending_a_tree_path_is_fine() {
        let got = claims(&[
            ("crates/a/src/lib.rs", ""),
            ("crates/a/AGENTS.md", "`src/lib.rs`\n"),
            ("src/main.rs", ""),
            ("CLAUDE.md", "`src/lib.rs` and `a/src/lib.rs`\n"),
        ]);
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn a_path_whose_first_directory_is_absent_is_not_flagged() {
        assert!(claims(&[("CLAUDE.md", "`origin/main`, `text/html`, `lib/x.rs`\n")]).is_empty());
    }

    #[test]
    fn fences_and_front_matter_hold_no_path_claims() {
        let got = claims(&[
            ("src/lib.rs", ""),
            (
                ".cursor/rules/a.mdc",
                "---\nglobs: `src/gone.rs`\n---\n```\n`src/gone2.rs`\n```\n`src/gone3.rs`\n",
            ),
        ]);
        assert_eq!(got, vec!["src/gone3.rs".to_string()]);
    }

    #[test]
    fn line_suffixes_anchors_and_punctuation_are_stripped() {
        for raw in [
            "src/a.rs:12",
            "src/a.rs:12:4",
            "src/a.rs#L3",
            "./src/a.rs",
            "src/a.rs.",
            "src/a.rs/",
        ] {
            assert_eq!(normalize_path(raw).as_deref(), Some("src/a.rs"), "{raw}");
        }
    }

    #[test]
    fn templates_placeholders_urls_and_build_output_are_skipped() {
        for raw in [
            "https://x.dev/a/b",
            "/etc/hosts",
            "~/x/y",
            "@scope/pkg",
            "$HOME/x",
            "-p/x",
            "../x/y",
            "src/<name>.rs",
            "src/{a,b}.rs",
            "src/*.rs",
            "a b/c",
            "src/.../x.rs",
            "src/…/x.rs",
            "a|b/c",
            "a\\b/c",
            "path/to/file.rs",
            "src/your_module.rs",
            "src/my-feature.ts",
            "src/foo.rs",
            "src/ExampleWidget.tsx",
            "src/name/x.rs",
            "node_modules/x/y",
            "target/debug/av",
            "dist/a.js",
            "build/x",
            "coverage/lcov.info",
            "__pycache__/a/b",
            "src",
            "src/a[0].rs",
        ] {
            assert_eq!(normalize_path(raw), None, "{raw}");
        }
        assert_eq!(
            normalize_path("examples/basic.rs").as_deref(),
            Some("examples/basic.rs")
        );
        assert_eq!(
            normalize_path("packages/@x/y.ts").as_deref(),
            Some("packages/@x/y.ts")
        );
    }

    #[test]
    fn a_line_that_speaks_of_change_or_example_is_skipped() {
        let got = claims(&[
            ("src/lib.rs", ""),
            (
                "CLAUDE.md",
                "`src/old.rs` was removed.\nCreate `src/new.rs` first.\nE.g. `src/x.rs`.\nNever edit `src/gen.rs`.\nIf `src/cfg.rs` exists, read it.\nThe output goes to `src/out.rs`.\n`src/real_gone.rs` holds the parser.\n",
            ),
        ]);
        assert_eq!(got, vec!["src/real_gone.rs".to_string()]);
    }

    #[test]
    fn a_gitignored_path_is_not_flagged() {
        let got = claims(&[
            ("src/lib.rs", ""),
            ("config/app.example.yml", ""),
            (
                ".gitignore",
                "# local\n/config/app.yml\n*.local.ts\nsrc/generated/\n",
            ),
            (
                "CLAUDE.md",
                "`config/app.yml`, `src/env.local.ts`, `src/generated/api.ts`, `config/db.yml`\n",
            ),
        ]);
        assert_eq!(got, vec!["config/db.yml".to_string()]);
    }

    #[test]
    fn code_spans_close_on_a_run_of_the_same_length() {
        let (spans, rest) = code_spans("a `x/y` b ``c ` d`` e `open");
        assert_eq!(spans, vec![(2, "x/y"), (10, "c ` d")]);
        assert!(!rest.contains("x/y") && rest.contains("open"));
    }

    #[test]
    fn missing_npm_scripts_are_found_and_others_left() {
        let pkg =
            r#"{"scripts": {"build": "x", "test:unit": "y"}, "devDependencies": {"eslint": "1"}}"#;
        let got = found(&[
            ("package.json", pkg),
            (
                "AGENTS.md",
                "Run `npm run build` and `npm run test:unit`.\n```bash\n$ pnpm run lint && npm run build\n# npm run commented\nyarn run eslint\nbun run src/index.ts\nnpm run dev:<name>\n```\n`npm run --silent gone`\n",
            ),
        ]);
        assert_eq!(
            got,
            vec![("AGENTS.md".into(), 3, "missing_script", "lint".into())]
        );
    }

    #[test]
    fn scripts_are_not_flagged_without_a_package_json_or_when_one_does_not_parse() {
        assert!(claims(&[("AGENTS.md", "`npm run lint`\n")]).is_empty());
        assert!(
            claims(&[
                ("package.json", r#"{"scripts": {}}"#),
                ("web/package.json", "{ not json"),
                ("AGENTS.md", "`npm run lint`\n"),
            ])
            .is_empty()
        );
    }

    #[test]
    fn a_script_in_any_package_json_of_the_tree_counts() {
        assert!(
            claims(&[
                ("package.json", r#"{"scripts": {}}"#),
                ("web/package.json", r#"{"scripts": {"lint": "x"}}"#),
                ("AGENTS.md", "`npm run lint`\n"),
            ])
            .is_empty()
        );
    }

    #[test]
    fn missing_make_targets_are_found() {
        let mk = "VAR := 1\n.PHONY: phony\nbuild test: deps\n\tcc -o $@ $(SRC)\nlint::\n\techo\n";
        let got = claims(&[
            ("Makefile", mk),
            (
                "CLAUDE.md",
                "`make build`, `make VAR=2 deploy`, `make -C sub x`, `make sure`\n```sh\nmake build test lint phony gone > log.txt\n# make comment\ncd web && make other\n```\n",
            ),
        ]);
        assert_eq!(got, vec!["deploy", "gone"]);
    }

    #[test]
    fn make_targets_are_not_flagged_when_the_makefile_can_make_more_than_it_lists() {
        for mk in [
            "include rules.mk\nbuild:\n",
            "%.o: %.c\n\tcc\n",
            "$(TARGETS):\n\techo\n",
            "define T\nx:\nendef\n",
        ] {
            assert!(
                claims(&[("Makefile", mk), ("CLAUDE.md", "`make deploy`\n")]).is_empty(),
                "{mk}"
            );
        }
        assert!(claims(&[("CLAUDE.md", "`make deploy`\n")]).is_empty());
        assert!(
            claims(&[
                ("Makefile", "a:\n"),
                ("hello.c", ""),
                ("CLAUDE.md", "`make hello`\n")
            ])
            .is_empty()
        );
    }

    #[test]
    fn missing_cargo_packages_are_found() {
        let got = claims(&[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nserde = \"1\"\n",
            ),
            (
                "crates/my_core/Cargo.toml",
                "[package]\nname = \"app-core\"\n",
            ),
            ("Cargo.lock", "[[package]]\nname = \"tokio\"\n"),
            (
                "CLAUDE.md",
                "`cargo test -p app-core`, `cargo test -p app_core`, `cargo update -p tokio`, `cargo build --package serde`, `cargo test --package=app-gone`, `cargo run -p app-cli@0.1 -- -p nope`\n",
            ),
        ]);
        assert_eq!(got, vec!["app-gone", "app-cli"]);
    }

    #[test]
    fn missing_just_recipes_are_found() {
        let jf = "set shell := [\"bash\"]\nversion := \"1\"\nalias b := build\n@build target=\"x\":\n    echo\n[private]\ntest *args:\n    echo\n";
        let got = claims(&[
            ("justfile", jf),
            (
                "CLAUDE.md",
                "`just build`, `just b`, `just test -x`, `just --list`, `just version`, `just deploy`\n",
            ),
        ]);
        assert_eq!(got, vec!["version", "deploy"]);
        assert!(
            claims(&[
                ("justfile", "import 'x.just'\n"),
                ("CLAUDE.md", "`just deploy`\n")
            ])
            .is_empty()
        );
    }

    #[test]
    fn a_command_line_that_says_removed_or_for_example_is_skipped() {
        assert!(
            claims(&[
                ("package.json", r#"{"scripts": {}}"#),
                (
                    "CLAUDE.md",
                    "`npm run old` was removed.\nFor example `npm run x`.\n"
                ),
            ])
            .is_empty()
        );
    }

    #[test]
    fn a_finding_is_reported_once_per_file_at_its_first_line() {
        let got = found(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", "`src/gone.rs`\n\n`src/gone.rs` again\n"),
        ]);
        assert_eq!(
            got,
            vec![("CLAUDE.md".into(), 1, "missing_path", "src/gone.rs".into())]
        );
    }

    #[test]
    fn rule_files_are_found_shallowest_first_and_skipped_dirs_are_not_walked() {
        let dir = tree(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", ""),
            ("a/b/AGENTS.md", ""),
            ("a/CLAUDE.md", ""),
            ("node_modules/x/CLAUDE.md", "`src/gone.rs`"),
            ("vendor/y/AGENTS.md", ""),
            ("docs/README.md", ""),
        ]);
        let r = check(dir.path()).unwrap();
        let paths: Vec<&str> = r.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, vec!["CLAUDE.md", "a/CLAUDE.md", "a/b/AGENTS.md"]);
    }

    #[test]
    fn a_rule_file_over_the_size_cap_is_not_read() {
        let big = format!("`src/gone.rs`\n{}", "x".repeat(MAX_FILE_BYTES as usize));
        let dir = tree(&[("src/lib.rs", ""), ("CLAUDE.md", &big)]);
        assert_eq!(check(dir.path()).unwrap().rule_files, 0);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed_out_of_the_tree() {
        let outside = tree(&[("CLAUDE.md", "`src/gone.rs`\n"), ("src/lib.rs", "")]);
        let dir = tree(&[("src/lib.rs", "")]);
        std::os::unix::fs::symlink(outside.path(), dir.path().join("linked")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("CLAUDE.md"),
            dir.path().join("AGENTS.md"),
        )
        .unwrap();
        assert_eq!(check(dir.path()).unwrap().rule_files, 0);
    }

    #[test]
    fn the_json_report_lists_every_rule_file_in_a_stable_key_order() {
        let dir = tree(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", "`src/gone.rs`\n"),
            ("AGENTS.md", "nothing\n"),
        ]);
        let r = check(dir.path()).unwrap();
        let v = serde_json::to_string(&r).unwrap();
        let keys: Vec<usize> = [
            "\"root\"",
            "\"rule_files\"",
            "\"checked\"",
            "\"findings\"",
            "\"walk_complete\"",
            "\"ignores_complete\"",
            "\"files\"",
        ]
        .iter()
        .map(|k| v.find(k).unwrap())
        .collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{v}");
        assert_eq!(r.files.len(), 2);
        assert!(
            v.contains(r#"{"line":1,"kind":"missing_path","claim":"src/gone.rs","reason":"#),
            "{v}"
        );
    }

    #[test]
    fn submodule_paths_per_machine_files_and_nested_ignores_are_not_flagged() {
        let got = claims(&[
            ("src/lib.rs", ""),
            ("third_party/lib/.keep", ""),
            (
                ".gitmodules",
                "[submodule \"lib\"]\n\tpath = third_party/lib\n\turl = x\n",
            ),
            (".claude/commands/a.md", ""),
            ("web/.gitignore", "cache/\n/secret.json\n"),
            ("web/src/a.ts", ""),
            (
                "CLAUDE.md",
                "`third_party/lib/x.h`, `.claude/settings.local.json`, `config/.env.production`, `src/.env`, `web/src/cache/a.json`, `web/secret.json`, `web/gone.ts`\n",
            ),
            ("config/app.yml", ""),
        ]);
        assert_eq!(got, vec!["web/gone.ts".to_string()]);
    }

    #[test]
    fn template_tokens_in_a_path_are_placeholders() {
        for raw in [
            "docs/adr/NNNN-title.md",
            "src/COMPONENT_NAME/index.ts",
            "notes/YYYY-MM-DD.md",
        ] {
            assert_eq!(normalize_path(raw), None, "{raw}");
        }
        assert_eq!(
            normalize_path("docs/CHANGELOG.md").as_deref(),
            Some("docs/CHANGELOG.md")
        );
        assert_eq!(
            normalize_path("scripts/ci-local.sh").as_deref(),
            Some("scripts/ci-local.sh")
        );
    }

    #[test]
    fn a_path_whose_parent_directory_is_absent_is_checked_but_not_flagged() {
        let dir = tree(&[
            ("packages/api/index.ts", ""),
            ("src/lib.rs", ""),
            (
                "CLAUDE.md",
                "`packages/web/src/components/docs/platform-api.ts`\nThe core is `src/main/core.js`.\n",
            ),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings), (2, 0));
    }

    #[test]
    fn a_parent_found_only_deeper_in_the_tree_needs_its_first_directory_too() {
        let got = claims(&[
            ("ee/daemon/tests/api.rs", ""),
            ("vendor/x/tests/cli.rs", ""),
            ("CLAUDE.md", "Fails under load (`tests/cli.rs`).\n"),
        ]);
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn a_two_segment_name_without_an_extension_is_not_a_path() {
        let dir = tree(&[
            ("tools/a.py", ""),
            ("json/a.json", ""),
            ("markdown/a.md", ""),
            ("supabase/a.sql", ""),
            (
                "CLAUDE.md",
                "`tools/scratchpad.count_live_entries_created_by`, `json/jsonc`, `markdown/gfm`, `supabase/troubleshooting`\n",
            ),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings), (0, 0));
    }

    #[test]
    fn a_path_under_a_dot_directory_is_not_checked() {
        let dir = tree(&[
            (".claude/commands/a.md", ""),
            (".continue/a.json", ""),
            (
                "CLAUDE.md",
                "- `.claude/settings.json`, `.continue/settings.json` (project)\n",
            ),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings), (0, 0));
    }

    #[test]
    fn a_path_in_another_repository_or_package_is_not_checked() {
        let dir = tree(&[
            ("docs/grafana-router/specs/a.md", ""),
            ("skills/.pilot/a.md", ""),
            ("docs/a.md", ""),
            ("src/main/a.js", ""),
            (
                "CLAUDE.md",
                "Specs, which live in the deployment_tools repository under `docs/grafana-router/specs/x.md`.\n\
                 Skills live in prisma/ignite (`skills/pilot.md`); This repo keeps only the index.\n\
                 Read `docs/README.md` inside that package first.\n\
                 See `docs/guide.md` upstream.\n\
                 Once installed, `docs/setup.md` explains it.\n\
                 Formatting follows Prettier's `src/main/core.js`.\n",
            ),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings), (0, 0));
    }

    #[test]
    fn a_report_word_is_not_a_repository_word() {
        let got = claims(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", "The report is built by `src/report.rs`.\n"),
        ]);
        assert_eq!(got, vec!["src/report.rs".to_string()]);
    }

    #[test]
    fn stale_paths_under_existing_parents_are_still_flagged() {
        let got = claims(&[
            ("a/b/utils/other.ts", ""),
            ("c/reportMembership.ts", ""),
            (
                "a/b/AGENTS.md",
                "Tab membership and counts live in `utils/reportMembership.ts`. Keep that file as the canonical place.\n",
            ),
            ("p/scenes/TaskTracker/components/TaskRunChat.tsx", ""),
            ("p/tests/pax/menu_script.py", ""),
            ("p/src/index.ts", ""),
            ("p/features/updater/src/lib.rs", ""),
            ("crates/x/src/engine.rs", ""),
            (
                "p/CLAUDE.md",
                "`scenes/TaskTracker/TaskRunChat`\n`tests/menu_script.py`\n`src/mcp.ts`\n\
                 - `src/shell/` - Cross-platform shell implementation\n\
                 `features/updater/src/engine.rs`\n",
            ),
        ]);
        assert_eq!(
            got,
            vec![
                "scenes/TaskTracker/TaskRunChat",
                "tests/menu_script.py",
                "src/mcp.ts",
                "src/shell",
                "features/updater/src/engine.rs",
                "utils/reportMembership.ts",
            ]
        );
    }

    #[test]
    fn a_default_make_rule_or_a_package_yaml_turns_those_checks_off() {
        assert!(
            claims(&[
                ("Makefile", ".DEFAULT:\n\techo\n"),
                ("CLAUDE.md", "`make deploy`\n")
            ])
            .is_empty()
        );
        assert!(
            claims(&[
                ("package.json", r#"{"scripts": {}}"#),
                ("web/package.yaml", "scripts:\n  lint: x\n"),
                ("CLAUDE.md", "`npm run lint`\n"),
            ])
            .is_empty()
        );
    }

    #[test]
    fn cargo_packages_are_not_checked_when_a_member_is_out_of_the_walk() {
        for manifest in [
            "[workspace]\nmembers = [\"vendor/x/crates/*\"]\n",
            "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\n",
        ] {
            assert!(
                claims(&[
                    ("Cargo.toml", manifest),
                    ("CLAUDE.md", "`cargo test -p gone`\n")
                ])
                .is_empty(),
                "{manifest}"
            );
        }
        let got = claims(&[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"vendor/x/crates/*\"]\n",
            ),
            ("Cargo.lock", "[[package]]\nname = \"x-core\"\n"),
            ("CLAUDE.md", "`cargo test -p x-core` `cargo test -p gone`\n"),
        ]);
        assert_eq!(got, vec!["gone".to_string()]);
    }

    /// How long this thread has had a processor: a busy machine does not count.
    #[cfg(unix)]
    fn worked() -> std::time::Duration {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the clock's answer is written to `t`, which outlives the call
        let r = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
        assert_eq!(r, 0, "{}", std::io::Error::last_os_error());
        std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    }

    /// Without that clock, the one on the wall.
    #[cfg(not(unix))]
    fn worked() -> std::time::Duration {
        static START: std::sync::LazyLock<std::time::Instant> =
            std::sync::LazyLock::new(std::time::Instant::now);
        START.elapsed()
    }

    #[test]
    fn a_hostile_gitignore_pattern_does_not_blow_up() {
        let name = format!("src/{}.rs", "a".repeat(40));
        let doc = format!("`{name}` and `x/{}/`\n", "a".repeat(40));
        let started = worked();
        let got = claims(&[
            ("src/lib.rs", ""),
            ("x/b.rs", ""),
            (".gitignore", "*a*a*a*a*a*a*a*a*a*a*a*b\n"),
            ("CLAUDE.md", &doc),
        ]);
        assert!(worked() - started < std::time::Duration::from_secs(2));
        assert_eq!(got.len(), 2, "{got:?}");
        let huge = format!("{}\n", "*a".repeat(50_000));
        let got = claims(&[
            ("src/lib.rs", ""),
            (".gitignore", &huge),
            ("CLAUDE.md", "`src/gone.rs`\n"),
        ]);
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn gitignore_patterns_keep_their_meaning() {
        let got = claims(&[
            ("src/lib.rs", ""),
            ("a/b/x.rs", ""),
            (
                ".gitignore",
                "/gen/\n*.tmp\na/**/out.rs\nsrc/?ache/\nlogs/**\n",
            ),
            ("gen/x.rs", ""),
            ("logs/x.rs", ""),
            (
                "CLAUDE.md",
                "`gen/y.rs` `src/x.tmp` `a/out.rs` `a/b/out.rs` `src/cache/x.rs` `logs/y.rs` `a/b/gone.rs` `src/gone.rs`\n",
            ),
        ]);
        assert_eq!(got, vec!["a/b/gone.rs", "src/gone.rs"]);
    }

    #[test]
    fn many_long_wildcard_gitignore_lines_stop_at_the_byte_cap_fast() {
        let line = "?".repeat(500);
        let text: String = (0..600).map(|_| format!("{line}\n")).collect();
        let dir = tree(&[
            ("src/lib.rs", ""),
            (".gitignore", &text),
            ("CLAUDE.md", "`src/gone.rs`\n"),
        ]);
        let started = worked();
        let r = check(dir.path()).unwrap();
        let took = worked() - started;
        assert!(took < std::time::Duration::from_secs(5), "{took:?}");
        assert_eq!((r.findings, r.truncated), (0, true));
        assert_eq!((r.walk_complete, r.ignores_complete), (true, false));
        let re = ignore_regex(&line).unwrap();
        assert!(re.is_match("é".repeat(250).as_bytes()));
        assert!(!re.is_match(b"short"));
        assert!(ignore_regex(&"?".repeat(MAX_IGNORE_PATTERN - 1)).is_none());
    }

    #[test]
    fn a_gitignore_that_cannot_be_read_flags_no_path() {
        let dir = tree(&[("src/lib.rs", ""), ("CLAUDE.md", "`src/gone.rs`\n")]);
        fs::write(dir.path().join(".gitignore"), [b'x', 0xff, b'\n']).unwrap();
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings, r.truncated), (1, 0, true));
        assert!(!r.ignores_complete);
        assert!(
            render(&r).contains("a .gitignore was not read in full"),
            "{}",
            render(&r)
        );
    }

    #[test]
    fn a_path_candidate_over_1024_bytes_is_not_checked() {
        let long = format!("src/{}.rs", "a".repeat(1100));
        let dir = tree(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", &format!("`{long}` `src/gone.rs`\n")),
        ]);
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings), (1, 1));
    }

    #[test]
    fn an_incomplete_check_that_found_nothing_does_not_say_nothing_wrong() {
        let dir = tree(&[
            ("CLAUDE.md", "`src/gone.rs`\n"),
            ("src/lib.rs", ""),
            ("src/b.rs", ""),
        ]);
        let partial = Limits {
            entries: 2,
            ..LIMITS
        };
        let short = Limits {
            claims: 0,
            ..LIMITS
        };
        for limits in [partial, short] {
            let out = render(&check_with(dir.path(), limits).unwrap());
            assert!(!out.contains("nothing wrong found"), "{out}");
            assert!(out.contains("the check is incomplete"), "{out}");
        }
        let fine = tree(&[("CLAUDE.md", "`src/lib.rs`\n"), ("src/lib.rs", "")]);
        let out = render(&check(fine.path()).unwrap());
        assert!(out.contains("nothing wrong found"), "{out}");
        assert!(!out.contains("incomplete"), "{out}");
    }

    #[test]
    fn gitignore_character_classes_and_escapes_are_read_as_git_does() {
        let got = claims(&[
            ("src/lib.rs", ""),
            ("Gen/a.rs", ""),
            ("xen/a.rs", ""),
            (".gitignore", "[Gx]en/\n*.py[cod]\nsrc/[!a-c]z.rs\n"),
            (
                "CLAUDE.md",
                "`Gen/x.rs` `xen/x.rs` `src/x.pyc` `src/x.pyd` `src/x.pyz` `src/dz.rs` `src/az.rs`\n",
            ),
        ]);
        assert_eq!(got, vec!["src/x.pyz", "src/az.rs"]);
        let m = |pat: &str, path: &str| ignore_regex(pat).unwrap().is_match(path.as_bytes());
        assert!(m("\\#x", "#x") && !m("\\#x", "\\#x"));
        assert!(m("a\\*b", "a*b") && !m("a\\*b", "axb"));
        assert!(m("[]a]", "]") && m("[!]]", "a") && !m("[!]]", "]"));
        assert!(m("[^a]x", "bx") && !m("[^a]x", "ax"));
        assert!(m("[a-]", "-") && m("[\\]]", "]"));
        assert!(m("a[/x]b", "axb") && !m("a[/x]b", "a/b") && !m("a[!x]b", "a/b"));
        assert!(m("é?", "éx") && !m("x?", "xé") && m("x??", "xé"));
        for bad in ["src/[ab", "[]", "[z-a]", "[é]", "[[:alpha:]]", "x\\"] {
            assert!(ignore_regex(bad).is_none(), "{bad}");
        }
        let got = claims(&[
            ("src/lib.rs", ""),
            (".gitignore", "src/[ab\n"),
            ("CLAUDE.md", "`src/gone.rs`\n"),
        ]);
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn the_stem_index_is_built_only_when_a_lookup_needs_it() {
        let dir = tree(&[("src/lib.rs", ""), ("src/x.rs", "")]);
        let co = Checkout::load(&dir.path().canonicalize().unwrap(), LIMITS);
        assert!(co.by_stem.get().is_none());
        assert!(!co.path_missing("src/lib.rs", ""));
        assert!(co.by_stem.get().is_none());
        assert!(!co.path_missing("src/x", ""));
        assert!(co.by_stem.get().is_some());
        assert!(co.path_missing("src/gone", ""));
    }

    #[cfg(unix)]
    #[test]
    fn control_and_bidi_characters_are_escaped_in_the_human_report() {
        let dir = tree(&[("src/lib.rs", "")]);
        let name = ".cursor/rules/a\u{1b}[31m\nb\u{202e}.mdc";
        fs::create_dir_all(dir.path().join(".cursor/rules")).unwrap();
        fs::write(dir.path().join(name), "`src/gone.rs`\n").unwrap();
        let r = check(dir.path()).unwrap();
        assert_eq!(r.findings, 1);
        let out = render(&r);
        assert!(
            !out.contains('\u{1b}') && !out.contains('\u{202e}'),
            "{out}"
        );
        assert!(
            out.contains(".cursor/rules/a\\u{1b}[31m\\u{a}b\\u{202e}.mdc:1  missing path"),
            "{out}"
        );
        assert_eq!(
            escape("a\u{7f}b\u{2066}c\u{85}"),
            "a\\u{7f}b\\u{2066}c\\u{85}"
        );
    }

    #[test]
    fn prose_in_a_plain_fence_or_a_code_span_is_not_a_make_or_just_command() {
        let got = claims(&[
            ("Makefile", "build:\n\techo\nall: build\n"),
            ("justfile", "build:\n    echo\n"),
            (
                "CLAUDE.md",
                "```\nmake sure the build passes\nmake sure\n$ make it\nmake gone\nmake all\njust run the tests\njust use it\njust missing\n```\n\
                 `make the change`, `make sure`, `make build gone2`, `make other`\n\
                 ```sh\nmake build gone3\n```\n",
            ),
        ]);
        assert_eq!(got, vec!["gone", "missing", "other", "gone3"]);
    }

    #[test]
    fn cargo_subcommands_that_name_dependencies_are_not_checked() {
        let got = claims(&[
            ("Cargo.toml", "[package]\nname = \"app\"\n"),
            (
                "CLAUDE.md",
                "`cargo update -p rand`, `cargo tree -p rand`, `cargo +nightly update -p rand`, `cargo install --package rg`, `cargo test -p gone`\n",
            ),
        ]);
        assert_eq!(got, vec!["gone"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_through_a_symlinked_directory_is_not_flagged() {
        let outside = tree(&[("sub/x.rs", "")]);
        let dir = tree(&[("src/lib.rs", "")]);
        std::os::unix::fs::symlink(outside.path(), dir.path().join("ext")).unwrap();
        fs::write(
            dir.path().join("CLAUDE.md"),
            "`ext/sub/gone.rs` `src/gone.rs`\n",
        )
        .unwrap();
        let r = check(dir.path()).unwrap();
        let got: Vec<&str> = r.files[0]
            .findings
            .iter()
            .map(|f| f.claim.as_str())
            .collect();
        assert_eq!(got, vec!["src/gone.rs"]);
    }

    #[test]
    fn a_rule_file_that_is_not_utf8_or_too_big_is_listed_as_skipped() {
        let big = "x".repeat(MAX_FILE_BYTES as usize + 1);
        let dir = tree(&[("src/lib.rs", ""), ("a/CLAUDE.md", &big)]);
        fs::write(dir.path().join("CLAUDE.md"), [0xff, 0xfe, b'\n']).unwrap();
        let r = check(dir.path()).unwrap();
        assert_eq!(r.rule_files, 0);
        let skipped: Vec<(&str, &str)> = r
            .skipped
            .iter()
            .map(|s| (s.path.as_str(), s.reason))
            .collect();
        assert_eq!(
            skipped,
            vec![("CLAUDE.md", "not UTF-8"), ("a/CLAUDE.md", "over 256 KiB")]
        );
        let out = render(&r);
        assert!(out.contains("skipped CLAUDE.md: not UTF-8"), "{out}");
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["skipped"][0]["reason"], "not UTF-8");
    }

    #[test]
    fn a_partial_walk_flags_nothing_of_any_kind() {
        let dir = tree(&[
            ("Makefile", "a:\n"),
            ("package.json", r#"{"scripts": {}}"#),
            ("CLAUDE.md", "`make gone` `npm run gone` `src/gone.rs`\n"),
            ("src/lib.rs", ""),
            ("src/b.rs", ""),
        ]);
        let limits = Limits {
            entries: 5,
            ..LIMITS
        };
        let r = check_with(dir.path(), limits).unwrap();
        assert_eq!((r.rule_files, r.findings, r.walk_complete), (1, 0, false));
        assert!(render(&r).contains("not read in full"));
        let r = check(dir.path()).unwrap();
        assert_eq!((r.findings, r.walk_complete), (3, true));
    }

    #[test]
    fn claims_past_the_caps_are_not_checked_and_the_report_says_so() {
        let many: String = (0..30).map(|i| format!("`src/gone{i}.rs`\n")).collect();
        let dir = tree(&[
            ("src/lib.rs", ""),
            ("CLAUDE.md", &many),
            ("a/CLAUDE.md", &many),
        ]);
        let limits = Limits {
            claims_per_file: 10,
            claims: 15,
            ..LIMITS
        };
        let r = check_with(dir.path(), limits).unwrap();
        assert_eq!((r.checked, r.truncated), (15, true));
        assert_eq!((r.files[0].checked, r.files[0].truncated), (10, true));
        assert_eq!((r.files[1].checked, r.files[1].truncated), (5, true));
        assert!(render(&r).contains("stopped early"), "{}", render(&r));
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(
            (
                v["truncated"].as_bool(),
                v["files"][0]["truncated"].as_bool()
            ),
            (Some(true), Some(true))
        );
        let r = check(dir.path()).unwrap();
        assert_eq!(
            (r.checked, r.truncated, r.files[0].truncated),
            (60, false, false)
        );
    }

    #[test]
    fn the_work_budget_stops_flagging_and_lookups_are_memoized() {
        let mut files: Vec<(String, String)> = (0..50)
            .map(|i| (format!("d{i}/x.rs"), String::new()))
            .collect();
        files.push(("src/z/a.rs".into(), String::new()));
        files.push(("CLAUDE.md".into(), "`src/z/x.rs`\n`src/z/x.rs`\n".into()));
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let dir = tree(&refs);
        let co = Checkout::load(&dir.path().canonicalize().unwrap(), LIMITS);
        assert!(co.path_missing("src/z/x.rs", ""));
        let used = co.steps.get();
        assert!(used >= 50, "{used}");
        assert!(co.path_missing("src/z/x.rs", ""));
        assert_eq!(co.steps.get(), used);
        let r = check_with(
            dir.path(),
            Limits {
                steps: 10,
                ..LIMITS
            },
        )
        .unwrap();
        assert_eq!((r.findings, r.truncated), (0, true));
        let r = check(dir.path()).unwrap();
        assert_eq!((r.checked, r.findings, r.truncated), (2, 1, false));
    }
}
