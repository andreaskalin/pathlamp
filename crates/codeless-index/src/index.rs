//! The index: the symbols of each file, and the files of each name.

use std::collections::BTreeMap;
use std::fs::Metadata;
use std::ops::Bound;
use std::time::UNIX_EPOCH;

use codeless_model::{Symbol, SymbolRole};

use crate::SourceName;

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
    /// The source that read the file; `None` for a file in a language
    /// no source covers, which has no symbols.
    pub source: Option<SourceName>,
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
    /// Per role and name, the files that have such a symbol, and
    /// where in each file's list those symbols are.
    names: [BTreeMap<String, BTreeMap<String, Vec<usize>>>; 2],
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
        for (at, symbol) in entry.symbols.iter().enumerate() {
            let files = self.names[slot(symbol.role)]
                .entry(symbol.name.clone())
                .or_default();
            match files.get_mut(path) {
                Some(places) => places.push(at),
                None => {
                    files.insert(path.to_owned(), vec![at]);
                }
            }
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

    /// The symbols of `role` named `name`, or whose name starts with
    /// it: by name, then path, then position. Nothing is looked at
    /// before it is asked for, so a caller that wants the first few
    /// of many takes them and pays for no more.
    pub fn lookup<'a>(
        &'a self,
        name: &'a str,
        role: SymbolRole,
        matching: Match,
    ) -> impl Iterator<Item = &'a Symbol> + 'a {
        self.names[slot(role)]
            .range::<str, _>((Bound::Included(name), Bound::Unbounded))
            .take_while(move |(found, _)| match matching {
                Match::Exact => found.as_str() == name,
                Match::Prefix => found.starts_with(name),
            })
            .flat_map(|(_, files)| files)
            .flat_map(|(path, places)| {
                let symbols = &self.files[path].symbols;
                places.iter().map(move |at| &symbols[*at])
            })
    }
}

/// Where a role's names are kept.
fn slot(role: SymbolRole) -> usize {
    match role {
        SymbolRole::Definition => 0,
        SymbolRole::Reference => 1,
    }
}
