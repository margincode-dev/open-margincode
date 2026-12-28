//! Names the definitions around given lines of a source file from its text alone: keywords and
//! indentation, any language, no parser and no index. For saying *which function* two agents both
//! change (`live.rs` in the daemon, the hooks in the CLI, which has no index). It is a guess that
//! is right on formatted code; anything that needs certainty uses `margincode-index`.

use std::ops::RangeInclusive;
use std::sync::LazyLock;

use regex::Regex;

/// Files of prose, where a line may well begin with `class` or `type`.
const PROSE: &[&str] = &[".md", ".mdx", ".txt", ".rst", ".adoc"];

/// What has the shape `word (...) {` and is not a definition.
const NOT_NAMES: &[&str] = &[
    "if",
    "for",
    "foreach",
    "while",
    "switch",
    "match",
    "catch",
    "with",
    "using",
    "lock",
    "synchronized",
    "function",
    "return",
    "elseif",
    "until",
    "unless",
];

/// `fn name`, `class Name`, `func (r *T) Name`, ... behind any modifiers.
static KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)^\s*(?:(?:pub(?:\([^)]*\))?|export|default|declare|async|static|public|private|protected|
            internal|final|abstract|override|virtual|unsafe|extern(?:\s+\x22[^\x22]*\x22)?|const|inline|
            open|sealed|data|partial|suspend)\s+)*
        (?:fn|fun|func|function\*?|def|defp|defmodule|class|struct|enum|trait|interface|mod|module|
            type|object|record|namespace|protocol|extension|macro_rules!)\s+
        (?:\([^)]*\)\s*)?([\w$]+)",
    )
    .expect("a valid pattern")
});
/// Rust's `impl Trait for Name`.
static IMPL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:unsafe\s+)?impl\b(?:<.*?>)?\s+(?:.*\sfor\s+)?&?(?:\w+::)*(\w+)")
        .expect("a valid pattern")
});
/// `const name = (...) =>` and `const name = function`.
static ARROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\s*(?:export\s+)?(?:const|let|var)\s+([\w$]+)[^=]*=\s*(?:async\s+)?(?:function\b|\([^)]*\)[^=]*=>|[\w$]+\s*=>)",
    )
    .expect("a valid pattern")
});
/// `int name(...) {` and a class's `name(...) {`.
static BRACED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:[\w<>\[\],.?*&:~]+\s+)*[*&]?([\w$]+)\s*\([^;{}()]*\)[^;={}()]*\{\s*\}?\s*$")
        .expect("a valid pattern")
});

fn defined(line: &str) -> Option<&str> {
    let name = [&*KEYWORD, &*IMPL, &*ARROW, &*BRACED]
        .iter()
        .find_map(|re| re.captures(line))?
        .get(1)?
        .as_str();
    (!NOT_NAMES.contains(&name)).then_some(name)
}

/// A line that goes on with the definition at its own indentation: `) -> u8 {`, `}`, `end`.
fn continues(line: &str) -> bool {
    line.starts_with([')', ']', '}', '{'])
        || matches!(
            line.split(|c: char| !c.is_alphanumeric()).next(),
            Some("end" | "where")
        )
}

/// The definitions that enclose any of the 1-based `lines` ranges of `path`, in file order, each
/// once, as `name` or `Outer.name`. Lines outside every definition name nothing, and neither do
/// blank lines and lone brackets: a function added below another starts, in a diff, with the
/// other's last bracket.
pub fn around(path: &str, text: &str, lines: &[RangeInclusive<usize>]) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    if lines.is_empty() || PROSE.iter().any(|ext| path.ends_with(ext)) {
        return found;
    }
    let mut open: Vec<(usize, &str)> = vec![];
    for (i, line) in text.lines().enumerate() {
        let body = line.trim_start();
        if body.trim_end().is_empty() {
            continue;
        }
        let indent = line.len() - body.len();
        let name = defined(line);
        let stays = name.is_none() && continues(body);
        while open
            .last()
            .is_some_and(|(at, _)| *at > indent || (*at == indent && !stays))
        {
            open.pop();
        }
        if let Some(name) = name {
            open.push((indent, name));
        }
        if !body.contains(char::is_alphanumeric) || !lines.iter().any(|r| r.contains(&(i + 1))) {
            continue;
        }
        let full = match open.as_slice() {
            [] => continue,
            [(_, only)] => (*only).to_owned(),
            [.., (_, outer), (_, inner)] => format!("{outer}.{inner}"),
        };
        if !found.contains(&full) {
            found.push(full);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<String> {
        text.lines()
            .enumerate()
            .flat_map(|(i, _)| {
                around("a.x", text, &[i + 1..=i + 1])
                    .into_iter()
                    .next()
                    .or(Some("-".to_owned()))
            })
            .collect()
    }

    #[test]
    fn python_methods_and_what_follows_them() {
        let text = "import os\n\nclass Greeter:\n    def greet(self, name):\n        if name:\n            return name\n\n        return 'you'\n\n    async def bye(self):\n        pass\n\nLIMIT = 3\n";
        let (greet, bye) = ("Greeter.greet", "Greeter.bye");
        assert_eq!(
            names(text),
            [
                "-", "-", "Greeter", greet, greet, greet, "-", greet, "-", bye, bye, "-", "-"
            ]
        );
    }

    #[test]
    fn rust_impls_and_what_follows_a_method() {
        let text = "use std::fs;\n\nimpl<'a> Display for Greeter<'a> {\n    pub(crate) async fn greet(&self) -> String {\n        let f = |x| {\n            x\n        };\n        f\n    }\n\n    const A: u8 = 1;\n}\n\npub fn free() {}\n";
        let greet = "Greeter.greet";
        assert_eq!(
            names(text),
            [
                "-", "-", "Greeter", greet, greet, greet, "-", greet, "-", "-", "Greeter", "-",
                "-", "free"
            ]
        );
    }

    #[test]
    fn a_signature_over_several_lines_stays_one_definition() {
        let text = "fn long<T>(\n    a: T,\n) -> u8\nwhere\n    T: Copy,\n{\n    a + b\n}\n";
        assert_eq!(
            names(text),
            ["long", "long", "long", "long", "long", "-", "long", "-"]
        );
        let py = "def long(\n    a,\n):\n    return a\n";
        assert_eq!(names(py), ["long", "long", "-", "long"]);
    }

    #[test]
    fn other_languages() {
        let go = "func (s *Server) Handle(w http.ResponseWriter) {\n\tw.Write(nil)\n}\n";
        assert_eq!(names(go), ["Handle", "Handle", "-"]);
        let ts = "export class Cart {\n  private total(items: Item[]): number {\n    for (const i of items) {\n    }\n  }\n}\nexport const add = async (a: number) => {\n  return a\n}\nexport default function run() {\n}\n";
        let total = "Cart.total";
        assert_eq!(
            names(ts),
            [
                "Cart", total, total, "-", "-", "-", "add", "add", "-", "run", "-"
            ]
        );
        let java = "public class A {\n    public static void main(String[] args) {\n        if (x) {\n            y();\n";
        assert_eq!(names(java), ["A", "A.main", "A.main", "A.main"]);
        let ruby = "class A\n  def hi\n    puts 1\n  end\nend\n";
        assert_eq!(names(ruby), ["A", "A.hi", "A.hi", "A.hi", "A"]);
        let c = "int sub(int a) {\n    return a;\n}\nstatic const char *name(void) {\n    return n;\n}\n";
        assert_eq!(names(c), ["sub", "sub", "-", "name", "name", "-"]);
        assert_eq!(
            names("deploy() {\n  echo hi\n}\n"),
            ["deploy", "deploy", "-"]
        );
    }

    #[test]
    fn a_call_with_a_function_in_it_is_no_definition() {
        let js = "describe('cart', function () {\n  it('adds', () => {\n    add(1)\n  })\n})\n";
        assert_eq!(names(js), ["-"; 5]);
    }

    #[test]
    fn a_range_names_everything_it_crosses_once() {
        let text = "def a():\n    pass\n\ndef b():\n    pass\n\ndef c():\n    pass\n";
        assert_eq!(around("a.x", text, &[2..=4, 5..=5]), ["a", "b"]);
        assert_eq!(around("a.x", text, &[]), Vec::<String>::new());
        assert_eq!(
            around("a.x", "just words\nhere\n", &[1..=2]),
            Vec::<String>::new()
        );
        let text = "class A:\n    x = 1\n    def m(self):\n        pass\n";
        assert_eq!(around("a.x", text, &[2..=2]), ["A"]);
        assert_eq!(around("a.x", text, &[2..=4]), ["A", "A.m"]);
    }

    #[test]
    fn prose_defines_nothing() {
        assert_eq!(
            around("README.md", "class action\ntype of thing\n", &[1..=2]),
            Vec::<String>::new()
        );
    }
}
