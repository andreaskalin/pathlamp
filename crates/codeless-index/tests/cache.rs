//! The index on disk, in a temporary cache directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use codeless_index::{FileEntry, Index, SourceName, Stamp, cache};
use codeless_model::{Location, Symbol, SymbolKind, SymbolRole};
use codeless_text::{Pos, Range};
use serde_json::Value;

const SOURCE: &str = "scopes/test";

/// A fresh cache directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-index-cache-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// The cache directory, which does not exist until something is
    /// saved.
    fn cache(&self) -> PathBuf {
        self.0.join("cache").join("codeless")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pos(offset: usize, line: usize, col: usize) -> Pos {
    Pos { offset, line, col }
}

fn sample() -> Index {
    let mut index = Index::new();
    index.insert(
        "/p/src/main.rs",
        FileEntry {
            stamp: Stamp {
                mtime: 1_700_000_000_123_456_789,
                size: 120,
            },
            source: Some(SourceName::TreeSitter),
            symbols: vec![
                Symbol {
                    name: "dispatch".to_owned(),
                    kind: SymbolKind::Function,
                    role: SymbolRole::Definition,
                    location: Location::new("/p/src/main.rs", pos(3, 1, 4)),
                    extent: Some(Range {
                        start: pos(0, 1, 1),
                        end: pos(40, 3, 2),
                    }),
                    level: 2,
                    stale: None,
                },
                Symbol {
                    name: "größe".to_owned(),
                    kind: SymbolKind::Constant,
                    role: SymbolRole::Reference,
                    location: Location::new("/p/src/main.rs", pos(60, 5, 9)),
                    extent: None,
                    level: 1,
                    stale: None,
                },
            ],
        },
    );
    index.insert(
        "/p/tools/run.jl",
        FileEntry {
            stamp: Stamp { mtime: 7, size: 3 },
            source: Some(SourceName::Scopes),
            symbols: Vec::new(),
        },
    );
    index.insert(
        "/p/notes.txt",
        FileEntry {
            stamp: Stamp { mtime: -5, size: 0 },
            source: None,
            symbols: Vec::new(),
        },
    );
    index
}

fn root() -> &'static Path {
    Path::new("/p")
}

#[test]
fn a_saved_index_loads_as_it_was() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    assert_eq!(
        cache::load(&scratch.cache(), root(), SOURCE),
        Some(sample())
    );
}

#[test]
fn the_cache_of_a_root_is_one_json_file_under_index_named_by_the_root() {
    let scratch = Scratch::new();
    let cache_dir = scratch.cache();
    let file = cache::file(&cache_dir, root());
    assert_eq!(file.parent(), Some(cache_dir.join("index").as_path()));
    assert_eq!(file.extension().and_then(|e| e.to_str()), Some("json"));
    assert_eq!(file, cache::file(&cache_dir, root()), "the name is stable");
    assert_ne!(file, cache::file(&cache_dir, Path::new("/p2")));
    assert!(!file.exists());
    cache::save(&cache_dir, root(), SOURCE, &sample()).unwrap();
    let saved: Vec<PathBuf> = fs::read_dir(cache_dir.join("index"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(saved, [file], "one file, and nothing left beside it");
}

#[test]
fn the_file_names_its_source_and_root_and_each_file_with_mtime_size_and_symbols() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    let text = fs::read_to_string(cache::file(&scratch.cache(), root())).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["source"], SOURCE);
    assert_eq!(json["root"], "/p");
    let files = json["files"].as_object().unwrap();
    assert_eq!(files.len(), 3);
    let main = &files["/p/src/main.rs"];
    assert_eq!(main["mtime"], 1_700_000_000_123_456_789_i64);
    assert_eq!(main["size"], 120);
    let symbols = main["symbols"].as_array().unwrap();
    assert_eq!(symbols.len(), 2);
    assert_eq!(symbols[0]["name"], "dispatch");
    assert_eq!(symbols[0]["kind"], "function");
    assert_eq!(symbols[0]["role"], "definition");
    assert_eq!(files["/p/notes.txt"]["mtime"], -5);
    assert_eq!(files["/p/notes.txt"]["symbols"], serde_json::json!([]));
}

#[test]
fn the_file_is_of_the_second_version_and_each_file_names_the_source_that_read_it() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    let text = fs::read_to_string(cache::file(&scratch.cache(), root())).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["version"], 2);
    let files = &json["files"];
    assert_eq!(files["/p/src/main.rs"]["source"], "tree-sitter");
    assert_eq!(files["/p/tools/run.jl"]["source"], "scopes");
    assert!(
        files["/p/notes.txt"].get("source").is_none(),
        "no source read a file with no language"
    );
}

/// A file written before the second version, whose files name no
/// source.
#[test]
fn a_cache_of_the_first_version_is_no_cache() {
    let scratch = Scratch::new();
    let file = cache::file(&scratch.cache(), root());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let first = serde_json::json!({
        "version": 1,
        "source": SOURCE,
        "root": "/p",
        "files": {"/p/a.rs": {"mtime": 1, "size": 1, "symbols": []}},
    });
    fs::write(&file, first.to_string()).unwrap();
    assert_eq!(cache::load(&scratch.cache(), root(), SOURCE), None);
    let second = first
        .to_string()
        .replacen("\"version\":1", "\"version\":2", 1);
    fs::write(&file, second).unwrap();
    assert!(
        cache::load(&scratch.cache(), root(), SOURCE).is_some(),
        "the same file of the second version is one"
    );
}

#[test]
fn saving_again_replaces_the_cache() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    let mut smaller = sample();
    smaller.remove("/p/src/main.rs");
    cache::save(&scratch.cache(), root(), SOURCE, &smaller).unwrap();
    assert_eq!(cache::load(&scratch.cache(), root(), SOURCE), Some(smaller));
}

#[test]
fn each_root_has_its_own_cache() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    cache::save(&scratch.cache(), Path::new("/q"), SOURCE, &Index::new()).unwrap();
    assert_eq!(
        cache::load(&scratch.cache(), root(), SOURCE),
        Some(sample())
    );
    assert_eq!(
        cache::load(&scratch.cache(), Path::new("/q"), SOURCE),
        Some(Index::new())
    );
}

#[test]
fn there_is_no_cache_where_none_was_saved() {
    let scratch = Scratch::new();
    assert_eq!(cache::load(&scratch.cache(), root(), SOURCE), None);
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    assert_eq!(cache::load(&scratch.cache(), Path::new("/q"), SOURCE), None);
}

#[test]
fn a_cache_of_another_source_is_no_cache() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    assert_eq!(cache::load(&scratch.cache(), root(), "scopes/other"), None);
}

#[test]
fn a_cache_written_for_another_root_is_no_cache() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    let other = Path::new("/q");
    fs::copy(
        cache::file(&scratch.cache(), root()),
        cache::file(&scratch.cache(), other),
    )
    .unwrap();
    assert_eq!(cache::load(&scratch.cache(), other, SOURCE), None);
}

#[test]
fn a_damaged_cache_is_no_cache() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    let file = cache::file(&scratch.cache(), root());
    let whole = fs::read_to_string(&file).unwrap();
    for damaged in ["", "{", "[]", &whole[..whole.len() / 2], "\u{0}\u{1}"] {
        fs::write(&file, damaged).unwrap();
        assert_eq!(
            cache::load(&scratch.cache(), root(), SOURCE),
            None,
            "{damaged:?}"
        );
    }
    let other_format = whole.replacen("\"version\":2", "\"version\":3", 1);
    assert_ne!(other_format, whole, "the file says which format it is");
    fs::write(&file, other_format).unwrap();
    assert_eq!(cache::load(&scratch.cache(), root(), SOURCE), None);
    fs::write(&file, whole).unwrap();
    assert_eq!(
        cache::load(&scratch.cache(), root(), SOURCE),
        Some(sample())
    );
}

#[test]
fn a_cache_directory_that_cannot_be_made_is_an_error_and_loads_nothing() {
    let scratch = Scratch::new();
    let blocked = scratch.0.join("file");
    fs::write(&blocked, "").unwrap();
    assert!(cache::save(&blocked, root(), SOURCE, &sample()).is_err());
    assert_eq!(cache::load(&blocked, root(), SOURCE), None);
}

/// An index of `files` files of forty symbols each, all named `name`.
fn sized(name: &str, files: usize) -> Index {
    let mut index = Index::new();
    for file in 0..files {
        let path = format!("/p/{name}/file{file:03}.rs");
        let symbols = (0..40)
            .map(|line| Symbol {
                name: name.to_owned(),
                kind: SymbolKind::Function,
                role: SymbolRole::Definition,
                location: Location::new(path.as_str(), pos(line * 20, line + 1, 1)),
                extent: None,
                level: 1,
                stale: None,
            })
            .collect();
        let stamp = Stamp { mtime: 1, size: 1 };
        let entry = FileEntry {
            stamp,
            source: Some(SourceName::Scopes),
            symbols,
        };
        index.insert(&path, entry);
    }
    index
}

/// Two writers of one process on one root never write through one
/// another: each save is whole. With one name beside the cache for
/// every writer of a process, as it was, two of them truncate and
/// fill the same file and one renames what the other is still
/// writing; this test then fails nearly always, and only nearly,
/// which is why it has no red commit of its own.
#[test]
fn writers_of_one_process_on_one_root_each_leave_a_whole_cache() {
    let scratch = Scratch::new();
    let cache_dir = scratch.cache();
    let candidates = [sized("first", 60), sized("second", 90), sized("third", 120)];
    let (candidates, cache_dir) = (&candidates, &cache_dir);
    std::thread::scope(|scope| {
        for index in candidates {
            scope.spawn(move || {
                for _ in 0..25 {
                    cache::save(cache_dir, root(), SOURCE, index).unwrap();
                    let loaded = cache::load(cache_dir, root(), SOURCE);
                    assert!(
                        loaded.is_some_and(|loaded| candidates.contains(&loaded)),
                        "a cache that is not one writer's whole index"
                    );
                }
            });
        }
    });
    let left: Vec<PathBuf> = fs::read_dir(cache_dir.join("index"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        left,
        [cache::file(cache_dir, root())],
        "nothing left beside it"
    );
}

#[test]
fn the_name_of_a_roots_cache_is_the_same_in_every_build() {
    let file = cache::file(Path::new("/c"), Path::new("/project"));
    assert_eq!(file, Path::new("/c/index/ef9693b34ad52be0.json"));
}

#[test]
fn a_file_changed_before_1970_has_a_negative_stamp() {
    let scratch = Scratch::new();
    let path = scratch.0.join("old.rs");
    fs::write(&path, "fn old() {}\n").unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(UNIX_EPOCH - Duration::from_secs(5))
        .unwrap();
    let stamp = Stamp::of(&fs::metadata(&path).unwrap());
    assert_eq!(
        stamp,
        Stamp {
            mtime: -5_000_000_000,
            size: 12
        }
    );
}

#[test]
fn the_cache_directories_and_the_file_are_private_to_the_reader() {
    let scratch = Scratch::new();
    cache::save(&scratch.cache(), root(), SOURCE, &sample()).unwrap();
    for path in [
        scratch.cache(),
        scratch.cache().join("index"),
        cache::file(&scratch.cache(), root()),
    ] {
        assert!(
            codeless_platform::private::is_private(&path).unwrap(),
            "{path:?}"
        );
    }
}
