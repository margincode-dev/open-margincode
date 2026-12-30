use margincode_index::{Symbol, SymbolKind, extract};

fn qnames(syms: &[Symbol]) -> Vec<&str> {
    let mut v: Vec<&str> = syms.iter().map(|s| s.qname.as_str()).collect();
    v.sort();
    v
}

fn find<'a>(syms: &'a [Symbol], q: &str) -> &'a Symbol {
    syms.iter()
        .find(|s| s.qname == q)
        .unwrap_or_else(|| panic!("no symbol {q} in {:?}", qnames(syms)))
}

const PY: &str = "\
def format_name(n):
    return n.title()

class Greeter:
    def hello(self, name):
        return format_name(name)

    @staticmethod
    def shout(x):
        return x.upper()

def main():
    print(Greeter().hello(\"x\"))
";

#[test]
fn extracts_python_class_method_and_function() {
    let syms = extract("app/g.py", PY.as_bytes()).unwrap();
    assert_eq!(
        qnames(&syms),
        vec![
            "Greeter",
            "Greeter.hello",
            "Greeter.shout",
            "format_name",
            "main"
        ]
    );
    assert_eq!(find(&syms, "Greeter").kind, SymbolKind::Type);
    assert_eq!(find(&syms, "Greeter.hello").kind, SymbolKind::Method);
    assert_eq!(find(&syms, "main").kind, SymbolKind::Function);
    let hello = find(&syms, "Greeter.hello");
    assert_eq!(hello.signature, "def hello(self, name):");
    assert_eq!((hello.start_line, hello.end_line), (5, 6));
    assert_eq!(hello.path, "app/g.py");
    assert!(hello.refs.contains(&"format_name".to_string()));
    assert!(
        !hello.refs.contains(&"hello".to_string()),
        "own name excluded"
    );
    let main = find(&syms, "main");
    assert!(main.refs.contains(&"Greeter".to_string()) && main.refs.contains(&"hello".to_string()));
}

const TS: &str = "\
export interface Shape { area(): number }
export class Circle implements Shape {
  area(): number { return helper(3); }
}
export const sq = (x: number): number => helper(x) * x;
export function helper(n: number): number { return n; }
type Id = string;
enum Color { Red }
";

#[test]
fn extracts_typescript_interface_class_arrow_function() {
    let syms = extract("src/s.ts", TS.as_bytes()).unwrap();
    assert_eq!(
        qnames(&syms),
        vec![
            "Circle",
            "Circle.area",
            "Color",
            "Id",
            "Shape",
            "helper",
            "sq"
        ]
    );
    assert_eq!(find(&syms, "Shape").kind, SymbolKind::Type);
    assert_eq!(find(&syms, "Circle.area").kind, SymbolKind::Method);
    assert_eq!(find(&syms, "sq").kind, SymbolKind::Function);
    assert!(
        find(&syms, "Circle.area")
            .refs
            .contains(&"helper".to_string())
    );
    assert!(find(&syms, "sq").refs.contains(&"helper".to_string()));
    assert!(
        extract("src/c.tsx", b"export const A = () => <div/>;\n")
            .unwrap()
            .iter()
            .any(|s| s.qname == "A")
    );
}

const RS: &str = "\
pub struct Foo { x: i32 }
impl Foo {
    pub fn bar(&self) -> i32 { baz() }
}
fn baz() -> i32 { 1 }
pub trait T { fn t(&self); }
enum E { A }
impl<X> Wrapper<X> { fn w(&self) {} }
";

#[test]
fn extracts_rust_struct_impl_methods_trait() {
    let syms = extract("src/lib.rs", RS.as_bytes()).unwrap();
    assert_eq!(
        qnames(&syms),
        vec!["E", "Foo", "Foo.bar", "T", "T.t", "Wrapper.w", "baz"]
    );
    assert_eq!(find(&syms, "Foo.bar").kind, SymbolKind::Method);
    assert_eq!(find(&syms, "Foo").kind, SymbolKind::Type);
    assert_eq!(find(&syms, "baz").kind, SymbolKind::Function);
    assert!(find(&syms, "Foo.bar").refs.contains(&"baz".to_string()));
    assert_eq!(find(&syms, "baz").signature, "fn baz() -> i32");
}

#[test]
fn unparseable_file_returns_empty_not_error() {
    let junk = ")))))) (((((( ===== class class def def ;;;; }}}} {{{{ 12 @@\n".repeat(20);
    assert!(extract("junk.py", junk.as_bytes()).unwrap().is_empty());
    assert!(extract("junk.rs", junk.as_bytes()).unwrap().is_empty());
    assert!(extract("junk.ts", junk.as_bytes()).unwrap().is_empty());
}

#[test]
fn partially_broken_file_still_yields_good_symbols() {
    let src = format!("{PY}\nx = = = (\n");
    let syms = extract("g.py", src.as_bytes()).unwrap();
    assert!(syms.iter().any(|s| s.qname == "Greeter.hello"));
}

#[test]
fn binary_and_non_utf8_return_empty() {
    assert!(
        extract("x.py", &[0xff, 0xfe, 0x00, 0x01, 0x80])
            .unwrap()
            .is_empty()
    );
    assert!(
        extract("y.py", b"def f():\n    pass\n\0\0\0")
            .unwrap()
            .is_empty(),
        "NUL byte means binary"
    );
}

#[test]
fn file_over_1mb_is_skipped() {
    let mut src = String::from("def top():\n    pass\n");
    while src.len() <= 1024 * 1024 {
        src.push_str("# padding padding padding padding padding padding padding\n");
    }
    assert!(extract("big.py", src.as_bytes()).unwrap().is_empty());
}

#[test]
fn unknown_extension_returns_empty() {
    assert!(extract("README.md", b"# hi\n").unwrap().is_empty());
    assert!(extract("Makefile", b"all:\n").unwrap().is_empty());
}

#[test]
fn extracts_module_constants_so_their_users_link_to_their_module() {
    let py = "\
BULK_QTY = 10
CENT: Decimal = Decimal(\"0.01\")
logger = make_logger()
a, B = 1, 2

class Cart:
    MAX = 3

def f():
    LOCAL = 1
    return BULK_QTY
";
    let syms = extract("shop/pricing.py", py.as_bytes()).unwrap();
    assert_eq!(qnames(&syms), vec!["BULK_QTY", "CENT", "Cart", "f"]);
    let q = find(&syms, "BULK_QTY");
    assert_eq!(q.kind, SymbolKind::Constant);
    assert_eq!(q.signature, "BULK_QTY = 10");
    assert_eq!((q.start_line, q.end_line), (1, 1));
    assert!(find(&syms, "CENT").refs.contains(&"Decimal".to_string()));
    assert!(find(&syms, "f").refs.contains(&"BULK_QTY".to_string()));

    let rs = "\
pub const MAX_FILE_BYTES: usize = 1024 * 1024;
static GREETING: &str = \"hi\";
struct S;
impl S {
    const LIMIT: u32 = 3;
}
";
    let syms = extract("src/lib.rs", rs.as_bytes()).unwrap();
    assert_eq!(
        qnames(&syms),
        vec!["GREETING", "MAX_FILE_BYTES", "S", "S.LIMIT"]
    );
    assert_eq!(find(&syms, "MAX_FILE_BYTES").kind, SymbolKind::Constant);
    assert_eq!(
        find(&syms, "MAX_FILE_BYTES").signature,
        "pub const MAX_FILE_BYTES: usize = 1024 * 1024"
    );
    assert_eq!(find(&syms, "S.LIMIT").kind, SymbolKind::Constant);

    let ts = "\
export const MAX_RETRIES = 5;
const routes = [];
let COUNTER = 0;
export const handler = () => 1;
";
    let syms = extract("src/a.ts", ts.as_bytes()).unwrap();
    assert_eq!(qnames(&syms), vec!["MAX_RETRIES", "handler"]);
    assert_eq!(find(&syms, "MAX_RETRIES").kind, SymbolKind::Constant);
}

#[test]
fn a_long_constant_keeps_only_its_first_line_as_signature() {
    let py = "TABLE = {\n    \"a\": 1,\n    \"b\": 2,\n}\n";
    let syms = extract("t.py", py.as_bytes()).unwrap();
    let t = find(&syms, "TABLE");
    assert_eq!(t.signature, "TABLE = {");
    assert_eq!((t.start_line, t.end_line), (1, 4));
}

const JS: &str = "\
import React from 'react';
export default function App({ items }) { return <Cart items={items} />; }
export const Cart = ({ items }) => <ul>{items.map(line)}</ul>;
class Store extends Base {
  #total = 0;
  add(item) { return price(item); }
}
async function load() {}
const MAX_ITEMS = 5;
let count = 0;
";

const COMMON_JS: &str = "\
'use strict';
const line = require('./line');
exports.price = function (item) { return line(item); };
module.exports.sum = (items) => items.length;
Cart.prototype.add = function add(item) { this.items.push(item); };
app.use = function use(fn) {};
app[method] = function () {};
exports.rates = { us: 1 };
module.exports = function () {};
";

#[test]
fn extracts_javascript_with_jsx_and_commonjs() {
    for path in ["a.js", "a.jsx", "a.mjs", "a.cjs"] {
        let syms = extract(path, JS.as_bytes()).unwrap();
        assert_eq!(
            qnames(&syms),
            vec!["App", "Cart", "MAX_ITEMS", "Store", "Store.add", "load"],
            "{path}"
        );
        assert!(find(&syms, "App").refs.contains(&"Cart".to_string()));
        assert!(find(&syms, "Store.add").refs.contains(&"price".to_string()));
    }
    let syms = extract("lib/cart.js", COMMON_JS.as_bytes()).unwrap();
    assert_eq!(qnames(&syms), vec!["Cart.add", "app.use", "price", "sum"]);
    let price = find(&syms, "price");
    assert_eq!(price.kind, SymbolKind::Function);
    assert_eq!(price.signature, "exports.price = function (item)");
    assert_eq!((price.start_line, price.end_line), (3, 3));
    assert!(price.refs.contains(&"line".to_string()));
    assert_eq!(find(&syms, "Cart.add").kind, SymbolKind::Method);
}

#[test]
fn javascript_written_by_a_tool_is_not_read() {
    let one = "function a(b){return b}";
    let line = "const icon = \"M12 0C5.37 0 0 5.37 0 12c0 5.3 3.4 9.8 8.2 11.4\";\n";
    let minified = one.repeat(400);
    let count = |path: &str, text: &str| extract(path, text.as_bytes()).unwrap().len();
    for path in [
        "web/app.min.js",
        "dist/app.js",
        ".next/a.js",
        "coverage/a.js",
    ] {
        assert_eq!(count(path, one), 0, "{path}");
    }
    // by its look, whatever its name: on one line, split at 500, one long line below short ones
    assert_eq!(count("public/main.4f3a.js", &minified), 0);
    let split = format!("{}\n", one.repeat(21)).repeat(20);
    assert_eq!(count("public/bundle.js", &split), 0);
    let below = format!("{}{minified}", "// a licence\n".repeat(600));
    assert_eq!(count("public/bundle.js", &below), 0);
    assert_eq!(count("api.js", &format!("/** @generated */\n{one}")), 0);
    assert_eq!(count("api.js", &format!("// DO NOT EDIT.\n{one}")), 0);
    // written by hand
    assert_eq!(count("build/webpack.config.js", one), 1);
    assert_eq!(
        count("icon.jsx", &format!("{one}\n// {}", "9".repeat(3_000))),
        1
    );
    assert_eq!(
        count("icons.js", &format!("{one}\n{}", line.repeat(200))),
        1
    );
    assert_eq!(count("dist/app.ts", one), 1);
}

#[test]
fn an_expression_of_many_thousand_terms_is_read_to_its_end() {
    let sum = "first + ".repeat(60_000) + "last";
    for (path, text) in [
        ("a.py", format!("TOTAL = {sum}\n")),
        ("a.ts", format!("export const TOTAL = {sum};\n")),
        ("a.rs", format!("const TOTAL: u64 = {sum};\n")),
        // with a slip in its first term
        ("b.py", format!("TOTAL = (first $ first) + {sum}\n")),
    ] {
        let syms = extract(path, text.as_bytes()).unwrap();
        assert_eq!(syms[0].refs, ["first", "last"], "{path}");
    }
}

#[test]
fn modules_and_classes_nested_thousands_deep_are_read_from_the_top() {
    let mods = format!(
        "fn top() {{}}\n{}{}",
        "mod a {".repeat(30_000),
        "}".repeat(30_000)
    );
    let syms = extract("a.rs", mods.as_bytes()).unwrap();
    assert_eq!(syms[0].qname, "top");

    let classes: String = (0..900)
        .map(|n| format!("{}class A:\n", " ".repeat(n)))
        .collect();
    let syms = extract(
        "a.py",
        format!("{classes}{}pass\n", " ".repeat(900)).as_bytes(),
    )
    .unwrap();
    assert!(syms.len() < 100, "{}", syms.len());
}
