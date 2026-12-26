//! The documents that say which Rust is needed say the `rust-version`
//! of `Cargo.toml`.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

/// `rust-version` of the workspace.
fn ours() -> String {
    let manifest = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = \""))
        .and_then(|rest| rest.split('"').next())
        .expect("rust-version in Cargo.toml")
        .to_string()
}

/// Every `1.x` that `text` gives as a version of Rust: the number after
/// the word `Rust` or `MSRV`, also across a line break.
fn named_versions(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .windows(2)
        .filter(|pair| {
            let word = pair[0].trim_start_matches(|c: char| !c.is_alphanumeric());
            word == "Rust" || word == "MSRV"
        })
        .filter_map(|pair| {
            let number: String = pair[1]
                .trim_start_matches(['`', '*'])
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let number = number.trim_end_matches('.');
            number.starts_with("1.").then(|| number.to_string())
        })
        .collect()
}

fn markdown_under(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_under(&path, found);
        } else if path.extension().is_some_and(|e| e == "md") {
            found.push(path);
        }
    }
}

/// The READMEs and `docs/`, without the records of a date: the decisions
/// and the research.
fn documents() -> Vec<String> {
    let root = root();
    let mut found = vec![root.join("README.md")];
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        let readme = entry.unwrap().path().join("README.md");
        if readme.is_file() {
            found.push(readme);
        }
    }
    markdown_under(&root.join("docs"), &mut found);
    let mut names: Vec<String> = found
        .iter()
        .map(|path| {
            let relative = path.strip_prefix(&root).unwrap();
            relative.to_string_lossy().replace('\\', "/")
        })
        .filter(|name| name != "docs/decisions.md" && !name.starts_with("docs/research/"))
        .collect();
    names.sort();
    names
}

fn read(name: &str) -> String {
    fs::read_to_string(root().join(name)).unwrap()
}

#[test]
fn every_document_that_names_a_rust_version_names_ours() {
    let ours = ours();
    let wrong: Vec<String> = documents()
        .iter()
        .flat_map(|name| {
            named_versions(&read(name))
                .into_iter()
                .filter(|version| *version != ours)
                .map(move |version| format!("{name}: Rust {version}"))
        })
        .collect();
    assert!(wrong.is_empty(), "rust-version is {ours}: {wrong:?}");
}

#[test]
fn the_readmes_the_user_guide_and_the_architecture_say_the_version() {
    let ours = ours();
    let documents = documents();
    for name in [
        "README.md",
        "crates/pathlamp/README.md",
        "docs/user-guide.md",
        "docs/architecture.md",
    ] {
        assert!(documents.iter().any(|d| d == name), "{name} is not read");
        assert!(
            named_versions(&read(name)).contains(&ours),
            "{name} does not say Rust {ours}"
        );
    }
}

#[test]
fn a_wrong_number_in_a_text_is_found() {
    let text = "Requires Rust 1.88 or newer.\n\
                Built with Rust\n1.90.1.\n\
                | Language | Rust, edition 2024, MSRV 1.85 |\n\
                (Rust `1.70`), **Rust 1.92**.\n\
                Rust 57 against 60; rust-toolchain.toml; Trust 1.5 of it.";
    assert_eq!(
        named_versions(text),
        ["1.88", "1.90.1", "1.85", "1.70", "1.92"]
    );
}
