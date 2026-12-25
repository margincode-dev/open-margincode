//! What an agent on a person's own computer leaves to show for its work: pictures and texts in
//! [`DIR`]. `av submit` sends them to a server that shows them to people, which also tells the
//! agent so when its task is checked out. Any other server answers 404, and nothing is said.
//!
//! A checkout holds what its repository holds, so no link there is followed, and what looks like
//! a key is blanked in a text before it leaves.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use margincode_core::secretscan;

use crate::client::{CliError, Client};
use crate::taskfile;

/// From the top of the checkout. No checkpoint takes `/target/`
/// (`margincode_core::taskfile::AGENT_IGNORES`).
const DIR: [&str; 2] = ["target", "av-show"];
const MAX_FILES: usize = 4;
const MAX_PICTURE_BYTES: u64 = 2 << 20;
const MAX_TEXT_BYTES: u64 = 16 << 10;

/// Prints what a server that shows files tells the agent about them.
pub fn invite(client: &Client, task: &str) {
    let r = client.get(&format!("/v1/tasks/{task}/show"), &[]);
    if let Some(say) = r.ok().as_ref().and_then(|r| r["say"].as_str()) {
        println!("\n{say}");
    }
}

/// Sends the first files there by name and returns those the server took. What is left out is
/// said and stops nothing.
pub fn send(client: &Client, task: &str, generation: Option<i64>, cwd: &Path) -> Vec<PathBuf> {
    let mut sent = Vec::new();
    let Some((root, _)) = taskfile::find(cwd).filter(|(_, tf)| tf.task == task) else {
        return sent;
    };
    for path in files(&root) {
        if sent.len() == MAX_FILES {
            println!("advisory: people see the first {MAX_FILES} files of target/av-show");
            break;
        }
        let name = name(&path);
        let to = format!("/v1/tasks/{task}/show/{}", sent.len());
        let taken = read(&path)
            .map_err(CliError::Local)
            .and_then(|body| client.post_bytes(&to, &[("name", &name)], &body, generation));
        match taken {
            Ok(_) => sent.push(path),
            Err(CliError::Api { status: 404, .. }) => break,
            Err(why) => println!("advisory: people do not see {name}: {why}"),
        }
    }
    sent
}

/// Removes the files `send` returned, so that work handed in later does not show them again.
pub fn done(sent: &[PathBuf]) {
    if sent.is_empty() {
        return;
    }
    for path in sent {
        let _ = fs::remove_file(path);
    }
    let names: Vec<String> = sent.iter().map(|p| name(p)).collect();
    println!("people see with your work: {}", names.join(", "));
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut dir = root.to_owned();
    for part in DIR {
        dir.push(part);
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            return Vec::new();
        }
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| !name(p).starts_with('.'))
        .collect();
    files.sort();
    files
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    let ending = path.extension().unwrap_or_default().to_string_lossy();
    let picture = match ending.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" => true,
        "txt" | "log" | "md" => false,
        _ => return Err("neither a picture (.png, .jpg) nor a text (.txt)".into()),
    };
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a file of its own".into());
    }
    if picture {
        if meta.len() > MAX_PICTURE_BYTES {
            return Err("larger than 2 MB".into());
        }
        return fs::read(path).map_err(|e| e.to_string());
    }
    let text = end_of(path, meta.len()).map_err(|e| e.to_string())?;
    if text.trim().is_empty() {
        return Err("empty".into());
    }
    Ok(secretscan::redact(&text).into_owned().into_bytes())
}

/// A text's last whole lines within the limit: what a test run says last is how it went.
fn end_of(path: &Path, len: u64) -> io::Result<String> {
    let start = len.saturating_sub(MAX_TEXT_BYTES);
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(match text.split_once('\n') {
        // the first line may be half a line, and half a key is not known for one
        Some((_, whole)) if start > 0 => whole.to_owned(),
        None if start > 0 => String::new(),
        _ => text.into_owned(),
    })
}
