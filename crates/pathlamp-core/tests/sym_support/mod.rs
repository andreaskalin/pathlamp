//! What the `sym.index` and `sym.search` tests share: a project in a
//! temporary directory of its own, with a cache directory beside it,
//! and a symbol source that counts and can be held.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use pathlamp_core::Session;
use pathlamp_index::{Found, SourceName, Sources, SymbolSource};
use serde_json::{Value, json};

/// The modification time, in seconds since the epoch, that
/// [`write`] gives a file.
pub const WRITTEN: u64 = 1_700_000_000;

/// A fresh directory holding a project and a cache directory, removed
/// when dropped.
pub struct Scratch {
    dir: PathBuf,
    _temp: Option<tempfile::TempDir>,
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let temp = tempfile::Builder::new()
            .prefix(&format!("pathlamp-sym-{name}-"))
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        Scratch::made(&dir, Some(temp))
    }

    /// A scratch directory for a static fixture, which is never dropped:
    /// a directory of this process under the target directory, which
    /// `cargo clean` removes. The first call also removes the directories
    /// of that name that earlier processes left, when they are more than
    /// a day old.
    pub fn fixed(name: &str) -> Scratch {
        let prefix = format!("pathlamp-sym-{name}-");
        let parent = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let day = Duration::from_secs(24 * 60 * 60);
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > day);
            if old && entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let dir = parent.join(format!("{prefix}{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch::made(&dir, None)
    }

    fn made(dir: &Path, temp: Option<tempfile::TempDir>) -> Scratch {
        // Each tree is a project of its own: a `.git` marks its root,
        // and the walk never enters it.
        for tree in ["project", "other"] {
            fs::create_dir_all(dir.join(tree).join(".git")).unwrap();
        }
        Scratch {
            dir: fs::canonicalize(dir).unwrap(),
            _temp: temp,
        }
    }

    /// The project's root, canonical.
    pub fn root(&self) -> PathBuf {
        self.dir.join("project")
    }

    /// The root of a second project beside the first, canonical.
    pub fn other_root(&self) -> PathBuf {
        self.dir.join("other")
    }

    /// A file of the project, as the index names it.
    pub fn path(&self, file: &str) -> String {
        self.root().join(file).to_string_lossy().into_owned()
    }

    /// A cache directory called `name`; nothing creates it but a cache
    /// being written.
    pub fn cache_named(&self, name: &str) -> PathBuf {
        self.dir.join(name).join("codeless")
    }

    pub fn cache(&self) -> PathBuf {
        self.cache_named("cache")
    }

    /// The cache files there are in the cache directory `cache`.
    pub fn cache_files_in(&self, cache: &Path) -> Vec<PathBuf> {
        fs::read_dir(cache.join("index"))
            .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
            .unwrap_or_default()
    }

    /// The one cache file of the cache directory `cache`, parsed.
    pub fn cached_in(&self, cache: &Path) -> Value {
        let files = self.cache_files_in(cache);
        assert_eq!(files.len(), 1, "{files:?}");
        serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap()
    }

    pub fn cached(&self) -> Value {
        self.cached_in(&self.cache())
    }

    /// A session whose index cache is this scratch's, and whose
    /// current document is the project's directory: what it searches
    /// is the project.
    pub fn session(&self) -> Session {
        self.session_caching(Some(self.cache()))
    }

    /// Like [`session`](Self::session), caching in `cache`; `None`
    /// for nowhere.
    pub fn session_caching(&self, cache: Option<PathBuf>) -> Session {
        let mut session = Session::new();
        session.set_cache_dir(cache);
        call(
            &mut session,
            "doc.open",
            json!({"path": self.root().to_str().unwrap()}),
        );
        session
    }
}

/// Writes `file` of the tree at `root`, modified at [`WRITTEN`].
pub fn write(root: &Path, file: &str, content: &str) {
    write_at(root, file, content, WRITTEN);
}

/// Writes `file` of the tree at `root`, modified at `seconds` since
/// the epoch: no test waits for the clock to tell two versions apart.
pub fn write_at(root: &Path, file: &str, content: &str, seconds: u64) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, content).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .unwrap();
}

pub const MAIN_RS: &str = "\
fn dispatch(command: &str) {
    display(command);
}

fn display(text: &str) {
    let _ = text;
}

fn main() {
    dispatch(\"open\");
}
";

pub const RUN_PY: &str = "\
def dispatch(command):
    return discard(command)


def discard(command):
    return None
";

pub const SERVER_GO: &str = "\
package server

func Serve() {
\thandle()
}

func handle() {
}
";

/// How many symbols the project's four walked files have: three
/// definitions and two calls in `main.rs`, two and one in `run.py`,
/// two and one in `server.go`, none in `notes.txt`.
pub const PROJECT_SYMBOLS: u64 = 11;

/// The project of the acceptance criteria: five files in three
/// languages, two of them defining `dispatch`, one ignored by
/// `.gitignore`, one `.txt`. Four are walked.
pub fn project(scratch: &Scratch) -> PathBuf {
    let root = scratch.root();
    write(&root, ".gitignore", "build/\n");
    write(&root, "src/main.rs", MAIN_RS);
    write(&root, "tools/run.py", RUN_PY);
    write(&root, "server.go", SERVER_GO);
    write(&root, "build/gen.rs", "fn dispatch() {}\n");
    write(&root, "notes.txt", "dispatch is defined twice\n");
    root
}

pub fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Lets the held index job of `session` through and waits for it to
/// end: the job writes its cache into the scratch directory, which a
/// test then removes only when nothing writes into it any more.
pub fn finish_index(session: &mut Session, source: &Instrumented) {
    let index = index_job(session);
    source.release();
    session.wait_job(&index, None).unwrap();
}

/// The id of the running `sym.index` job of `session`.
pub fn index_job(session: &mut Session) -> String {
    let jobs = call(session, "job.list", json!({}))["jobs"].clone();
    let running = jobs
        .as_array()
        .unwrap()
        .iter()
        .find(|job| job["state"] == "running" && job["command"] == "sym.index")
        .unwrap_or_else(|| panic!("no running index job in {jobs}"));
    running["job"].as_str().unwrap().to_owned()
}

/// Runs `sym.index` with `params` and waits for its result.
pub fn index(session: &mut Session, params: Value) -> Value {
    let handle = call(session, "sym.index", params);
    assert_eq!(handle["state"], "running", "{handle}");
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, None)
        .unwrap_or_else(|e| panic!("sym.index: {e:?}"))
}

/// Runs `sym.index` on the tree at `root`.
pub fn index_root(session: &mut Session, root: &Path) -> Value {
    index(session, json!({"path": root.to_str().unwrap()}))
}

/// What `sym.search` found, as `file:line kind name` with each file
/// relative to `root`.
pub fn found(root: &Path, result: &Value) -> Vec<String> {
    result["symbols"]
        .as_array()
        .unwrap_or_else(|| panic!("{result}"))
        .iter()
        .map(|symbol| {
            let path = Path::new(symbol["location"]["path"].as_str().unwrap());
            format!(
                "{}:{} {} {}",
                path.strip_prefix(root)
                    .unwrap_or_else(|_| panic!("{} is outside the root", path.display()))
                    .display(),
                symbol["location"]["pos"]["line"],
                symbol["kind"].as_str().unwrap(),
                symbol["name"].as_str().unwrap()
            )
        })
        .collect()
}

/// The build's symbol source, counting the texts it is asked for and
/// holding each until the gate is open.
pub struct Instrumented {
    inner: Sources,
    extracted: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
    /// Raised when a text is asked for, held or not.
    asked: Condvar,
    /// Run when the first text is asked for: the files after it have
    /// not been read by then.
    at_first: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Instrumented {
    /// A source that holds nothing.
    pub fn counting() -> Arc<Instrumented> {
        Instrumented::new(true)
    }

    /// A source that holds every text until [`release`](Self::release).
    pub fn held() -> Arc<Instrumented> {
        Instrumented::new(false)
    }

    fn new(open: bool) -> Arc<Instrumented> {
        Arc::new(Instrumented {
            inner: Sources::shipped(),
            extracted: AtomicUsize::new(0),
            open: Mutex::new(open),
            opened: Condvar::new(),
            asked: Condvar::new(),
            at_first: Mutex::new(None),
        })
    }

    /// Sets what runs when the first text is asked for.
    pub fn at_first(&self, hook: impl FnOnce() + Send + 'static) {
        *self.at_first.lock().unwrap() = Some(Box::new(hook));
    }

    /// How many texts the source was asked the symbols of.
    pub fn extracted(&self) -> usize {
        self.extracted.load(Ordering::SeqCst)
    }

    /// Lets every held and later text through.
    pub fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }

    /// Waits until a worker has asked for a text: its job is running.
    pub fn until_asked(&self) {
        let mut open = self.open.lock().unwrap();
        while self.extracted() == 0 {
            open = self.asked.wait(open).unwrap();
        }
    }
}

impl SymbolSource for Instrumented {
    fn id(&self) -> String {
        self.inner.id()
    }

    fn symbols(&self, path: &str, language: &str, text: &str) -> Option<Vec<Found>> {
        if let Some(hook) = self.at_first.lock().unwrap().take() {
            hook();
        }
        let mut open = self.open.lock().unwrap();
        self.extracted.fetch_add(1, Ordering::SeqCst);
        self.asked.notify_all();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
        drop(open);
        self.inner.symbols(path, language, text)
    }

    fn which(&self, language: &str) -> Option<SourceName> {
        self.inner.which(language)
    }
}
