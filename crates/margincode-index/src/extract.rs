//! tree-sitter symbol extraction for Python, TypeScript/TSX, JavaScript/JSX and Rust.

use std::collections::BTreeSet;

use margincode_core::{AvError, Result};
use serde::{Deserialize, Serialize};
use tree_sitter::{Language, Node, Parser};

pub const MAX_FILE_BYTES: usize = 1024 * 1024;
/// Files where more than this share of bytes sits inside syntax errors are skipped.
const MAX_ERROR_SHARE: f64 = 0.30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Type,
    /// Module-level `UPPER_CASE` (Python/TS/JS) or `const`/`static` (Rust), so users link to its module.
    Constant,
}

impl SymbolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Method => "method",
            Self::Type => "type",
            Self::Constant => "constant",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub path: String,
    /// `Class.method`, `Type.fn`, or just the name for free functions/types.
    pub qname: String,
    pub kind: SymbolKind,
    pub signature: String,
    pub start_line: u32,
    pub end_line: u32,
    /// Distinct identifiers used inside the symbol (own name excluded).
    pub refs: Vec<String>,
}

#[derive(Clone, Copy)]
enum Lang {
    Python,
    TypeScript,
    Tsx,
    JavaScript,
    Rust,
}

impl Lang {
    fn for_path(path: &str) -> Option<Lang> {
        match path.rsplit_once('.')?.1 {
            "js" | "jsx" | "mjs" | "cjs" if is_js_output(path) => None,
            "py" => Some(Lang::Python),
            "ts" => Some(Lang::TypeScript),
            "tsx" => Some(Lang::Tsx),
            "js" | "jsx" | "mjs" | "cjs" => Some(Lang::JavaScript),
            "rs" => Some(Lang::Rust),
            _ => None,
        }
    }

    fn language(self) -> Language {
        match self {
            Lang::Python => tree_sitter_python::LANGUAGE.into(),
            Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            // the TSX grammar reads JavaScript, JSX and Flow types too (tree-sitter-typescript's README)
            Lang::Tsx | Lang::JavaScript => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        }
    }

    fn ref_kinds(self) -> &'static [&'static str] {
        match self {
            Lang::Python => &["identifier"],
            Lang::TypeScript | Lang::Tsx | Lang::JavaScript => {
                &["identifier", "property_identifier", "type_identifier"]
            }
            Lang::Rust => &["identifier", "type_identifier", "field_identifier"],
        }
    }
}

/// Where build tools put the JavaScript they write. `build` and `out` are not here: projects keep
/// scripts written by hand there, and `is_written_by_a_tool` finds the minified files.
const JS_OUTPUT_DIRS: [&str; 3] = ["dist", ".next", "coverage"];

fn is_js_output(path: &str) -> bool {
    path.ends_with(".min.js") || path.split('/').any(|dir| JS_OUTPUT_DIRS.contains(&dir))
}

/// Whether JavaScript is minified or marked as generated: its one-letter names would link to
/// everything. An icon or a small file with one long line is not.
fn is_written_by_a_tool(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1_000)]).to_lowercase();
    if head.contains("@generated") || head.contains("do not edit") {
        return true;
    }
    let lines = bytes.split(|b| *b == b'\n');
    let in_long_lines: usize = lines.clone().map(<[u8]>::len).filter(|l| *l > 5_000).sum();
    bytes.len() > 5_000 && (bytes.len() / lines.count() > 300 || in_long_lines > bytes.len() / 2)
}

/// Whether the index has a parser for `path`'s language. A symbol named in any other file cannot
/// be resolved, so an anchor on it stands for the whole file.
pub fn is_indexable(path: &str) -> bool {
    Lang::for_path(path).is_some()
}

/// How deep symbols are looked for in nested classes, impls and modules. People's code nests a few.
const MAX_NESTING: usize = 64;

/// Extracts symbols from one file. Unknown extensions, binary / non-UTF8 files, files over
/// `MAX_FILE_BYTES` and files that are mostly syntax errors yield `Ok(vec![])`, never an error.
pub fn extract(path: &str, bytes: &[u8]) -> Result<Vec<Symbol>> {
    let Some(lang) = Lang::for_path(path) else {
        return Ok(vec![]);
    };
    if bytes.len() > MAX_FILE_BYTES || bytes.contains(&0) || std::str::from_utf8(bytes).is_err() {
        return Ok(vec![]);
    }
    if matches!(lang, Lang::JavaScript) && is_written_by_a_tool(bytes) {
        return Ok(vec![]);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&lang.language())
        .map_err(|e| AvError::Index(e.to_string()))?;
    let Some(tree) = parser.parse(bytes, None) else {
        return Ok(vec![]);
    };
    let root = tree.root_node();
    if error_bytes(root) as f64 > bytes.len() as f64 * MAX_ERROR_SHARE {
        return Ok(vec![]);
    }
    let mut w = Walker {
        src: bytes,
        path,
        lang,
        depth: 0,
        out: vec![],
    };
    match lang {
        Lang::Python => w.py_block(root, "", false),
        Lang::TypeScript | Lang::Tsx | Lang::JavaScript => w.ts_block(root, ""),
        Lang::Rust => w.rs_block(root, ""),
    }
    Ok(w.out)
}

/// Bytes covered by outermost ERROR / MISSING nodes. A list of what is left, as in `collect_refs`.
fn error_bytes(root: Node) -> usize {
    let (mut bytes, mut left) = (0, vec![root]);
    while let Some(node) = left.pop() {
        if node.is_error() || node.is_missing() {
            bytes += node.end_byte() - node.start_byte();
        } else if node.has_error() {
            let mut cursor = node.walk();
            left.extend(node.children(&mut cursor));
        }
    }
    bytes
}

struct Walker<'a> {
    src: &'a [u8],
    path: &'a str,
    lang: Lang,
    /// How many classes, impls and modules the walk is in.
    depth: usize,
    out: Vec<Symbol>,
}

impl<'a> Walker<'a> {
    fn text(&self, n: Node) -> &'a str {
        std::str::from_utf8(&self.src[n.start_byte()..n.end_byte()]).unwrap_or("")
    }

    fn name_of(&self, n: Node) -> Option<&'a str> {
        n.child_by_field_name("name").map(|c| self.text(c))
    }

    fn qualify(prefix: &str, name: &str) -> String {
        if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}.{name}")
        }
    }

    /// `header_end`: byte where the signature stops. `refs_end`: refs are collected before this byte.
    fn push(
        &mut self,
        node: Node,
        qname: String,
        kind: SymbolKind,
        header_end: usize,
        refs_end: usize,
    ) {
        let own = qname.rsplit('.').next().unwrap_or(&qname).to_owned();
        let header =
            std::str::from_utf8(&self.src[node.start_byte()..header_end.max(node.start_byte())])
                .unwrap_or("");
        let signature = header
            .trim()
            .trim_end_matches(';')
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let mut refs = BTreeSet::new();
        self.collect_refs(node, refs_end, &mut refs);
        refs.remove(&own);
        self.out.push(Symbol {
            path: self.path.to_owned(),
            qname,
            kind,
            signature,
            start_line: node.start_position().row as u32 + 1,
            end_line: node.end_position().row as u32 + 1,
            refs: refs.into_iter().collect(),
        });
    }

    /// Not recursive: a sum of 5,000 terms is a tree 5,000 deep, and a thread that runs out of
    /// stack ends the whole process.
    fn collect_refs(&self, root: Node, until: usize, out: &mut BTreeSet<String>) {
        let mut left = vec![root];
        while let Some(node) = left.pop() {
            if node.start_byte() >= until {
                continue;
            }
            if self.lang.ref_kinds().contains(&node.kind()) {
                out.insert(self.text(node).to_owned());
            }
            let mut cursor = node.walk();
            left.extend(node.children(&mut cursor));
        }
    }

    fn body_start(node: Node) -> usize {
        node.child_by_field_name("body")
            .map(|b| b.start_byte())
            .unwrap_or_else(|| node.end_byte())
    }

    fn push_callable(&mut self, node: Node, prefix: &str, kind: SymbolKind) {
        if let Some(name) = self.name_of(node) {
            let q = Self::qualify(prefix, name);
            self.push(node, q, kind, Self::body_start(node), node.end_byte());
        }
    }

    /// A type whose members are separate symbols: refs cover only its header.
    fn push_container(&mut self, node: Node, prefix: &str) -> Option<String> {
        let name = self.name_of(node)?;
        let q = Self::qualify(prefix, name);
        let header = Self::body_start(node);
        self.push(node, q.clone(), SymbolKind::Type, header, header);
        Some(q)
    }

    /// A constant: its signature is its first line (a table can run for pages), refs cover it all.
    fn push_constant(&mut self, node: Node, prefix: &str, name: &str) {
        let start = node.start_byte();
        let first_line_end = self.src[start..node.end_byte()]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(node.end_byte(), |i| start + i);
        let q = Self::qualify(prefix, name);
        self.push(
            node,
            q,
            SymbolKind::Constant,
            first_line_end,
            node.end_byte(),
        );
    }

    /// A type with no member symbols: refs cover the whole node.
    fn push_leaf_type(&mut self, node: Node, prefix: &str) {
        if let Some(name) = self.name_of(node) {
            let q = Self::qualify(prefix, name);
            self.push(
                node,
                q,
                SymbolKind::Type,
                Self::body_start(node),
                node.end_byte(),
            );
        }
    }

    /// The members of a class, impl or module, found by `walk`; none below `MAX_NESTING`.
    fn nested(&mut self, walk: impl FnOnce(&mut Self)) {
        if self.depth < MAX_NESTING {
            self.depth += 1;
            walk(self);
            self.depth -= 1;
        }
    }

    fn py_block(&mut self, parent: Node, prefix: &str, in_class: bool) {
        let mut cursor = parent.walk();
        let children: Vec<Node> = parent.named_children(&mut cursor).collect();
        for child in children {
            let node = if child.kind() == "decorated_definition" {
                match child.child_by_field_name("definition") {
                    Some(def) => def,
                    None => continue,
                }
            } else {
                child
            };
            self.py_one(node, prefix, in_class);
        }
    }

    fn py_one(&mut self, node: Node, prefix: &str, in_class: bool) {
        match node.kind() {
            "function_definition" => {
                let kind = if in_class {
                    SymbolKind::Method
                } else {
                    SymbolKind::Function
                };
                self.push_callable(node, prefix, kind);
            }
            "expression_statement" if prefix.is_empty() && !in_class => {
                let Some(assign) = node.named_child(0).filter(|a| a.kind() == "assignment") else {
                    return;
                };
                let Some(left) = assign.child_by_field_name("left") else {
                    return;
                };
                if left.kind() == "identifier" && is_constant_name(self.text(left)) {
                    let name = self.text(left);
                    self.push_constant(node, prefix, name);
                }
            }
            "class_definition" => {
                if let Some(q) = self.push_container(node, prefix)
                    && let Some(body) = node.child_by_field_name("body")
                {
                    self.nested(|w| w.py_block(body, &q, true));
                }
            }
            _ => {}
        }
    }

    fn ts_block(&mut self, parent: Node, prefix: &str) {
        let mut cursor = parent.walk();
        let children: Vec<Node> = parent.named_children(&mut cursor).collect();
        for child in children {
            match child.kind() {
                "export_statement" => self.nested(|w| w.ts_block(child, prefix)),
                "function_declaration" | "generator_function_declaration" => {
                    self.push_callable(child, prefix, SymbolKind::Function)
                }
                "class_declaration" | "abstract_class_declaration" => {
                    if let Some(q) = self.push_container(child, prefix)
                        && let Some(body) = child.child_by_field_name("body")
                    {
                        let mut c = body.walk();
                        let members: Vec<Node> = body.named_children(&mut c).collect();
                        for m in members
                            .into_iter()
                            .filter(|m| m.kind() == "method_definition")
                        {
                            self.push_callable(m, &q, SymbolKind::Method);
                        }
                    }
                }
                "interface_declaration" | "type_alias_declaration" | "enum_declaration" => {
                    self.push_leaf_type(child, prefix)
                }
                "lexical_declaration" | "variable_declaration" => {
                    let mut c = child.walk();
                    let decls: Vec<Node> = child.named_children(&mut c).collect();
                    for d in decls
                        .into_iter()
                        .filter(|d| d.kind() == "variable_declarator")
                    {
                        let Some(value) = d.child_by_field_name("value") else {
                            continue;
                        };
                        if !matches!(
                            value.kind(),
                            "arrow_function" | "function_expression" | "function"
                        ) {
                            let is_const = child.child(0).is_some_and(|k| k.kind() == "const");
                            if let Some(name) = self.name_of(d)
                                && is_const
                                && is_constant_name(name)
                            {
                                self.push_constant(child, prefix, name);
                            }
                            continue;
                        }
                        if let Some(name) = self.name_of(d) {
                            let q = Self::qualify(prefix, name);
                            self.push(
                                child,
                                q,
                                SymbolKind::Function,
                                Self::body_start(value),
                                child.end_byte(),
                            );
                        }
                    }
                }
                "expression_statement" if matches!(self.lang, Lang::JavaScript) => {
                    self.js_assignment(child)
                }
                _ => {}
            }
        }
    }

    /// A function given to a name of a module or an object, as CommonJS code writes it:
    /// `exports.load = ...` is `load`, `Cart.prototype.add = ...` is `Cart.add`, `app.use = ...` is
    /// `app.use`.
    fn js_assignment(&mut self, statement: Node) {
        let Some(assign) = statement
            .named_child(0)
            .filter(|a| a.kind() == "assignment_expression")
        else {
            return;
        };
        let (Some(left), Some(value)) = (
            assign.child_by_field_name("left"),
            assign.child_by_field_name("right"),
        ) else {
            return;
        };
        if left.kind() != "member_expression"
            || !matches!(value.kind(), "arrow_function" | "function_expression")
        {
            return;
        }
        let name = self.text(left).replace(".prototype.", ".");
        let name = name.strip_prefix("module.").unwrap_or(&name);
        let name = name.strip_prefix("exports.").unwrap_or(name);
        let plain = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
        if name == "exports" || !name.chars().all(plain) {
            return;
        }
        let kind = if name.contains('.') {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        };
        let header = Self::body_start(value);
        self.push(
            statement,
            name.to_owned(),
            kind,
            header,
            statement.end_byte(),
        );
    }

    fn rs_block(&mut self, parent: Node, prefix: &str) {
        let mut cursor = parent.walk();
        let children: Vec<Node> = parent.named_children(&mut cursor).collect();
        for child in children {
            match child.kind() {
                "function_item" => {
                    let kind = if prefix.is_empty() {
                        SymbolKind::Function
                    } else {
                        SymbolKind::Method
                    };
                    self.push_callable(child, prefix, kind);
                }
                "function_signature_item" => self.push_callable(child, prefix, SymbolKind::Method),
                "const_item" | "static_item" => {
                    if let Some(name) = self.name_of(child) {
                        self.push_constant(child, prefix, name);
                    }
                }
                "struct_item" | "enum_item" | "union_item" | "type_item" => {
                    self.push_leaf_type(child, prefix)
                }
                "trait_item" => {
                    if let Some(q) = self.push_container(child, prefix)
                        && let Some(body) = child.child_by_field_name("body")
                    {
                        self.nested(|w| w.rs_block(body, &q));
                    }
                }
                "impl_item" => {
                    let Some(ty) = child.child_by_field_name("type") else {
                        continue;
                    };
                    let name = self.rs_type_name(ty).to_owned();
                    if let Some(body) = child.child_by_field_name("body") {
                        self.nested(|w| w.rs_block(body, &name));
                    }
                }
                "mod_item" => {
                    if let Some(body) = child.child_by_field_name("body") {
                        self.nested(|w| w.rs_block(body, prefix));
                    }
                }
                _ => {}
            }
        }
    }

    fn rs_type_name(&self, mut node: Node<'a>) -> &'a str {
        loop {
            let next = match node.kind() {
                "generic_type" | "reference_type" => node.child_by_field_name("type"),
                "scoped_type_identifier" => node.child_by_field_name("name"),
                _ => None,
            };
            match next {
                Some(n) => node = n,
                None => return self.text(node),
            }
        }
    }
}

/// `BULK_QTY`, `MAX_2`: the naming convention that marks a module-level value as a constant in
/// Python, TypeScript and JavaScript (where any variable may be reassigned).
fn is_constant_name(name: &str) -> bool {
    name.len() >= 2
        && name.chars().any(|c| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
