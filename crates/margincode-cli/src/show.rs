//! What an agent on a person's own computer leaves to show for its work: pictures and texts in
//! [`DIR`]. `av submit` sends them to a server that shows them to people, which also tells the
//! agent so when its task is checked out.
//!
//! It is the person's computer, so: only what lies in that directory of that task is sent, `av`
//! itself takes no picture and looks nowhere else; the server is asked first, and one that shows
//! nothing is sent nothing; what went where is printed; `AV_SHOW=off` ends it. A checkout holds
//! what its repository holds, so no link there is followed, and what looks like a key is blanked
//! in a text before it leaves.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use margincode_core::secretscan;

use crate::client::Client;
use crate::taskfile;

/// From the top of the checkout. No checkpoint takes `/target/`
/// (`margincode_core::taskfile::AGENT_IGNORES`).
const DIR: [&str; 2] = ["target", "av-show"];
const MAX_FILES: usize = 4;
const MAX_PICTURE_BYTES: u64 = 2 << 20;
const MAX_TEXT_BYTES: u64 = 16 << 10;

fn on() -> bool {
    let set = std::env::var("AV_SHOW").unwrap_or_default();
    !["off", "0", "false", "no"].contains(&set.trim().to_ascii_lowercase().as_str())
}

/// What a server that shows files tells the agent about them; nothing with `AV_SHOW=off`.
pub fn invitation(client: &Client, task: &str) -> Option<String> {
    if !on() {
        return None;
    }
    let r = client.get(&format!("/v1/tasks/{task}/show"), &[]).ok()?;
    r["say"].as_str().map(str::to_owned)
}

/// Prints the server's invitation, if it has one.
pub fn invite(client: &Client, task: &str) {
    if let Some(say) = invitation(client, task) {
        println!("\n{say}");
    }
}

/// Sends the first files there by name, says so, and returns them. What is left out is said and
/// stops nothing.
pub fn send(client: &Client, task: &str, generation: Option<i64>, cwd: &Path) -> Vec<PathBuf> {
    let mut sent = Vec::new();
    let Some((root, _)) = taskfile::find(cwd).filter(|(_, tf)| tf.task == task) else {
        return sent;
    };
    let files = files(&root);
    if files.is_empty() || invitation(client, task).is_none() {
        return sent;
    }
    let server = client.base();
    for path in files {
        if sent.len() == MAX_FILES {
            println!("advisory: only the first {MAX_FILES} files of target/av-show are sent");
            break;
        }
        let name = name(&path);
        let body = match read(&path) {
            Ok(body) => body,
            Err(why) => {
                println!("advisory: not sent: {name}: {why}");
                continue;
            }
        };
        let to = format!("/v1/tasks/{task}/show/{}", sent.len());
        match client.post_bytes(&to, &[("name", &name)], &body, generation) {
            Ok(_) => sent.push(path),
            Err(why) => println!("advisory: {server} did not take {name}: {why}"),
        }
    }
    if !sent.is_empty() {
        let names: Vec<String> = sent.iter().map(|p| self::name(p)).collect();
        println!(
            "sent to {server} for people to see with this work: {} (AV_SHOW=off sends none)",
            names.join(", ")
        );
    }
    sent
}

/// Removes the files `send` returned, so that work handed in later does not show them again.
pub fn done(sent: &[PathBuf]) {
    for path in sent {
        let _ = fs::remove_file(path);
    }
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
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        // PNG, JPEG
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") && !bytes.starts_with(b"\xff\xd8\xff") {
            return Err("not a PNG or a JPEG".into());
        }
        return Ok(bytes);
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
