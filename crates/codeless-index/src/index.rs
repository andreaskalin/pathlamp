//! The index: the symbols of each file, and the files of each name.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;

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
    pub fn of(_metadata: &Metadata) -> Stamp {
        todo!("Stamp::of")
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
    pub fn insert(&mut self, _path: &str, _entry: FileEntry) {
        todo!("Index::insert")
    }

    /// Takes the file at `path` out of the index, with its names.
    pub fn remove(&mut self, _path: &str) -> Option<FileEntry> {
        todo!("Index::remove")
    }

    /// The file at `path`, if the index has it.
    pub fn file(&self, _path: &str) -> Option<&FileEntry> {
        todo!("Index::file")
    }

    /// Every file, in path order.
    pub fn files(&self) -> impl Iterator<Item = (&str, &FileEntry)> {
        self.files
            .iter()
            .map(|(path, entry)| (path.as_str(), entry))
    }

    /// How many files the index has.
    pub fn file_count(&self) -> usize {
        todo!("Index::file_count")
    }

    /// How many symbols, definitions and references, the index has.
    pub fn symbol_count(&self) -> usize {
        todo!("Index::symbol_count")
    }

    /// The symbols of `role` named `name`, or whose name starts with
    /// it: by name, then path, then position, `limit` at most.
    pub fn lookup(
        &self,
        _name: &str,
        _role: SymbolRole,
        _matching: Match,
        _limit: usize,
    ) -> Vec<&Symbol> {
        let _ = &self.names;
        todo!("Index::lookup")
    }
}
