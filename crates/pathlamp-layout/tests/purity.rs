//! The crate is pure. Rust has no test double that fails on file-system
//! or network calls, so purity is checked structurally: the source names
//! no I/O module, and the manifest depends only on the pure model, text,
//! data and draw crates.

use std::path::Path;

const IO_MODULES: &[&str] = &["std::fs", "std::io", "std::net", "std::process", "std::env"];

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push((
                path.display().to_string(),
                std::fs::read_to_string(&path).unwrap(),
            ));
        }
    }
}

#[test]
fn the_source_uses_no_io_module() {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.iter().any(|(p, _)| p.ends_with("lib.rs")));
    for (path, text) in &files {
        for module in IO_MODULES {
            assert!(!text.contains(module), "{path} mentions {module}");
        }
    }
}

#[test]
fn the_crate_depends_only_on_the_model_text_data_and_draw_crates() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap();
    let names: Vec<&str> = deps
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split(['.', '=', ' ']).next().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "pathlamp-model",
            "pathlamp-text",
            "pathlamp-data",
            "pathlamp-draw"
        ]
    );
}
