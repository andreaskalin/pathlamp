//! `codeless render --color always` of a source file with a line longer
//! than `source.long_line_threshold`: the line is plain text, the other
//! lines are coloured, as a black box.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `codeless render FILE --color always` at 80 columns with 16 colours
/// and no configuration, under `--set source.long_line_threshold=N` when
/// a threshold is given; its standard output.
fn render(file: &Path, threshold: Option<u64>) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
    if let Some(n) = threshold {
        command
            .arg("--set")
            .arg(format!("source.long_line_threshold={n}"));
    }
    let output = command
        .args(["render", "--no-query", "--width", "80", "--color", "always"])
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

fn fixture(name: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless-render-long-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

/// Whether the `len` bytes at `at` of the rendered text are a token of
/// their own: a colour sequence right before them and a reset right
/// after. Unclassified text is one run, so a word in it is not.
fn token_at(rendered: &str, at: usize, len: usize) -> bool {
    rendered[..at].ends_with('m') && rendered[at + len..].starts_with("\x1b[0m")
}

#[test]
fn a_line_over_the_threshold_is_plain_and_its_neighbours_are_coloured() {
    let text = format!(
        "fn main() {{}}\nlet s = \"{}\";\nfn other() {{}}\n",
        "a".repeat(1_500)
    );
    let file = fixture("long.rs", &text);
    let guarded = render(&file, Some(1_000));
    let first = |r: &str, word: &str| r.find(word).unwrap();
    assert!(token_at(&guarded, first(&guarded, "fn"), 2), "{guarded:?}");
    assert!(
        token_at(&guarded, guarded.rfind("fn").unwrap(), 2),
        "{guarded:?}"
    );
    assert!(
        !token_at(&guarded, first(&guarded, "let"), 3),
        "{guarded:?}"
    );
    let default = render(&file, None);
    assert!(token_at(&default, first(&default, "let"), 3), "{default:?}");
}
