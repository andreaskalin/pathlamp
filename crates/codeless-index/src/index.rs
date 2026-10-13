//! The index: the symbols of each file, and the files of each name.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::ops::Bound;
use std::time::UNIX_EPOCH;

use codeless_model::{Symbol, SymbolRole};

/// What a file looked like when its symbols were extracted. A file
/// with the same stamp is taken to have the same symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// Nanoseconds since the Unix epoch; negative before it.
    pub mtime: i64,
    /// Bytes.
    pub size: u64,
}

impl Stamp {
    /// The stamp of the file `metadata` describes.
    pub fn of(metadata: &Metadata) -> Stamp {
        let mtime = metadata
            .modified()
            .map_or(0, |time| match time.duration_since(UNIX_EPOCH) {
                Ok(after) => i64::try_from(after.as_nanos()).unwrap_or(i64::MAX),
                Err(before) => i64::try_from(before.duration().as_nanos()).map_or(i64::MIN, |n| -n),
            });
        Stamp {
            mtime,
            size: metadata.len(),
        }
    }
}

/// One file of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub stamp: Stamp,
    /// The file's definitions and references, in source order.
    pub symbols: Vec<Symbol>,
}

/// How [`Index::lookup`] compares names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    /// The name itself.
    Exact,
    /// Every name that starts with the text.
    Prefix,
}

/// The symbols of a tree, by file and by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    files: BTreeMap<String, FileEntry>,
    /// Per role, the files that have a symbol of each name.
    names: [BTreeMap<String, BTreeSet<String>>; 2],
}

impl Index {
    /// An index of no files.
    pub fn new() -> Self {
        Index::default()
    }

    /// Puts the file at `path` in the index, in place of what the
    /// index had for it.
    pub fn insert(&mut self, path: &str, entry: FileEntry) {
        self.remove(path);
        for symbol in &entry.symbols {
            self.names[slot(symbol.role)]
                .entry(symbol.name.clone())
                .or_default()
                .insert(path.to_owned());
        }
        self.files.insert(path.to_owned(), entry);
    }

    /// Takes the file at `path` out of the index, with its names.
    pub fn remove(&mut self, path: &str) -> Option<FileEntry> {
        let entry = self.files.remove(path)?;
        for symbol in &entry.symbols {
            let names = &mut self.names[slot(symbol.role)];
            if let Some(files) = names.get_mut(&symbol.name) {
                files.remove(path);
                if files.is_empty() {
                    names.remove(&symbol.name);
                }
            }
        }
        Some(entry)
    }

    /// The file at `path`, if the index has it.
    pub fn file(&self, path: &str) -> Option<&FileEntry> {
        self.files.get(path)
    }

    /// Every file, in path order.
    pub fn files(&self) -> impl Iterator<Item = (&str, &FileEntry)> {
        self.files
            .iter()
            .map(|(path, entry)| (path.as_str(), entry))
    }

    /// How many files the index has.
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// How many symbols, definitions and references, the index has.
    pub fn symbol_count(&self) -> usize {
        self.files.values().map(|entry| entry.symbols.len()).sum()
    }

    /// The symbols of `role` named `name`, or whose name starts with
    /// it: by name, then path, then position, `limit` at most.
    pub fn lookup(
        &self,
        name: &str,
        role: SymbolRole,
        matching: Match,
        limit: usize,
    ) -> Vec<&Symbol> {
        self.names[slot(role)]
            .range::<str, _>((Bound::Included(name), Bound::Unbounded))
            .take_while(|(found, _)| match matching {
                Match::Exact => found.as_str() == name,
                Match::Prefix => found.starts_with(name),
            })
            .flat_map(|(found, files)| {
                files.iter().flat_map(move |path| {
                    self.files[path]
                        .symbols
                        .iter()
                        .filter(move |symbol| symbol.role == role && symbol.name == *found)
                })
            })
            .take(limit)
            .collect()
    }
}

/// Where a role's names are kept.
fn slot(role: SymbolRole) -> usize {
    match role {
        SymbolRole::Definition => 0,
        SymbolRole::Reference => 1,
    }
}
