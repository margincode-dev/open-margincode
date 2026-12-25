//! What an anchor on a symbol points at when the index has no row for the symbol.

use crate::extract::{extract, is_indexable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchoredCode {
    /// The symbol's first and last line, counted from 1.
    Lines(u32, u32),
    /// The whole file stands for the symbol.
    File,
}

/// What an anchor on `symbol` points at in `path`, which holds `bytes`; `None` when the symbol is
/// gone. In a language the index does not read that is the file. Else it is the symbol's lines when
/// the index does not hold the file yet (`indexed`): what a note is compared with must not change
/// when it does. Else it is the file while that still says the name: the index takes no symbol for
/// a nested function, a component inside `memo(...)`, a lower-case variable, nor from a file that
/// is too large or does not parse.
pub fn anchored_code(
    path: &str,
    symbol: &str,
    bytes: &[u8],
    indexed: bool,
) -> Option<AnchoredCode> {
    if !is_indexable(path) {
        return Some(AnchoredCode::File);
    }
    let in_name = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let name = symbol.rsplit(|c| !in_name(c)).find(|n| !n.is_empty())?;
    let text = String::from_utf8_lossy(bytes);
    if !text.split(|c| !in_name(c)).any(|word| word == name) {
        return None;
    }
    let read = if indexed {
        vec![]
    } else {
        extract(path, bytes).unwrap_or_default()
    };
    Some(match read.iter().find(|s| s.qname == symbol) {
        Some(s) => AnchoredCode::Lines(s.start_line, s.end_line),
        None => AnchoredCode::File,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_the_index_has_no_row_for_is_its_lines_its_file_or_gone() {
        let ts = b"const a = 1;\nexport function add() {\n  return a;\n}\nexport const Cart = memo(add);\n";
        let at = |symbol, indexed| anchored_code("cart.ts", symbol, ts, indexed);
        assert_eq!(at("add", false), Some(AnchoredCode::Lines(2, 4)));
        assert_eq!(at("Cart", false), Some(AnchoredCode::File));
        assert_eq!(at("Cart", true), Some(AnchoredCode::File));
        assert_eq!(at("Car", false), None);
        assert_eq!(at("", false), None);
        let go = anchored_code("cart.go", "Gone", b"package cart\n", false);
        assert_eq!(go, Some(AnchoredCode::File));
    }
}
