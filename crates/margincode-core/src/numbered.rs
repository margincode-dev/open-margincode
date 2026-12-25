//! Folders whose files count up, one file for each number: migrations, decision records, specs.
//! Two agents that each take the next number add two files git merges without a conflict, and what
//! reads the numbers breaks later. Told from the names alone: a folder that does not clearly give
//! each number out once (dates, versions, variants of one name) is none of these.

use std::collections::{BTreeMap, BTreeSet};

/// So many digits are a timestamp, which leaves gaps on purpose.
const TIMESTAMP: usize = 12;

/// A new file with the number of another one.
#[derive(Debug, PartialEq)]
pub struct Taken {
    /// Up to the numbered name, which can be a folder's.
    pub ours: String,
    pub theirs: String,
    /// Who else takes it, as an index in `others`; `None` when it is on main.
    pub by: Option<usize>,
    /// The first number after everybody's, written as this one; `None` for a timestamp.
    pub free: Option<String>,
}

#[derive(Clone, Copy)]
struct Entry<'a> {
    digits: &'a str,
    path: &'a str,
}

/// By number, then by the name behind it.
type Numbers<'a> = BTreeMap<u64, BTreeMap<&'a str, Entry<'a>>>;

/// `V42__add_users.up.sql` is `("V", "42", "add_users")`.
fn parts(file: &str) -> Option<(&str, &str, &str)> {
    let at = file.find(|c: char| c.is_ascii_digit())?;
    let (prefix, rest) = file.split_at(at);
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .filter(|end| *end <= 18)?;
    let (digits, rest) = rest.split_at(end);
    let name = rest
        .strip_prefix(['_', '-'])?
        .trim_start_matches(['_', '-']);
    let name = name.split('.').next()?;
    name.contains(char::is_alphabetic)
        .then_some((prefix, digits, name))
}

/// Whether the file, or a folder it is in, has a number and a name.
pub fn is_numbered(path: &str) -> bool {
    path.split('/').any(|part| parts(part).is_some())
}

/// The numbered names in `paths`, by their folder and what stands before the number.
fn places<'a>(
    paths: impl IntoIterator<Item = &'a String>,
) -> BTreeMap<(&'a str, &'a str), Numbers<'a>> {
    let mut places: BTreeMap<_, Numbers> = BTreeMap::new();
    for path in paths {
        let mut from = 0;
        for part in path.split('/') {
            let to = from + part.len();
            if let Some((prefix, digits, name)) = parts(part)
                && let Ok(number) = digits.parse()
            {
                let path = &path[..to];
                let place = places.entry((&path[..from], prefix)).or_default();
                let names = place.entry(number).or_default();
                names.insert(name, Entry { digits, path });
            }
            from = to + 1;
        }
    }
    places
}

/// `2026`, `20261224`: two files of one year or day are nobody's mistake.
fn is_date(digits: &str) -> bool {
    match digits.len() {
        4 => digits.starts_with("19") || digits.starts_with("20"),
        n => (8..TIMESTAMP).contains(&n),
    }
}

/// Whether what is `there` gives each number out once and counts up. Fewer than three files show
/// it only when the new number is written to be counted: `001`, or a timestamp.
fn counts_up(there: &Numbers, digits: &str) -> bool {
    if is_date(digits) {
        return false;
    }
    let timestamp = digits.len() >= TIMESTAMP;
    let written_to_count = timestamp || digits.len() >= 3 && digits.starts_with('0');
    let (Some((first, _)), Some((last, _))) = (there.first_key_value(), there.last_key_value())
    else {
        return written_to_count;
    };
    let numbers = there.len();
    let files: usize = there.values().map(BTreeMap::len).sum();
    let names: BTreeSet<_> = there.values().flat_map(BTreeMap::keys).collect();
    files == numbers
        && names.len() * 2 >= files
        && (timestamp || numbers as u64 * 4 >= (last - first + 1) * 3)
        && (written_to_count || numbers >= 3)
}

/// The numbers `ours` takes that main or one of `others` has under another name, the lowest for
/// each of them and folder. `main` is every file there, without those `ours` removes; the rest
/// are the files each one adds or changes.
pub fn taken(main: &[String], ours: &[String], others: &[&[String]]) -> Vec<Taken> {
    let ours = places(ours);
    let main = places(main);
    let others: Vec<_> = others.iter().map(|o| places(*o)).collect();
    let mut found = vec![];
    for (place, numbers) in &ours {
        let nothing = Numbers::new();
        let there = main.get(place).unwrap_or(&nothing);
        let theirs = || others.iter().map(|o| o.get(place).unwrap_or(&nothing));
        let last = std::iter::once(there)
            .chain(theirs())
            .filter_map(|n| n.keys().next_back())
            .max();
        let sides = theirs().enumerate().map(|(i, n)| (Some(i), n));
        for (by, side) in std::iter::once((None, there)).chain(sides) {
            let clash = numbers.iter().find_map(|(number, names)| {
                let on_main = there.get(number);
                let new = |name: &str| !on_main.is_some_and(|m| m.contains_key(name));
                let (_, ours) = names.iter().find(|(name, _)| new(name))?;
                let (_, theirs) = side
                    .get(number)?
                    .iter()
                    .find(|(name, _)| !names.contains_key(*name) && (by.is_none() || new(name)))?;
                Some((ours, theirs))
            });
            let Some((ours, theirs)) = clash.filter(|(o, _)| counts_up(there, o.digits)) else {
                continue;
            };
            let width = ours.digits.len();
            found.push(Taken {
                ours: ours.path.to_owned(),
                theirs: theirs.path.to_owned(),
                by,
                free: last
                    .filter(|_| width < TIMESTAMP)
                    .map(|last| format!("{:0width$}", last + 1)),
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    /// What `theirs` on another task means for `ours`: the two paths and the free number.
    fn other(main: &[&str], ours: &[&str], theirs: &[&str]) -> Option<(String, String, String)> {
        let mut found = taken(&paths(main), &paths(ours), &[&paths(theirs)]);
        assert!(found.len() < 2, "{found:?}");
        let t = found.pop()?;
        assert_eq!(t.by, Some(0));
        Some((t.ours, t.theirs, t.free.unwrap_or_default()))
    }

    fn clash(ours: &str, theirs: &str, free: &str) -> Option<(String, String, String)> {
        Some((ours.into(), theirs.into(), free.into()))
    }

    const MIGRATIONS: [&str; 4] = [
        "db/0001_init.sql",
        "db/0002_users.sql",
        "db/0003_index.sql",
        "src/main.rs",
    ];

    #[test]
    fn two_that_take_the_next_number_clash() {
        assert_eq!(
            other(&MIGRATIONS, &["db/0004_orders.sql"], &["db/0004_teams.sql"]),
            clash("db/0004_orders.sql", "db/0004_teams.sql", "0005")
        );
        assert_eq!(
            other(&MIGRATIONS, &["db/0005_orders.sql"], &["db/0004_teams.sql"]),
            None
        );
        assert_eq!(
            other(
                &MIGRATIONS,
                &["db/0004_orders.sql"],
                &["web/0004_teams.sql"]
            ),
            None,
            "another folder"
        );
        assert_eq!(
            other(&MIGRATIONS, &["db/0002_users.sql"], &["db/0002_users.sql"]),
            None,
            "both change what is there"
        );
        assert_eq!(
            other(
                &MIGRATIONS,
                &["db/0004_orders.sql"],
                &["db/0004_orders.sql"]
            ),
            None,
            "one name: the merge finds it"
        );
    }

    #[test]
    fn what_main_has_is_taken_too() {
        let main = paths(&MIGRATIONS);
        let found = taken(&main, &paths(&["db/0003_orders.sql"]), &[]);
        assert_eq!(
            found,
            [Taken {
                ours: "db/0003_orders.sql".into(),
                theirs: "db/0003_index.sql".into(),
                by: None,
                free: Some("0004".into()),
            }]
        );
        assert!(taken(&main, &paths(&["db/0003_index.sql"]), &[]).is_empty());
    }

    #[test]
    fn the_free_number_comes_after_everybodys_and_leaves_ones_own_in_order() {
        let ours = paths(&["db/0004_orders.sql", "db/0005_order_index.sql"]);
        let teams = paths(&["db/0004_teams.sql"]);
        let plans = paths(&["db/0006_plans.sql", "db/0007_prices.sql"]);
        let found = taken(&paths(&MIGRATIONS), &ours, &[&teams, &plans]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].free.as_deref(), Some("0008"));
        let found = taken(&paths(&MIGRATIONS), &ours, &[&teams]);
        assert_eq!(
            found[0].free.as_deref(),
            Some("0005"),
            "both move up by one"
        );
    }

    #[test]
    fn other_ways_to_count_are_known() {
        for (main, ours, theirs, free) in [
            // both files of one migration are one name
            (
                vec![
                    "m/1_a.up.sql",
                    "m/1_a.down.sql",
                    "m/2_b.up.sql",
                    "m/3_c.up.sql",
                ],
                "m/4_d.up.sql",
                "m/4_e.down.sql",
                "5",
            ),
            (
                vec!["V8__a.sql", "V9__b.sql", "V10__c.sql"],
                "V11__d.sql",
                "V11__e.sql",
                "12",
            ),
            (
                vec!["docs/adr-007-jj.md", "docs/adr-008-postgres.md"],
                "docs/adr-009-axum.md",
                "docs/adr-009-actix.md",
                "010",
            ),
        ] {
            assert_eq!(other(&main, &[ours], &[theirs]), clash(ours, theirs, free));
        }
        // a numbered folder
        assert_eq!(
            other(
                &["specs/001-login/spec.md"],
                &["specs/002-search/spec.md", "specs/002-search/plan.md"],
                &["specs/002-export/spec.md"]
            ),
            clash("specs/002-search", "specs/002-export", "003")
        );
        // a timestamp two agents made up
        assert_eq!(
            other(
                &["m/20261201093011_a.sql"],
                &["m/20261224000000_b.sql"],
                &["m/20261224000000_c.sql"]
            ),
            clash("m/20261224000000_b.sql", "m/20261224000000_c.sql", "")
        );
        // the first files of a folder
        assert_eq!(
            other(&[], &["m/0001_a.sql"], &["m/0001_b.sql"]),
            clash("m/0001_a.sql", "m/0001_b.sql", "0002")
        );
    }

    #[test]
    fn a_folder_that_does_not_give_each_number_once_says_nothing() {
        for (main, ours, theirs) in [
            // dates
            (
                vec!["s/2026-10-29-lean.md", "s/2026-11-06-stemma.md"],
                "s/2026-12-24-live.md",
                "s/2026-12-24-mcp.md",
            ),
            (
                vec!["20261221_a.md", "20261222_b.md", "20261223_c.md"],
                "20261224_d.md",
                "20261224_e.md",
            ),
            (
                vec!["2023-plan.md", "2024-goals.md", "2025-review.md"],
                "2026-budget.md",
                "2026-hiring.md",
            ),
            // a number that names a thing: issues, ports, sizes
            (
                vec!["t/issue-12-a.rs", "t/issue-340-b.rs", "t/issue-977-c.rs"],
                "t/issue-1200-d.rs",
                "t/issue-1200-e.rs",
            ),
            // several files for one step
            (
                vec!["1-a.md", "1-b.md", "2-c.md", "3-d.md"],
                "4-e.md",
                "4-f.md",
            ),
            // variants of one name
            (
                vec!["run-1-log.txt", "run-2-log.txt", "run-3-log.txt"],
                "run-4-log.txt",
                "run-4-trace.txt",
            ),
            // order with room left between
            (
                vec!["10-root.conf", "20-user.conf", "30-net.conf"],
                "40-a.conf",
                "40-b.conf",
            ),
            // versions
            (
                vec!["v1.0.0.md", "v1.1.0.md", "v2.0.0.md"],
                "v3.0.0.md",
                "v3.0.1.md",
            ),
            // too few to tell
            (vec!["1-a.md", "2-b.md"], "3-c.md", "3-d.md"),
            (vec![], "s3_client.rs", "s3_server.rs"),
        ] {
            assert_eq!(other(&main, &[ours], &[theirs]), None, "{main:?}");
        }
    }

    #[test]
    fn odd_names_are_no_numbers() {
        for name in [
            "",
            "a/b.rs",
            "42",
            "0042.sql",
            "utf8.rs",
            "i18n/en.json",
            "123456789012345678901234567890_x.sql",
            "2026-12",
            "é1ü",
        ] {
            assert!(!is_numbered(name), "{name}");
        }
        assert!(is_numbered("db/0042_x.sql"));
        assert!(is_numbered("db/0042_x/up.sql"));
    }
}
