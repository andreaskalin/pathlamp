//! The `cargo xtask` alias must not build xtask where the workspace build
//! does: `cargo xtask ci` runs `cargo test --workspace`, which rebuilds the
//! xtask binary, and Windows does not let a running executable be replaced.

use std::path::Path;

fn alias() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let config = std::fs::read_to_string(root.join(".cargo/config.toml")).unwrap();
    let line = config
        .lines()
        .find(|line| line.trim_start().starts_with("xtask"))
        .expect("an xtask alias");
    line.split('"').nth(1).expect("a quoted alias").to_string()
}

#[test]
fn the_xtask_alias_builds_xtask_into_its_own_target_directory() {
    let alias = alias();
    let words: Vec<&str> = alias.split_whitespace().collect();
    let at = words
        .iter()
        .position(|word| *word == "--target-dir")
        .unwrap_or_else(|| panic!("no --target-dir in the alias: {alias}"));
    assert_eq!(words[at + 1], "target/xtask", "{alias}");
    assert!(
        at < words.iter().position(|word| *word == "--").unwrap(),
        "--target-dir must be a cargo flag, before `--`: {alias}"
    );
}
