//! The history of a project's searches: what `search.history` lists and
//! `search.recall` repeats. An [`Entry`] is a query as it was given;
//! [`push`] keeps the list newest first, without a repeat of the newest
//! query, and no longer than its cap. A list is kept in one JSON file
//! per project in a state directory, which is an argument: this crate
//! reads no environment. This module does I/O: it reads and writes
//! that file.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pathlamp_fs::{Kept, Lock, NotWritten, lock_kept, read_kept, write_kept};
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

/// The history `kept`, with the searches of `unwritten`, newest first,
/// put in at their times: what was in neither list twice in a row stays
/// so, and the list keeps at most `cap` entries (at least one). With
/// nothing unwritten it is `kept` as it is.
pub fn merge(mut kept: Vec<Entry>, unwritten: &[Entry], cap: usize) -> Vec<Entry> {
    if unwritten.is_empty() {
        return kept;
    }
    kept.splice(0..0, unwritten.iter().cloned());
    // Stable: of two searches in one second the unwritten stays first.
    kept.sort_by_key(|entry| Reverse(entry.at));
    kept.dedup_by(|older, newer| newer.repeats(older));
    kept.truncate(cap.max(1));
    kept
}

/// The directory of the histories below a state directory.
const KIND: &str = "search-history";

/// The file that holds the history of the project `key` under the state
/// directory `dir`.
pub fn file(dir: &Path, key: &str) -> PathBuf {
    dir.join(KIND).join(format!("{key}.json"))
}

/// The lock to hold from [`load`] to [`save`], as [`lock_kept`] gives
/// it.
pub fn lock(dir: &Path, patience: Duration) -> Option<Lock> {
    lock_kept(dir, KIND, patience)
}

/// What is at the place of the history of the project `key`, newest
/// first.
pub fn load(dir: &Path, key: &str) -> Kept<Vec<Entry>> {
    read_kept(&file(dir, key), parse)
}

/// Writes `entries` as the history of the project `key`, in place of what
/// was there, as [`write_kept`] does.
pub fn save(dir: &Path, key: &str, entries: &[Entry]) -> Result<(), NotWritten> {
    let file = file(dir, key);
    let bytes = serde_json::to_vec(entries).map_err(|error| NotWritten::Failed {
        file: file.clone(),
        error: std::io::Error::other(error),
    })?;
    write_kept(dir, &file, &bytes, |there| parse(there).is_some())
}

fn parse(bytes: &[u8]) -> Option<Vec<Entry>> {
    serde_json::from_slice(bytes).ok()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use proptest::prelude::*;

    use super::*;

    fn loaded(dir: &Path, key: &str) -> Vec<Entry> {
        match load(dir, key) {
            Kept::Read(entries) => entries,
            other => panic!("{other:?}"),
        }
    }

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

    fn scratch(name: &str) -> (tempfile::TempDir, PathBuf) {
        let handle = tempfile::Builder::new()
            .prefix(&format!("pathlamp-search-history-{name}-"))
            .tempdir()
            .unwrap();
        let dir = handle.path().to_owned();
        (handle, dir)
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
    fn the_unwritten_are_put_in_at_their_times_within_the_cap_without_a_repeat() {
        let kept = vec![entry("c", 5), entry("a", 1)];
        let unwritten = [entry("d", 7), entry("c", 3), entry("b", 2)];
        let merged = merge(kept.clone(), &unwritten, 3);
        assert_eq!(merged, [entry("d", 7), entry("c", 5), entry("b", 2)]);
        assert_eq!(merge(kept.clone(), &[], 1), kept);
    }

    #[test]
    fn a_list_saved_is_loaded_as_it_was() {
        let (_tmp, dir) = scratch("round");
        let mut with_options = entry("b", 2);
        with_options.path = Some("crates".into());
        with_options.types = Some(vec!["rust".into()]);
        let entries = vec![with_options, entry("a", 1)];
        save(&dir, "key", &entries).unwrap();
        assert_eq!(loaded(&dir, "key"), entries);
        assert_eq!(file(&dir, "key"), dir.join("search-history/key.json"));
    }

    #[test]
    fn a_project_has_its_own_file() {
        let (_tmp, dir) = scratch("keys");
        save(&dir, "one", &[entry("a", 1)]).unwrap();
        assert!(matches!(load(&dir, "two"), Kept::Missing));
    }

    #[test]
    fn a_missing_file_and_a_malformed_one_are_told_apart() {
        let (_tmp, dir) = scratch("broken");
        assert!(matches!(load(&dir, "key"), Kept::Missing));
        fs::create_dir_all(dir.join("search-history")).unwrap();
        for text in ["", "not json", "{\"pattern\": 1}", "[{\"pattern\": 1}]"] {
            fs::write(file(&dir, "key"), text).unwrap();
            assert!(matches!(load(&dir, "key"), Kept::Damaged(_)), "{text:?}");
        }
    }

    #[test]
    fn the_directories_and_the_file_are_private_to_the_reader() {
        let (_tmp, root) = scratch("private");
        let dir = root.join("state");
        save(&dir, "key", &[entry("a", 1)]).unwrap();
        for path in [dir.clone(), dir.join("search-history"), file(&dir, "key")] {
            assert!(
                pathlamp_platform::private::is_private(&path).unwrap(),
                "{path:?}"
            );
        }
    }

    #[test]
    fn saving_leaves_only_the_file() {
        let (_tmp, dir) = scratch("atomic");
        save(&dir, "key", &[entry("a", 1)]).unwrap();
        save(&dir, "key", &[entry("b", 2)]).unwrap();
        let names: Vec<_> = fs::read_dir(dir.join("search-history"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["key.json"]);
    }

    #[test]
    fn saving_under_a_file_is_an_error_not_a_panic() {
        let (_tmp, dir) = scratch("blocked");
        fs::write(dir.join("search-history"), "").unwrap();
        assert!(save(&dir, "key", &[entry("a", 1)]).is_err());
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
