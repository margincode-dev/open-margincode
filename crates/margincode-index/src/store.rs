//! Postgres persistence for the code index: symbols, reference graph, parse cache.

use std::collections::{BTreeSet, HashMap, HashSet};

use async_trait::async_trait;
use margincode_core::{
    Anchor, AvError, ChangeId, NewOutbox, OutboxOp, Result, SemanticKind, SymbolId, TaskId,
};
use sha2::{Digest, Sha256};
use sqlx::postgres::PgPool;
use sqlx::types::Json;
use sqlx::{PgConnection, Row};
use uuid::Uuid;

use crate::extract::{Symbol, SymbolKind, extract};

const IGNORED_SEGMENTS: [&str; 4] = ["node_modules", ".venv", "target", ".git"];
const MAX_HOPS: u8 = 2;
/// In `index_scopes` instead of a change: files of the scope were written without their links.
/// Only linking the whole scope takes it away; until then no change can be recorded.
const UNLINKED: &str = "";
/// Chunk text kept for embedding and lexical code search, counted in Unicode scalars.
pub const MAX_EMBED_CHARS: usize = 2000;

#[derive(Clone, Copy, PartialEq)]
enum Links {
    Now,
    /// `link_scope` makes them.
    Later,
    /// An overlay: its view works them out.
    Never,
}

fn ierr(e: sqlx::Error) -> AvError {
    AvError::Index(e.to_string())
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndexStats {
    /// Files parsed by tree-sitter.
    pub parsed: usize,
    /// Files whose symbols came from the content-hash parse cache.
    pub cached: usize,
    /// Files already indexed with identical content.
    pub unchanged: usize,
    /// Files dropped because their path is inside an ignored directory.
    pub skipped: usize,
    /// Files whose extraction returned an error (the batch still continues).
    pub failed: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndexedSymbol {
    pub id: SymbolId,
    pub symbol: Symbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeChunk {
    pub symbol_id: SymbolId,
    pub repo: String,
    pub scope: String,
    pub path: String,
    pub task_id: Option<TaskId>,
    pub change_id: Option<ChangeId>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorResolution {
    Symbol(SymbolId),
    /// The file exists but the anchor's symbol is absent (renamed/removed) or the anchor named no symbol.
    PathOnly(String),
    /// The anchored file is gone.
    Stale,
}

/// What a read sees: one scope of a repo. When `scope_overlays` has a row for the task, the view
/// is `main` plus the task's overlay (masked paths come from the overlay, the rest from `main`);
/// otherwise it is the scope alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScopeView {
    pub repo: String,
    pub scope: String,
}

impl ScopeView {
    pub fn new(repo: &str, scope: &str) -> Self {
        Self {
            repo: repo.to_owned(),
            scope: scope.to_owned(),
        }
    }

    pub fn main(repo: &str) -> Self {
        Self::new(repo, "main")
    }

    fn parts(&self) -> (&str, &str) {
        (&self.repo, &self.scope)
    }
}

#[async_trait]
pub trait CodeIndex: Send + Sync {
    /// Indexes `files` (path, bytes) into `(repo, scope)`; unchanged content is not re-parsed.
    async fn index_paths(
        &self,
        repo: &str,
        scope: &str,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        self.index_paths_at(repo, scope, None, true, files).await
    }
    /// As `index_paths`, recording `change`. Upserts are enqueued only when `embed` is set;
    /// symbol deletes are always enqueued. A symbol whose text did not change keeps its id and
    /// enqueues nothing.
    async fn index_paths_at(
        &self,
        repo: &str,
        scope: &str,
        change: Option<&ChangeId>,
        embed: bool,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats>;
    /// As `index_paths_at`, leaving the links out: an import of many batches makes them once, with
    /// `link_scope` after the last one. Linking per batch goes over every earlier symbol that
    /// mentions a common name again.
    async fn index_paths_unlinked(
        &self,
        repo: &str,
        scope: &str,
        change: Option<&ChangeId>,
        embed: bool,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        self.index_paths_at(repo, scope, change, embed, files).await
    }
    /// Links the whole of `(repo, scope)` when `index_paths_unlinked` wrote to it since it was
    /// last linked, whoever did.
    async fn link_scope(&self, _repo: &str, _scope: &str) -> Result<()> {
        Ok(())
    }
    /// The change `(repo, scope)` fully reflects, links included, if recorded. `remove_paths` and
    /// any indexing that finds a changed file clear it;
    /// whoever completes an index of one change records it.
    async fn scope_change(&self, repo: &str, scope: &str) -> Result<Option<ChangeId>>;
    /// Does nothing while links are missing (`index_paths_unlinked`): the scope stays unknown.
    async fn set_scope_change(&self, repo: &str, scope: &str, change: &ChangeId) -> Result<()>;
    /// Inserts `scope_overlays(repo, scope, main_at)` when missing. Does not touch overlay paths.
    async fn ensure_overlay(&self, repo: &str, scope: &str, main_at: &ChangeId) -> Result<()>;
    async fn overlay_main_at(&self, repo: &str, scope: &str) -> Result<Option<ChangeId>>;
    async fn set_overlay_main_at(&self, repo: &str, scope: &str, main_at: &ChangeId) -> Result<()>;
    /// Paths currently in the overlay (including tombstones), or all of `main`'s.
    async fn overlay_paths(&self, repo: &str, scope: &str) -> Result<Vec<String>>;
    /// Indexes `files` into the overlay: no embedding, no stored edges, clears any tombstone.
    async fn upsert_overlay_paths(
        &self,
        repo: &str,
        scope: &str,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats>;
    /// Marks paths deleted in the task tree: tombstone file rows, no symbols.
    async fn tombstone_overlay_paths(
        &self,
        repo: &str,
        scope: &str,
        paths: &[String],
    ) -> Result<()>;
    /// Removes paths from the overlay entirely (task content matches `main`).
    async fn clear_overlay_paths(&self, repo: &str, scope: &str, paths: &[String]) -> Result<()>;
    /// Removes every overlay path row; keeps the `scope_overlays` row.
    async fn clear_overlay(&self, repo: &str, scope: &str) -> Result<()>;
    async fn list_code_chunks(&self, repo: Option<&str>) -> Result<Vec<CodeChunk>>;
    async fn chunk_exists(&self, symbol_id: SymbolId) -> Result<bool>;
    async fn remove_paths(&self, repo: &str, scope: &str, paths: &[String]) -> Result<()>;
    async fn symbols_in(&self, view: &ScopeView, path: &str) -> Result<Vec<IndexedSymbol>>;
    async fn get_symbols(&self, ids: &[SymbolId]) -> Result<Vec<IndexedSymbol>>;
    /// Case-insensitive literal substring match on qname or path; exact qname matches first.
    async fn search_symbols(
        &self,
        view: &ScopeView,
        query: &str,
        limit: usize,
    ) -> Result<Vec<IndexedSymbol>>;
    async fn resolve(&self, view: &ScopeView, anchor: &Anchor) -> Result<AnchorResolution>;
    /// Code chunks of a scope ranked by full-text match against `terms` (lowercase words), each
    /// term weighted by its rarity in the scope (BM25's IDF), best first. Works without the
    /// semantic layer. The default finds nothing.
    async fn search_code_lexical(
        &self,
        _view: &ScopeView,
        _terms: &[String],
        _limit: usize,
    ) -> Result<Vec<(SymbolId, f32)>> {
        Ok(vec![])
    }
    /// Symbols within `hops` (1..=2) of `seeds`, following references in both directions,
    /// each with its minimum hop distance. Seeds are excluded.
    async fn neighbors(
        &self,
        view: &ScopeView,
        seeds: &[SymbolId],
        hops: u8,
    ) -> Result<Vec<(SymbolId, u8)>>;
    /// Per symbol, how many symbols of the view reference it; symbols nothing references are
    /// absent.
    async fn in_degree(&self, view: &ScopeView, ids: &[SymbolId])
    -> Result<HashMap<SymbolId, u32>>;
    async fn symbol_scope(&self, id: SymbolId) -> Result<Option<(String, String)>>;
    /// Path and qualified name of the functions, methods and types of `main` with one of `names`,
    /// but for a name that more than `most` of them share. The default finds nothing.
    async fn defined_as(
        &self,
        _repo: &str,
        _names: &[String],
        _most: i64,
    ) -> Result<Vec<(String, String)>> {
        Ok(vec![])
    }
    /// Removes a whole scope (symbols, edges, chunks, file hashes, its overlay row and recorded
    /// change) and enqueues a vector delete per code chunk. The parse cache stays
    /// (`prune_parse_cache`).
    async fn drop_scope(&self, repo: &str, scope: &str) -> Result<()>;
    /// Deletes parse-cache entries whose content no scope holds any more; returns how many.
    async fn prune_parse_cache(&self) -> Result<u64>;
}

#[derive(Clone)]
pub struct PgIndex {
    pool: PgPool,
    max_fanout: Option<u32>,
}

impl PgIndex {
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            max_fanout: None,
        }
    }

    /// Caps name fan-out: a reference whose name more than `cap` other symbols of the scope
    /// define links to none of them (`None`, the default, links every one). Stored edges follow
    /// the cap they were built with, so set it before a repo is imported: reindexing skips
    /// unchanged files and relinks only what changes. Overlay views apply it to the names as the
    /// view sees them.
    pub fn with_max_fanout(mut self, cap: Option<u32>) -> Self {
        self.max_fanout = cap;
        self
    }

    /// Paths the overlay hides from `main`. `None` means no overlay row (or the scope is `main`):
    /// callers keep today's scope-only SQL. `Some` (even empty) means the view is `main ∪ overlay`.
    async fn overlay_mask(&self, view: &ScopeView) -> Result<Option<Vec<String>>> {
        let (repo, scope) = view.parts();
        if scope == "main" {
            return Ok(None);
        }
        let has: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM scope_overlays WHERE repo = $1 AND scope = $2)",
        )
        .bind(repo)
        .bind(scope)
        .fetch_one(&self.pool)
        .await
        .map_err(ierr)?;
        if !has {
            return Ok(None);
        }
        sqlx::query_scalar("SELECT path FROM index_files WHERE repo = $1 AND scope = $2")
            .bind(repo)
            .bind(scope)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)
            .map(Some)
    }

    /// Test/reference helper: copies `from`'s full index into empty `to` (new symbol ids, edges
    /// remapped, chunks and file hashes copied; nothing enqueued). Used by the differential
    /// harness and `tests/clone.rs`. Production start uses overlays instead.
    pub async fn clone_scope(
        &self,
        repo: &str,
        from: &str,
        to: &str,
        change: &ChangeId,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        // every statement below sees the same version of `from`, even while it is being written
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(&mut *tx)
            .await
            .map_err(ierr)?;
        let at: Option<String> =
            sqlx::query_scalar("SELECT change_id FROM index_scopes WHERE repo = $1 AND scope = $2")
                .bind(repo)
                .bind(from)
                .fetch_optional(&mut *tx)
                .await
                .map_err(ierr)?;
        if at.as_deref() != Some(change.0.as_str()) {
            return Ok(false);
        }
        let occupied: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM index_files WHERE repo = $1 AND scope = $2)
                 OR EXISTS (SELECT 1 FROM symbols WHERE repo = $1 AND scope = $2)",
        )
        .bind(repo)
        .bind(to)
        .fetch_one(&mut *tx)
        .await
        .map_err(ierr)?;
        if occupied {
            return Err(AvError::Invalid(format!(
                "index scope {to} of {repo} already has an index"
            )));
        }
        let task_id = task_id_for_scope(&mut tx, repo, to).await?;
        // `(path, qname)` is unique per scope, so it maps each source symbol to its copy.
        let statements = [
            // source id order, so relative ids (and tie-breaks that use them) match a fresh index
            "INSERT INTO symbols (repo, scope, path, qname, name, kind, signature, start_line,
                                  end_line, refs)
             SELECT repo, $3, path, qname, name, kind, signature, start_line, end_line, refs
             FROM symbols WHERE repo = $1 AND scope = $2 ORDER BY id",
            "INSERT INTO symbol_refs (src, dst, weight)
             SELECT ns.id, nd.id, r.weight FROM symbol_refs r
             JOIN symbols os ON os.id = r.src
             JOIN symbols od ON od.id = r.dst
             JOIN symbols ns ON ns.repo = $1 AND ns.scope = $3
                            AND ns.path = os.path AND ns.qname = os.qname
             JOIN symbols nd ON nd.repo = $1 AND nd.scope = $3
                            AND nd.path = od.path AND nd.qname = od.qname
             WHERE os.repo = $1 AND os.scope = $2",
            "INSERT INTO code_chunks (symbol_id, repo, scope, path, task_id, change_id, text)
             SELECT ns.id, c.repo, $3, c.path, $4, $5, c.text FROM code_chunks c
             JOIN symbols os ON os.id = c.symbol_id
             JOIN symbols ns ON ns.repo = $1 AND ns.scope = $3
                            AND ns.path = os.path AND ns.qname = os.qname
             WHERE os.repo = $1 AND os.scope = $2",
            "INSERT INTO index_files (repo, scope, path, content_hash)
             SELECT repo, $3, path, content_hash FROM index_files
             WHERE repo = $1 AND scope = $2",
            "INSERT INTO index_scopes (repo, scope, change_id) VALUES ($1, $3, $5)
             ON CONFLICT (repo, scope) DO UPDATE SET change_id = EXCLUDED.change_id",
        ];
        for sql in statements {
            // the same five parameters for each (a typed parameter a statement ignores is fine)
            sqlx::query(sql)
                .bind(repo)
                .bind(from)
                .bind(to)
                .bind(task_id.map(|id| id.0))
                .bind(&change.0)
                .execute(&mut *tx)
                .await
                .map_err(ierr)?;
        }
        tx.commit().await.map_err(ierr)?;
        Ok(true)
    }

    /// Skips stored `symbol_refs` under `Links::Never` (overlay writes): view neighbors
    /// compute those edges at read time.
    async fn index_paths_inner(
        &self,
        repo: &str,
        scope: &str,
        change: Option<&ChangeId>,
        embed: bool,
        links: Links,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        // A fixed number of statements per call, however many files and symbols: per-symbol round
        // trips dominated.
        let mut stats = IndexStats::default();
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        lock_scope(&mut tx, repo, scope).await?;
        let task_id = task_id_for_scope(&mut tx, repo, scope).await?;

        // input order is kept (it decides symbol ids); a repeated path keeps its last content
        let mut order: Vec<(String, Vec<u8>)> = Vec::with_capacity(files.len());
        let mut pos: HashMap<String, usize> = HashMap::new();
        for (path, bytes) in files {
            if is_ignored(&path) {
                stats.skipped += 1;
            } else if let Some(&i) = pos.get(&path) {
                order[i].1 = bytes;
            } else {
                pos.insert(path.clone(), order.len());
                order.push((path, bytes));
            }
        }
        let all_paths: Vec<&str> = order.iter().map(|(p, _)| p.as_str()).collect();
        let existing: HashMap<String, String> = sqlx::query_as(
            "SELECT path, content_hash FROM index_files
             WHERE repo = $1 AND scope = $2 AND path = ANY($3) AND NOT deleted",
        )
        .bind(repo)
        .bind(scope)
        .bind(&all_paths)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?
        .into_iter()
        .collect();
        let mut changed = vec![];
        for (path, bytes) in order {
            let (hash, key) = cache_key(&path, &bytes);
            if existing.get(&path) == Some(&hash) {
                stats.unchanged += 1;
            } else {
                changed.push((path, bytes, hash, key));
            }
        }
        if changed.is_empty() {
            tx.commit().await.map_err(ierr)?;
            return Ok(stats);
        }
        if links == Links::Later {
            sqlx::query(
                "INSERT INTO index_scopes (repo, scope, change_id) VALUES ($1, $2, $3)
                 ON CONFLICT (repo, scope) DO UPDATE SET change_id = EXCLUDED.change_id",
            )
            .bind(repo)
            .bind(scope)
            .bind(UNLINKED)
            .execute(&mut *tx)
            .await
            .map_err(ierr)?;
        } else {
            forget_scope_change(&mut tx, repo, scope).await?;
        }
        let keys: Vec<&str> = changed.iter().map(|(_, _, _, k)| k.as_str()).collect();
        let mut cache: HashMap<String, Vec<Symbol>> =
            sqlx::query_as::<_, (String, Json<Vec<Symbol>>)>(
                "SELECT cache_key, symbols FROM parse_cache WHERE cache_key = ANY($1)",
            )
            .bind(&keys)
            .fetch_all(&mut *tx)
            .await
            .map_err(ierr)?
            .into_iter()
            .map(|(k, Json(syms))| (k, syms))
            .collect();

        let mut new_cache: Vec<(String, serde_json::Value)> = vec![];
        let mut parsed: Vec<(String, Vec<u8>, String, Vec<Symbol>)> = vec![];
        for (path, bytes, hash, key) in changed {
            let mut symbols = match cache.get(&key) {
                Some(syms) => {
                    stats.cached += 1;
                    syms.clone()
                }
                None => match extract(&path, &bytes) {
                    Ok(syms) => {
                        stats.parsed += 1;
                        new_cache.push((
                            key.clone(),
                            serde_json::to_value(&syms)
                                .map_err(|e| AvError::Index(e.to_string()))?,
                        ));
                        cache.insert(key, syms.clone());
                        syms
                    }
                    Err(_) => {
                        stats.failed += 1; // the file keeps its previous symbols
                        continue;
                    }
                },
            };
            for s in &mut symbols {
                s.path = path.clone();
            }
            parsed.push((path, bytes, hash, symbols));
        }
        if !new_cache.is_empty() {
            let (k, v): (Vec<String>, Vec<serde_json::Value>) = new_cache.into_iter().unzip();
            sqlx::query(
                "INSERT INTO parse_cache (cache_key, symbols)
                 SELECT * FROM unnest($1::text[], $2::jsonb[]) ON CONFLICT DO NOTHING",
            )
            .bind(k)
            .bind(v)
            .execute(&mut *tx)
            .await
            .map_err(ierr)?;
        }
        if parsed.is_empty() {
            tx.commit().await.map_err(ierr)?;
            return Ok(stats);
        }

        let paths: Vec<&str> = parsed.iter().map(|(p, ..)| p.as_str()).collect();
        // A repeated qname in one file keeps its first symbol.
        let mut seen: HashSet<(&str, &str)> = HashSet::new();
        let mut syms: Vec<(&str, &Symbol, String)> = vec![];
        for (path, bytes, _, ss) in &parsed {
            for s in ss {
                if seen.insert((path, &s.qname)) {
                    syms.push((path, s, chunk_text(path, s, bytes)));
                }
            }
        }

        // A symbol whose text is the same keeps its row, and so its id and its vector.
        let mut texts: HashMap<(String, String), (i64, String)> = sqlx::query_as(
            "SELECT s.path, s.qname, s.id, c.text
             FROM symbols s JOIN code_chunks c ON c.symbol_id = s.id
             WHERE s.repo = $1 AND s.scope = $2 AND s.path = ANY($3)",
        )
        .bind(repo)
        .bind(scope)
        .bind(&paths)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?
        .into_iter()
        .map(|(path, qname, id, text)| ((path, qname), (id, text)))
        .collect();
        let (mut kept_ids, mut kept): (Vec<i64>, Vec<&Symbol>) = (vec![], vec![]);
        syms.retain(
            |(path, s, text)| match texts.remove(&((*path).to_owned(), s.qname.clone())) {
                Some((id, old)) if old == *text => {
                    kept_ids.push(id);
                    kept.push(s);
                    false
                }
                _ => true,
            },
        );
        // Its lines move with the code above it, and a text cut at the cap may hide a new name.
        let mut relinked: Vec<i64> = sqlx::query_scalar::<_, Option<i64>>(
            "UPDATE symbols s
             SET kind = u.kind, signature = u.signature, start_line = u.start_line,
                 end_line = u.end_line, refs = u.refs
             FROM (SELECT id, kind, signature, start_line, end_line,
                          ARRAY(SELECT jsonb_array_elements_text(refs)) AS refs
                   FROM unnest($1::bigint[], $2::text[], $3::text[], $4::int[], $5::int[],
                               $6::jsonb[])
                        AS k(id, kind, signature, start_line, end_line, refs)) u,
                  symbols was
             WHERE s.id = u.id AND was.id = u.id
               AND (was.kind, was.signature, was.start_line, was.end_line, was.refs)
                   IS DISTINCT FROM (u.kind, u.signature, u.start_line, u.end_line, u.refs)
             RETURNING CASE WHEN was.refs IS DISTINCT FROM u.refs THEN s.id END",
        )
        .bind(&kept_ids)
        .bind(kept.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>())
        .bind(
            kept.iter()
                .map(|s| s.signature.as_str())
                .collect::<Vec<_>>(),
        )
        .bind(kept.iter().map(|s| s.start_line as i32).collect::<Vec<_>>())
        .bind(kept.iter().map(|s| s.end_line as i32).collect::<Vec<_>>())
        .bind(
            kept.iter()
                .map(|s| serde_json::json!(s.refs))
                .collect::<Vec<_>>(),
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?
        .into_iter()
        .flatten()
        .collect();

        let old: Vec<(i64, String, String)> = sqlx::query_as(
            "DELETE FROM symbols WHERE repo = $1 AND scope = $2 AND path = ANY($3)
                AND NOT (id = ANY($4))
             RETURNING id, name, path",
        )
        .bind(repo)
        .bind(scope)
        .bind(&paths)
        .bind(&kept_ids)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?;
        let mut touched_names: BTreeSet<String> = BTreeSet::new();
        let mut outbox: Vec<NewOutbox> = vec![];
        for (id, name, path) in old {
            touched_names.insert(name);
            // Deletes are enqueued even when embed is false, so a later embed cannot leave orphans.
            let ctx = ChunkCtx {
                repo,
                task_id,
                change,
                path: &path,
            };
            outbox.push(symbol_outbox(&ctx, OutboxOp::Delete, id, None));
        }

        let last = |q: &str| q.rsplit('.').next().unwrap_or(q).to_owned();
        let inserted: Vec<(i64, String, String)> = sqlx::query_as(
            "INSERT INTO symbols (repo, scope, path, qname, name, kind, signature, start_line, end_line, refs)
             SELECT $1, $2, u.path, u.qname, u.name, u.kind, u.signature, u.start_line, u.end_line,
                    ARRAY(SELECT jsonb_array_elements_text(u.refs))
             FROM unnest($3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::int[],
                         $9::int[], $10::jsonb[])
                  WITH ORDINALITY AS u(path, qname, name, kind, signature, start_line, end_line,
                                       refs, ord)
             ORDER BY u.ord
             ON CONFLICT (repo, scope, path, qname) DO NOTHING
             RETURNING id, path, qname",
        )
        .bind(repo)
        .bind(scope)
        .bind(syms.iter().map(|(p, ..)| *p).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| s.qname.as_str()).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| last(&s.qname)).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| s.kind.as_str()).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| s.signature.as_str()).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| s.start_line as i32).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| s.end_line as i32).collect::<Vec<_>>())
        .bind(syms.iter().map(|(_, s, _)| serde_json::json!(s.refs)).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?;

        let mut new_text: HashMap<(&str, &str), String> = syms
            .iter()
            .map(|(path, s, text)| ((*path, s.qname.as_str()), text.clone()))
            .collect();
        let (mut chunk_ids, mut chunk_paths, mut chunk_texts) = (vec![], vec![], vec![]);
        for (id, path, qname) in &inserted {
            let Some(text) = new_text.remove(&(path.as_str(), qname.as_str())) else {
                continue;
            };
            relinked.push(*id);
            touched_names.insert(last(qname));
            if embed {
                let ctx = ChunkCtx {
                    repo,
                    task_id,
                    change,
                    path,
                };
                outbox.push(symbol_outbox(
                    &ctx,
                    OutboxOp::Upsert,
                    *id,
                    Some(text.clone()),
                ));
            }
            chunk_ids.push(*id);
            chunk_paths.push(path.as_str());
            chunk_texts.push(text);
        }
        sqlx::query(
            "INSERT INTO code_chunks (symbol_id, repo, scope, path, task_id, change_id, text)
             SELECT u.id, $1, $2, u.path, $3, $4, u.text
             FROM unnest($5::bigint[], $6::text[], $7::text[]) AS u(id, path, text)",
        )
        .bind(repo)
        .bind(scope)
        .bind(task_id.map(|id| id.0))
        .bind(change.map(|c| c.0.clone()))
        .bind(&chunk_ids)
        .bind(&chunk_paths)
        .bind(&chunk_texts)
        .execute(&mut *tx)
        .await
        .map_err(ierr)?;
        margincode_store::PgStore::enqueue_many(&mut *tx, &outbox)
            .await
            .map_err(|e| AvError::Index(e.to_string()))?;
        sqlx::query(
            "INSERT INTO index_files (repo, scope, path, content_hash, deleted)
             SELECT $1, $2, u.path, u.hash, false FROM unnest($3::text[], $4::text[]) AS u(path, hash)
             ON CONFLICT (repo, scope, path) DO UPDATE
             SET content_hash = EXCLUDED.content_hash, deleted = false",
        )
        .bind(repo)
        .bind(scope)
        .bind(&paths)
        .bind(
            parsed
                .iter()
                .map(|(_, _, h, _)| h.as_str())
                .collect::<Vec<_>>(),
        )
        .execute(&mut *tx)
        .await
        .map_err(ierr)?;

        if links == Links::Now {
            let names: Vec<String> = touched_names.into_iter().collect();
            relink(
                &mut tx,
                repo,
                scope,
                Some((&relinked, &names)),
                self.max_fanout,
            )
            .await?;
        }
        tx.commit().await.map_err(ierr)?;
        Ok(stats)
    }
}

const SYMBOL_COLS: &str = "id, path, qname, kind, signature, start_line, end_line, refs";

fn symbol_from_row(r: &sqlx::postgres::PgRow) -> Result<IndexedSymbol> {
    Ok(IndexedSymbol {
        id: SymbolId(r.try_get("id").map_err(ierr)?),
        symbol: Symbol {
            path: r.try_get("path").map_err(ierr)?,
            qname: r.try_get("qname").map_err(ierr)?,
            kind: kind_from_str(&r.try_get::<String, _>("kind").map_err(ierr)?)?,
            signature: r.try_get("signature").map_err(ierr)?,
            start_line: r.try_get::<i32, _>("start_line").map_err(ierr)? as u32,
            end_line: r.try_get::<i32, _>("end_line").map_err(ierr)? as u32,
            refs: r.try_get("refs").map_err(ierr)?,
        },
    })
}

fn is_ignored(path: &str) -> bool {
    path.split('/').any(|seg| IGNORED_SEGMENTS.contains(&seg))
}

fn cache_key(path: &str, bytes: &[u8]) -> (String, String) {
    let hash = format!("{:x}", Sha256::digest(bytes));
    let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    (hash.clone(), format!("{hash}:{ext}"))
}

fn kind_from_str(s: &str) -> Result<SymbolKind> {
    match s {
        "function" => Ok(SymbolKind::Function),
        "method" => Ok(SymbolKind::Method),
        "type" => Ok(SymbolKind::Type),
        "constant" => Ok(SymbolKind::Constant),
        other => Err(AvError::Index(format!("unknown symbol kind {other}"))),
    }
}

/// A name defined by more than this many symbols is too common to say which definition a call
/// means (`new`, `call`, `check`): its callers are not counted for any of them in `in_degree`.
/// A bare-name ref cannot tell `Foo::new` from `Bar::new`, and splitting the callers 1/k is not
/// enough: 600 callers over 2 definitions is still 300 each, over 17 it is 35. So only a name
/// with exactly one definition, where the call is unambiguous, yields a count.
const MAX_SHARED_NAME: u32 = 1;

/// SQL for the in-degree of a group of edges: the callers a symbol has that name it
/// unambiguously. An edge whose weight (1/k when k symbols share the called name) says more than
/// `MAX_SHARED_NAME` symbols share the name counts for nothing (the weight is exact in float4 and
/// float8 alike, so the cut falls between 1/MAX and 1/(MAX+1)). The sum is rounded to the nearest
/// whole caller; the small excess keeps a sum that lands on .5 from rounding down.
fn degree_of_weights() -> String {
    format!(
        "floor(sum(CASE WHEN weight::float8 > 1.0 / ({MAX_SHARED_NAME} + 0.5) \
         THEN weight::float8 ELSE 0 END) + 0.5001)::bigint"
    )
}

/// CTEs `view_syms`, `overlay_syms` and `pairs` (src, dst) for an overlay view; binds `$1` repo,
/// `$2` scope, `$3` masked paths. Pairs: (1) main→main stored refs with both ends unmasked;
/// (2) out-edges of overlay symbols via their refs[]; (3) in-edges onto overlay symbols via view
/// refs. Stored task-scope `symbol_refs` are ignored.
///
/// With `max_fanout`, a full index of the view's tree would link a name only if at most that
/// many other symbols define it, counted in the view. The stored edges were capped by main's
/// count, so two kinds of edge differ: a name the overlay defines more often is over the cap
/// here (filtered below), and a name a masked main file defined is defined less often here and
/// may fall under it (its main→main pairs are computed again, (4)).
fn view_pairs(max_fanout: Option<u32>) -> String {
    let base = "view_syms AS (
                     SELECT id, name, refs, path, scope FROM symbols
                     WHERE repo = $1 AND (
                         scope = $2 OR (scope = 'main' AND NOT (path = ANY($3)))
                     )
                 ),
                 overlay_syms AS (
                     SELECT id, name, refs FROM view_syms WHERE scope = $2
                 )";
    let raw = "SELECT e.src, e.dst
                     FROM symbol_refs e
                     JOIN symbols s ON s.id = e.src
                     JOIN symbols d ON d.id = e.dst
                     WHERE s.repo = $1 AND d.repo = $1
                       AND s.scope = 'main' AND d.scope = 'main'
                       AND NOT (s.path = ANY($3)) AND NOT (d.path = ANY($3))
                     UNION
                     SELECT o.id, v.id
                     FROM overlay_syms o
                     CROSS JOIN LATERAL unnest(o.refs) AS r(name)
                     JOIN view_syms v ON v.name = r.name AND v.id <> o.id
                     UNION
                     SELECT v.id, o.id
                     FROM overlay_syms o
                     JOIN view_syms v ON o.name = ANY(v.refs) AND v.id <> o.id";
    match max_fanout {
        None => format!("{base},\n pairs AS ({raw})"),
        Some(cap) => format!(
            "{base},
                 name_k AS (SELECT name, count(*) AS k FROM view_syms GROUP BY name),
                 -- only names few enough here to pass the filter below; `new` defined in a
                 -- masked file stays over the cap and is not recomputed
                 masked_names AS (
                     SELECT DISTINCT m.name FROM symbols m
                     JOIN name_k n ON n.name = m.name
                     WHERE m.repo = $1 AND m.scope = 'main' AND m.path = ANY($3)
                       AND n.k <= {cap} + 1
                 ),
                 raw_pairs AS (
                     {raw}
                     UNION
                     SELECT s.id, d.id
                     FROM view_syms s
                     CROSS JOIN LATERAL unnest(s.refs) AS r(name)
                     JOIN masked_names m ON m.name = r.name
                     JOIN view_syms d ON d.name = r.name AND d.id <> s.id
                     WHERE s.scope = 'main' AND d.scope = 'main'
                 ),
                 pairs AS (
                     SELECT p.src, p.dst
                     FROM raw_pairs p
                     JOIN view_syms s ON s.id = p.src
                     JOIN view_syms d ON d.id = p.dst
                     JOIN name_k n ON n.name = d.name
                     WHERE n.k - (s.name = d.name)::int <= {cap}
                 )"
        ),
    }
}

/// Makes links again: a symbol links to every other symbol of its scope whose last qname segment
/// is in its `refs`, each of a name's k candidates with weight 1/k. With a `max_fanout`, a name
/// with more than that many candidates links to none.
///
/// `only` is what an edit changed: the symbols whose own mentions are new, and the names whose
/// definitions are. A link goes by its target's name alone, so no other link can have changed.
/// `None` is the whole scope.
async fn relink(
    conn: &mut PgConnection,
    repo: &str,
    scope: &str,
    only: Option<(&[i64], &[String])>,
    max_fanout: Option<u32>,
) -> Result<()> {
    let (ids, names) = only.unwrap_or_default();
    if only.is_some() && ids.is_empty() && names.is_empty() {
        return Ok(());
    }
    let (stale, mentions, defined): (&[&str], _, _) = if only.is_some() {
        (
            &[
                "DELETE FROM symbol_refs WHERE src = ANY($3)",
                "DELETE FROM symbol_refs r USING symbols d
                 WHERE d.id = r.dst AND d.repo = $1 AND d.scope = $2 AND d.name = ANY($4)",
            ],
            "SELECT s.id, s.name AS own, r.name
             FROM symbols s CROSS JOIN LATERAL unnest(s.refs) AS r(name)
             WHERE s.id = ANY($3)
             UNION
             SELECT s.id, s.name, r.name
             FROM symbols s CROSS JOIN LATERAL unnest(s.refs) AS r(name)
             WHERE s.repo = $1 AND s.scope = $2 AND s.refs && $4 AND r.name = ANY($4)",
            "AND name IN (SELECT name FROM mentions)",
        )
    } else {
        (
            &["DELETE FROM symbol_refs r USING symbols s
               WHERE s.id = r.src AND s.repo = $1 AND s.scope = $2"],
            "SELECT DISTINCT s.id, s.name AS own, r.name
             FROM symbols s CROSS JOIN LATERAL unnest(s.refs) AS r(name)
             WHERE s.repo = $1 AND s.scope = $2",
            "",
        )
    };
    // Postgres has no statistics on rows this transaction wrote, takes them for few, and would
    // compare every mention with every name.
    sqlx::query(
        "SELECT set_config('enable_nestloop', 'off', true), set_config('jit', 'off', true)",
    )
    .execute(&mut *conn)
    .await
    .map_err(ierr)?;
    // Each name's candidates are gathered once, not once per link.
    let insert = format!(
        "WITH mentions AS MATERIALIZED ({mentions}),
              defs AS MATERIALIZED (
                  SELECT name, count(*) AS k, array_agg(id) AS ids FROM symbols
                  WHERE repo = $1 AND scope = $2 {defined} GROUP BY name)
         INSERT INTO symbol_refs (src, dst, weight)
         SELECT m.id, d.id, (1.0 / (n.k - (m.own = m.name)::int))::real
         FROM mentions m JOIN defs n ON n.name = m.name CROSS JOIN LATERAL unnest(n.ids) AS d(id)
         WHERE d.id <> m.id AND ($5::bigint IS NULL OR n.k - (m.own = m.name)::int <= $5)
         ON CONFLICT (src, dst) DO UPDATE SET weight = EXCLUDED.weight"
    );
    for sql in stale.iter().copied().chain([insert.as_str()]) {
        sqlx::query(sql)
            .bind(repo)
            .bind(scope)
            .bind(ids)
            .bind(names)
            .bind(max_fanout.map(i64::from))
            .execute(&mut *conn)
            .await
            .map_err(ierr)?;
    }
    Ok(())
}

/// Keeps at most `max_chars` scalars (at least 1). A truncated value ends with `…`.
pub fn cap_chars(text: String, max_chars: usize) -> String {
    let max_chars = max_chars.max(1);
    if text.chars().count() <= max_chars {
        return text;
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('\u{2026}');
    out
}

/// 1-based inclusive line slice of `bytes`. Missing lines are omitted.
fn line_slice(bytes: &[u8], start_line: u32, end_line: u32) -> String {
    if start_line == 0 || end_line < start_line {
        return String::new();
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return String::new();
    };
    let mut out = String::new();
    for (i, line) in text.split_inclusive('\n').enumerate() {
        let n = i as u32 + 1;
        if n < start_line {
            continue;
        }
        if n > end_line {
            break;
        }
        out.push_str(line);
    }
    out
}

/// A symbol's chunk before the embedding cap: path, qualified name, signature, then its source
/// lines. `bytes` is the whole file the symbol was extracted from.
pub fn chunk_source(path: &str, symbol: &Symbol, bytes: &[u8]) -> String {
    let body = line_slice(bytes, symbol.start_line, symbol.end_line);
    format!("{path}\n{}\n{}\n{body}", symbol.qname, symbol.signature)
}

fn chunk_text(path: &str, symbol: &Symbol, bytes: &[u8]) -> String {
    cap_chars(chunk_source(path, symbol, bytes), MAX_EMBED_CHARS)
}

async fn task_id_for_scope(
    conn: &mut PgConnection,
    repo: &str,
    scope: &str,
) -> Result<Option<TaskId>> {
    if scope == "main" {
        return Ok(None);
    }
    let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM tasks WHERE repo = $1 AND slug = $2")
        .bind(repo)
        .bind(scope)
        .fetch_optional(&mut *conn)
        .await
        .map_err(ierr)?;
    Ok(id.map(TaskId))
}

/// Writers of one scope take turns, until the transaction ends: a merge while an import links
/// would deadlock with it, or leave weights that count the wrong candidates.
async fn lock_scope(conn: &mut PgConnection, repo: &str, scope: &str) -> Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("av.index:{repo}/{scope}"))
        .execute(&mut *conn)
        .await
        .map_err(ierr)?;
    Ok(())
}

/// Any write to a scope makes its recorded change unknown until a complete index records it again.
async fn forget_scope_change(conn: &mut PgConnection, repo: &str, scope: &str) -> Result<()> {
    lock_scope(conn, repo, scope).await?;
    sqlx::query("DELETE FROM index_scopes WHERE repo = $1 AND scope = $2 AND change_id <> $3")
        .bind(repo)
        .bind(scope)
        .bind(UNLINKED)
        .execute(&mut *conn)
        .await
        .map_err(ierr)?;
    Ok(())
}

struct ChunkCtx<'a> {
    repo: &'a str,
    task_id: Option<TaskId>,
    change: Option<&'a ChangeId>,
    path: &'a str,
}

fn symbol_outbox(
    ctx: &ChunkCtx<'_>,
    op: OutboxOp,
    symbol_id: i64,
    text: Option<String>,
) -> NewOutbox {
    NewOutbox {
        kind: SemanticKind::CodeChunk,
        op,
        entity_id: symbol_id.to_string(),
        repo: ctx.repo.to_owned(),
        task_id: ctx.task_id,
        record_id: None,
        symbol_id: Some(SymbolId(symbol_id)),
        convention_id: None,
        path: Some(ctx.path.to_owned()),
        change_id: ctx.change.cloned(),
        superseded: false,
        text,
    }
}

async fn enqueue_symbol(
    conn: &mut PgConnection,
    ctx: &ChunkCtx<'_>,
    op: OutboxOp,
    symbol_id: i64,
    text: Option<String>,
) -> Result<()> {
    margincode_store::PgStore::enqueue(&mut *conn, &symbol_outbox(ctx, op, symbol_id, text))
        .await
        .map_err(|e| AvError::Index(e.to_string()))
}

#[async_trait]
impl CodeIndex for PgIndex {
    async fn index_paths_at(
        &self,
        repo: &str,
        scope: &str,
        change: Option<&ChangeId>,
        embed: bool,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        self.index_paths_inner(repo, scope, change, embed, Links::Now, files)
            .await
    }

    async fn index_paths_unlinked(
        &self,
        repo: &str,
        scope: &str,
        change: Option<&ChangeId>,
        embed: bool,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        self.index_paths_inner(repo, scope, change, embed, Links::Later, files)
            .await
    }

    async fn link_scope(&self, repo: &str, scope: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        lock_scope(&mut tx, repo, scope).await?;
        let unlinked = sqlx::query(
            "DELETE FROM index_scopes WHERE repo = $1 AND scope = $2 AND change_id = $3",
        )
        .bind(repo)
        .bind(scope)
        .bind(UNLINKED)
        .execute(&mut *tx)
        .await
        .map_err(ierr)?
        .rows_affected();
        if unlinked > 0 {
            relink(&mut tx, repo, scope, None, self.max_fanout).await?;
        }
        tx.commit().await.map_err(ierr)
    }

    async fn scope_change(&self, repo: &str, scope: &str) -> Result<Option<ChangeId>> {
        let at: Option<String> =
            sqlx::query_scalar("SELECT change_id FROM index_scopes WHERE repo = $1 AND scope = $2")
                .bind(repo)
                .bind(scope)
                .fetch_optional(&self.pool)
                .await
                .map_err(ierr)?;
        Ok(at.filter(|at| at != UNLINKED).map(ChangeId))
    }

    async fn set_scope_change(&self, repo: &str, scope: &str, change: &ChangeId) -> Result<()> {
        sqlx::query(
            "INSERT INTO index_scopes (repo, scope, change_id) VALUES ($1, $2, $3)
             ON CONFLICT (repo, scope) DO UPDATE SET change_id = EXCLUDED.change_id
             WHERE index_scopes.change_id <> $4",
        )
        .bind(repo)
        .bind(scope)
        .bind(&change.0)
        .bind(UNLINKED)
        .execute(&self.pool)
        .await
        .map_err(ierr)?;
        Ok(())
    }

    async fn ensure_overlay(&self, repo: &str, scope: &str, main_at: &ChangeId) -> Result<()> {
        if scope == "main" {
            return Err(AvError::Invalid("main never has an overlay".into()));
        }
        sqlx::query(
            "INSERT INTO scope_overlays (repo, scope, main_at) VALUES ($1, $2, $3)
             ON CONFLICT (repo, scope) DO NOTHING",
        )
        .bind(repo)
        .bind(scope)
        .bind(&main_at.0)
        .execute(&self.pool)
        .await
        .map_err(ierr)?;
        Ok(())
    }

    async fn overlay_main_at(&self, repo: &str, scope: &str) -> Result<Option<ChangeId>> {
        let at: Option<String> =
            sqlx::query_scalar("SELECT main_at FROM scope_overlays WHERE repo = $1 AND scope = $2")
                .bind(repo)
                .bind(scope)
                .fetch_optional(&self.pool)
                .await
                .map_err(ierr)?;
        Ok(at.map(ChangeId))
    }

    async fn set_overlay_main_at(&self, repo: &str, scope: &str, main_at: &ChangeId) -> Result<()> {
        let n =
            sqlx::query("UPDATE scope_overlays SET main_at = $3 WHERE repo = $1 AND scope = $2")
                .bind(repo)
                .bind(scope)
                .bind(&main_at.0)
                .execute(&self.pool)
                .await
                .map_err(ierr)?
                .rows_affected();
        if n == 0 {
            return Err(AvError::Invalid(format!("no overlay for {repo}/{scope}")));
        }
        Ok(())
    }

    async fn overlay_paths(&self, repo: &str, scope: &str) -> Result<Vec<String>> {
        sqlx::query_scalar(
            "SELECT path FROM index_files WHERE repo = $1 AND scope = $2 ORDER BY path",
        )
        .bind(repo)
        .bind(scope)
        .fetch_all(&self.pool)
        .await
        .map_err(ierr)
    }

    async fn upsert_overlay_paths(
        &self,
        repo: &str,
        scope: &str,
        files: Vec<(String, Vec<u8>)>,
    ) -> Result<IndexStats> {
        self.index_paths_inner(repo, scope, None, false, Links::Never, files)
            .await
    }

    async fn tombstone_overlay_paths(
        &self,
        repo: &str,
        scope: &str,
        paths: &[String],
    ) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        forget_scope_change(&mut tx, repo, scope).await?;
        let task_id = task_id_for_scope(&mut tx, repo, scope).await?;
        let removed = sqlx::query(
            "DELETE FROM symbols WHERE repo = $1 AND scope = $2 AND path = ANY($3) RETURNING id, path",
        )
        .bind(repo)
        .bind(scope)
        .bind(paths)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?;
        for r in &removed {
            let id: i64 = r.try_get("id").map_err(ierr)?;
            let path: String = r.try_get("path").map_err(ierr)?;
            let ctx = ChunkCtx {
                repo,
                task_id,
                change: None,
                path: &path,
            };
            enqueue_symbol(&mut tx, &ctx, OutboxOp::Delete, id, None).await?;
        }
        sqlx::query(
            "INSERT INTO index_files (repo, scope, path, content_hash, deleted)
             SELECT $1, $2, p, '', true FROM unnest($3::text[]) AS p
             ON CONFLICT (repo, scope, path) DO UPDATE
             SET content_hash = '', deleted = true",
        )
        .bind(repo)
        .bind(scope)
        .bind(paths)
        .execute(&mut *tx)
        .await
        .map_err(ierr)?;
        tx.commit().await.map_err(ierr)
    }

    async fn clear_overlay_paths(&self, repo: &str, scope: &str, paths: &[String]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        self.remove_paths(repo, scope, paths).await
    }

    async fn clear_overlay(&self, repo: &str, scope: &str) -> Result<()> {
        let paths = self.overlay_paths(repo, scope).await?;
        if !paths.is_empty() {
            self.remove_paths(repo, scope, &paths).await?;
        }
        Ok(())
    }

    async fn list_code_chunks(&self, repo: Option<&str>) -> Result<Vec<CodeChunk>> {
        let rows = sqlx::query(
            "SELECT symbol_id, repo, scope, path, task_id, change_id, text
             FROM code_chunks
             WHERE $1::text IS NULL OR repo = $1
             ORDER BY symbol_id",
        )
        .bind(repo)
        .fetch_all(&self.pool)
        .await
        .map_err(ierr)?;
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            let task_id: Option<Uuid> = r.try_get("task_id").map_err(ierr)?;
            let change_id: Option<String> = r.try_get("change_id").map_err(ierr)?;
            out.push(CodeChunk {
                symbol_id: SymbolId(r.try_get("symbol_id").map_err(ierr)?),
                repo: r.try_get("repo").map_err(ierr)?,
                scope: r.try_get("scope").map_err(ierr)?,
                path: r.try_get("path").map_err(ierr)?,
                task_id: task_id.map(TaskId),
                change_id: change_id.map(ChangeId),
                text: r.try_get("text").map_err(ierr)?,
            });
        }
        Ok(out)
    }

    async fn chunk_exists(&self, symbol_id: SymbolId) -> Result<bool> {
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM code_chunks WHERE symbol_id = $1)")
            .bind(symbol_id.0)
            .fetch_one(&self.pool)
            .await
            .map_err(ierr)
    }

    async fn remove_paths(&self, repo: &str, scope: &str, paths: &[String]) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        forget_scope_change(&mut tx, repo, scope).await?;
        let task_id = task_id_for_scope(&mut tx, repo, scope).await?;
        let removed = sqlx::query(
            "DELETE FROM symbols WHERE repo = $1 AND scope = $2 AND path = ANY($3) RETURNING id, name, path",
        )
        .bind(repo)
        .bind(scope)
        .bind(paths)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?;
        sqlx::query("DELETE FROM index_files WHERE repo = $1 AND scope = $2 AND path = ANY($3)")
            .bind(repo)
            .bind(scope)
            .bind(paths)
            .execute(&mut *tx)
            .await
            .map_err(ierr)?;
        let mut names = vec![];
        for r in &removed {
            let id: i64 = r.try_get("id").map_err(ierr)?;
            names.push(r.try_get::<String, _>("name").map_err(ierr)?);
            let path: String = r.try_get("path").map_err(ierr)?;
            let ctx = ChunkCtx {
                repo,
                task_id,
                change: None,
                path: &path,
            };
            enqueue_symbol(&mut tx, &ctx, OutboxOp::Delete, id, None).await?;
        }
        relink(&mut tx, repo, scope, Some((&[], &names)), self.max_fanout).await?;
        tx.commit().await.map_err(ierr)
    }

    async fn symbols_in(&self, view: &ScopeView, path: &str) -> Result<Vec<IndexedSymbol>> {
        let (repo, scope) = view.parts();
        let rows = match self.overlay_mask(view).await? {
            None => {
                sqlx::query(&format!(
                    "SELECT {SYMBOL_COLS} FROM symbols WHERE repo = $1 AND scope = $2 AND path = $3 ORDER BY start_line, id"
                ))
                .bind(repo)
                .bind(scope)
                .bind(path)
                .fetch_all(&self.pool)
                .await
                .map_err(ierr)?
            }
            Some(masked) => {
                sqlx::query(&format!(
                    "SELECT {SYMBOL_COLS} FROM symbols
                     WHERE repo = $1 AND path = $3 AND (
                         scope = $2 OR (scope = 'main' AND NOT (path = ANY($4)))
                     )
                     ORDER BY start_line, id"
                ))
                .bind(repo)
                .bind(scope)
                .bind(path)
                .bind(&masked)
                .fetch_all(&self.pool)
                .await
                .map_err(ierr)?
            }
        };
        rows.iter().map(symbol_from_row).collect()
    }

    async fn get_symbols(&self, ids: &[SymbolId]) -> Result<Vec<IndexedSymbol>> {
        let ids: Vec<i64> = ids.iter().map(|s| s.0).collect();
        let rows = sqlx::query(&format!(
            "SELECT {SYMBOL_COLS} FROM symbols WHERE id = ANY($1) ORDER BY id"
        ))
        .bind(&ids)
        .fetch_all(&self.pool)
        .await
        .map_err(ierr)?;
        rows.iter().map(symbol_from_row).collect()
    }

    async fn search_symbols(
        &self,
        view: &ScopeView,
        query: &str,
        limit: usize,
    ) -> Result<Vec<IndexedSymbol>> {
        let (repo, scope) = view.parts();
        if query.trim().is_empty() {
            return Ok(vec![]);
        }
        // position() is a literal substring test, so '%' and '_' in the query need no escaping.
        let q = query.trim();
        let rows = match self.overlay_mask(view).await? {
            None => {
                sqlx::query(&format!(
                    "SELECT {SYMBOL_COLS} FROM symbols
                     WHERE repo = $1 AND scope = $2
                       AND (position(lower($3) in lower(qname)) > 0 OR position(lower($3) in lower(path)) > 0)
                     ORDER BY (lower(qname) = lower($3)) DESC, path COLLATE \"C\", start_line, id
                     LIMIT $4"
                ))
                .bind(repo)
                .bind(scope)
                .bind(q)
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(ierr)?
            }
            Some(masked) => {
                sqlx::query(&format!(
                    "SELECT {SYMBOL_COLS} FROM symbols
                     WHERE repo = $1 AND (
                         scope = $2 OR (scope = 'main' AND NOT (path = ANY($4)))
                     )
                       AND (position(lower($3) in lower(qname)) > 0 OR position(lower($3) in lower(path)) > 0)
                     ORDER BY (lower(qname) = lower($3)) DESC, path COLLATE \"C\", start_line, id
                     LIMIT $5"
                ))
                .bind(repo)
                .bind(scope)
                .bind(q)
                .bind(&masked)
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(ierr)?
            }
        };
        rows.iter().map(symbol_from_row).collect()
    }

    async fn search_code_lexical(
        &self,
        view: &ScopeView,
        terms: &[String],
        limit: usize,
    ) -> Result<Vec<(SymbolId, f32)>> {
        let (repo, scope) = view.parts();
        if terms.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        let mask = self.overlay_mask(view).await?;
        let (n, avgdl) = match &mask {
            None => {
                let (n, avgdl): (i64, Option<f64>) = sqlx::query_as(
                    "SELECT count(*), avg(length(tsv))::float8 FROM code_chunks WHERE repo = $1 AND scope = $2",
                )
                .bind(repo)
                .bind(scope)
                .fetch_one(&self.pool)
                .await
                .map_err(ierr)?;
                (n, avgdl.unwrap_or(1.0).max(1.0))
            }
            // N and avgdl: main's totals, minus masked paths, plus the overlay (small queries over O).
            Some(masked) => {
                let (n_main, sum_main): (i64, f64) = sqlx::query_as(
                    "SELECT count(*), coalesce(sum(length(tsv)), 0)::float8
                     FROM code_chunks WHERE repo = $1 AND scope = 'main'",
                )
                .bind(repo)
                .fetch_one(&self.pool)
                .await
                .map_err(ierr)?;
                let (n_mask, sum_mask): (i64, f64) = sqlx::query_as(
                    "SELECT count(*), coalesce(sum(length(tsv)), 0)::float8
                     FROM code_chunks WHERE repo = $1 AND scope = 'main' AND path = ANY($2)",
                )
                .bind(repo)
                .bind(masked)
                .fetch_one(&self.pool)
                .await
                .map_err(ierr)?;
                let (n_over, sum_over): (i64, f64) = sqlx::query_as(
                    "SELECT count(*), coalesce(sum(length(tsv)), 0)::float8
                     FROM code_chunks WHERE repo = $1 AND scope = $2",
                )
                .bind(repo)
                .bind(scope)
                .fetch_one(&self.pool)
                .await
                .map_err(ierr)?;
                let n = n_main - n_mask + n_over;
                let avgdl = if n > 0 {
                    ((sum_main - sum_mask + sum_over) / n as f64).max(1.0)
                } else {
                    1.0
                };
                (n, avgdl)
            }
        };
        if n == 0 {
            return Ok(vec![]);
        }
        let dfs: Vec<(String, i64)> = match &mask {
            None => sqlx::query_as(
                "SELECT t, count(c.symbol_id) FROM unnest($3::text[]) AS t
                     LEFT JOIN code_chunks c ON c.repo = $1 AND c.scope = $2
                                            AND c.tsv @@ plainto_tsquery('simple', t)
                     GROUP BY t",
            )
            .bind(repo)
            .bind(scope)
            .bind(terms)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?,
            Some(masked) => sqlx::query_as(
                "SELECT t,
                        (SELECT count(*) FROM code_chunks c
                         WHERE c.repo = $1 AND c.scope = 'main'
                           AND c.tsv @@ plainto_tsquery('simple', t))
                      - (SELECT count(*) FROM code_chunks c
                         WHERE c.repo = $1 AND c.scope = 'main' AND c.path = ANY($3)
                           AND c.tsv @@ plainto_tsquery('simple', t))
                      + (SELECT count(*) FROM code_chunks c
                         WHERE c.repo = $1 AND c.scope = $2
                           AND c.tsv @@ plainto_tsquery('simple', t))
                 FROM unnest($4::text[]) AS t",
            )
            .bind(repo)
            .bind(scope)
            .bind(masked)
            .bind(terms)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?,
        };
        let (mut words, mut idfs) = (vec![], vec![]);
        for (t, df) in dfs.into_iter().filter(|(_, df)| *df > 0) {
            let (n, df) = (n as f64, df as f64);
            words.push(t);
            idfs.push(((n - df + 0.5) / (df + 0.5) + 1.0).ln());
        }
        if words.is_empty() {
            return Ok(vec![]);
        }
        // Okapi BM25 (k1 = 1.2, b = 0.75): a term's count in the chunk is the number of its positions,
        // a chunk's length its number of distinct words (cheap, and the same measure for the average).
        // Each chunk's terms are summed in one order: Postgres hands an aggregate its rows in no
        // fixed order, and a float sum depends on it, so copies of one function would tie or not
        // by the plan. Ties go by path, line, then id.
        let rows: Vec<(i64, f64)> = match &mask {
            None => {
                sqlx::query_as(
                    "SELECT c.symbol_id,
                            sum(w.idf * tf.n * 2.2 / (tf.n + 1.2 * (0.25 + 0.75 * length(c.tsv) / $6)) ORDER BY w.t)::float8 AS s
                     FROM code_chunks c
                     JOIN symbols y ON y.id = c.symbol_id
                     JOIN unnest($3::text[], $4::float8[]) AS w(t, idf)
                       ON c.tsv @@ plainto_tsquery('simple', w.t)
                     CROSS JOIN LATERAL (
                         SELECT coalesce(sum(coalesce(array_length(u.positions, 1), 1)), 1)::float8 AS n
                         FROM unnest(c.tsv) AS u WHERE u.lexeme = w.t
                     ) AS tf
                     WHERE c.repo = $1 AND c.scope = $2
                     GROUP BY c.symbol_id, c.path, y.start_line
                     ORDER BY s DESC, c.path COLLATE \"C\", y.start_line, c.symbol_id
                     LIMIT $5",
                )
                .bind(repo)
                .bind(scope)
                .bind(&words)
                .bind(&idfs)
                .bind(limit as i64)
                .bind(avgdl)
                .fetch_all(&self.pool)
                .await
                .map_err(ierr)?
            }
            Some(masked) => sqlx::query_as(
                "SELECT c.symbol_id,
                        sum(w.idf * tf.n * 2.2 / (tf.n + 1.2 * (0.25 + 0.75 * length(c.tsv) / $7)) ORDER BY w.t)::float8 AS s
                 FROM code_chunks c
                 JOIN symbols y ON y.id = c.symbol_id
                 JOIN unnest($3::text[], $4::float8[]) AS w(t, idf)
                   ON c.tsv @@ plainto_tsquery('simple', w.t)
                 CROSS JOIN LATERAL (
                     SELECT coalesce(sum(coalesce(array_length(u.positions, 1), 1)), 1)::float8 AS n
                     FROM unnest(c.tsv) AS u WHERE u.lexeme = w.t
                 ) AS tf
                 WHERE c.repo = $1 AND (
                     c.scope = $2 OR (c.scope = 'main' AND NOT (c.path = ANY($6)))
                 )
                 GROUP BY c.symbol_id, c.path, y.start_line
                 ORDER BY s DESC, c.path COLLATE \"C\", y.start_line, c.symbol_id
                 LIMIT $5",
            )
            .bind(repo)
            .bind(scope)
            .bind(&words)
            .bind(&idfs)
            .bind(limit as i64)
            .bind(masked)
            .bind(avgdl)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?,
        };
        Ok(rows
            .into_iter()
            .map(|(id, s)| (SymbolId(id), s as f32))
            .collect())
    }

    async fn resolve(&self, view: &ScopeView, anchor: &Anchor) -> Result<AnchorResolution> {
        let (repo, scope) = view.parts();
        let mask = self.overlay_mask(view).await?;
        if let Some(q) = &anchor.symbol {
            let hit: Option<(i64,)> = match &mask {
                None => {
                    sqlx::query_as(
                        "SELECT id FROM symbols WHERE repo = $1 AND scope = $2 AND path = $3 AND qname = $4",
                    )
                    .bind(repo)
                    .bind(scope)
                    .bind(&anchor.path)
                    .bind(q)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(ierr)?
                }
                Some(masked) => sqlx::query_as(
                    "SELECT id FROM symbols
                     WHERE repo = $1 AND path = $3 AND qname = $4 AND (
                         scope = $2 OR (scope = 'main' AND NOT (path = ANY($5)))
                     )",
                )
                .bind(repo)
                .bind(scope)
                .bind(&anchor.path)
                .bind(q)
                .bind(masked)
                .fetch_optional(&self.pool)
                .await
                .map_err(ierr)?,
            };
            if let Some((id,)) = hit {
                return Ok(AnchorResolution::Symbol(SymbolId(id)));
            }
        }
        // PathOnly only when a non-deleted file row is in the view; a tombstone means the path is
        // gone in H → Stale.
        let alive: Option<(i32,)> = match &mask {
            None => sqlx::query_as(
                "SELECT 1 FROM index_files
                     WHERE repo = $1 AND scope = $2 AND path = $3 AND NOT deleted",
            )
            .bind(repo)
            .bind(scope)
            .bind(&anchor.path)
            .fetch_optional(&self.pool)
            .await
            .map_err(ierr)?,
            Some(masked) => sqlx::query_as(
                "SELECT 1 FROM index_files
                 WHERE repo = $1 AND path = $3 AND NOT deleted AND (
                     scope = $2 OR (scope = 'main' AND NOT (path = ANY($4)))
                 )",
            )
            .bind(repo)
            .bind(scope)
            .bind(&anchor.path)
            .bind(masked)
            .fetch_optional(&self.pool)
            .await
            .map_err(ierr)?,
        };
        Ok(match alive {
            Some(_) => AnchorResolution::PathOnly(anchor.path.clone()),
            None => AnchorResolution::Stale,
        })
    }

    async fn neighbors(
        &self,
        view: &ScopeView,
        seeds: &[SymbolId],
        hops: u8,
    ) -> Result<Vec<(SymbolId, u8)>> {
        if seeds.is_empty() || hops == 0 {
            return Ok(vec![]);
        }
        let seed_ids: Vec<i64> = seeds.iter().map(|s| s.0).collect();
        let limit = hops.min(MAX_HOPS) as i32;
        let (repo, scope) = view.parts();
        let mask = self.overlay_mask(view).await?;
        // Empty O: view equals main; seeds are main ids. Use the plain walk so packs stay fast.
        let plain = match &mask {
            None => true,
            Some(m) => m.is_empty(),
        };
        let rows = if plain {
            sqlx::query(
                "WITH RECURSIVE walk(id, hops) AS (
                     SELECT unnest($1::bigint[]), 0
                   UNION
                     SELECT CASE WHEN e.src = w.id THEN e.dst ELSE e.src END, w.hops + 1
                     FROM walk w JOIN symbol_refs e ON (e.src = w.id OR e.dst = w.id)
                     WHERE w.hops < $2
                 )
                 SELECT id, MIN(hops) AS hops FROM walk WHERE NOT (id = ANY($1))
                 GROUP BY id ORDER BY MIN(hops), id",
            )
            .bind(&seed_ids)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?
        } else {
            let masked = mask.as_ref().expect("non-plain has a mask");
            sqlx::query(&format!(
                "WITH RECURSIVE
                 {},
                 walk(id, hops) AS (
                     SELECT unnest($4::bigint[]), 0
                   UNION
                     SELECT CASE WHEN e.src = w.id THEN e.dst ELSE e.src END, w.hops + 1
                     FROM walk w JOIN pairs e ON (e.src = w.id OR e.dst = w.id)
                     WHERE w.hops < $5
                 )
                 SELECT id, MIN(hops) AS hops FROM walk WHERE NOT (id = ANY($4))
                 GROUP BY id ORDER BY MIN(hops), id",
                view_pairs(self.max_fanout)
            ))
            .bind(repo)
            .bind(scope)
            .bind(masked)
            .bind(&seed_ids)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?
        };
        rows.iter()
            .map(|r| {
                Ok((
                    SymbolId(r.try_get("id").map_err(ierr)?),
                    r.try_get::<i32, _>("hops").map_err(ierr)? as u8,
                ))
            })
            .collect()
    }
    async fn symbol_scope(&self, id: SymbolId) -> Result<Option<(String, String)>> {
        sqlx::query_as("SELECT repo, scope FROM symbols WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(ierr)
    }

    async fn drop_scope(&self, repo: &str, scope: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(ierr)?;
        forget_scope_change(&mut tx, repo, scope).await?;
        let task_id = task_id_for_scope(&mut tx, repo, scope).await?;
        let chunks: Vec<(i64, String)> = sqlx::query_as(
            "SELECT symbol_id, path FROM code_chunks WHERE repo = $1 AND scope = $2
             ORDER BY symbol_id",
        )
        .bind(repo)
        .bind(scope)
        .fetch_all(&mut *tx)
        .await
        .map_err(ierr)?;
        let deletes: Vec<NewOutbox> = chunks
            .iter()
            .map(|(id, path)| {
                let ctx = ChunkCtx {
                    repo,
                    task_id,
                    change: None,
                    path,
                };
                symbol_outbox(&ctx, OutboxOp::Delete, *id, None)
            })
            .collect();
        margincode_store::PgStore::enqueue_many(&mut *tx, &deletes)
            .await
            .map_err(|e| AvError::Index(e.to_string()))?;
        // edges and chunks go with their symbols (ON DELETE CASCADE)
        for table in ["symbols", "index_files", "index_scopes", "scope_overlays"] {
            sqlx::query(&format!(
                "DELETE FROM {table} WHERE repo = $1 AND scope = $2"
            ))
            .bind(repo)
            .bind(scope)
            .execute(&mut *tx)
            .await
            .map_err(ierr)?;
        }
        tx.commit().await.map_err(ierr)
    }

    async fn prune_parse_cache(&self) -> Result<u64> {
        // keyed `<content sha256>:<ext>`; kept while any scope holds a file with that content
        let done = sqlx::query(
            "DELETE FROM parse_cache p WHERE NOT EXISTS (
                 SELECT 1 FROM index_files f WHERE f.content_hash = split_part(p.cache_key, ':', 1))",
        )
        .execute(&self.pool)
        .await
        .map_err(ierr)?;
        Ok(done.rows_affected())
    }

    async fn defined_as(
        &self,
        repo: &str,
        names: &[String],
        most: i64,
    ) -> Result<Vec<(String, String)>> {
        sqlx::query_as(
            "SELECT path, qname FROM (
               SELECT path, qname, count(*) OVER (PARTITION BY name) AS share FROM symbols
               WHERE repo = $1 AND scope = 'main' AND name = ANY($2) AND kind <> 'constant'
             ) q WHERE share <= $3 ORDER BY path, qname",
        )
        .bind(repo)
        .bind(names)
        .bind(most)
        .fetch_all(&self.pool)
        .await
        .map_err(ierr)
    }

    async fn in_degree(
        &self,
        view: &ScopeView,
        ids: &[SymbolId],
    ) -> Result<HashMap<SymbolId, u32>> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let ids: Vec<i64> = ids.iter().map(|s| s.0).collect();
        let (repo, scope) = view.parts();
        let mask = self.overlay_mask(view).await?;
        let plain = match &mask {
            None => true,
            Some(m) => m.is_empty(),
        };
        let rows: Vec<(i64, i64)> = if plain {
            sqlx::query_as(&format!(
                "SELECT dst, {} FROM symbol_refs WHERE dst = ANY($1) GROUP BY dst",
                degree_of_weights()
            ))
            .bind(&ids)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?
        } else {
            let masked = mask.as_ref().expect("non-plain has a mask");
            sqlx::query_as(&format!(
                "WITH
                 {},
                 -- a name several symbols share weighs 1/k per edge, as the stored edges do, so
                 -- a rebuilt scope and an overlay view count alike
                 edges AS (
                     SELECT p.src, p.dst,
                            1.0::float8 / (SELECT count(*) FROM view_syms v2
                                           WHERE v2.name = d.name AND v2.id <> p.src) AS weight
                     FROM pairs p JOIN view_syms d ON d.id = p.dst
                 )
                 SELECT dst, {} FROM edges WHERE dst = ANY($4) GROUP BY dst",
                view_pairs(self.max_fanout),
                degree_of_weights()
            ))
            .bind(repo)
            .bind(scope)
            .bind(masked)
            .bind(&ids)
            .fetch_all(&self.pool)
            .await
            .map_err(ierr)?
        };
        Ok(rows
            .into_iter()
            .map(|(id, n)| (SymbolId(id), n as u32))
            .collect())
    }
}
