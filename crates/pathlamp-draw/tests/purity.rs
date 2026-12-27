//! The crate is pure, and it alone knows the drawing libraries. Rust has no
//! test double that fails on file-system or network calls, so purity is
//! checked structurally: the source names no I/O module, and the manifest
//! names what the crate table allows and the libraries.

use std::path::{Path, PathBuf};

/// The library of diagrams, and that of formulas.
const LIBRARIES: [&str; 2] = ["mathra", "vt-mermaid"];
const IO_MODULES: &[&str] = &["std::fs", "std::io", "std::net", "std::process", "std::env"];

fn crate_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn sources(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((path, text));
        }
    }
}

/// The names under `[dependencies]` of the crate in `dir`.
fn dependencies(dir: &Path) -> Vec<String> {
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let Some(after) = manifest.split("[dependencies]").nth(1) else {
        return Vec::new();
    };
    let table = after.split("\n[").next().unwrap();
    table
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split(['.', '=', ' ']).next().unwrap().to_owned())
        .collect()
}

#[test]
fn the_source_uses_no_io_module() {
    let mut files = Vec::new();
    sources(&crate_dir().join("src"), &mut files);
    assert!(files.iter().any(|(p, _)| p.ends_with("lib.rs")));
    for (path, text) in &files {
        for module in IO_MODULES {
            assert!(
                !text.contains(module),
                "{} mentions {module}",
                path.display()
            );
        }
    }
}

#[test]
fn the_crate_depends_on_the_text_crate_and_the_libraries() {
    let mut names = dependencies(crate_dir());
    names.sort();
    assert_eq!(names, [LIBRARIES[0], "pathlamp-text", LIBRARIES[1]]);
}

#[test]
fn no_other_crate_names_a_library() {
    for entry in std::fs::read_dir(crate_dir().parent().unwrap()).unwrap() {
        let dir = entry.unwrap().path();
        if dir != crate_dir() && dir.join("Cargo.toml").exists() {
            let names = dependencies(&dir);
            assert!(
                !names
                    .iter()
                    .any(|n| n.starts_with("vt-") || n == "mathra" || n == "ttf-parser"),
                "{}",
                dir.display()
            );
        }
    }
}

/// So that each can be replaced by changing one module.
#[test]
fn one_module_names_the_library_of_formulas() {
    let mut files = Vec::new();
    sources(&crate_dir().join("src"), &mut files);
    let naming = files.iter().filter(|(_, text)| text.contains("mathra::"));
    let naming: Vec<_> = naming.map(|(path, _)| path.display()).collect();
    assert_eq!(naming.len(), 1, "{naming:?}");
}

#[test]
fn no_type_of_a_library_is_offered() {
    let mut files = Vec::new();
    sources(&crate_dir().join("src"), &mut files);
    for (path, text) in &files {
        for line in text.lines().filter(|l| l.trim_start().starts_with("pub ")) {
            let named = line.contains("vt_") || line.contains("mathra");
            assert!(!named, "{}: {line}", path.display());
        }
    }
}
