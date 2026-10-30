//! The index on disk: one JSON file per root under `<cache>/index/`,
//! named by a hash of the root's path. It holds the id of the source
//! that found the symbols and, per file, its stamp, the name of the
//! source that read it, and its symbols. A file
//! that is missing, unreadable, damaged, written for another root or
//! by another source is no cache at all: nothing here fails for what
//! the cache holds, and deleting it only costs the next index.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use codeless_model::{Location, Symbol, SymbolKind, SymbolRole};
use codeless_text::{Pos, Range};
use serde::{Deserialize, Serialize};

use crate::{FileEntry, Index, SourceName, Stamp};

/// The format of the file. A file of another version is no cache;
/// version 1 had no source per file.
const VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct Stored<'a> {
    version: u32,
    source: Cow<'a, str>,
    root: Cow<'a, str>,
    files: BTreeMap<Cow<'a, str>, StoredFile<'a>>,
}

#[derive(Serialize, Deserialize)]
struct StoredFile<'a> {
    mtime: i64,
    size: u64,
    /// The source that read the file; none for a file no source covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<SourceName>,
    symbols: Vec<StoredSymbol<'a>>,
}

/// A symbol without its path, which is its file's.
#[derive(Serialize, Deserialize)]
struct StoredSymbol<'a> {
    name: Cow<'a, str>,
    kind: SymbolKind,
    role: SymbolRole,
    pos: Pos,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    extent: Option<Range>,
    level: u8,
}

/// Where the cache of the tree at `root` lies under the cache
/// directory `cache`: `root` is the tree's canonical path.
pub fn file(cache: &Path, root: &Path) -> PathBuf {
    let name = crate::hash([root.as_os_str().as_encoded_bytes()]);
    cache.join("index").join(format!("{name:016x}.json"))
}

/// The cached index of the tree at `root` as the source `source`
/// found it; `None` when there is no such cache.
pub fn load(cache: &Path, root: &Path, source: &str) -> Option<Index> {
    let bytes = fs::read(file(cache, root)).ok()?;
    let stored: Stored = serde_json::from_slice(&bytes).ok()?;
    if stored.version != VERSION || stored.source != source || stored.root != root.to_string_lossy()
    {
        return None;
    }
    let mut index = Index::new();
    for (path, file) in stored.files {
        let symbols = file
            .symbols
            .into_iter()
            .map(|symbol| Symbol {
                name: symbol.name.into_owned(),
                kind: symbol.kind,
                role: symbol.role,
                location: Location::new(&*path, symbol.pos),
                extent: symbol.extent,
                level: symbol.level,
            })
            .collect();
        let stamp = Stamp {
            mtime: file.mtime,
            size: file.size,
        };
        index.insert(
            &path,
            FileEntry {
                stamp,
                source: file.source,
                symbols,
            },
        );
    }
    Some(index)
}

/// Writes `index`, found by the source `source`, as the cache of the
/// tree at `root`, in place of any other: the file is whole or absent
/// at every moment, since it is written beside itself, under a name
/// of this write's own, and renamed.
pub fn save(cache: &Path, root: &Path, source: &str, index: &Index) -> io::Result<()> {
    let stored = Stored {
        version: VERSION,
        source: source.into(),
        root: root.to_string_lossy(),
        files: index
            .files()
            .map(|(path, entry)| (path.into(), stored_file(entry)))
            .collect(),
    };
    let file = file(cache, root);
    fs::create_dir_all(cache.join("index"))?;
    // A name no other write has: two jobs of one process may write
    // the cache of one root at once.
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let write_number = WRITES.fetch_add(1, Ordering::Relaxed);
    let beside = file.with_extension(format!("{}.{write_number}.tmp", std::process::id()));
    let written = write(&beside, &stored).and_then(|()| fs::rename(&beside, &file));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

fn stored_file(entry: &FileEntry) -> StoredFile<'_> {
    StoredFile {
        mtime: entry.stamp.mtime,
        size: entry.stamp.size,
        source: entry.source,
        symbols: entry
            .symbols
            .iter()
            .map(|symbol| StoredSymbol {
                name: symbol.name.as_str().into(),
                kind: symbol.kind,
                role: symbol.role,
                pos: symbol.location.pos,
                extent: symbol.extent,
                level: symbol.level,
            })
            .collect(),
    }
}

fn write(path: &Path, stored: &Stored) -> io::Result<()> {
    let mut out = BufWriter::new(File::create(path)?);
    serde_json::to_writer(&mut out, stored)?;
    out.flush()
}
