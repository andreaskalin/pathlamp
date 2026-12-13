//! `pathlamp render` expands tabs at the width the file's
//! `.editorconfig` gives it, else at the option `tabs.width`, and reads
//! a file declared Latin-1 as such, as a black box. On
//! `fixtures/editorconfig`, whose trees have `root = true` at their
//! top, and on scratch trees that have it too.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `pathlamp ARGS` in the repository root with no configuration and a
/// bare environment.
fn pathlamp(args: &[&str]) -> Command {
    let mut command = common::pathlamp();
    command
        .args(args)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8");
    command
}

/// The lines `pathlamp BEFORE render --no-query --width 80 FILE AFTER`
/// prints.
fn render(before: &[&str], file: &Path, after: &[&str]) -> Vec<String> {
    let output = pathlamp(before)
        .args(["render", "--no-query", "--width", "80"])
        .arg(file)
        .args(after)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn fixture(name: &str) -> PathBuf {
    repo_root().join("fixtures/editorconfig").join(name)
}

/// A scratch directory holding an `.editorconfig` that is the root and
/// says nothing else.
fn scratch(name: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("pathlamp-render-tabs-{name}-"))
        .tempdir()
        .unwrap();
    std::fs::write(dir.path().join(".editorconfig"), "root = true\n").unwrap();
    dir
}

/// `text` with its SGR sequences taken out.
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

const PYTHON_AT_2: [&str; 3] = ["def f():", "  if True:", "    return 1"];

#[test]
fn a_python_file_is_at_its_editorconfig_width_and_a_go_file_beside_it_at_4() {
    assert_eq!(render(&[], &fixture("project/tabs.py"), &[]), PYTHON_AT_2);
    let go = render(&[], &fixture("project/main.go"), &[]);
    assert_eq!(go[3], "    println(\"hi\")");
    assert_eq!(go[5], "        return");
}

#[test]
fn the_option_sets_the_width_of_a_file_no_editorconfig_speaks_for() {
    let set = ["--set", "tabs.width=8"];
    let go = render(&set, &fixture("project/main.go"), &[]);
    assert_eq!(go[3], "        println(\"hi\")");
    assert_eq!(go[5], "                return");
    assert_eq!(render(&set, &fixture("project/tabs.py"), &[]), PYTHON_AT_2);

    let dir = scratch("file");
    std::fs::create_dir_all(dir.path().join("xdg/pathlamp")).unwrap();
    std::fs::write(
        dir.path().join("xdg/pathlamp/config.toml"),
        "tabs.width = 2\n",
    )
    .unwrap();
    let output = pathlamp(&["render", "--no-query", "--width", "80"])
        .arg(fixture("project/main.go"))
        .env("XDG_CONFIG_HOME", dir.path().join("xdg"))
        .output()
        .unwrap();
    let go = String::from_utf8(output.stdout).unwrap();
    assert_eq!(go.lines().nth(3), Some("  println(\"hi\")"));
}

#[test]
fn a_makefile_takes_the_later_section_of_its_editorconfig() {
    assert_eq!(
        render(&[], &fixture("precedence/Makefile"), &[]),
        ["all:", "   echo hi"]
    );
    assert_eq!(
        render(&[], &fixture("precedence/other.c"), &[])[1],
        "        return 0;"
    );
}

#[test]
fn the_coloured_rendering_has_the_same_tab_stops() {
    let colour = ["--color", "always"];
    let python: Vec<String> = render(&[], &fixture("project/tabs.py"), &colour)
        .iter()
        .map(|line| strip(line))
        .collect();
    assert_eq!(python, PYTHON_AT_2);
    let go = render(
        &["--set", "tabs.width=8"],
        &fixture("project/main.go"),
        &colour,
    );
    assert_eq!(strip(&go[3]), "        println(\"hi\")");
}

#[test]
fn the_option_sets_the_width_in_a_markdown_code_block_and_a_text_file() {
    let dir = scratch("kinds");
    let markdown = dir.path().join("a.md");
    std::fs::write(&markdown, "```\n\tx\n```\n").unwrap();
    let text = dir.path().join("a.txt");
    std::fs::write(&text, "a\tb\n").unwrap();
    let code = |set: &[&str]| render(set, &markdown, &[])[1].clone();
    assert!(code(&[]).starts_with("│     x  "), "{}", code(&[]));
    let wide = code(&["--set", "tabs.width=8"]);
    assert!(wide.starts_with("│         x  "), "{wide}");
    assert_eq!(
        render(&["--set", "tabs.width=8"], &text, &[]),
        ["a       b"]
    );
    assert_eq!(render(&["--set", "tabs.width=1"], &text, &[]), ["a b"]);
}

#[test]
fn a_latin1_file_is_readable_and_its_c1_bytes_never_reach_the_output() {
    for colour in [&[][..], &["--color", "always"][..]] {
        let output = pathlamp(&["render", "--no-query", "--width", "80"])
            .arg(fixture("project/latin1.txt"))
            .args(colour)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let text = strip(&String::from_utf8(output.stdout).unwrap());
        assert_eq!(text, "caf\u{e9} na\u{ef}ve\n    csi \u{fffd}31mred\n");
        assert!(!text.chars().any(|c| ('\u{80}'..='\u{9f}').contains(&c)));
    }
}

#[test]
fn a_file_without_tabs_is_the_same_at_every_width() {
    let file = repo_root().join("fixtures/markdown/blocks.md");
    assert!(!std::fs::read_to_string(&file).unwrap().contains('\t'));
    let default = render(&[], &file, &[]);
    for width in ["1", "8", "16"] {
        let set = format!("tabs.width={width}");
        assert_eq!(render(&["--set", &set], &file, &[]), default, "{width}");
    }
}
