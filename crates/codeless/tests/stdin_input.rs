//! A document from standard input: `-`, and no FILE with stdin not a
//! terminal; and the refusal of a device, as a black box.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn codeless_with_stdin(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .current_dir(repo_root())
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .env_remove("COLUMNS")
        .env_remove("TERM")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

const MARKDOWN: &str = "# Piped title\n\nSome *piped* prose.\n";

fn kind_of(stdin: &str) -> String {
    let output = codeless_with_stdin(&["run", "doc.parse", "path=-"], stdin);
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    result["document"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn parse_of_dash_reads_markdown_from_stdin() {
    assert_eq!(kind_of(MARKDOWN), "markdown");
}

#[test]
fn prose_without_markers_is_text_and_a_shebang_is_source() {
    assert_eq!(kind_of("just some prose\nand more\n"), "text");
    assert_eq!(kind_of("#!/bin/sh\necho hi\n"), "source");
}

#[test]
fn render_of_dash_renders_stdin_and_a_piped_codeless_dash_prints_the_same() {
    let rendered = codeless_with_stdin(&["render", "-"], MARKDOWN);
    assert_eq!(rendered.status.code(), Some(0), "{:?}", rendered.stderr);
    let text = stdout(&rendered);
    assert!(text.contains("Piped title"), "{text}");
    assert!(text.contains("Some piped prose."), "{text}");
    let piped = codeless_with_stdin(&["-"], MARKDOWN);
    assert_eq!(piped.status.code(), Some(0), "{:?}", piped.stderr);
    assert_eq!(piped.stdout, rendered.stdout);
}

#[test]
fn no_file_with_stdin_not_a_terminal_is_dash() {
    let explicit = codeless_with_stdin(&["-"], MARKDOWN);
    let implicit = codeless_with_stdin(&[], MARKDOWN);
    assert_eq!(implicit.status.code(), Some(0), "{:?}", implicit.stderr);
    assert_eq!(implicit.stdout, explicit.stdout);
    let render_explicit = codeless_with_stdin(&["render", "-"], MARKDOWN);
    let render_implicit = codeless_with_stdin(&["render"], MARKDOWN);
    assert_eq!(
        render_implicit.status.code(),
        Some(0),
        "{:?}",
        render_implicit.stderr
    );
    assert_eq!(render_implicit.stdout, render_explicit.stdout);
}

#[test]
fn a_character_device_is_refused_by_the_cli() {
    if !Path::new("/dev/null").exists() {
        return;
    }
    for args in [vec!["render", "/dev/null"], vec!["/dev/null"]] {
        let output = codeless_with_stdin(&args, "");
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["code"], 1003, "{error}");
        assert_eq!(error["data"]["kind"], "doc.unreadable");
    }
}

mod terminal {
    use std::time::Duration;

    use codeless_ptytest::{Harness, Options, Size};

    const TIMEOUT: Duration = Duration::from_secs(10);

    #[test]
    fn no_file_with_a_terminal_on_stdin_prints_the_help_and_exits_2() {
        let harness = Harness::spawn(
            Path::new(env!("CARGO_BIN_EXE_codeless")),
            &[],
            Size { cols: 80, rows: 24 },
            Options::default(),
        )
        .unwrap();
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert_eq!(status.exit_code(), 2, "{status:?}");
        let output = String::from_utf8_lossy(&harness.output()).into_owned();
        assert!(output.contains("Usage: codeless"), "{output}");
        assert!(output.contains("--no-query"), "{output}");
    }

    #[test]
    fn render_with_no_file_and_a_terminal_on_stdin_is_the_usage_error() {
        let harness = Harness::spawn(
            Path::new(env!("CARGO_BIN_EXE_codeless")),
            &["render"],
            Size { cols: 80, rows: 24 },
            Options::default(),
        )
        .unwrap();
        // It must not wait reading the terminal.
        let status = harness.wait_exit(TIMEOUT).unwrap();
        assert_eq!(status.exit_code(), 2, "{status:?}");
        let output = String::from_utf8_lossy(&harness.output()).into_owned();
        assert!(output.contains("a FILE is required"), "{output}");
    }

    use super::Path;
}
