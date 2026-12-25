//! The line that put `av` on `PATH` in a shell's start-up file: `scripts/install.sh` and the npm
//! package (`addToPath` in `npm/lib/install.js`) add it, `av uninstall` takes it out.

use std::path::{Path, PathBuf};

use crate::local::home_dir;

/// What the installers write: an empty line, this one, then the line for `PATH`.
const TITLE: &[u8] = b"# margincode\n";

/// Every file they can have written to, whatever the shell is now.
fn start_files(home: &Path, zdotdir: Option<PathBuf>) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = [
        ".zshrc",
        ".bashrc",
        ".bash_profile",
        ".bash_login",
        ".profile",
    ]
    .map(|f| home.join(f))
    .into();
    files.extend(zdotdir.filter(|z| z != home).map(|z| z.join(".zshrc")));
    files
}

/// `text` without the installers' lines, when it has any.
fn without(text: &[u8]) -> Option<Vec<u8>> {
    let lines: Vec<&[u8]> = text.split_inclusive(|b| *b == b'\n').collect();
    let mut kept: Vec<&[u8]> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let next = lines.get(i + 1).map_or(&b""[..], |l| l.trim_ascii_end());
        if lines[i] == TITLE && next.starts_with(b"export PATH=\"") && next.ends_with(b":$PATH\"") {
            if kept.last() == Some(&&b"\n"[..]) {
                kept.pop();
            }
            i += 2;
        } else {
            kept.push(lines[i]);
            i += 1;
        }
    }
    (kept.len() < lines.len()).then(|| kept.concat())
}

/// `av uninstall`'s part.
pub fn remove(dry_run: bool) {
    let Some(home) = home_dir() else { return };
    let zdotdir = std::env::var_os("ZDOTDIR").map(PathBuf::from);
    for file in start_files(&home, zdotdir) {
        let Some(kept) = std::fs::read(&file).ok().and_then(|t| without(&t)) else {
            continue;
        };
        if dry_run {
            println!("would take av's PATH line out of {}", file.display());
        } else if let Err(e) = std::fs::write(&file, kept) {
            eprintln!(
                "av: cannot take av's PATH line out of {}: {e}",
                file.display()
            );
        } else {
            println!("took av's PATH line out of {}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_an_installer_wrote_goes() {
        let ours = "\n# margincode\nexport PATH=\"/home/u/.local/bin:$PATH\"\n";
        let own = "alias ll='ls -l'\nexport PATH=\"/opt/x:$PATH\"\n";
        let out = |t: &str| without(t.as_bytes()).map(|b| String::from_utf8(b).unwrap());
        assert_eq!(out(&format!("{own}{ours}")).unwrap(), own);
        assert_eq!(
            out(&format!("{own}{ours}{own}")).unwrap(),
            format!("{own}{own}")
        );
        assert_eq!(out(ours).unwrap(), "");
        for left in [own, "", "# margincode\n", "# margincode\nalias av=x\n"] {
            assert_eq!(out(left), None, "{left:?}");
        }
        let mut odd = b"\xff\n".to_vec();
        odd.extend(ours.as_bytes());
        assert_eq!(without(&odd).unwrap(), b"\xff\n");
    }

    #[test]
    fn zsh_with_a_folder_of_its_own_is_looked_at_too() {
        let files = start_files(Path::new("/h"), Some("/h/z".into()));
        for f in ["/h/.bashrc", "/h/.zshrc", "/h/z/.zshrc", "/h/.profile"] {
            assert!(files.contains(&f.into()), "{f}");
        }
    }
}
