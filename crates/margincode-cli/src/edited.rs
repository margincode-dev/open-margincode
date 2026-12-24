//! Which functions an agent's edit changed, from the call its host's hook reports and the file as
//! the edit left it: what a session without a task tells the daemon (`POST
//! /v1/repos/{name}/edits`), by name, never the text.

use std::ops::RangeInclusive;
use std::path::Path;

use margincode_core::definitions;
use serde_json::Value;

/// The functions the tool call `input` changed in `file`, whose path is `path` and whose content
/// is `text`. Empty when the call does not say where in the file it wrote.
pub fn functions(input: &Value, file: &Path, path: &str, text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let call = &input["tool_input"];
    let lines: Vec<_> = if call["content"].is_string() {
        vec![1..=text.lines().count()]
    } else if input["tool_name"] == "apply_patch" {
        let added = added_by_patch(call["command"].as_str().unwrap_or_default(), input, file);
        added
            .iter()
            .flat_map(|run| places(&text, "", run, false))
            .collect()
    } else {
        let one = std::slice::from_ref(call);
        call["edits"]
            .as_array()
            .map_or(one, Vec::as_slice)
            .iter()
            .flat_map(|e| {
                let field = |k: &str| e[k].as_str().unwrap_or_default().replace("\r\n", "\n");
                let all = e["replace_all"] == true;
                places(&text, &field("old_string"), &field("new_string"), all)
            })
            .collect()
    };
    definitions::around(path, &text, &lines)
}

/// The lines of `text` where `new` took the place of `old`, without the lines both begin or end
/// with. None when `new` is not in `text`, or is there more than once and not `all` were meant.
fn places(text: &str, old: &str, new: &str, all: bool) -> Vec<RangeInclusive<usize>> {
    if new.trim().is_empty() {
        return vec![];
    }
    let at: Vec<usize> = text.match_indices(new).map(|(i, _)| i).collect();
    if at.len() > 1 && !all {
        return vec![];
    }
    let (before, after): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same =
        |pairs: &mut dyn Iterator<Item = (&&str, &&str)>| pairs.take_while(|(a, b)| a == b).count();
    let head = same(&mut before.iter().zip(&after));
    let tail = same(&mut before.iter().rev().zip(after.iter().rev()))
        .min(before.len().min(after.len()) - head);
    at.into_iter()
        .map(|i| {
            let first = text[..i].matches('\n').count() + 1;
            // where lines only went away: the line before them
            let from = (first + head).min(first + after.len() - tail - 1).max(1);
            from..=(first + after.len() - tail - 1).max(from)
        })
        .collect()
}

/// The runs of lines a Codex patch adds to `file`.
fn added_by_patch(patch: &str, input: &Value, file: &Path) -> Vec<String> {
    let cwd = Path::new(input["cwd"].as_str().unwrap_or_default());
    let mut runs: Vec<String> = vec![];
    let (mut ours, mut open) = (false, false);
    for line in patch.lines() {
        if let Some(header) = line.strip_prefix("*** ") {
            if let Some((_, path)) = header.split_once(" File: ") {
                ours = cwd.join(path.trim()) == file;
            }
            open = false;
        } else if let Some(added) = line.strip_prefix('+').filter(|_| ours) {
            match runs.last_mut().filter(|_| open) {
                Some(run) => {
                    run.push('\n');
                    run.push_str(added);
                }
                None => runs.push(added.to_owned()),
            }
            open = true;
        } else {
            open = false;
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = "class Greeter:\n    def hello(self, name):\n        return 'Dear ' + name\n\n    def bye(self):\n        return 'bye'\n\ndef free():\n    return 'bye'\n";

    fn of(tool: &str, tool_input: Value) -> Vec<String> {
        let input = json!({"tool_name": tool, "tool_input": tool_input, "cwd": "/w"});
        functions(
            &input,
            Path::new("/w/app/greeter.py"),
            "app/greeter.py",
            TEXT,
        )
    }

    #[test]
    fn an_edit_names_the_function_it_wrote_in_not_the_context_it_quoted() {
        assert_eq!(
            of(
                "Edit",
                json!({"old_string": "return name", "new_string": "return 'Dear ' + name"})
            ),
            ["Greeter.hello"]
        );
        // `hello` is quoted only to place the edit
        assert_eq!(
            of(
                "Edit",
                json!({"old_string": "return 'Dear ' + name\n\n    def bye(self):\n        return 'x'\n",
                       "new_string": "return 'Dear ' + name\n\n    def bye(self):\n        return 'bye'\n"})
            ),
            ["Greeter.bye"]
        );
    }

    #[test]
    fn a_deletion_inside_quoted_lines_names_where_it_was() {
        assert_eq!(
            of(
                "Edit",
                json!({"old_string": "    def bye(self):\n        x = 1\n        return 'bye'\n\ndef free",
                       "new_string": "    def bye(self):\n        return 'bye'\n\ndef free"})
            ),
            ["Greeter.bye"]
        );
    }

    #[test]
    fn text_that_is_there_twice_names_nothing_unless_every_place_was_replaced() {
        let edit = |all: bool| json!({"old_string": "'x'", "new_string": "return 'bye'", "replace_all": all});
        assert_eq!(of("Edit", edit(false)), Vec::<String>::new());
        assert_eq!(of("Edit", edit(true)), ["Greeter.bye", "free"]);
        assert_eq!(
            of("Edit", json!({"old_string": "gone", "new_string": ""})),
            Vec::<String>::new()
        );
    }

    #[test]
    fn many_edits_and_a_whole_file() {
        assert_eq!(
            of(
                "MultiEdit",
                json!({"edits": [{"old_string": "a", "new_string": "'Dear '"},
                                 {"old_string": "b", "new_string": "def free():"}]})
            ),
            ["Greeter.hello", "free"]
        );
        assert_eq!(
            of("Write", json!({"content": TEXT})),
            ["Greeter", "Greeter.hello", "Greeter.bye", "free"]
        );
    }

    #[test]
    fn a_codex_patch_names_what_it_added_to_this_file() {
        let patch = "*** Begin Patch\n*** Update File: other.py\n@@\n+def free():\n*** Update File: app/greeter.py\n@@ class Greeter:\n     def hello(self, name):\n-        return name\n+        return 'Dear ' + name\n*** End Patch\n";
        assert_eq!(
            of("apply_patch", json!({"command": patch})),
            ["Greeter.hello"]
        );
    }

    #[test]
    fn windows_line_ends_do_not_hide_the_place() {
        let input = json!({"tool_input": {"old_string": "x", "new_string": "    def bye(self):\n        return 'bye'"}});
        let text = TEXT.replace('\n', "\r\n");
        assert_eq!(
            functions(
                &input,
                Path::new("/w/app/greeter.py"),
                "app/greeter.py",
                &text
            ),
            ["Greeter.bye"]
        );
    }
}
