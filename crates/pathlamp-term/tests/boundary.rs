//! Hard rule: only pathlamp-term writes escape sequences, so no other
//! crate may use crossterm, the library that writes them for it
//! (pathlamp-tui will be the one exception, for ratatui's backend).

use std::fs;
use std::path::{Path, PathBuf};

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every file under `dir` that `wanted` accepts, recursively.
fn files(dir: &Path, wanted: &dyn Fn(&Path) -> bool, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, wanted, found);
        } else if wanted(&path) {
            found.push(path);
        }
    }
}

/// The files `wanted` accepts, in every crate that may not use
/// crossterm, that mention it.
fn mentions_crossterm_outside_codeless_term(wanted: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(crates_dir()).unwrap() {
        let krate = entry.unwrap().path();
        let allowed = ["pathlamp-term", "pathlamp-tui"];
        if !krate.is_dir() || allowed.iter().any(|name| krate.ends_with(name)) {
            continue;
        }
        files(&krate, wanted, &mut found);
    }
    found
        .into_iter()
        .filter(|path| fs::read_to_string(path).unwrap().contains("crossterm"))
        .collect()
}

#[test]
fn no_other_crate_depends_on_crossterm() {
    assert_eq!(
        mentions_crossterm_outside_codeless_term(&|p| p.ends_with("Cargo.toml")),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn no_other_crate_calls_crossterm() {
    assert_eq!(
        mentions_crossterm_outside_codeless_term(&|p| { p.extension().is_some_and(|e| e == "rs") }),
        Vec::<PathBuf>::new()
    );
}
