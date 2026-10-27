//! `codeless render` and `codeless FILE`, as a black box: exit status,
//! stdout and stderr, and snapshots of every milestone-2 fixture.

use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Size};
use serde_json::Value;

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn codeless(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
    command
        .args(args)
        .current_dir(repo_root())
        // Never the user's configuration: `view.join_lines` and the
        // like change what is rendered.
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .env_remove("COLUMNS")
        .env_remove("TERM");
    command
}

fn render(args: &[&str]) -> Output {
    codeless(&[&["render"], args].concat()).output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn render_prints_the_laid_out_document_at_the_given_width_and_exits_zero() {
    let output = render(&["fixtures/markdown/blocks.md", "--width", "80"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let text = stdout(&output);
    assert!(text.ends_with('\n'));
    assert!(text.lines().count() > 5, "{text}");
    for line in text.lines() {
        assert!(line.chars().count() <= 80, "{line:?}");
        assert_eq!(line, line.trim_end(), "trailing whitespace");
    }
}

#[test]
fn the_width_changes_the_wrapping() {
    let wide = stdout(&render(&["prompt.md", "--width", "120"]));
    let narrow = stdout(&render(&["prompt.md", "--width", "40"]));
    assert!(narrow.lines().count() > wide.lines().count());
    assert!(narrow.lines().all(|l| l.chars().count() <= 40));
}

#[test]
fn ascii_glyphs_leave_only_ascii_frames_and_markers() {
    let text = stdout(&render(&[
        "fixtures/markdown/blocks.md",
        "--width",
        "40",
        "--glyphs",
        "ascii",
    ]));
    // The fixture's prose is plain ASCII, so the whole output must be.
    let odd: Vec<char> = text.chars().filter(|c| !c.is_ascii()).collect();
    assert!(odd.is_empty(), "non-ASCII characters: {odd:?}\n{text}");
    assert!(
        text.contains('+') || text.contains('|'),
        "no code frame in:\n{text}"
    );
    let unicode = stdout(&render(&["fixtures/markdown/blocks.md", "--width", "40"]));
    assert!(!unicode.is_ascii(), "unicode output should use box glyphs");
}

#[test]
fn glyph_sets_are_unicode_basic_and_ascii() {
    for set in ["unicode", "basic", "ascii"] {
        let output = render(&["prompt.md", "--glyphs", set]);
        assert_eq!(output.status.code(), Some(0), "{set}");
    }
    let output = render(&["prompt.md", "--glyphs", "fancy"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_text_file_renders_its_lines() {
    let output = render(&["fixtures/text/long-words.txt", "--width", "80"]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    let source = std::fs::read_to_string(repo_root().join("fixtures/text/long-words.txt")).unwrap();
    let first = source.lines().next().unwrap().trim_end();
    assert!(stdout(&output).contains(&first[..first.len().min(20)]));
}

#[test]
fn a_missing_file_is_a_doc_not_found_error_on_stderr_and_exit_one() {
    let output = render(&["no-such-file.md"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_found");
    assert_eq!(error["data"]["path"], "no-such-file.md");
}

#[test]
fn width_comes_from_the_flag_then_columns_then_80() {
    let longest = |output: &Output| stdout(output).lines().map(|l| l.chars().count()).max();
    let by_env = |columns: &str, extra: &[&str]| {
        codeless(&[&["render", "prompt.md"], extra].concat())
            .env("COLUMNS", columns)
            .output()
            .unwrap()
    };
    assert!(longest(&by_env("50", &[])).unwrap() <= 50);
    assert!(longest(&by_env("50", &["--width", "30"])).unwrap() <= 30);
    // Not a positive integer: ignored.
    assert!(longest(&by_env("wide", &[])).unwrap() <= 80);
    assert!(longest(&by_env("0", &[])).unwrap() <= 80);
    assert!(longest(&render(&["prompt.md"])).unwrap() <= 80);
}

#[test]
fn a_piped_codeless_file_equals_render_at_the_inherited_width() {
    for file in ["prompt.md", "fixtures/markdown/gfm.md"] {
        let piped = codeless(&[file]).env("COLUMNS", "60").output().unwrap();
        let rendered = codeless(&["render", file])
            .env("COLUMNS", "60")
            .output()
            .unwrap();
        assert_eq!(piped.status.code(), Some(0), "{file}");
        assert_eq!(piped.stdout, rendered.stdout, "{file}");
        assert!(!piped.stdout.is_empty());
        // `-F` changes nothing where there is no terminal.
        let quitting = codeless(&["-F", file])
            .env("COLUMNS", "60")
            .output()
            .unwrap();
        assert_eq!(quitting.status.code(), Some(0), "{file}");
        assert_eq!(quitting.stdout, rendered.stdout, "{file}");
    }
}

#[test]
fn term_dumb_takes_the_plain_path_too() {
    let dumb = codeless(&["prompt.md"])
        .env("COLUMNS", "60")
        .env("TERM", "dumb")
        .output()
        .unwrap();
    let rendered = codeless(&["render", "prompt.md"])
        .env("COLUMNS", "60")
        .output()
        .unwrap();
    assert_eq!(dumb.status.code(), Some(0));
    assert_eq!(dumb.stdout, rendered.stdout);
}

#[test]
fn a_tty_with_term_dumb_renders_plain() {
    let options = Options {
        term: "dumb".into(),
        ..Options::default()
    };
    let harness = Harness::spawn(
        env!("CARGO_BIN_EXE_codeless"),
        &[repo_root().join("prompt.md").to_str().unwrap()],
        Size { cols: 70, rows: 24 },
        options,
    )
    .unwrap();
    let status = harness.wait_exit(Duration::from_secs(10)).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
}

#[test]
fn term_dumb_on_a_tty_writes_no_escape_byte() {
    let options = Options {
        term: "dumb".into(),
        ..Options::default()
    };
    let harness = Harness::spawn(
        env!("CARGO_BIN_EXE_codeless"),
        &[repo_root().join("prompt.md").to_str().unwrap()],
        Size { cols: 70, rows: 24 },
        options,
    )
    .unwrap();
    let status = harness.wait_exit(Duration::from_secs(10)).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    let output = harness.output();
    assert!(!output.is_empty());
    assert!(
        !output.contains(&0x1b),
        "an escape byte in {:?}",
        String::from_utf8_lossy(&output)
    );
    let rendered = codeless(&["render", "prompt.md"])
        .env("COLUMNS", "70")
        .output()
        .unwrap();
    let lines = String::from_utf8(output).unwrap().replace("\r\n", "\n");
    assert_eq!(lines, stdout(&rendered));
}

#[test]
fn a_reader_that_closes_the_pipe_early_ends_codeless_with_status_zero_and_a_quiet_stderr() {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    let dir = repo_root().join("target/tier-d");
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.md");
    let text: String = (0..20_000)
        .map(|n| format!("line {n} of a long file\n\n"))
        .collect();
    std::fs::write(&big, text).unwrap();

    for args in [
        vec![big.to_str().unwrap()],
        vec!["render", big.to_str().unwrap()],
    ] {
        let mut child = codeless(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(!line.is_empty());
        drop(reader);
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{args:?}");
    }
}

#[test]
fn snapshots_of_every_milestone_2_fixture() {
    let fixtures = [
        "fixtures/markdown/blocks.md",
        "fixtures/markdown/inlines.md",
        "fixtures/markdown/links.md",
        "fixtures/markdown/gfm.md",
        "fixtures/markdown/nested-lists.md",
        "fixtures/markdown/wide-tables.md",
        "fixtures/markdown/outline.md",
        "prompt.md",
        "idea-review.md",
    ];
    for file in fixtures {
        for width in ["40", "80", "120"] {
            let output = render(&[file, "--width", width]);
            assert_eq!(output.status.code(), Some(0), "{file} {width}");
            let name = format!(
                "{}_{width}",
                Path::new(file).file_stem().unwrap().to_string_lossy()
            );
            insta::assert_snapshot!(name, stdout(&output));
        }
    }
    let output = render(&[
        "fixtures/markdown/blocks.md",
        "--width",
        "40",
        "--glyphs",
        "ascii",
    ]);
    insta::assert_snapshot!("blocks_40_ascii", stdout(&output));
}

#[test]
fn a_directory_renders_one_line_per_entry_with_or_without_a_trailing_slash() {
    let dir = std::env::temp_dir().join(format!("codeless-render-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("a.md"), "# a\n").unwrap();
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    std::fs::write(dir.join(".hidden"), "h\n").unwrap();
    let dir = dir.to_str().unwrap();
    for given in [dir.to_string(), format!("{dir}/")] {
        let output = render(&[&given, "--width", "80"]);
        assert_eq!(output.status.code(), Some(0), "{given}");
        assert!(output.stderr.is_empty());
        assert_eq!(stdout(&output), "sub/\na.md\nb.txt\n", "{given}");
    }
    // Without a subcommand and without a terminal, the same listing.
    let output = codeless(&[dir]).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout(&output), "sub/\na.md\nb.txt\n");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_directory_keeps_the_not_found_error() {
    let output = render(&["missing-dir/"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1001, "{error}");
    assert_eq!(error["data"]["kind"], "doc.not_found");
}

mod join_lines {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// Four source lines of 20 columns, a hard break of each kind.
    const PARAGRAPH: &str = "aaaa bbbb cccc dddd\n\
                             eeee ffff gggg hhhh\n\
                             iiii jjjj kkkk llll\n\
                             mmmm nnnn oooo pppp\n\
                             \n\
                             one  \n\
                             two\\\n\
                             three\n";

    /// A directory with `p.md` and an XDG configuration directory, so
    /// the user's real configuration is never read.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "codeless-render-join-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("xdg/codeless")).unwrap();
        fs::write(dir.join("p.md"), PARAGRAPH).unwrap();
        dir
    }

    fn render_in(dir: &Path, args: &[&str]) -> Vec<String> {
        let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
            .args(args)
            .arg(dir.join("p.md"))
            .env("HOME", dir)
            .env("XDG_CONFIG_HOME", dir.join("xdg"))
            .env_remove("CODELESS_CONFIG")
            .env_remove("CODELESS")
            .env_remove("COLUMNS")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        stdout(&output).lines().map(String::from).collect()
    }

    #[test]
    fn a_paragraph_is_one_line_at_width_100_and_wraps_by_width_at_30() {
        let dir = scratch("widths");
        assert_eq!(
            render_in(&dir, &["render", "--width", "100"]),
            [
                "aaaa bbbb cccc dddd eeee ffff gggg hhhh iiii jjjj kkkk llll mmmm nnnn oooo pppp",
                "",
                "one",
                "two",
                "three",
            ]
        );
        assert_eq!(
            render_in(&dir, &["render", "--width", "30"])[..3],
            [
                "aaaa bbbb cccc dddd eeee ffff",
                "gggg hhhh iiii jjjj kkkk llll",
                "mmmm nnnn oooo pppp",
            ]
        );
    }

    #[test]
    fn join_lines_off_keeps_the_source_line_endings_from_set_or_file() {
        let kept = [
            "aaaa bbbb cccc dddd",
            "eeee ffff gggg hhhh",
            "iiii jjjj kkkk llll",
            "mmmm nnnn oooo pppp",
            "",
            "one",
            "two",
            "three",
        ];
        let dir = scratch("set");
        let args = ["--set", "view.join_lines=false", "render", "--width", "100"];
        assert_eq!(render_in(&dir, &args), kept);
        let dir = scratch("file");
        fs::write(
            dir.join("xdg/codeless/config.toml"),
            "view.join_lines = false\n",
        )
        .unwrap();
        assert_eq!(render_in(&dir, &["render", "--width", "100"]), kept);
    }
}
