//! `codeless render --color always` of a source file: the tokens of
//! its language are coloured by the same highlighting as a markdown
//! code block's, and `--color never` is the plain text, as a black box.

mod common;

use std::path::{Path, PathBuf};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `codeless render --no-query FILE --color WHEN` with 16 colours, no
/// configuration, and its standard output.
fn render(file: &Path, color: &str) -> String {
    let output = common::codeless()
        .args(["render", "--no-query", "--width", "80", "--color", color])
        .arg(file)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// A fixture file in a directory of this test process.
fn fixture(name: &str, content: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-render-source-")
        .tempdir()
        .unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    (dir, path)
}

/// The text without its SGR sequences.
fn strip(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('\x1b') {
        plain.push_str(&rest[..at]);
        let end = rest[at..].find('m').unwrap();
        rest = &rest[at + end + 1..];
    }
    plain.push_str(rest);
    plain
}

/// The line of `rendered` that contains `needle`.
fn line_with<'a>(rendered: &'a str, needle: &str) -> &'a str {
    rendered
        .lines()
        .find(|line| strip(line).contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle:?} in {rendered:?}"))
}

/// Whether `needle` is written in a colour (a 3x or 9x foreground)
/// on `line`: an SGR sequence that sets one, then `needle`, then a reset.
fn coloured(line: &str, needle: &str) -> bool {
    line.match_indices(needle).any(|(at, _)| {
        let before = &line[..at];
        let Some(start) = before.rfind("\x1b[") else {
            return false;
        };
        let parameters = before[start + 2..].strip_suffix('m').unwrap_or("");
        let sets_colour = parameters
            .split(';')
            .any(|p| matches!(p.parse::<u8>(), Ok(30..=37 | 90..=97)));
        sets_colour && line[at + needle.len()..].starts_with("\x1b[0m")
    })
}

const RUST: &str = "// hello\nfn main() {\n    let s = \"x\";\n}\n";
const PYTHON: &str = "# hello\ndef f():\n    s = \"x\"\n    return 1\n";
const SHELL: &str = "# hello\nif true; then\n  echo \"x\"\nfi\n";

#[test]
fn a_rust_file_has_its_keywords_strings_and_comments_coloured() {
    let (_dir, file) = fixture("a.rs", RUST);
    let rendered = render(&file, "always");
    assert!(coloured(line_with(&rendered, "// hello"), "// hello"));
    assert!(coloured(line_with(&rendered, "fn main"), "fn"));
    assert!(coloured(line_with(&rendered, "let s"), "let"));
    assert!(coloured(line_with(&rendered, "let s"), "\"x\""));
    assert_eq!(strip(&rendered), RUST);
}

#[test]
fn a_python_file_has_its_keywords_strings_and_comments_coloured() {
    let (_dir, file) = fixture("a.py", PYTHON);
    let rendered = render(&file, "always");
    assert!(coloured(line_with(&rendered, "# hello"), "# hello"));
    assert!(coloured(line_with(&rendered, "def f"), "def"));
    assert!(coloured(line_with(&rendered, "s ="), "\"x\""));
    assert!(coloured(line_with(&rendered, "return"), "return"));
    assert_eq!(strip(&rendered), PYTHON);
}

#[test]
fn a_shell_file_has_its_keywords_strings_and_comments_coloured() {
    let (_dir, file) = fixture("a.sh", SHELL);
    let rendered = render(&file, "always");
    assert!(coloured(line_with(&rendered, "# hello"), "# hello"));
    assert!(coloured(line_with(&rendered, "if true"), "if"));
    assert!(coloured(line_with(&rendered, "echo"), "\"x\""));
    assert_eq!(strip(&rendered), SHELL);
}

#[test]
fn never_and_the_default_are_the_text_of_the_file() {
    for (name, text) in [("n.rs", RUST), ("n.py", PYTHON), ("n.sh", SHELL)] {
        let (_dir, file) = fixture(name, text);
        assert_eq!(render(&file, "never"), text);
        assert_eq!(render(&file, "auto"), text);
    }
}

#[test]
fn a_file_of_no_known_language_is_not_coloured() {
    let (_dir, file) = fixture("data.frobnicate", "fn main() { let s = \"x\"; }\n");
    let rendered = render(&file, "always");
    assert!(!rendered.contains('\x1b'), "{rendered:?}");
}
