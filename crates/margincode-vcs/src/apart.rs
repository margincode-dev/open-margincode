//! The repository's store for work that must not open the store's files.
//!
//! What reads a workspace's files may meet a symlink that whoever works there just put in, so it
//! runs confined to the workspace ([`crate::confined`]): a link to the store, which holds the other
//! tasks' work, opens nothing. jj writes each file it reads to the store at once, so its store is an
//! [`Apart`]: it hands every request to threads made before the limit, which touch the store and
//! never open a path of the workspace.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::task::{Context, Poll};

use async_trait::async_trait;
use futures::io::{AsyncRead, AsyncReadExt as _};
use futures::stream::BoxStream;
use jj_lib::backend::{
    Backend, BackendError, BackendResult, ChangeId, Commit, CommitId, CopyHistory, CopyId,
    CopyRecord, FileId, RelatedCopy, SigningFn, SymlinkId, Tree, TreeId,
};
use jj_lib::merged_tree::MergedTree;
use jj_lib::repo_path::{RepoPath, RepoPathBuf};
use jj_lib::signing::Signer;
use jj_lib::store::Store;
use margincode_core::Result;
use pollster::block_on;

/// Threads at the store: as many as walk a workspace.
const HANDS: usize = 4;
/// A file goes to the store in pieces of this size: the git backend holds it whole already.
const PIECE: usize = 64 * 1024;
/// A file larger than this is taken in one at a time; the others wait at this size.
const LARGE: usize = 16 * 1024 * 1024;

type Job = Box<dyn FnOnce(&Arc<Store>) + Send>;

/// Runs `f` with a store that is `store`, reached through threads with the limits of this one.
/// Past `f` the store given answers nothing.
pub(crate) fn with_store<T>(
    store: &Arc<Store>,
    f: impl FnOnce(&Arc<Store>) -> Result<T>,
) -> Result<T> {
    let (jobs, queue) = mpsc::channel();
    let queue = Mutex::new(queue);
    let large = Arc::new(Mutex::new(()));
    let apart = Store::new(
        Box::new(Apart {
            store: store.clone(),
            jobs: jobs.clone(),
            large,
        }),
        // it writes no commit, so it signs none
        Signer::new(None, vec![]),
        store.merge_options().clone(),
    );
    std::thread::scope(|s| {
        for _ in 0..HANDS {
            s.spawn(|| {
                while let Some(job) = next(&queue) {
                    // jj panicked: the one who asked gets an error, the others still an answer
                    let _ = catch_unwind(AssertUnwindSafe(|| job(store)));
                }
            });
        }
        let _done = Done(jobs);
        f(&apart)
    })
}

/// `tree` as `store` has it.
pub(crate) fn in_store(store: &Arc<Store>, tree: &MergedTree) -> MergedTree {
    MergedTree::new(
        store.clone(),
        tree.tree_ids().clone(),
        tree.labels().clone(),
    )
}

fn next(queue: &Mutex<mpsc::Receiver<Option<Job>>>) -> Option<Job> {
    let queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
    queue.recv().ok().flatten()
}

/// Sends the threads home, also when the work panicked: the scope waits for them.
struct Done(mpsc::Sender<Option<Job>>);

impl Drop for Done {
    fn drop(&mut self) {
        for _ in 0..HANDS {
            let _ = self.0.send(None);
        }
    }
}

struct Apart {
    store: Arc<Store>,
    jobs: mpsc::Sender<Option<Job>>,
    large: Arc<Mutex<()>>,
}

impl std::fmt::Debug for Apart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Apart").field(&self.store).finish()
    }
}

impl Apart {
    fn ask<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Arc<Store>) -> BackendResult<T> + Send + 'static,
    ) -> BackendResult<T> {
        self.start(work)?.recv().map_err(|_| gone())?
    }

    fn start<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Arc<Store>) -> BackendResult<T> + Send + 'static,
    ) -> BackendResult<mpsc::Receiver<BackendResult<T>>> {
        let (reply, answer) = mpsc::channel();
        let job: Job = Box::new(move |store| {
            let _ = reply.send(work(store));
        });
        self.jobs.send(Some(job)).map_err(|_| gone())?;
        Ok(answer)
    }
}

fn gone() -> BackendError {
    BackendError::Other("the store did not answer".into())
}

/// A file on its way to the store. Only a piece shorter than [`PIECE`] ends it.
struct Pieces {
    from: mpsc::Receiver<Vec<u8>>,
    piece: Vec<u8>,
    at: usize,
    last: bool,
}

impl AsyncRead for Pieces {
    /// Waits for the next piece on this thread, which is the store's own.
    fn poll_read(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        if self.at == self.piece.len() && !self.last {
            match self.from.recv() {
                Ok(piece) => {
                    self.last = piece.len() < PIECE;
                    (self.piece, self.at) = (piece, 0);
                }
                Err(_) => return Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into())),
            }
        }
        let n = buf.len().min(self.piece.len() - self.at);
        buf[..n].copy_from_slice(&self.piece[self.at..self.at + n]);
        self.at += n;
        Poll::Ready(Ok(n))
    }
}

fn unused<T>(what: &str) -> BackendResult<T> {
    Err(BackendError::Unsupported(format!(
        "{what} while a workspace is read"
    )))
}

#[async_trait]
impl Backend for Apart {
    fn name(&self) -> &str {
        self.store.backend().name()
    }

    fn commit_id_length(&self) -> usize {
        self.store.backend().commit_id_length()
    }

    fn change_id_length(&self) -> usize {
        self.store.backend().change_id_length()
    }

    fn root_commit_id(&self) -> &CommitId {
        self.store.backend().root_commit_id()
    }

    fn root_change_id(&self) -> &ChangeId {
        self.store.backend().root_change_id()
    }

    fn empty_tree_id(&self) -> &TreeId {
        self.store.backend().empty_tree_id()
    }

    fn concurrency(&self) -> usize {
        self.store.backend().concurrency()
    }

    async fn read_file(
        &self,
        path: &RepoPath,
        id: &FileId,
    ) -> BackendResult<Pin<Box<dyn AsyncRead + Send>>> {
        let (path, id) = (path.to_owned(), id.clone());
        self.ask(move |s| block_on(s.backend().read_file(&path, &id)))
    }

    async fn write_file(
        &self,
        path: &RepoPath,
        contents: &mut (dyn AsyncRead + Send + Unpin),
    ) -> BackendResult<FileId> {
        let (pieces, from) = mpsc::sync_channel(1);
        let path = path.to_owned();
        let answer = self.start(move |s| {
            let mut file = Pieces {
                from,
                piece: vec![],
                at: 0,
                last: false,
            };
            block_on(s.backend().write_file(&path, &mut file))
        })?;
        let mut large: Option<MutexGuard<'_, ()>> = None;
        let mut sent = 0;
        // read here, on the thread that may read the workspace
        loop {
            let mut piece = Vec::new();
            let read = block_on((&mut *contents).take(PIECE as u64).read_to_end(&mut piece));
            // returning drops `pieces` before its last one, so nothing is written
            let read = read.map_err(|e| BackendError::Other(e.into()))?;
            sent += read;
            if sent > LARGE && large.is_none() {
                large = Some(self.large.lock().unwrap_or_else(PoisonError::into_inner));
            }
            if pieces.send(piece).is_err() || read < PIECE {
                break;
            }
        }
        answer.recv().map_err(|_| gone())?
    }

    async fn read_symlink(&self, path: &RepoPath, id: &SymlinkId) -> BackendResult<String> {
        let (path, id) = (path.to_owned(), id.clone());
        self.ask(move |s| block_on(s.backend().read_symlink(&path, &id)))
    }

    async fn write_symlink(&self, path: &RepoPath, target: &str) -> BackendResult<SymlinkId> {
        let (path, target) = (path.to_owned(), target.to_owned());
        self.ask(move |s| block_on(s.backend().write_symlink(&path, &target)))
    }

    async fn read_copy(&self, _id: &CopyId) -> BackendResult<CopyHistory> {
        unused("reading a copy")
    }

    async fn write_copy(&self, _copy: &CopyHistory) -> BackendResult<CopyId> {
        unused("writing a copy")
    }

    async fn get_related_copies(&self, _id: &CopyId) -> BackendResult<Vec<RelatedCopy>> {
        unused("reading copies")
    }

    async fn read_tree(&self, path: &RepoPath, id: &TreeId) -> BackendResult<Tree> {
        let (path, id) = (path.to_owned(), id.clone());
        // through the store's cache, warm from the snapshots before
        self.ask(move |s| Ok(block_on(s.get_tree(path, &id))?.data().clone()))
    }

    async fn write_tree(&self, path: &RepoPath, contents: &Tree) -> BackendResult<TreeId> {
        let (path, tree) = (path.to_owned(), contents.clone());
        self.ask(move |s| Ok(block_on(s.write_tree(&path, tree))?.id().clone()))
    }

    async fn read_commit(&self, id: &CommitId) -> BackendResult<Commit> {
        let id = id.clone();
        self.ask(move |s| block_on(s.backend().read_commit(&id)))
    }

    async fn write_commit(
        &self,
        _contents: Commit,
        _sign_with: Option<&mut SigningFn>,
    ) -> BackendResult<(CommitId, Commit)> {
        unused("writing a commit")
    }

    fn get_copy_records(
        &self,
        _paths: Option<&[RepoPathBuf]>,
        _root: &CommitId,
        _head: &CommitId,
    ) -> BackendResult<BoxStream<'_, BackendResult<CopyRecord>>> {
        unused("reading copies")
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use jj_lib::simple_backend::SimpleBackend;
    use jj_lib::tree_merge::MergeOptions;

    use super::*;

    fn store(dir: &std::path::Path) -> Arc<Store> {
        let merge = MergeOptions {
            hunk_level: jj_lib::files::FileMergeHunkLevel::Line,
            same_change: jj_lib::merge::SameChange::Accept,
        };
        let backend = Box::new(SimpleBackend::init(dir));
        Store::new(backend, Signer::new(None, vec![]), merge)
    }

    fn path() -> &'static RepoPath {
        RepoPath::from_internal_string("f").unwrap()
    }

    #[test]
    fn a_file_of_any_size_arrives_whole() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        with_store(&store, |apart| {
            for size in [0, 1, PIECE - 1, PIECE, PIECE + 1, 3 * PIECE] {
                let bytes: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
                let id = block_on(apart.write_file(path(), &mut bytes.as_slice())).unwrap();
                let mut back = Vec::new();
                let mut file = block_on(store.read_file(path(), &id)).unwrap();
                block_on(file.read_to_end(&mut back)).unwrap();
                assert!(back == bytes, "{size} bytes");
            }
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_request_that_panics_is_an_error_and_the_next_is_answered() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        with_store(&store, |apart| {
            let backend = apart.backend_impl::<Apart>().unwrap();
            for _ in 0..2 * HANDS {
                backend.ask::<()>(|_| panic!("in a test")).unwrap_err();
            }
            block_on(apart.write_file(path(), &mut &b"x"[..])).unwrap();
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_to_its_end_is_an_error() {
        struct Breaks(usize);
        impl AsyncRead for Breaks {
            fn poll_read(
                mut self: Pin<&mut Self>,
                _: &mut Context<'_>,
                buf: &mut [u8],
            ) -> Poll<io::Result<usize>> {
                if self.0 == 0 {
                    return Poll::Ready(Err(io::Error::other("the disk")));
                }
                let n = buf.len().min(self.0);
                self.0 -= n;
                Poll::Ready(Ok(n))
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        with_store(&store, |apart| {
            for good in [0, 10, PIECE, 2 * PIECE + 1] {
                let e = block_on(apart.write_file(path(), &mut Breaks(good))).unwrap_err();
                assert!(matches!(&e, BackendError::Other(e) if e.to_string() == "the disk"));
            }
            Ok(())
        })
        .unwrap();
    }

    /// `left` bytes, counted in `held` as they are read.
    struct Counted<'a> {
        left: usize,
        held: &'a AtomicUsize,
        most: &'a AtomicUsize,
    }

    impl AsyncRead for Counted<'_> {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &mut [u8],
        ) -> Poll<io::Result<usize>> {
            let n = buf.len().min(self.left);
            self.left -= n;
            let now = self.held.fetch_add(n, Ordering::SeqCst) + n;
            self.most.fetch_max(now, Ordering::SeqCst);
            Poll::Ready(Ok(n))
        }
    }

    #[test]
    fn large_files_are_taken_in_one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path());
        let (held, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let size = 2 * LARGE;
        with_store(&store, |apart| {
            std::thread::scope(|s| {
                for _ in 0..HANDS {
                    s.spawn(|| {
                        let mut file = Counted {
                            left: size,
                            held: &held,
                            most: &most,
                        };
                        block_on(apart.write_file(path(), &mut file)).unwrap();
                        held.fetch_sub(size, Ordering::SeqCst);
                    });
                }
            });
            Ok(())
        })
        .unwrap();
        // one that is done is counted until its thread says so, so two may overlap
        let bound = 2 * size + (HANDS - 2) * (LARGE + PIECE);
        assert!(most.load(Ordering::SeqCst) <= bound, "{most:?}");
    }
}
