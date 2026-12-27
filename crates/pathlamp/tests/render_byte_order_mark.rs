//! `pathlamp render` of files that start with a byte order mark and a code
//! block, as a black box: the code has the indent it has in the file.

mod common;

/// `text` behind a byte order mark, rendered 16 columns wide.
fn render(text: &str) -> String {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-mark-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("doc.md");
    std::fs::write(&path, format!("\u{feff}{text}")).unwrap();
    let output = common::pathlamp()
        .args(["render", "--width", "16"])
        .arg(&path)
        .env("XDG_CONFIG_HOME", dir.path())
        .env("LANG", "C.UTF-8")
        .env_remove("COLUMNS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_fence_is_rendered_with_its_indent() {
    let expected = "\
┌ yaml ────────┐
│ a:           │
│   b: 1       │
│  c           │
└──────────────┘
";
    assert_eq!(render("```yaml\na:\n  b: 1\n c\n```\n"), expected);
}

#[test]
fn an_indented_block_is_rendered_with_its_indent() {
    let expected = "\
┌──────────────┐
│ a:           │
│   b: 1       │
│  c           │
└──────────────┘
";
    assert_eq!(render("    a:\n      b: 1\n     c\n"), expected);
}

#[test]
fn a_math_fence_is_rendered_with_its_indent() {
    let expected = "\
┌ math ────────┐
│ x            │
│   + y        │
└──────────────┘
";
    assert_eq!(render("```math\nx\n  + y\n```\n"), expected);
}
