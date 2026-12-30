//! Where `av start` works on a project its workspace already has: the folder it was run in, a copy
//! this computer has ([`copies`]), or a new folder that gets the project from the workspace
//! ([`bring`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::client::{CliError, Client, Result};
use crate::local;
use crate::send::{fail, git, keeps_only_notes, run_git};

#[derive(Debug, PartialEq)]
pub enum Place {
    /// The project's folder on this computer.
    Copy(PathBuf),
    /// No copy was found: a folder to make.
    New(PathBuf),
}

/// `from`: the project's web address, if it has one. `known`: a folder of this project that this
/// computer is signed in for.
pub fn find(cwd: &Path, project: &str, from: &str, known: Option<PathBuf>) -> Result<Place> {
    let folder = folder_name(project);
    let root = git(cwd, &["rev-parse", "--show-toplevel"]).map(PathBuf::from);
    if let Some(root) = &root
        && (is_named(&main_name(root), &folder) || same_address(&origin(root), from))
    {
        return Ok(Place::Copy(root.clone()));
    }
    if let Some(known) = known {
        return Ok(Place::Copy(known));
    }
    let here = cwd.join(&folder);
    if root.is_none() && here.join(".git").exists() {
        return Ok(Place::Copy(here));
    }
    // a folder made for it by hand, or its files without git
    let to = if root.is_none() && is_named(&local::repo_name(cwd), &folder) {
        cwd.to_owned()
    } else {
        beside(cwd, root.as_deref(), local::home_dir().as_deref()).join(&folder)
    };
    if to.join(".git").exists() {
        return Ok(Place::Copy(to));
    }
    let mut copies = local::home_dir().map_or_else(Vec::new, |home| copies(&home, &folder, from));
    if copies.len() > 1 {
        return Err(several(project, &copies));
    }
    if let Some(copy) = copies.pop() {
        return Ok(Place::Copy(copy));
    }
    if !is_free(&to) {
        return Err(taken(&to));
    }
    Ok(Place::New(to))
}

/// Where people keep their projects, in the home folder: GitHub Desktop's, Visual Studio's, OneDrive's
/// copies of Windows' own folders, and names many choose.
const PLACES: [&str; 17] = [
    "",
    "Documents",
    "Documents/GitHub",
    "GitHub",
    "Desktop",
    "projects",
    "Projects",
    "code",
    "Code",
    "dev",
    "src",
    "repos",
    "git",
    "source/repos",
    "OneDrive/Documents",
    "OneDrive/Documents/GitHub",
    "OneDrive/Desktop",
];

/// The copies of the project `from` an address in [`PLACES`]. Asks only for a folder with its name,
/// and lists none: macOS asks the person before a terminal may look into Documents or Desktop.
fn copies(home: &Path, folder: &str, from: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = vec![];
    if from.is_empty() {
        return found;
    }
    for place in PLACES {
        // one kind of slash on Windows
        let copy: PathBuf = home.join(place).join(folder).components().collect();
        if copy.join(".git").exists()
            && same_address(&origin(&copy), from)
            && !found.iter().any(|f| local::real(f) == local::real(&copy))
        {
            found.push(copy);
        }
    }
    found
}

fn several(project: &str, copies: &[PathBuf]) -> CliError {
    let list: String = copies
        .iter()
        .map(|c| format!("    {}\n", c.display()))
        .collect();
    fail(format!(
        "{project} is on this computer more than once:\n\n{list}\nGo to the one you work in (cd) and \
         paste the line again: it stays good for 30 minutes"
    ))
}

/// Nothing is there, or a folder with nothing in it.
fn is_free(to: &Path) -> bool {
    match std::fs::read_dir(to) {
        Ok(mut files) => files.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn taken(to: &Path) -> CliError {
    fail(format!(
        "{} is there already and has files in it, so the project was not put into it. Go to \
         another folder and paste the line again: it stays good for 30 minutes",
        to.display()
    ))
}

/// The name of the git repository `cwd` is in, when it is not the one at `root`.
pub fn other_project(cwd: &Path, root: &Path) -> Option<String> {
    let here = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"])?);
    let is_home = local::home_dir().is_some_and(|home| home.starts_with(&here));
    (!is_home && local::real(&here) != local::real(root)).then(|| main_name(&here))
}

/// The name comes from a server and becomes a folder: one plain part of a path, whatever it says.
fn folder_name(project: &str) -> String {
    let one_part = project.replace(['/', '\\', ':'], "-");
    let name = local::repo_name(Path::new(&one_part));
    name.trim_end_matches('.').to_owned()
}

/// What of `path` is below a Windows drive as WSL shows it (`/mnt/c`).
pub fn windows_drive(path: &Path) -> Option<&Path> {
    let rest = path.strip_prefix("/mnt").ok()?;
    let drive = rest.iter().next()?;
    (drive.len() == 1).then(|| rest.strip_prefix(drive).ok())?
}

/// Windows and macOS take `Shop` and `shop` for one folder.
fn is_named(name: &str, folder: &str) -> bool {
    name.eq_ignore_ascii_case(folder)
}

fn main_name(root: &Path) -> String {
    local::repo_name(local::main_checkout(root).as_deref().unwrap_or(root))
}

fn origin(root: &Path) -> String {
    git(root, &["config", "--get", "remote.origin.url"]).unwrap_or_default()
}

/// Whether two addresses are one repository, by https or ssh.
fn same_address(a: &str, b: &str) -> bool {
    let plain = |url: &str| {
        let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let rest = rest.split_once('@').map_or(rest, |(_, rest)| rest);
        rest.replacen(':', "/", 1).to_ascii_lowercase()
    };
    !a.is_empty() && plain(a) == plain(b)
}

/// The folder a new project goes into: this one; beside another project, never inside it; and the
/// home folder where a terminal opened in a system folder, or WSL's in Windows' own home, where
/// a Linux tool is slow.
fn beside(cwd: &Path, root: Option<&Path>, home: Option<&Path>) -> PathBuf {
    let at_home = |root: &Path| home.is_some_and(|home| home.starts_with(root));
    if let Some(parent) = root.filter(|root| !at_home(root)).and_then(Path::parent) {
        return parent.to_owned();
    }
    let path = cwd
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let windows_home = windows_drive(cwd).is_some_and(|rest| {
        let rest: Vec<_> = rest.iter().collect();
        rest.is_empty() || rest.len() <= 2 && rest[0].eq_ignore_ascii_case("users")
    });
    let system = cwd.parent().is_none() || path.ends_with("/windows/system32") || windows_home;
    match home {
        Some(home) if system => home.to_owned(),
        _ => cwd.to_owned(),
    }
}

/// Makes the folder `to` if it is not there, before the line's code is used, so that a place
/// nobody may write to costs nothing. Looks at it again: files may have come while the question
/// waited. Whether it was made.
pub fn make(to: &Path) -> Result<bool> {
    if !is_free(to) {
        return Err(taken(to));
    }
    if to.is_dir() {
        return Ok(false);
    }
    std::fs::create_dir(to).map(|()| true).map_err(|e| {
        fail(format!(
            "cannot make the folder {}: {e}. Go to a folder of your own and paste the line again: \
             it stays good for 30 minutes",
            to.display()
        ))
    })
}

/// Takes the folder away that [`make`] made, unless somebody put something in it.
pub fn undo(to: &Path, made: bool) {
    if made {
        let _ = std::fs::remove_dir(to);
    }
}

fn cannot(to: &Path, e: std::io::Error) -> CliError {
    fail(format!("cannot write into {}: {e}", to.display()))
}

fn came(to: &Path) -> CliError {
    fail(format!(
        "files came into {} meanwhile, so the project was not put there",
        to.display()
    ))
}

/// Moves everything in `whole`, a folder inside `to`, up into `to`, where nothing else may be. When
/// that fails, what was moved goes back: nothing in `to` is replaced or deleted. `.git` goes last, so
/// a move that is cut off never looks like a finished copy.
fn move_up(whole: &Path, to: &Path) -> Result<()> {
    let list = |dir: &Path| -> std::io::Result<Vec<_>> {
        std::fs::read_dir(dir)?
            .map(|e| Ok(e?.file_name()))
            .collect()
    };
    if list(to).map_err(|e| cannot(to, e))?.len() != 1 {
        return Err(came(to));
    }
    let mut names = list(whole).map_err(|e| cannot(to, e))?;
    names.sort_by_key(|name| name == ".git");
    move_each(whole, to, &names)
}

fn move_each(whole: &Path, to: &Path, names: &[OsString]) -> Result<()> {
    for (n, name) in names.iter().enumerate() {
        let target = to.join(name);
        // a rename would replace a file
        let done = match target.symlink_metadata() {
            Ok(_) => Err(came(to)),
            Err(_) => std::fs::rename(whole.join(name), target).map_err(|e| cannot(to, e)),
        };
        if done.is_err() {
            for name in &names[..n] {
                let _ = std::fs::rename(to.join(name), whole.join(name));
            }
            return done;
        }
    }
    Ok(())
}

/// Puts `project` as the workspace has it into the empty `folder`: its main branch with its
/// whole history. `from` becomes `origin`, so `git push` goes where the project came from. It is
/// made in a folder of its own in there, which goes away by itself when a step fails.
pub fn bring(client: &Client, project: &str, from: &str, folder: &Path) -> Result<()> {
    let repo = format!("/v1/repos/{}", crate::urlencode(project));
    let log = client.get(&format!("{repo}/log"), &[("limit", "200")])?;
    if keeps_only_notes(&log) {
        return Err(fail(format!(
            "{project} keeps only notes in the workspace, and its code on the computer it was \
             added from: go to its folder there"
        )));
    }
    let dir = tempfile::tempdir().map_err(|e| fail(format!("no temporary directory: {e}")))?;
    let file = dir.path().join("project.bundle");
    let mut out = std::fs::File::create(&file)
        .map_err(|e| fail(format!("cannot write what the workspace sends: {e}")))?;
    client
        .get_to(&format!("{repo}/trunk/bundle"), &mut out)
        .map_err(|e| too_old(e, from))?;
    drop(out);

    let file = file.to_string_lossy();
    let whole = tempfile::Builder::new()
        .prefix(".av-")
        .tempdir_in(folder)
        .map_err(|e| fail(format!("cannot write into {}: {e}", folder.display())))?;
    let to = whole.path();
    run_git(to, &["init", "--quiet"])?;
    let heads = run_git(to, &["bundle", "list-heads", &file])?;
    let branch = heads
        .split_once(' ')
        .map(|(_, name)| name)
        .filter(|name| name.starts_with("refs/heads/"))
        .ok_or_else(|| fail("the workspace sent no branch"))?;
    run_git(to, &["check-ref-format", branch])?;
    let refs = format!("{branch}:{branch}");
    let args = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
    run_git(
        to,
        &[&args[..], &["--update-head-ok", &file, &refs]].concat(),
    )?;
    run_git(to, &["symbolic-ref", "HEAD", branch])?;
    write_files(to)?;
    if web_address(from) {
        let name = &branch["refs/heads/".len()..];
        run_git(to, &["remote", "add", "origin", from])?;
        run_git(to, &["config", &format!("branch.{name}.remote"), "origin"])?;
        run_git(to, &["config", &format!("branch.{name}.merge"), branch])?;
    }
    move_up(to, folder)
}

/// Files in Git LFS stay pointers: getting them asks for a sign-in, and nobody could answer here.
fn write_files(to: &Path) -> Result<()> {
    let out = Command::new("git")
        .current_dir(to)
        .args(["reset", "--quiet", "--hard"])
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| fail(format!("cannot run git: {e}")))?;
    if out.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(fail(format!("git could not write the files: {why}")))
}

/// An address with no user or password in it, that git can take as no option or command.
pub fn web_address(from: &str) -> bool {
    from.strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('@'))
        && from.bytes().all(|b| b.is_ascii_graphic())
}

/// A server from before this gives out only what is newer than a commit.
fn too_old(e: CliError, from: &str) -> CliError {
    let clone = if web_address(from) {
        format!("`git clone {from}`")
    } else {
        "get it with git".to_owned()
    };
    match e {
        CliError::Api { status: 400, .. } => fail(format!(
            "this workspace cannot send a whole project yet: {clone}, go into its folder"
        )),
        e => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_server_is_one_folder_and_never_a_way_out() {
        for (project, folder) in [
            ("my-shop", "my-shop"),
            ("My Shop", "My-Shop"),
            ("..", "repo"),
            ("../../.ssh", "ssh"),
            ("..\\..\\x", "x"),
            ("/etc", "etc"),
            ("C:\\Windows", "C--Windows"),
            (".git", "git"),
            ("shop.", "shop"),
        ] {
            let got = folder_name(project);
            assert!(!got.contains(['/', '\\', ':']) && !got.starts_with('.'));
            assert_eq!(got, folder, "{project}");
        }
    }

    #[test]
    fn a_new_folder_is_never_inside_a_project_or_a_system_folder() {
        let home = Some(Path::new("/home/ana"));
        for (cwd, root, into) in [
            ("/home/ana/code", None, "/home/ana/code"),
            (
                "/home/ana/code/blog/src",
                Some("/home/ana/code/blog"),
                "/home/ana/code",
            ),
            // a home folder that is itself in git, for its settings files
            ("/home/ana/code", Some("/home/ana"), "/home/ana/code"),
            ("/", None, "/home/ana"),
            ("/mnt/c/WINDOWS/system32", None, "/home/ana"),
            ("/mnt/c", None, "/home/ana"),
            ("/mnt/c/Users/Ana", None, "/home/ana"),
            ("/mnt/c/Users/Ana/code", None, "/mnt/c/Users/Ana/code"),
            ("/mnt/data", None, "/mnt/data"),
        ] {
            let got = beside(Path::new(cwd), root.map(Path::new), home);
            assert_eq!(got, Path::new(into), "{cwd}");
        }
    }

    #[test]
    fn a_move_that_cannot_end_leaves_no_git_folder_and_replaces_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (to, whole) = (dir.path(), dir.path().join(".av-x"));
        std::fs::create_dir_all(whole.join(".git")).unwrap();
        std::fs::create_dir(whole.join("src")).unwrap();
        for file in [".git/HEAD", "src/a.py", "b.py"] {
            std::fs::write(whole.join(file), "ours").unwrap();
        }
        let names = |dir: &Path| {
            let mut names: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .collect();
            names.sort();
            names
        };
        std::fs::write(to.join("b.py"), "theirs").unwrap();
        assert!(move_up(&whole, to).is_err());
        // the same file, landing after the first look
        assert!(move_each(&whole, to, &names(&whole)).is_err());
        assert_eq!(std::fs::read(to.join("b.py")).unwrap(), b"theirs");
        assert_eq!(names(to), [".av-x", "b.py"]);
        assert_eq!(names(&whole), [".git", "b.py", "src"]);

        std::fs::remove_file(to.join("b.py")).unwrap();
        move_up(&whole, to).unwrap();
        assert_eq!(names(to), [".av-x", ".git", "b.py", "src"]);
        assert!(names(&whole).is_empty());
    }

    #[test]
    fn one_repository_has_one_address_by_https_and_ssh() {
        let web = "https://github.com/ana/Shop.git";
        for same in [
            "https://github.com/ana/shop",
            "git@github.com:ana/shop.git",
            "ssh://git@github.com/ana/shop/",
        ] {
            assert!(same_address(same, web), "{same}");
        }
        for other in ["https://github.com/bo/shop", ""] {
            assert!(!same_address(other, web), "{other}");
        }
        assert!(!same_address("", ""));
    }

    #[test]
    fn only_a_plain_web_address_becomes_origin() {
        assert!(web_address("https://github.com/ana/shop"));
        for no in [
            "",
            "https://",
            "https://t0ken@github.com/a/b",
            "ext::sh -c id",
            "--upload-pack=x",
            "http://x/y",
            "/srv/x",
            "https://x/\ny",
        ] {
            assert!(!web_address(no), "{no:?}");
        }
    }
}
