//! The history of a project's searches: what `search.history` lists and
//! `search.recall` repeats. An [`Entry`] is a query as it was given;
//! [`push`] keeps the list newest first, without a repeat of the newest
//! query, and no longer than its cap. A list is kept in one JSON file
//! per project in a state directory, which is an argument: this crate
//! reads no environment. This module does I/O: it reads and writes
//! that file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// One search as it was started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub pattern: String,
    pub mode: String,
    pub case: String,
    pub word: bool,
    pub scope: String,
    /// The directory searched, relative to the project root; absolute
    /// when it lies outside the project. `None`: the project root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
    pub ignore: bool,
    /// When it was started, in seconds since the Unix epoch.
    pub at: u64,
}

impl Entry {
    /// Whether `other` is the same query: everything but when.
    pub fn repeats(&self, other: &Entry) -> bool {
        Entry {
            at: other.at,
            ..self.clone()
        } == *other
    }
}

/// Puts `entry` first in `entries`: when it repeats the newest it
/// replaces it (with the later time), and the list keeps at most `cap`
/// entries (at least one), the oldest evicted first.
pub fn push(entries: &mut Vec<Entry>, entry: Entry, cap: usize) {
    if entries.first().is_some_and(|newest| newest.repeats(&entry)) {
        entries.remove(0);
    }
    entries.insert(0, entry);
    entries.truncate(cap.max(1));
}

/// The file that holds the history of the project `key` under the state
/// directory `dir`.
pub fn file(dir: &Path, key: &str) -> PathBuf {
    dir.join("search-history").join(format!("{key}.json"))
}

/// The history of the project `key`, newest first; a missing or
/// malformed file is an empty history, not an error.
pub fn load(dir: &Path, key: &str) -> Vec<Entry> {
    fs::read(file(dir, key))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes `entries` as the history of the project `key`, creating the
/// directory, in place of what was there: the file is whole or absent
/// at every moment, since it is written beside itself, under a name of
/// this write's own, and renamed.
pub fn save(dir: &Path, key: &str, entries: &[Entry]) -> io::Result<()> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let file = file(dir, key);
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let number = WRITES.fetch_add(1, Ordering::Relaxed);
    let beside = file.with_extension(format!("{}.{number}.tmp", std::process::id()));
    let written = serde_json::to_vec(entries)
        .map_err(io::Error::other)
        .and_then(|bytes| fs::write(&beside, bytes))
        .and_then(|()| fs::rename(&beside, &file));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn entry(pattern: &str, at: u64) -> Entry {
        Entry {
            pattern: pattern.into(),
            mode: "plain".into(),
            case: "smart".into(),
            word: false,
            scope: "subtree".into(),
            path: None,
            types: None,
            ignore: true,
            at,
        }
    }

    fn patterns(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.pattern.as_str()).collect()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "codeless-search-history-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_pushed_entry_is_the_newest() {
        let mut entries = Vec::new();
        push(&mut entries, entry("a", 1), 10);
        push(&mut entries, entry("b", 2), 10);
        assert_eq!(patterns(&entries), ["b", "a"]);
    }

    #[test]
    fn the_newest_query_repeated_is_one_entry_with_the_later_time() {
        let mut entries = Vec::new();
        push(&mut entries, entry("a", 1), 10);
        push(&mut entries, entry("a", 5), 10);
        assert_eq!(entries, [entry("a", 5)]);
    }

    #[test]
    fn the_same_pattern_with_another_option_is_another_entry() {
        let mut entries = Vec::new();
        push(&mut entries, entry("a", 1), 10);
        let mut sensitive = entry("a", 2);
        sensitive.case = "sensitive".into();
        push(&mut entries, sensitive, 10);
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn a_query_that_is_not_the_newest_is_added_again() {
        let mut entries = Vec::new();
        push(&mut entries, entry("a", 1), 10);
        push(&mut entries, entry("b", 2), 10);
        push(&mut entries, entry("a", 3), 10);
        assert_eq!(patterns(&entries), ["a", "b", "a"]);
    }

    #[test]
    fn the_oldest_is_evicted_past_the_cap() {
        let mut entries = Vec::new();
        for (at, pattern) in ["a", "b", "c", "d"].into_iter().enumerate() {
            push(&mut entries, entry(pattern, at as u64), 3);
        }
        assert_eq!(patterns(&entries), ["d", "c", "b"]);
    }

    #[test]
    fn a_cap_of_nothing_keeps_the_newest() {
        let mut entries = Vec::new();
        push(&mut entries, entry("a", 1), 0);
        push(&mut entries, entry("b", 2), 0);
        assert_eq!(patterns(&entries), ["b"]);
    }

    #[test]
    fn a_list_saved_is_loaded_as_it_was() {
        let dir = scratch("round");
        let mut with_options = entry("b", 2);
        with_options.path = Some("crates".into());
        with_options.types = Some(vec!["rust".into()]);
        let entries = vec![with_options, entry("a", 1)];
        save(&dir, "key", &entries).unwrap();
        assert_eq!(load(&dir, "key"), entries);
        assert_eq!(file(&dir, "key"), dir.join("search-history/key.json"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_project_has_its_own_file() {
        let dir = scratch("keys");
        save(&dir, "one", &[entry("a", 1)]).unwrap();
        assert!(load(&dir, "two").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_or_malformed_file_is_an_empty_list() {
        let dir = scratch("broken");
        assert!(load(&dir, "key").is_empty());
        fs::create_dir_all(dir.join("search-history")).unwrap();
        for text in ["", "not json", "{\"pattern\": 1}", "[{\"pattern\": 1}]"] {
            fs::write(file(&dir, "key"), text).unwrap();
            assert!(load(&dir, "key").is_empty(), "{text:?}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_directories_and_the_file_are_private_to_the_reader() {
        let dir = scratch("private").join("state");
        save(&dir, "key", &[entry("a", 1)]).unwrap();
        for path in [dir.clone(), dir.join("search-history"), file(&dir, "key")] {
            assert!(
                codeless_platform::private::is_private(&path).unwrap(),
                "{path:?}"
            );
        }
        fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn saving_leaves_only_the_file() {
        let dir = scratch("atomic");
        save(&dir, "key", &[entry("a", 1)]).unwrap();
        save(&dir, "key", &[entry("b", 2)]).unwrap();
        let names: Vec<_> = fs::read_dir(dir.join("search-history"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["key.json"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saving_under_a_file_is_an_error_not_a_panic() {
        let dir = scratch("blocked");
        fs::write(dir.join("search-history"), "").unwrap();
        assert!(save(&dir, "key", &[entry("a", 1)]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    proptest! {
        #[test]
        fn any_sequence_of_queries_keeps_the_list_unrepeated_capped_and_newest_first(
            queries in prop::collection::vec((0..3usize, 0..2usize, 0..4u64), 0..40),
            cap in 1..8usize,
        ) {
            let mut entries = Vec::new();
            let mut at = 0;
            for (pattern, case, step) in queries {
                at += step;
                let mut query = entry(["a", "b", "c"][pattern], at);
                query.case = ["smart", "sensitive"][case].into();
                push(&mut entries, query, cap);
                prop_assert!(entries.len() <= cap);
                prop_assert!(entries.windows(2).all(|w| !w[0].repeats(&w[1])));
                prop_assert!(entries.windows(2).all(|w| w[0].at >= w[1].at));
            }
        }
    }
}
