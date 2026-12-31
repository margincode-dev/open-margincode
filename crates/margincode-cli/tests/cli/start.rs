//! `av start` and `av send`: a project on this machine and a server that is not on it.

use super::*;

const JOB: &str = "Read my project and write down how it works";
const CODE: &str = "BCDF-GHJK-LMNP-QRST";

/// A sign-in server whose setup code is good for `d`'s token.
fn setup_server(d: &Daemon) -> LoginServer {
    login_server(vec![granted(&d.url)])
}

/// `dir/claude`: a stand-in that has no `av` server yet and writes its arguments, `AV_TOKEN` and
/// where `av` is on its `PATH` when it is started with a job.
#[cfg(unix)]
fn fake_claude(dir: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let log = dir.join("claude.log");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = mcp ] && {{ [ \"$2\" = add ]; exit $?; }}\n\
         printf '%s|' \"$#\" \"$1\" \"$AV_TOKEN\" \"$PWD\" > {log}\ncommand -v av >> {log}\n",
        log = log.display()
    );
    let bin = dir.join("claude");
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    format!("{}:/usr/bin:/bin", dir.display())
}

fn objects(repo: &Path) -> String {
    let count = Command::new("git")
        .current_dir(repo)
        .args(["count-objects", "-v"])
        .output();
    out(&count.unwrap())
}

fn repo_names(d: &Daemon, home: &Path, cwd: &Path) -> String {
    ok(av_signed(
        home,
        cwd,
        &[("AV_URL", &d.url), ("AV_TOKEN", FAKE_LOGIN_TOKEN)],
        &["repo", "list"],
    ))
}

fn name_of(repo: &TempDir) -> String {
    repo.path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .trim_start_matches('.')
        .to_owned()
}

#[cfg(unix)]
#[test]
fn start_signs_in_sends_the_project_and_starts_the_tool_with_the_job() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, bin, repo) = (TempDir::new().unwrap(), TempDir::new().unwrap(), git_repo());
    std::fs::write(repo.path().join("secret.env"), "KEY=1\n").unwrap();
    let path = fake_claude(bin.path());

    let o = av_signed(
        home.path(),
        repo.path(),
        &[("PATH", &path)],
        &["start", &s.url, CODE, "--for", "claude", "--yes"],
    );
    let (stdout, stderr) = (out(&o), err(&o));
    assert!(o.status.success(), "{stdout}\n{stderr}");
    let sent = "a copy of 1 file and 1 commit of main to the workspace of acme there";
    let shown = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in ["ana@example.com", &name_of(&repo), sent, JOB] {
        assert!(shown.contains(part), "{part} in {stdout}");
    }
    for secret in [FAKE_LOGIN_TOKEN, CODE] {
        assert!(!stdout.contains(secret) && !stderr.contains(secret));
    }

    let redeemed = s.seen("POST /auth/cli/token");
    assert_eq!(redeemed.len(), 1, "{redeemed:?}");
    assert!(redeemed[0].contains(CODE), "{redeemed:?}");
    assert!(repo_names(&d, home.path(), repo.path()).contains(&name_of(&repo)));
    let show = |path: &str| {
        let name = name_of(&repo);
        av_signed(
            home.path(),
            repo.path(),
            &[],
            &["show", path, "--repo", &name],
        )
    };
    assert_eq!(ok(show("README.md")), "# login\n");
    assert!(!show("secret.env").status.success(), "never committed");

    let log = std::fs::read_to_string(bin.path().join("claude.log")).unwrap();
    let root = repo.path().canonicalize().unwrap();
    assert!(
        log.starts_with(&format!("1|{JOB}|{FAKE_LOGIN_TOKEN}|{}|", root.display())),
        "{log}"
    );
    let av_dir = Path::new(env!("CARGO_BIN_EXE_av")).parent().unwrap();
    assert!(log.contains(av_dir.to_str().unwrap()), "av is found: {log}");
    let settings = std::fs::read_to_string(home.path().join(".claude/settings.json")).unwrap();
    assert!(settings.contains("av hook session-start"), "{settings}");
}

#[cfg(unix)]
#[test]
fn start_opens_antigravity_cursor_and_opencode_with_the_job_when_their_command_is_here() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    for (tool, program, given) in [
        ("antigravity", "agy", format!("[-i][{JOB}]")),
        ("cursor", "cursor-agent", format!("[{JOB}]")),
        ("opencode", "opencode", format!("[--prompt][{JOB}]")),
        // an OpenCode 2 whose help does not name --prompt
        (
            "opencode",
            "opencode",
            format!("paste its first job:\n  {JOB}\n"),
        ),
    ] {
        let s = setup_server(&d);
        let (home, bin, repo) = (TempDir::new().unwrap(), TempDir::new().unwrap(), git_repo());
        let help = if given.starts_with("[--prompt]") {
            "  --prompt, -p string     Prompt to use"
        } else {
            ""
        };
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = --help ] && echo '{help}' && exit\n\
             for a; do printf '[%s]' \"$a\"; done\n"
        );
        write_script(&bin.path().join(program), &script);
        let path = format!(
            "{}:{}",
            bin.path().display(),
            std::env::var("PATH").unwrap()
        );
        let o = av_signed(
            home.path(),
            repo.path(),
            &[("PATH", &path)],
            &["start", &s.url, CODE, "--for", tool, "--yes"],
        );
        assert!(o.status.success(), "{}", err(&o));
        assert!(out(&o).ends_with(&given), "{}", out(&o));
    }
}

/// Cursor and Antigravity are often an app with no command.
#[test]
fn start_connects_a_tool_that_has_no_command_here_and_says_to_open_it() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    let o = av_signed(
        home.path(),
        repo.path(),
        &[],
        &["start", &s.url, CODE, "--for", "cursor", "--yes"],
    );
    let (stdout, stderr) = (out(&o), err(&o));
    assert!(o.status.success(), "{stdout}\n{stderr}");
    let root = repo.path().canonicalize().unwrap();
    let next = format!(
        "Ready. Now open Cursor in {} and paste its first job:\n  {JOB}\n",
        root.display()
    );
    assert!(stdout.ends_with(&next), "{stdout}");
    assert!(home.path().join(".cursor/hooks.json").is_file());
}

#[test]
fn start_without_a_terminal_or_yes_uses_nothing_up() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    let o = av_signed(
        home.path(),
        repo.path(),
        &[],
        &["start", &s.url, CODE, "--no-launch"],
    );
    assert!(!o.status.success());
    assert!(err(&o).contains("--yes"), "{}", err(&o));
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");
    assert!(credentials(home.path()).is_none());
}

#[test]
fn start_checks_this_machine_before_it_asks_the_server_anything() {
    let s = login_server(vec![pending()]);
    let home = TempDir::new().unwrap();
    let plain = TempDir::new().unwrap();
    let unborn = TempDir::new().unwrap();
    git(unborn.path(), &["init", "-q", "-b", "main"]);
    let repo = git_repo();
    let empty_path = TempDir::new().unwrap();
    let git_only = std::env::var("PATH").unwrap();
    for (dir, path, says) in [
        (plain.path(), git_only.as_str(), "git repository"),
        (unborn.path(), git_only.as_str(), "no commit"),
    ] {
        let o = av_signed(
            home.path(),
            dir,
            &[("PATH", path)],
            &["start", &s.url, CODE, "--yes", "--no-launch"],
        );
        assert!(!o.status.success() && err(&o).contains(says), "{}", err(&o));
    }
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");
    let told = s.seen("POST /auth/cli/setup/stopped");
    assert_eq!(told.len(), 2, "{told:?}");
    for t in &told {
        let body = t.split_once('{').unwrap().1;
        assert_eq!(body, format!(r#""at":"folder","code":"{CODE}"}}"#));
    }
    s.seen.lock().unwrap().clear();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/usr/bin/git", empty_path.path().join("git")).unwrap();
        let o = av_signed(
            home.path(),
            repo.path(),
            &[("PATH", empty_path.path().to_str().unwrap())],
            &["start", &s.url, CODE, "--yes", "--for", "codex"],
        );
        assert!(!o.status.success());
        let said = err(&o);
        assert!(said.contains("Codex is not installed"), "{said}");
        assert!(
            said.contains("\n    curl -fsSL https://chatgpt.com/codex/install.sh | sh\n"),
            "{said}"
        );
        let no_git = TempDir::new().unwrap();
        let o = av_signed(
            home.path(),
            repo.path(),
            &[("PATH", no_git.path().to_str().unwrap())],
            &["start", &s.url, CODE, "--yes", "--no-launch"],
        );
        assert!(!o.status.success());
        assert!(err(&o).contains("git is not installed"), "{}", err(&o));
        let told = std::mem::take(&mut *s.seen.lock().unwrap());
        assert_eq!(told.len(), 2, "nothing else was sent: {told:?}");
        for (t, at) in told.iter().zip(["tool", "git"]) {
            assert!(
                t.starts_with("POST /auth/cli/setup/stopped - ")
                    && t.contains(&format!(r#""at":"{at}""#)),
                "{t}"
            );
        }
    }
    let _ = (&repo, &empty_path);
    assert!(s.seen.lock().unwrap().is_empty(), "nothing was sent");
}

/// `av` in a terminal of its own, with `typed` as what the person types.
#[cfg(target_os = "linux")]
fn in_a_terminal(home: &Path, cwd: &Path, path: &str, args: &[&str], typed: &str) -> String {
    use std::io::Write as _;
    let line = [&[env!("CARGO_BIN_EXE_av")], args].concat().join(" ");
    let mut cmd = av_signed_command(home, cwd, &[("PATH", path)], &[]);
    let env: Vec<_> = cmd
        .get_envs()
        .map(|(k, v)| (k.to_owned(), v.map(|v| v.to_owned())))
        .collect();
    let mut script = Command::new("/usr/bin/script");
    script.args(["-qec", &line, "/dev/null"]).current_dir(cwd);
    for (k, v) in env {
        match v {
            Some(v) => script.env(k, v),
            None => script.env_remove(k),
        };
    }
    cmd = script;
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(typed.as_bytes())
        .unwrap();
    out(&child.wait_with_output().unwrap())
}

#[cfg(target_os = "linux")]
#[test]
fn start_installs_claude_code_after_a_yes_and_goes_on() {
    if !Path::new("/usr/bin/script").exists() {
        return;
    }
    let s = login_server(vec![pending()]);
    let (home, bin, repo) = (TempDir::new().unwrap(), TempDir::new().unwrap(), git_repo());
    // the maker's script, as `curl` would bring it
    write_script(
        &bin.path().join("curl"),
        "#!/bin/sh\necho 'mkdir -p ~/.local/bin; printf \"#!/bin/sh\\n\" > ~/.local/bin/claude; chmod +x ~/.local/bin/claude'\n",
    );
    let path = format!("{}:/usr/bin:/bin", bin.path().display());
    let args = ["start", &s.url, CODE, "--for", "claude"];
    let run = |typed: &str| in_a_terminal(home.path(), repo.path(), &path, &args, typed);

    let said = run("n\n");
    assert!(
        said.contains("Install it now?") && said.contains("is not installed here"),
        "{said}"
    );
    assert!(!home.path().join(".local/bin/claude").exists());
    assert!(!said.contains("Go ahead?"), "{said}");
    assert_eq!(s.seen("POST /auth/cli/setup/stopped").len(), 1);

    let said = run("y\nn\n");
    assert!(home.path().join(".local/bin/claude").exists(), "{said}");
    assert!(
        said.contains("Go ahead?") && said.contains("Nothing was changed"),
        "{said}"
    );
    let told = s.seen("POST /auth/cli/setup/stopped");
    assert!(told[1].contains(r#""at":"no""#), "{told:?}");
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");
}

#[test]
fn start_says_a_used_code_needs_a_new_line() {
    let s = login_server(vec![pending()]);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    let o = av_signed(
        home.path(),
        repo.path(),
        &[],
        &["start", &s.url, "USED", "--yes", "--no-launch"],
    );
    assert!(!o.status.success());
    let said = err(&o);
    assert!(said.contains("used or has expired"), "{said}");
    assert!(s.seen("POST /auth/cli/token").is_empty());
}

#[test]
fn start_with_notes_only_keeps_the_code_on_this_machine() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    let before = objects(repo.path());
    let said = ok(av_signed(
        home.path(),
        repo.path(),
        &[],
        &[
            "start",
            &s.url,
            CODE,
            "--yes",
            "--no-launch",
            "--notes-only",
        ],
    ));
    assert!(said.contains("your code stays on this machine"), "{said}");
    assert_eq!(objects(repo.path()), before);
    let name = name_of(&repo);
    let o = av_signed(
        home.path(),
        repo.path(),
        &[],
        &["show", "README.md", "--repo", &name],
    );
    assert!(!o.status.success(), "no code there: {}", out(&o));
    let record = ["record", "--kind", "note", "--summary", "kept without code"];
    ok(av_signed(home.path(), repo.path(), &[], &record));
    let pack = ok(av_signed(home.path(), repo.path(), &[], &["context"]));
    assert!(pack.contains("kept without code"), "{pack}");
}

#[test]
fn start_refuses_a_job_that_a_tool_could_read_as_an_option() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    let o = av_signed(
        home.path(),
        repo.path(),
        &[],
        &["start", &s.url, "OPTION-JOB", "--yes", "--no-launch"],
    );
    assert!(!o.status.success());
    assert!(err(&o).contains("the job"), "{}", err(&o));
    assert!(s.seen("POST /auth/cli/token").is_empty());
}

fn git_text(repo: &Path, args: &[&str]) -> String {
    let o = Command::new("git").current_dir(repo).args(args).output();
    ok(o.unwrap()).trim().to_owned()
}

/// `shop` in `d`'s workspace, sent from another computer: its folder there.
fn shop_there(d: &Daemon) -> (TempDir, PathBuf) {
    let (home, (dir, shop)) = (TempDir::new().unwrap(), git_repo_named("shop"));
    commit(&shop, "later.txt");
    signed_in(d, home.path(), &shop);
    ok(av_signed(home.path(), &shop, &[], &["send"]));
    (dir, shop)
}

/// `av start` with the line of the project `shop`, in `cwd`.
fn start_shop(s: &LoginServer, home: &Path, cwd: &Path) -> Output {
    let args = ["start", &s.url, "FOR-shop", "--yes", "--no-launch"];
    av_signed(home, cwd, &[], &args)
}

#[test]
fn start_gets_a_project_this_computer_does_not_have() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (_dir, theirs) = shop_there(&d);
    let s = setup_server(&d);
    let (home, code) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let o = start_shop(&s, home.path(), code.path());
    let (stdout, stderr) = (out(&o), err(&o));
    assert!(o.status.success(), "{stdout}\n{stderr}");
    let mine = code.path().canonicalize().unwrap().join("shop");
    let shown = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    let gets = "its files and history from the workspace of acme, into a new folder:";
    assert!(shown.contains(gets), "{stdout}");
    assert!(stdout.contains(mine.to_str().unwrap()), "{stdout}");
    assert!(!stdout.contains(FAKE_LOGIN_TOKEN), "{stdout}");

    let head = |repo: &Path| git_text(repo, &["rev-parse", "HEAD"]);
    assert_eq!(head(&mine), head(&theirs));
    assert_eq!(git_text(&mine, &["rev-list", "--count", "main"]), "2");
    assert_eq!(git_text(&mine, &["status", "--porcelain"]), "");
    assert!(mine.join("app.py").exists() && mine.join("later.txt").exists());
    let origin = git_text(&mine, &["remote", "get-url", "origin"]);
    assert_eq!(origin, "https://git.example.com/ana/shop.git");

    // it is a project of this computer now, and its sessions send what is new
    let av = |args: &[&str]| ok(av_signed(home.path(), &mine, &[], args));
    av(&["record", "--kind", "note", "--summary", "ships on Fridays"]);
    assert!(session_starts(home.path(), &mine).contains("ships on Fridays"));
    commit(&mine, "mine.txt");
    assert!(av(&["send"]).contains("1 new commit of main sent"));

    // a second line, from any folder, finds it
    let elsewhere = TempDir::new().unwrap();
    let said = ok(start_shop(&s, home.path(), elsewhere.path()));
    assert!(said.contains(mine.to_str().unwrap()), "{said}");
    assert!(!elsewhere.path().join("shop").exists());
}

#[test]
fn start_puts_a_project_beside_another_and_into_no_folder_with_files() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let _there = shop_there(&d);
    let s = setup_server(&d);
    let (home, (code, blog)) = (TempDir::new().unwrap(), git_repo_named("blog"));
    let shop = code.path().join("shop");
    std::fs::create_dir(&shop).unwrap();
    std::fs::write(shop.join("mine.txt"), "mine").unwrap();
    for cwd in [&blog, &shop] {
        let o = start_shop(&s, home.path(), cwd);
        assert!(!o.status.success(), "{}", out(&o));
        assert!(err(&o).contains("is there already"), "{}", err(&o));
    }
    assert_eq!(std::fs::read(shop.join("mine.txt")).unwrap(), b"mine");
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");

    std::fs::remove_file(shop.join("mine.txt")).unwrap();
    let said = ok(start_shop(&s, home.path(), &blog));
    assert!(said.contains("--name blog"), "how to add this one: {said}");
    assert!(shop.join("app.py").exists());
    assert!(!blog.join("shop").exists());
}

#[test]
fn start_in_the_projects_own_folder_makes_no_other() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (_there, theirs) = shop_there(&d);
    let code = TempDir::new().unwrap();
    // cloned by hand, under another name, by ssh
    let from = theirs.to_str().unwrap();
    git(code.path(), &["clone", "-q", "--no-local", from, "my-copy"]);
    let copy = code.path().join("my-copy");
    let ssh = "git@git.example.com:ana/shop.git";
    git(&copy, &["remote", "set-url", "origin", ssh]);
    for cwd in [&theirs, &copy] {
        let (s, home) = (setup_server(&d), TempDir::new().unwrap());
        let said = ok(start_shop(&s, home.path(), cwd));
        assert!(said.contains("shop is there and up to date"), "{said}");
        assert!(!cwd.with_file_name("shop").join("shop").exists());
        let told = ok(av_signed(home.path(), cwd, &[], &["send"]));
        assert!(told.starts_with("shop is there"), "{told}");
    }
    assert!(!code.path().join("shop").exists());
}

/// A terminal opens in the home folder, and GitHub Desktop keeps projects in `Documents/GitHub`.
#[cfg(unix)]
#[test]
fn start_in_the_home_folder_finds_the_project_where_people_keep_theirs() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (_there, theirs) = shop_there(&d);
    let (s, dir) = (setup_server(&d), TempDir::new().unwrap());
    let home = dir.path().canonicalize().unwrap();
    let clone = |place: &str, origin: &str| {
        let to = home.join(place).join("shop");
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        let from = theirs.to_str().unwrap();
        git(
            &home,
            &["clone", "-q", "--no-local", from, to.to_str().unwrap()],
        );
        git(&to, &["remote", "set-url", "origin", origin]);
        std::fs::write(to.join(".env"), "KEY=1").unwrap();
        to
    };
    let same = "git@git.example.com:ana/shop.git";
    // another project of that name is not it
    clone("Desktop", "https://git.example.com/bo/shop.git");
    let desktop = clone("Documents/GitHub", same);
    let twice = clone("code", same);

    let o = start_shop(&s, &home, &home);
    let said = err(&o);
    assert!(!o.status.success(), "{}", out(&o));
    for folder in [&desktop, &twice] {
        assert!(said.contains(folder.to_str().unwrap()), "{said}");
    }
    assert!(!said.contains("Desktop/shop"), "{said}");
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");

    // one folder under two names is one
    std::fs::remove_dir_all(home.join("code")).unwrap();
    std::os::unix::fs::symlink(home.join("Documents/GitHub"), home.join("code")).unwrap();
    let said = ok(start_shop(&s, &home, &home));
    let shown = format!("shop ({})", desktop.display());
    assert!(said.contains(&shown), "{said}");
    assert!(!home.join("shop").exists());
    assert_eq!(std::fs::read(desktop.join(".env")).unwrap(), b"KEY=1");
}

/// Nothing half made stays: the next line finds the place free.
#[test]
fn start_leaves_no_folder_when_the_project_does_not_come() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, notes) = (TempDir::new().unwrap(), git_repo_named("shop"));
    signed_in(&d, home.path(), &notes.1);
    ok(av_signed(
        home.path(),
        &notes.1,
        &[],
        &["send", "--notes-only"],
    ));
    let (s, home, code) = (
        setup_server(&d),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    let o = start_shop(&s, home.path(), code.path());
    assert!(!o.status.success(), "{}", out(&o));
    let said = err(&o);
    assert!(
        said.contains("only notes") && said.contains("used up"),
        "{said}"
    );
    assert!(std::fs::read_dir(code.path()).unwrap().next().is_none());

    let refused = login_server(vec![pending()]);
    let o = start_shop(&refused, home.path(), code.path());
    assert!(!o.status.success(), "{}", out(&o));
    assert!(std::fs::read_dir(code.path()).unwrap().next().is_none());
}

/// Somebody saves a file into the project's folder while `av start` works: a `git` that does it at
/// its `nth` call with the word `at`, and then fails the command `fails`.
#[cfg(unix)]
fn start_shop_while_a_file_lands(
    (s, home, cwd): (&LoginServer, &Path, &Path),
    (at, nth): (&str, u32),
    fails: &str,
) -> Output {
    let bin = TempDir::new().unwrap();
    let path = std::env::var("PATH").unwrap();
    let script = format!(
        "#!/bin/sh\nPATH='{path}'\ncase \" $* \" in *' {at} '*)\n\
         echo x >> '{bin}/calls'\n\
         if [ \"$(wc -l < '{bin}/calls')\" -eq {nth} ]; then\n\
         mkdir -p '{cwd}/shop/photos'; echo mine > '{cwd}/shop/photos/one.txt'; \
         echo mine > '{cwd}/shop/app.py'; fi;; esac\n\
         case \" $* \" in *' {fails} '*) exit 1;; esac\nexec git \"$@\"\n",
        bin = bin.path().display(),
        cwd = cwd.display(),
    );
    write_script(&bin.path().join("git"), &script);
    let path = format!("{}:{path}", bin.path().display());
    let args = ["start", &s.url, "FOR-shop", "--yes", "--no-launch"];
    av_signed(home, cwd, &[("PATH", &path)], &args)
}

/// Exactly what [`start_shop_while_a_file_lands`] put there.
#[cfg(unix)]
fn only_theirs(shop: &Path) {
    let mut names: Vec<_> = std::fs::read_dir(shop)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["app.py", "photos"]);
    for file in ["app.py", "photos/one.txt"] {
        assert_eq!(std::fs::read(shop.join(file)).unwrap(), b"mine\n");
    }
}

#[cfg(unix)]
#[test]
fn start_looks_at_the_folder_again_after_the_yes() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let _there = shop_there(&d);
    let (s, home, code) = (
        setup_server(&d),
        TempDir::new().unwrap(),
        TempDir::new().unwrap(),
    );
    // the second one is made when the folder was found free, just before the question
    let place = (&s, home.path(), code.path());
    let o = start_shop_while_a_file_lands(place, ("--show-toplevel", 2), "nothing");
    assert!(!o.status.success(), "{}", out(&o));
    assert!(err(&o).contains("is there already"), "{}", err(&o));
    assert!(s.seen("POST /auth/cli/token").is_empty(), "code still good");
    only_theirs(&code.path().join("shop"));
}

#[cfg(unix)]
#[test]
fn start_takes_away_only_what_it_wrote() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let _there = shop_there(&d);
    // the project does not come, or it comes and finds the folder taken
    for fails in ["fetch", "nothing"] {
        let (s, home, code) = (
            setup_server(&d),
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
        );
        let place = (&s, home.path(), code.path());
        let o = start_shop_while_a_file_lands(place, ("init", 1), fails);
        assert!(!o.status.success(), "{fails}: {}", out(&o));
        only_theirs(&code.path().join("shop"));
    }
}

/// Signed in to `d` in `repo`, with no agent wired and no project sent.
fn signed_in(d: &Daemon, home: &Path, repo: &Path) {
    let canonical = repo.canonicalize().unwrap();
    let creds = serde_json::json!({
        "logins": {d.url.as_str(): {"issuer": d.url, "token": FAKE_LOGIN_TOKEN}},
        "repos": {canonical.to_str().unwrap(): d.url},
    });
    std::fs::create_dir_all(home.join("av")).unwrap();
    std::fs::write(home.join("av/credentials.json"), creds.to_string()).unwrap();
}

#[test]
fn send_takes_the_default_branch_and_not_the_one_checked_out() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    git(repo.path(), &["checkout", "-q", "-b", "half-done"]);
    std::fs::write(repo.path().join("wip.txt"), "wip\n").unwrap();
    git(repo.path(), &["add", "-A"]);
    git(repo.path(), &["commit", "-q", "-m", "wip"]);
    signed_in(&d, home.path(), repo.path());

    let sent = ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    assert!(sent.contains("1 file and 1 commit of main"), "{sent}");
    let name = name_of(&repo);
    let show = |p: &str| av_signed(home.path(), repo.path(), &[], &["show", p, "--repo", &name]);
    ok(show("README.md"));
    assert!(!show("wip.txt").status.success());
}

#[test]
fn send_finds_the_default_branch_after_it_was_renamed_on_the_web() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, web, clones) = (TempDir::new().unwrap(), git_repo(), TempDir::new().unwrap());
    git(web.path(), &["branch", "-m", "main", "master"]);
    let from = web.path().to_str().unwrap();
    git(clones.path(), &["clone", "-q", from, "renamed"]);
    let repo = clones.path().join("renamed");
    git(web.path(), &["branch", "-m", "master", "main"]);
    // what the page on the web says to run after a rename, without its last line
    git(&repo, &["branch", "-m", "master", "main"]);
    git(&repo, &["fetch", "-q", "--prune", "origin"]);
    git(
        &repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/master",
        ],
    );
    let env = [("AV_URL", d.url.as_str()), ("AV_TOKEN", FAKE_LOGIN_TOKEN)];
    let said = ok(av_signed(home.path(), &repo, &env, &["send"]));
    assert!(said.contains("1 commit of main"), "{said}");
}

#[test]
fn a_repository_git_refuses_is_not_called_none() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let s = setup_server(&d);
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    // git's own switch for a folder that belongs to another user
    let env = [("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")];
    for args in [
        &["login", &s.url, "--no-claude"][..],
        &["start", &s.url, CODE, "--yes", "--no-launch"],
        &["send"],
    ] {
        let o = av_signed(home.path(), repo.path(), &env, args);
        let said = err(&o);
        assert!(!o.status.success(), "{args:?}: {}", out(&o));
        assert!(
            said.contains("safe.directory") && !said.contains("git init"),
            "{args:?}: {said}"
        );
    }
    let creds = credentials(home.path()).unwrap();
    assert_eq!(creds["logins"][&d.url]["account"], "ana@example.com");
}

#[test]
fn send_does_not_mix_two_projects_of_one_name() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    ok(av_signed(home.path(), repo.path(), &[], &["send"]));

    let elsewhere = TempDir::new().unwrap();
    let other = elsewhere.path().join(name_of(&repo));
    std::fs::create_dir(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]);
    git(
        &other,
        &["commit", "-q", "--allow-empty", "-m", "another project"],
    );
    signed_in(&d, home.path(), &other);
    let o = av_signed(home.path(), &other, &[], &["send"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("another project"), "{}", err(&o));
}

#[test]
fn send_refuses_a_shallow_clone_with_the_command_that_mends_it() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "second"],
    );
    let clones = TempDir::new().unwrap();
    let url = format!("file://{}", repo.path().display());
    git(clones.path(), &["clone", "-q", "--depth", "1", &url, "c"]);
    let shallow = clones.path().join("c");
    signed_in(&d, home.path(), &shallow);
    let o = av_signed(home.path(), &shallow, &[], &["send"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("git fetch --unshallow"), "{}", err(&o));
}

/// What the daemon can't read is said before anything is sent, so no half-made project stays there.
#[cfg(target_os = "linux")]
#[test]
fn send_refuses_a_file_name_that_is_not_utf8_and_names_it() {
    use std::os::unix::ffi::OsStrExt;
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let name = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
    std::fs::write(repo.path().join(name), "menu\n").unwrap();
    git(repo.path(), &["add", "-A"]);
    git(repo.path(), &["commit", "-qm", "the menu"]);

    let o = av_signed(home.path(), repo.path(), &[], &["send"]);
    assert!(!o.status.success());
    let said = err(&o);
    assert!(
        said.contains("caf\u{fffd}.txt") && said.contains("git mv"),
        "{said}"
    );
    assert!(!repo_names(&d, home.path(), repo.path()).contains(&name_of(&repo)));
}

#[test]
fn send_says_that_the_code_of_a_submodule_stays_out() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let id = "1".repeat(40);
    let entry = format!("160000,{id},third_party/zlib");
    git(
        repo.path(),
        &["update-index", "--add", "--cacheinfo", &entry],
    );
    git(repo.path(), &["commit", "-qm", "zlib as a submodule"]);

    let said = ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    assert!(said.contains("1 file and 2 commits of main"), "{said}");
    assert!(
        said.contains("without the code of its submodule third_party/zlib"),
        "{said}"
    );
}

fn commit(repo: &Path, file: &str) {
    std::fs::write(repo.join(file), "new\n").unwrap();
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", file]);
}

/// Whether the server's main has `file`, asked from `repo`.
fn has(home: &Path, repo: &Path, name: &str, file: &str) -> bool {
    let show = ["show", file, "--repo", name];
    av_signed(home, repo, &[], &show).status.success()
}

#[test]
fn send_again_sends_only_what_the_default_branch_gained() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let send = || ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    let name = name_of(&repo);
    let first = send();
    assert!(first.contains("av send --stop"), "how to end it: {first}");

    commit(repo.path(), "mine.txt");
    let said = send();
    assert!(said.contains("1 new commit of main sent"), "{said}");
    assert!(has(home.path(), repo.path(), &name, "mine.txt"));
    assert!(send().contains("up to date"));

    // work on a branch, and main only fetched: the remote's main is the newer one
    git(repo.path(), &["checkout", "-q", "-b", "topic"]);
    commit(repo.path(), "theirs.txt");
    let topic = "refs/heads/topic";
    git(
        repo.path(),
        &["update-ref", "refs/remotes/origin/main", topic],
    );
    commit(repo.path(), "wip.txt");
    let said = send();
    assert!(said.contains("1 new commit of main sent"), "{said}");
    assert!(has(home.path(), repo.path(), &name, "theirs.txt"));
    assert!(!has(home.path(), repo.path(), &name, "wip.txt"));
}

#[test]
fn send_leaves_a_main_that_went_another_way_alone() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let name = name_of(&repo);
    ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    git(repo.path(), &["checkout", "-q", "-b", "kept"]);
    git(repo.path(), &["checkout", "-q", "main"]);
    commit(repo.path(), "one.txt");
    ok(av_signed(home.path(), repo.path(), &[], &["send"]));

    git(repo.path(), &["reset", "-q", "--hard", "kept"]);
    let behind = ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    assert!(behind.contains("up to date"), "{behind}");
    commit(repo.path(), "other.txt");
    let said = ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    assert!(said.contains("nothing was sent"), "{said}");
    assert!(!said.contains("when a session starts"), "{said}");
    assert!(has(home.path(), repo.path(), &name, "one.txt"));

    // no one reads what a session's start sends: the next session is told
    let newer = || av_signed(home.path(), repo.path(), &[], &["send", "--newer"]);
    let o = newer();
    assert!(!o.status.success(), "{}", out(&o));
    let told = session_starts(home.path(), repo.path());
    assert!(
        told.contains("has commits that main here does not have"),
        "{told}"
    );
    log_says(home.path(), "nothing was sent");
    git(repo.path(), &["reset", "-q", "--hard", "kept"]);
    ok(newer());
    let told = session_starts(home.path(), repo.path());
    assert!(!told.contains("does not have"), "{told}");
}

/// Git names the repository to a hook or an alias in a linked worktree, and that goes before the
/// folder a command runs in.
#[test]
fn send_from_a_git_hook_leaves_the_branches_here_alone() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo, trees) = (TempDir::new().unwrap(), git_repo(), TempDir::new().unwrap());
    signed_in(&d, home.path(), repo.path());
    ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    let linked = trees.path().join("linked");
    let to = linked.to_str().unwrap();
    git(repo.path(), &["worktree", "add", "-q", to, "-b", "topic"]);
    // somebody else's work, fetched and not pulled yet
    commit(&linked, "theirs.txt");
    let origin = "refs/remotes/origin/main";
    git(repo.path(), &["update-ref", origin, "topic"]);

    let read = |file: &str| std::fs::read_to_string(repo.path().join(".git").join(file)).unwrap();
    let main = read("refs/heads/main");
    let git_dir = repo.path().join(".git/worktrees/linked");
    let env = [("GIT_DIR", git_dir.to_str().unwrap())];
    let said = ok(av_signed(home.path(), &linked, &env, &["send"]));
    assert!(said.contains("1 new commit of main sent"), "{said}");
    assert_eq!(read("refs/heads/main"), main);

    // sends a commit of its own
    let notes = ["send", "--notes-only", "--name", "notes"];
    ok(av_signed(home.path(), &linked, &env, &notes));
    assert_eq!(read("refs/heads/main"), main);
}

/// Waits until the `av send` that a session's start runs has said `text`.
fn log_says(home: &Path, text: &str) {
    let log = home.join("av/send.log");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        if said.contains(text) {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "{said}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Runs the hook a Claude Code session starts with, in `dir`; what it tells the agent.
fn session_starts(home: &Path, dir: &Path) -> String {
    let input = serde_json::json!({
        "hook_event_name": "SessionStart", "source": "startup", "cwd": dir,
        "session_id": uuid::Uuid::new_v4().to_string(),
    });
    let mut child = av_signed_command(home, dir, &[], &["hook", "session-start"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::io::Write::write_all(&mut stdin, input.to_string().as_bytes()).unwrap();
    drop(stdin);
    ok(child.wait_with_output().unwrap())
}

#[test]
fn a_session_sends_the_new_commits_of_a_project_until_it_is_stopped() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let name = name_of(&repo);
    let log = home.path().join("av/send.log");
    session_starts(home.path(), repo.path());
    assert!(!log.exists(), "nobody said this project may be sent");

    ok(av_signed(home.path(), repo.path(), &[], &["send"]));
    commit(repo.path(), "later.txt");
    let tree = TempDir::new().unwrap();
    let linked = tree.path().join("linked");
    let to = linked.to_str().unwrap();
    git(repo.path(), &["worktree", "add", "-q", to, "-b", "topic"]);
    session_starts(home.path(), &linked);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !has(home.path(), repo.path(), &name, "later.txt") {
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        assert!(std::time::Instant::now() < deadline, "{said}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    let said = ok(av_signed(
        home.path(),
        repo.path(),
        &[],
        &["send", "--stop"],
    ));
    assert!(said.contains("stay on this machine"), "{said}");
    std::fs::remove_file(&log).unwrap();
    session_starts(home.path(), repo.path());
    assert!(!log.exists(), "stopped");
}

#[test]
fn a_session_never_sends_a_project_kept_for_notes_only() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    for args in [&["send", "--notes-only"][..], &["send"]] {
        let said = ok(av_signed(home.path(), repo.path(), &[], args));
        assert!(said.contains("notes"), "{said}");
        session_starts(home.path(), repo.path());
        assert!(!home.path().join("av/send.log").exists(), "{args:?}");
    }
}

/// Sent under a name of its own, a project is that one here: for its sessions, and for the next
/// `av send`, also when none of its new commits go there.
#[test]
fn a_project_sent_under_another_name_is_known_by_it() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    for how in [
        &["send", "--name", "orders"][..],
        &["send", "--notes-only", "--name", "notes"],
    ] {
        let (home, repo) = (TempDir::new().unwrap(), git_repo());
        signed_in(&d, home.path(), repo.path());
        let av = |args: &[&str]| ok(av_signed(home.path(), repo.path(), &[], args));
        let told = session_starts(home.path(), repo.path());
        assert!(
            told.contains("starts without memory") && told.contains("av send"),
            "{told}"
        );
        av(how);
        av(&["send", "--stop"]);
        av(&["record", "--kind", "note", "--summary", "ships on Fridays"]);
        let told = session_starts(home.path(), repo.path());
        assert!(told.contains("ships on Fridays"), "{told}");
        let name = how.last().unwrap();
        let again = av(&["send"]);
        assert!(again.starts_with(name), "{again}");
    }
}

#[test]
fn what_a_session_sends_never_makes_a_project_that_was_removed_there() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let o = av_signed(home.path(), repo.path(), &[], &["send", "--newer"]);
    assert!(!o.status.success());
    assert!(err(&o).contains("is not there"), "{}", err(&o));
    assert!(!repo_names(&d, home.path(), repo.path()).contains(&name_of(&repo)));
}

/// A clone of `repo` on another machine (`home`), signed in to `d` and named as `repo` is.
fn elsewhere(d: &Daemon, home: &Path, repo: &TempDir) -> TempDir {
    let dir = TempDir::new().unwrap();
    let to = dir.path().join(name_of(repo));
    let from = repo.path().to_str().unwrap();
    git(
        dir.path(),
        &["clone", "-q", "--no-local", from, to.to_str().unwrap()],
    );
    signed_in(d, home, &to);
    dir
}

#[test]
fn pull_brings_what_main_gained_on_the_server() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    let av = |args: &[&str]| av_signed(home.path(), repo.path(), &[], args);
    let o = av(&["pull"]);
    assert!(err(&o).contains("av send"), "nothing is there: {}", err(&o));
    ok(av(&["send"]));
    assert!(ok(av(&["pull"])).contains("nothing new"));

    let there = TempDir::new().unwrap();
    let other = elsewhere(&d, there.path(), &repo);
    let other = other.path().join(name_of(&repo));
    let gains = |file: &str| {
        commit(&other, file);
        ok(av_signed(there.path(), &other, &[], &["send"]));
    };
    gains("one.txt");
    let said = ok(av(&["send"]));
    assert!(said.contains("av pull"), "{said}");
    let said = ok(av(&["pull"]));
    assert!(said.contains("1 new commit"), "{said}");
    assert!(repo.path().join("one.txt").exists());
    let told = session_starts(home.path(), repo.path());
    assert!(!told.contains("av pull"), "{told}");

    // main is not checked out, and what is being worked on stays
    git(repo.path(), &["checkout", "-q", "-b", "topic"]);
    std::fs::write(repo.path().join("wip.txt"), "wip").unwrap();
    gains("two.txt");
    ok(av(&["pull"]));
    assert!(!repo.path().join("two.txt").exists());
    git(repo.path(), &["cat-file", "-e", "main:two.txt"]);

    // main here has work of its own: it is left alone
    git(repo.path(), &["checkout", "-q", "main"]);
    commit(repo.path(), "mine.txt");
    gains("three.txt");
    let said = ok(av(&["pull"]));
    assert!(said.contains("git merge margincode/main"), "{said}");
    assert!(!repo.path().join("three.txt").exists());
    git(repo.path(), &["merge", "-q", "margincode/main"]);
    assert!(repo.path().join("three.txt").exists());
    let said = ok(av(&["send"]));
    assert!(said.contains("2 new commits"), "{said}");

    // a file here is in the way
    gains_after_pull(there.path(), &other, "four.txt");
    std::fs::write(repo.path().join("four.txt"), "mine").unwrap();
    let said = ok(av(&["pull"]));
    assert!(said.contains("margincode/main"), "{said}");
    let kept = std::fs::read_to_string(repo.path().join("four.txt")).unwrap();
    assert_eq!(kept, "mine");
}

fn gains_after_pull(home: &Path, repo: &Path, file: &str) {
    ok(av_signed(home, repo, &[], &["pull"]));
    commit(repo, file);
    ok(av_signed(home, repo, &[], &["send"]));
}

#[test]
fn a_second_line_adds_no_second_key_for_this_computer() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (status, reply) = granted(&d.url);
    let other = |token: &str| (status, reply.replace(FAKE_LOGIN_TOKEN, token));
    let s = login_server(vec![
        granted(&d.url),
        other("second-key"),
        other("third-key"),
    ]);
    let home = TempDir::new().unwrap();
    let start = |repo: &TempDir| {
        let line = ["start", &s.url, CODE, "--yes", "--no-launch"];
        av_signed(home.path(), repo.path(), &[], &line)
    };
    let stored = || credentials(home.path()).unwrap()["logins"][&d.url]["token"].clone();
    let (one, two) = (git_repo(), git_repo());
    ok(start(&one));
    assert!(s.seen("DELETE /auth/cli/token").is_empty());

    ok(start(&two));
    assert_eq!(stored(), FAKE_LOGIN_TOKEN);
    assert!(repo_names(&d, home.path(), two.path()).contains(&name_of(&two)));
    let given_back = s.seen("DELETE /auth/cli/token");
    assert_eq!(given_back, ["DELETE /auth/cli/token Bearer second-key "]);

    // one that is refused makes room for the new one
    let file = home.path().join("av/credentials.json");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace(FAKE_LOGIN_TOKEN, "ended-key")).unwrap();
    assert!(!start(&two).status.success(), "the daemon takes one key");
    assert_eq!(stored(), "third-key");
    assert_eq!(s.seen("DELETE /auth/cli/token").len(), 1);
}

#[test]
fn a_login_with_a_name_waits_for_a_sleeping_workspace() {
    let d = start_daemon_with(Some(FAKE_LOGIN_TOKEN));
    let (home, repo) = (TempDir::new().unwrap(), git_repo());
    signed_in(&d, home.path(), repo.path());
    ok(av_signed(
        home.path(),
        repo.path(),
        &[],
        &["send", "--name", "shop"],
    ));

    let port: u16 = d.url.rsplit_once(':').unwrap().1.parse().unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.2:0").unwrap();
    let workspace = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        // the first two get no answer
        for conn in listener.incoming().flatten().skip(2) {
            std::thread::spawn(move || https::tunnel(conn, port));
        }
    });
    let s = login_server(vec![granted(&workspace)]);
    let other = TempDir::new().unwrap();
    let args = ["login", &s.url, "--name", "shop", "--no-claude"];
    let said = ok(av_signed(other.path(), repo.path(), &[], &args));
    assert!(
        said.contains("Waiting for your workspace") && said.contains("repo shop already added"),
        "{said}"
    );
}

#[test]
fn a_login_in_a_linked_worktree_connects_the_project_of_its_main_checkout() {
    for host in ["127.0.0.1", "127.0.0.2"] {
        let d = start_daemon_on(host, Some(FAKE_LOGIN_TOKEN));
        let s = setup_server(&d);
        let repo = git_repo();
        let (_dir, wt) = linked_worktree(repo.path());
        let homes = [TempDir::new().unwrap(), TempDir::new().unwrap()];
        if host == "127.0.0.2" {
            signed_in(&d, homes[0].path(), repo.path());
            ok(av_signed(homes[0].path(), repo.path(), &[], &["send"]));
        }
        let args = ["login", &s.url, "--no-claude"];
        let said = ok(av_signed(homes[1].path(), &wt, &[], &args));
        let name = name_of(&repo);
        assert!(said.contains(&format!("repo {name} ")), "{host}: {said}");
        let listed = repo_names(&d, homes[1].path(), &wt);
        assert!(!listed.contains("wt-feature"), "{host}: {listed}");
    }
}

/// The address of `d` as a daemon in Docker is reached: it cannot read this computer's folders.
fn in_docker(d: &Daemon) -> String {
    use std::io::Write as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let daemon = d.url.trim_start_matches("http://").to_owned();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let (Ok(mut conn), daemon) = (conn, daemon.clone()) else {
                continue;
            };
            std::thread::spawn(move || {
                let got = read_request(&mut conn);
                if got.starts_with(b"POST /v1/repos HTTP") {
                    // what 0.0.19 answers
                    let body = r#"{"error":"git_source /home/ana/shop does not exist (or cannot be read) on the daemon's side: the daemon reads the path where it runs, not where `av repo add` runs."}"#;
                    let _ = write!(
                        conn,
                        "HTTP/1.1 400 X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    return;
                }
                let mut there = std::net::TcpStream::connect(daemon).unwrap();
                let line = got.windows(2).position(|w| w == b"\r\n").unwrap();
                there.write_all(&got[..line]).unwrap();
                there.write_all(b"\r\nconnection: close").unwrap();
                there.write_all(&got[line..]).unwrap();
                let _ = std::io::copy(&mut there, &mut conn);
            });
        }
    });
    url
}

#[test]
fn init_beside_a_daemon_in_docker_sends_nothing_unasked_and_names_the_way() {
    let d = start_daemon();
    let url = in_docker(&d);
    let home = TempDir::new().unwrap();
    let env = [("HOME", home.path().to_str().unwrap())];
    let init = ["init", "--no-claude", "--name", "shop"];

    let o = av_env(&url, &d.src, &env, &init);
    assert!(!o.status.success());
    let said = err(&o);
    assert!(said.contains("cannot read this folder"), "{said}");
    assert!(said.contains("`av send --name shop`"), "{said}");
    let listed = ok(av_env(&url, &d.src, &env, &["repo", "list"]));
    assert!(!listed.contains("shop"), "{listed}");

    ok(av_env(&url, &d.src, &env, &["send", "--name", "shop"]));
    let again = ok(av_env(&url, &d.src, &env, &init));
    assert!(again.contains("repo shop already added"), "{again}");
}

/// `script` gives the program a terminal.
#[cfg(target_os = "linux")]
#[test]
fn init_beside_a_daemon_in_docker_asks_and_sends_the_project() {
    let d = start_daemon();
    let url = in_docker(&d);
    let answer = |answer: &str| {
        use std::io::Write as _;
        let home = TempDir::new().unwrap();
        let mut child = Command::new("script")
            .args(["-qec"])
            .arg(format!(
                "{} init --no-claude --name shop",
                env!("CARGO_BIN_EXE_av")
            ))
            .arg("/dev/null")
            .current_dir(&d.src)
            .env("AV_URL", &url)
            .env("AV_HOME", home.path().join("av"))
            .env("HOME", home.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "{answer}").unwrap();
        let o = child.wait_with_output().unwrap();
        (o.status.success(), out(&o))
    };
    let (went, said) = answer("n");
    assert!(!went, "{said}");
    assert!(
        said.contains(
            "Send it 2 files and 1 commit of main, with the whole history and its authors' names"
        ),
        "{said}"
    );
    assert!(said.contains("nothing was sent"), "{said}");
    let (went, said) = answer("y");
    assert!(went, "{said}");
    assert!(
        said.contains("shop sent: 2 files and 1 commit of main"),
        "{said}"
    );
    assert!(said.contains("\nNext: "), "{said}");
}
