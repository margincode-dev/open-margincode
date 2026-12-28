use margincode_core::{Anchor, ChangeId, SymbolId};
use margincode_index::{AnchorResolution, CodeIndex, PgIndex, ScopeView};
use margincode_store::PgStore;
use margincode_testutil::TestDb;
use sqlx::PgPool;

async fn setup() -> (TestDb, PgIndex, PgPool) {
    let db = TestDb::new().await;
    let pool = PgStore::connect(&db.url).await.unwrap().pool().clone();
    (db, PgIndex::new(pool.clone()), pool)
}

fn f(path: &str, src: &str) -> (String, Vec<u8>) {
    (path.to_owned(), src.as_bytes().to_vec())
}

async fn sym(idx: &PgIndex, scope: &str, path: &str, qname: &str) -> SymbolId {
    let syms = idx
        .symbols_in(&ScopeView::new("demo", scope), path)
        .await
        .unwrap();
    syms.iter()
        .find(|s| s.symbol.qname == qname)
        .unwrap_or_else(|| panic!("{path}:{qname} not indexed"))
        .id
}

fn sorted(mut v: Vec<(SymbolId, u8)>) -> Vec<(i64, u8)> {
    v.sort_by_key(|(id, h)| (*h, id.0));
    v.into_iter().map(|(id, h)| (id.0, h)).collect()
}

#[tokio::test]
async fn unchanged_content_is_not_reparsed() {
    let (_db, idx, _) = setup().await;
    let files = vec![f("a.py", "def a():\n    pass\n")];
    let first = idx
        .index_paths("demo", "main", files.clone())
        .await
        .unwrap();
    assert_eq!((first.parsed, first.unchanged), (1, 0));
    let second = idx
        .index_paths("demo", "main", files.clone())
        .await
        .unwrap();
    assert_eq!((second.parsed, second.cached, second.unchanged), (0, 0, 1));
    // same bytes in another scope: parse cache hit, no new parse
    let other = idx.index_paths("demo", "task-1", files).await.unwrap();
    assert_eq!((other.parsed, other.cached), (0, 1));
}

#[tokio::test]
async fn neighbors_two_hops_both_directions() {
    let (_db, idx, _) = setup().await;
    idx.index_paths(
        "demo",
        "main",
        vec![
            f("a.py", "def a():\n    b()\n"),
            f("b.py", "def b():\n    c()\n"),
            f("c.py", "def c():\n    pass\n"),
        ],
    )
    .await
    .unwrap();
    let (a, b, c) = (
        sym(&idx, "main", "a.py", "a").await,
        sym(&idx, "main", "b.py", "b").await,
        sym(&idx, "main", "c.py", "c").await,
    );
    assert_eq!(
        sorted(
            idx.neighbors(&ScopeView::new("demo", "main"), &[b], 1)
                .await
                .unwrap()
        ),
        vec![(a.0.min(c.0), 1), (a.0.max(c.0), 1)]
    );
    assert_eq!(
        sorted(
            idx.neighbors(&ScopeView::new("demo", "main"), &[a], 2)
                .await
                .unwrap()
        ),
        vec![(b.0, 1), (c.0, 2)]
    );
    assert_eq!(
        sorted(
            idx.neighbors(&ScopeView::new("demo", "main"), &[a], 1)
                .await
                .unwrap()
        ),
        vec![(b.0, 1)]
    );
    assert!(
        idx.neighbors(&ScopeView::new("demo", "main"), &[], 2)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn ambiguous_name_links_all_candidates_with_split_weight() {
    let (_db, idx, pool) = setup().await;
    idx.index_paths(
        "demo",
        "main",
        vec![
            f("x.py", "def run():\n    go()\n"),
            f("p.py", "def go():\n    pass\n"),
            f("q.py", "def go():\n    pass\n"),
        ],
    )
    .await
    .unwrap();
    let run = sym(&idx, "main", "x.py", "run").await;
    let weights: Vec<(f32,)> =
        sqlx::query_as("SELECT weight FROM symbol_refs WHERE src = $1 ORDER BY dst")
            .bind(run.0)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(weights, vec![(0.5,), (0.5,)]);
}

#[tokio::test]
async fn edges_follow_cross_file_changes() {
    let (_db, idx, pool) = setup().await;
    idx.index_paths("demo", "main", vec![f("a.py", "def a():\n    b()\n")])
        .await
        .unwrap();
    let a = sym(&idx, "main", "a.py", "a").await;
    let edge_count = |pool: PgPool| async move {
        sqlx::query_as::<_, (i64,)>("SELECT count(*) FROM symbol_refs")
            .fetch_one(&pool)
            .await
            .unwrap()
            .0
    };
    assert_eq!(edge_count(pool.clone()).await, 0);
    idx.index_paths("demo", "main", vec![f("b.py", "def b():\n    pass\n")])
        .await
        .unwrap();
    let b = sym(&idx, "main", "b.py", "b").await;
    assert_eq!(
        sorted(
            idx.neighbors(&ScopeView::new("demo", "main"), &[a], 1)
                .await
                .unwrap()
        ),
        vec![(b.0, 1)]
    );
    idx.remove_paths("demo", "main", &["b.py".into()])
        .await
        .unwrap();
    assert_eq!(edge_count(pool).await, 0);
    assert!(
        idx.symbols_in(&ScopeView::new("demo", "main"), "b.py")
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn resolve_returns_stale_when_symbol_removed_and_path_gone() {
    let (_db, idx, _) = setup().await;
    idx.index_paths("demo", "main", vec![f("a.py", "def f():\n    pass\n")])
        .await
        .unwrap();
    let anchor = Anchor {
        path: "a.py".into(),
        symbol: Some("f".into()),
    };
    assert!(matches!(
        idx.resolve(&ScopeView::new("demo", "main"), &anchor)
            .await
            .unwrap(),
        AnchorResolution::Symbol(_)
    ));
    idx.remove_paths("demo", "main", &["a.py".into()])
        .await
        .unwrap();
    assert_eq!(
        idx.resolve(&ScopeView::new("demo", "main"), &anchor)
            .await
            .unwrap(),
        AnchorResolution::Stale
    );
}

#[tokio::test]
async fn resolve_returns_pathonly_when_symbol_renamed_but_path_exists() {
    let (_db, idx, _) = setup().await;
    idx.index_paths("demo", "main", vec![f("a.py", "def old():\n    pass\n")])
        .await
        .unwrap();
    idx.index_paths("demo", "main", vec![f("a.py", "def new():\n    pass\n")])
        .await
        .unwrap();
    let old = Anchor {
        path: "a.py".into(),
        symbol: Some("old".into()),
    };
    let new = Anchor {
        path: "a.py".into(),
        symbol: Some("new".into()),
    };
    let file = Anchor {
        path: "a.py".into(),
        symbol: None,
    };
    assert_eq!(
        idx.resolve(&ScopeView::new("demo", "main"), &old)
            .await
            .unwrap(),
        AnchorResolution::PathOnly("a.py".into())
    );
    assert!(matches!(
        idx.resolve(&ScopeView::new("demo", "main"), &new)
            .await
            .unwrap(),
        AnchorResolution::Symbol(_)
    ));
    assert_eq!(
        idx.resolve(&ScopeView::new("demo", "main"), &file)
            .await
            .unwrap(),
        AnchorResolution::PathOnly("a.py".into())
    );
}

#[tokio::test]
async fn scopes_are_isolated() {
    let (_db, idx, _) = setup().await;
    idx.index_paths("demo", "main", vec![f("a.py", "def f():\n    pass\n")])
        .await
        .unwrap();
    idx.index_paths("demo", "task-1", vec![f("a.py", "def g():\n    pass\n")])
        .await
        .unwrap();
    let names = |s: Vec<margincode_index::IndexedSymbol>| {
        s.into_iter().map(|x| x.symbol.qname).collect::<Vec<_>>()
    };
    assert_eq!(
        names(
            idx.symbols_in(&ScopeView::new("demo", "main"), "a.py")
                .await
                .unwrap()
        ),
        vec!["f"]
    );
    assert_eq!(
        names(
            idx.symbols_in(&ScopeView::new("demo", "task-1"), "a.py")
                .await
                .unwrap()
        ),
        vec!["g"]
    );
}

#[tokio::test]
async fn ignored_dirs_never_indexed() {
    let (_db, idx, _) = setup().await;
    let stats = idx
        .index_paths(
            "demo",
            "main",
            vec![
                f("node_modules/x.py", "def x():\n    pass\n"),
                f("app/.venv/lib/y.py", "def y():\n    pass\n"),
                f("target/z.rs", "fn z() {}\n"),
                f("pkg/ok.py", "def ok():\n    pass\n"),
            ],
        )
        .await
        .unwrap();
    assert_eq!((stats.parsed, stats.skipped), (1, 3));
    assert!(
        idx.symbols_in(&ScopeView::new("demo", "main"), "node_modules/x.py")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        idx.symbols_in(&ScopeView::new("demo", "main"), "pkg/ok.py")
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn unparseable_file_does_not_abort_the_batch() {
    let (_db, idx, _) = setup().await;
    let junk = ")))))) (((((( ===== class class def def ;;;;\n".repeat(20);
    let stats = idx
        .index_paths(
            "demo",
            "main",
            vec![
                f("junk.py", &junk),
                f("blob.py", "\u{0}\u{0}"),
                f("ok.py", "def ok():\n    pass\n"),
            ],
        )
        .await
        .unwrap();
    assert_eq!(
        idx.symbols_in(&ScopeView::new("demo", "main"), "ok.py")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(stats.failed, 0);
}

#[tokio::test]
async fn get_symbols_returns_requested_ids_only() {
    let (_db, idx, _) = setup().await;
    idx.index_paths(
        "demo",
        "main",
        vec![f("a.py", "def a():\n    pass\n\ndef b():\n    pass\n")],
    )
    .await
    .unwrap();
    let a = sym(&idx, "main", "a.py", "a").await;
    let got = idx.get_symbols(&[a]).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(
        (
            got[0].id,
            got[0].symbol.qname.as_str(),
            got[0].symbol.path.as_str()
        ),
        (a, "a", "a.py")
    );
    assert!(idx.get_symbols(&[]).await.unwrap().is_empty());
    assert!(idx.get_symbols(&[SymbolId(-5)]).await.unwrap().is_empty());
}

#[tokio::test]
async fn search_symbols_matches_qname_and_path_substring_case_insensitively() {
    let (_db, idx, _) = setup().await;
    idx.index_paths(
        "demo",
        "main",
        vec![
            f("auth/login.py", "def verify_password(p):\n    pass\n"),
            f(
                "util.py",
                "class PasswordHasher:\n    def hash(self):\n        pass\n",
            ),
            f("misc.py", "def zebra():\n    pass\n"),
        ],
    )
    .await
    .unwrap();
    let names = |v: Vec<margincode_index::IndexedSymbol>| {
        v.into_iter().map(|s| s.symbol.qname).collect::<Vec<_>>()
    };
    assert_eq!(
        names(
            idx.search_symbols(&ScopeView::new("demo", "main"), "PASSWORD", 10)
                .await
                .unwrap()
        ),
        vec!["verify_password", "PasswordHasher", "PasswordHasher.hash"]
    );
    assert_eq!(
        names(
            idx.search_symbols(&ScopeView::new("demo", "main"), "auth/", 10)
                .await
                .unwrap()
        ),
        vec!["verify_password"]
    );
    assert_eq!(
        idx.search_symbols(&ScopeView::new("demo", "main"), "password", 1)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        idx.search_symbols(&ScopeView::new("demo", "main"), "100%_never", 10)
            .await
            .unwrap()
            .is_empty(),
        "wildcards are literal"
    );
    assert!(
        idx.search_symbols(&ScopeView::new("demo", "other-scope"), "password", 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        idx.search_symbols(&ScopeView::new("demo", "main"), "", 10)
            .await
            .unwrap()
            .is_empty()
    );
}

/// A call to a name several symbols share cannot tell which one it means, so it counts for none
/// of them; a name only one symbol defines still gets every caller.
#[tokio::test]
async fn in_degree_does_not_attribute_a_shared_name() {
    let (_db, idx, _) = setup().await;
    let mut files = vec![
        f("a.py", "def get():\n    pass\n"),
        f("b.py", "def get():\n    pass\n"),
        f("c.py", "def put():\n    pass\n"),
    ];
    for n in 0..6 {
        files.push(f(
            &format!("user{n}.py"),
            &format!("def user{n}():\n    get()\n    put()\n"),
        ));
    }
    idx.index_paths("demo", "main", files).await.unwrap();
    let a = sym(&idx, "main", "a.py", "get").await;
    let b = sym(&idx, "main", "b.py", "get").await;
    let put = sym(&idx, "main", "c.py", "put").await;
    let deg = idx
        .in_degree(&ScopeView::main("demo"), &[a, b, put])
        .await
        .unwrap();
    assert_eq!(deg.get(&a).copied().unwrap_or(0), 0, "{deg:?}");
    assert_eq!(deg.get(&b).copied().unwrap_or(0), 0, "{deg:?}");
    assert_eq!(deg.get(&put), Some(&6), "`put` is unique: all six callers");
}

/// Two unrelated types both define `new` and hundreds of symbols call a `new`: neither may look
/// like a hot spot (the risk threshold is 5).
#[tokio::test]
async fn in_degree_is_low_for_two_unrelated_new() {
    let (_db, idx, _) = setup().await;
    let mut files = vec![
        f(
            "tool.py",
            "class ExtTool:\n    def new(self):\n        pass\n",
        ),
        f(
            "state.py",
            "class AppState:\n    def new(self):\n        pass\n",
        ),
    ];
    for n in 0..300 {
        files.push(f(
            &format!("user{n}.py"),
            &format!("def user{n}():\n    new()\n"),
        ));
    }
    idx.index_paths("demo", "main", files).await.unwrap();
    let tool = sym(&idx, "main", "tool.py", "ExtTool.new").await;
    let state = sym(&idx, "main", "state.py", "AppState.new").await;
    let deg = idx
        .in_degree(&ScopeView::main("demo"), &[tool, state])
        .await
        .unwrap();
    for id in [tool, state] {
        assert!(deg.get(&id).copied().unwrap_or(0) < 5, "{deg:?}");
    }
}

#[tokio::test]
async fn in_degree_counts_the_symbols_that_reference_each_one() {
    let (_db, idx, _) = setup().await;
    let mut files = vec![f(
        "core.py",
        "def core():\n    pass\n\ndef lonely():\n    pass\n",
    )];
    for n in 0..6 {
        files.push(f(
            &format!("user{n}.py"),
            &format!("def user{n}():\n    core()\n"),
        ));
    }
    idx.index_paths("demo", "main", files).await.unwrap();
    let core = sym(&idx, "main", "core.py", "core").await;
    let lonely = sym(&idx, "main", "core.py", "lonely").await;
    let deg = idx
        .in_degree(&ScopeView::main("demo"), &[core, lonely])
        .await
        .unwrap();
    assert_eq!(deg.get(&core), Some(&6));
    assert_eq!(deg.get(&lonely).copied().unwrap_or(0), 0);
}

#[tokio::test]
async fn a_name_more_symbols_share_than_the_fanout_cap_links_to_none() {
    let (_db, idx, _) = setup().await;
    let idx = idx.with_max_fanout(Some(2));
    idx.index_paths(
        "demo",
        "main",
        vec![
            f("caller.py", "def caller():\n    load()\n    save()\n"),
            f("l1.py", "def load():\n    pass\n"),
            f("l2.py", "def load():\n    pass\n"),
            f("s1.py", "def save():\n    pass\n"),
            f("s2.py", "def save():\n    pass\n"),
            f("s3.py", "def save():\n    pass\n"),
        ],
    )
    .await
    .unwrap();
    let main = ScopeView::new("demo", "main");
    let caller = sym(&idx, "main", "caller.py", "caller").await;
    let loads = [
        sym(&idx, "main", "l1.py", "load").await,
        sym(&idx, "main", "l2.py", "load").await,
    ];
    let near = sorted(idx.neighbors(&main, &[caller], 1).await.unwrap());
    let mut want: Vec<(i64, u8)> = loads.iter().map(|l| (l.0, 1)).collect();
    want.sort();
    assert_eq!(
        near, want,
        "load's two definitions linked, save's three not"
    );

    // one `save` goes: the name is under the cap again and its callers are relinked
    idx.remove_paths("demo", "main", &["s3.py".to_owned()])
        .await
        .unwrap();
    let near = idx.neighbors(&main, &[caller], 1).await.unwrap();
    assert_eq!(near.len(), 4, "load twice and save twice: {near:?}");
}

async fn links(pool: &PgPool, repo: &str) -> Vec<(String, String, f32)> {
    sqlx::query_as(
        "SELECT s.path || ':' || s.qname, d.path || ':' || d.qname, r.weight FROM symbol_refs r
         JOIN symbols s ON s.id = r.src JOIN symbols d ON d.id = r.dst
         WHERE s.repo = $1 ORDER BY 1, 2",
    )
    .bind(repo)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// `run` is defined in several files and calls itself in one, `long` mentions `late` past the
/// part of its text that is kept.
#[tokio::test]
async fn links_do_not_depend_on_the_batches_or_edits_they_were_made_in() {
    let (_db, idx, pool) = setup().await;
    let long = |last: &str| {
        let body = "    x = 1\n".repeat(300);
        f("long.py", &format!("def long():\n{body}    {last}()\n"))
    };
    let before = vec![
        f("a.py", "def run():\n    run()\n    help()\n"),
        f("b.py", "def run():\n    pass\n\n\ndef go():\n    run()\n"),
        f("c.py", "def help():\n    go()\n    run()\n"),
        long("early"),
        f(
            "d.py",
            "def early():\n    pass\n\n\ndef late():\n    pass\n",
        ),
    ];
    let edits = vec![
        f("a.py", "# moved\ndef run():\n    run()\n    help()\n"),
        f("b.py", "def go():\n    run()\n\n\ndef early():\n    go()\n"),
        long("late"),
    ];
    let mut after = edits.clone();
    after.push(before[4].clone());
    for (cap, idx) in [(None, idx.clone()), (Some(1), idx.with_max_fanout(Some(1)))] {
        let repo = |what: &str| format!("{what}-{cap:?}");
        let fresh = async |name: String, files: &[(String, Vec<u8>)]| {
            idx.index_paths(&name, "main", files.to_vec())
                .await
                .unwrap();
            links(&pool, &name).await
        };
        let (old, new) = (
            fresh(repo("old"), &before).await,
            fresh(repo("new"), &after).await,
        );
        assert!(old.iter().any(|l| l.1 == "d.py:early"), "{old:?}");
        assert!(new.iter().any(|l| l.1 == "d.py:late"), "{new:?}");

        let (each, end) = (repo("each"), repo("end"));
        for file in &before {
            let file = vec![file.clone()];
            idx.index_paths(&each, "main", file.clone()).await.unwrap();
            idx.index_paths_unlinked(&end, "main", None, true, file)
                .await
                .unwrap();
        }
        assert_eq!(links(&pool, &end).await, vec![]);
        idx.link_scope(&end, "main").await.unwrap();
        for name in [&each, &end] {
            assert_eq!(links(&pool, name).await, old, "{name}");
            for file in &edits {
                idx.index_paths(name, "main", vec![file.clone()])
                    .await
                    .unwrap();
            }
            idx.remove_paths(name, "main", &["c.py".into()])
                .await
                .unwrap();
            assert_eq!(links(&pool, name).await, new, "{name}, edited");
        }
    }
}

#[tokio::test]
async fn an_edit_while_a_scope_is_linked_leaves_the_right_links() {
    let (_db, idx, pool) = setup().await;
    let callers: String = (0..300)
        .map(|i| format!("def c{i}():\n    hub()\n\n\n"))
        .collect();
    let hub = |path: &str| f(path, "def hub():\n    return 1\n");
    idx.index_paths("demo", "main", vec![f("callers.py", &callers), hub("a.py")])
        .await
        .unwrap();
    for round in 0..20 {
        let other = f("other.py", &format!("def other():\n    return {round}\n"));
        idx.index_paths_unlinked("demo", "main", None, true, vec![other])
            .await
            .unwrap();
        let edit = async {
            if round % 2 == 0 {
                idx.index_paths("demo", "main", vec![hub("b.py")])
                    .await
                    .unwrap();
            } else {
                idx.remove_paths("demo", "main", &["b.py".into()])
                    .await
                    .unwrap();
            }
        };
        let (linked, ()) = tokio::join!(idx.link_scope("demo", "main"), edit);
        linked.unwrap();
        let (hubs, weight) = if round % 2 == 0 { (2, 0.5) } else { (1, 1.0) };
        let links = links(&pool, "demo").await;
        assert_eq!(links.len(), 300 * hubs, "round {round}");
        assert!(links.iter().all(|l| l.2 == weight), "round {round}");
    }
}

/// So a reindex that finds nothing to do links nothing, and a merge does not wait for it.
#[tokio::test]
async fn only_a_changed_file_makes_the_recorded_change_unknown() {
    let (_db, idx, _) = setup().await;
    let at = ChangeId("one".into());
    let index = async |src: &str| {
        idx.index_paths("demo", "main", vec![f("a.py", src)])
            .await
            .unwrap();
        idx.scope_change("demo", "main").await.unwrap()
    };
    assert_eq!(index("def a():\n    pass\n").await, None);
    idx.set_scope_change("demo", "main", &at).await.unwrap();
    assert_eq!(index("def a():\n    pass\n").await, Some(at));
    assert_eq!(index("def b():\n    pass\n").await, None);
}
