//! The less flags on the command line: `-N -S -i -R -F -X`, each standing
//! for the assignment its `CODELESS` letter stands for, as a black box.
//! The user's real configuration is never read: HOME and
//! XDG_CONFIG_HOME point into a scratch directory.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use codeless_ptytest::{Harness, Modes, Options, Size};

use serde_json::{Value, json};

fn scratch(name: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("codeless-pager-{name}-"))
        .tempdir()
        .unwrap();
    fs::create_dir_all(dir.path().join("xdg/codeless")).unwrap();
    dir
}

/// `codeless ARGS`, in `dir`, with `env` over a clean environment.
fn codeless(dir: &Path, env: &[(&str, &str)], args: &[&str]) -> Output {
    common::codeless()
        .args(args)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join("xdg"))
        .env_remove("CODELESS_CONFIG")
        .env_remove("CODELESS")
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The value of the option `name` for `codeless ARGS... run config.get`.
fn option(dir: &Path, env: &[(&str, &str)], flags: &[&str], name: &str) -> Value {
    let mut args = flags.to_vec();
    let name = format!("name={name}");
    args.extend(["run", "config.get", &name]);
    let output = codeless(dir, env, &args);
    assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn each_flag_sets_the_option_its_codeless_letter_sets() {
    let tmp = scratch("each");
    let dir = tmp.path();
    for (flag, name, value) in [
        ("-N", "view.line_numbers", json!(true)),
        ("-S", "view.wrap", json!(false)),
        ("-i", "search.case", json!("smart")),
        ("-R", "view.raw_control", json!(true)),
        ("-F", "term.quit_if_one_screen", json!(true)),
        ("-X", "term.alternate_screen", json!(false)),
    ] {
        assert_eq!(option(dir, &[], &[flag], name), value, "{flag}");
    }
}

#[test]
fn a_cluster_is_split_into_its_flags() {
    let tmp = scratch("cluster");
    let dir = tmp.path();
    let flags = ["-FX"];
    assert_eq!(
        option(dir, &[], &flags, "term.quit_if_one_screen"),
        json!(true)
    );
    assert_eq!(
        option(dir, &[], &flags, "term.alternate_screen"),
        json!(false)
    );
}

#[test]
fn a_flag_is_accepted_after_the_command_too() {
    let tmp = scratch("after");
    let dir = tmp.path();
    let output = codeless(dir, &[], &["run", "config.get", "name=view.wrap", "-S"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap(),
        json!(false)
    );
}

#[test]
fn a_flag_is_accepted_before_and_after_a_file() {
    let tmp = scratch("file");
    let dir = tmp.path();
    let file = dir.join("a.txt");
    fs::write(&file, "a\n").unwrap();
    let file = file.to_str().unwrap();
    // Not on a terminal: the plain rendering, whatever the flags.
    for args in [["-N", file], [file, "-N"]] {
        let output = codeless(dir, &[], &args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        assert_eq!(output.stdout, b"a\n", "{args:?}");
    }
}

#[test]
fn a_flag_wins_over_codeless_and_over_set() {
    let tmp = scratch("wins");
    let dir = tmp.path();
    // The flags are the command-line layer: over CODELESS (which they
    // add to) and over a --set before them.
    let env = [("CODELESS", "-N")];
    assert_eq!(option(dir, &env, &["-S"], "view.line_numbers"), json!(true));
    assert_eq!(option(dir, &env, &["-S"], "view.wrap"), json!(false));
    assert_eq!(
        option(dir, &[], &["--set", "view.wrap=true", "-S"], "view.wrap"),
        json!(false)
    );
}

#[test]
fn the_help_lists_each_flag_with_the_option_it_sets() {
    let tmp = scratch("help");
    let dir = tmp.path();
    let output = codeless(dir, &[], &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    for (flag, name) in [
        ("-N", "view.line_numbers"),
        ("-S", "view.wrap"),
        ("-i", "search.case"),
        ("-R", "view.raw_control"),
        ("-F", "term.quit_if_one_screen"),
        ("-X", "term.alternate_screen"),
    ] {
        let line = help
            .lines()
            .find(|line| line.trim_start().starts_with(flag))
            .unwrap_or_else(|| panic!("no help for {flag}:\n{help}"));
        assert!(line.contains(name), "{flag}: no {name} in {line:?}");
    }
}

// `-F`: the file is printed on the main screen when it fits.

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// The modes a shell expects to find: nothing was set.
const NOTHING_SET: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// A markdown file in `dir` that renders as `lines` lines: a tight list
/// of items with a strong word, so the rendering has colour.
fn markdown(dir: &Path, name: &str, lines: usize) -> PathBuf {
    let text: String = (2..lines + 2)
        .map(|n| format!("- line {n} with **bold**\n"))
        .collect();
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    assert_eq!(rendered(dir, &path).len(), lines);
    path
}

/// `codeless --no-query ARGS` in a PTY of 80x24, with `env` set, run
/// through `sh -c` as `open_at.rs` does.
fn in_terminal(env: &str, args: &[&str]) -> Harness {
    let quoted: Vec<String> = args.iter().map(|a| format!("'{a}'")).collect();
    let line = format!(
        "{env} exec '{}' --no-query {}",
        env!("CARGO_BIN_EXE_codeless"),
        quoted.join(" ")
    );
    Harness::spawn(
        Path::new("/bin/sh"),
        &["-c", &line],
        SIZE,
        Options {
            no_query: false,
            ..Options::default()
        },
    )
    .unwrap()
}

/// `codeless render FILE --width 80`, the lines.
fn rendered(dir: &Path, file: &Path) -> Vec<String> {
    let output = codeless(
        dir,
        &[],
        &["render", file.to_str().unwrap(), "--width", "80"],
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Asserts that the harness printed `file` and exited 0 with no key:
/// the rows are the rendering's, in colour, and no terminal mode was set.
fn assert_printed(harness: &Harness, dir: &Path, file: &Path) {
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    let expected = rendered(dir, file);
    let screen = harness.screen();
    assert_eq!(&screen.rows()[..expected.len()], &expected[..], "{screen}");
    assert!(
        screen.rows()[expected.len()..].iter().all(String::is_empty),
        "{screen}"
    );
    let bytes = harness.output();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("\x1b["), "no colour: {text:?}");
    assert!(!text.contains("1049"), "the alternate screen: {text:?}");
    assert_eq!(harness.modes().unwrap(), NOTHING_SET);
}

/// Asserts that the viewer is up on the alternate screen and quits on `q`.
fn assert_viewer(harness: &Harness) {
    harness
        .wait_for(|screen| screen.contains("line 2 with"), TIMEOUT)
        .unwrap();
    assert!(harness.modes().unwrap().alternate_screen);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    assert_eq!(harness.modes().unwrap(), NOTHING_SET);
}

#[test]
fn f_prints_a_file_that_fits_on_one_screen_and_exits() {
    let tmp = scratch("f-fits");
    let dir = tmp.path();
    let file = markdown(dir, "fits.md", 23);
    let harness = in_terminal("", &["-F", file.to_str().unwrap()]);
    assert_printed(&harness, dir, &file);
}

#[test]
fn f_runs_the_viewer_for_a_file_of_a_screen_or_more() {
    let tmp = scratch("f-long");
    let dir = tmp.path();
    let file = markdown(dir, "long.md", 24);
    let harness = in_terminal("", &["-F", file.to_str().unwrap()]);
    assert_viewer(&harness);
    let file = markdown(dir, "longer.md", 100);
    assert_viewer(&in_terminal("", &["-F", file.to_str().unwrap()]));
}

#[test]
fn codeless_f_and_set_do_the_same() {
    let tmp = scratch("f-env");
    let dir = tmp.path();
    let file = markdown(dir, "fits.md", 10);
    let path = file.to_str().unwrap();
    assert_printed(&in_terminal("CODELESS=-F", &[path]), dir, &file);
    assert_printed(
        &in_terminal("", &["--set", "term.quit_if_one_screen=true", path]),
        dir,
        &file,
    );
}

#[test]
fn f_shows_a_directory_in_the_viewer() {
    let tmp = scratch("f-dir");
    let dir = tmp.path();
    fs::create_dir_all(dir.join("listing")).unwrap();
    fs::write(dir.join("listing/only.txt"), "x\n").unwrap();
    let harness = in_terminal("", &["-F", dir.join("listing").to_str().unwrap()]);
    harness
        .wait_for(|screen| screen.contains("only.txt"), TIMEOUT)
        .unwrap();
    assert!(harness.modes().unwrap().alternate_screen);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

#[test]
fn f_on_a_file_that_cannot_be_read_reports_it() {
    let tmp = scratch("f-missing");
    let dir = tmp.path();
    let output = codeless(dir, &[], &["-F", "/no/such/file.md"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

// `-F` on a pipe.

/// `codeless -F < FIFO` in a PTY of 80x24, and the write end of the
/// fifo, opened once the shell has opened the read end.
fn on_a_fifo(dir: &Path) -> (Harness, fs::File) {
    let fifo = dir.join("producer.fifo");
    let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
    assert!(made.success());
    let line = format!(
        "exec '{}' --no-query -F < '{}'",
        env!("CARGO_BIN_EXE_codeless"),
        fifo.display()
    );
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &["-c", &line],
        SIZE,
        Options {
            no_query: false,
            ..Options::default()
        },
    )
    .unwrap();
    let producer = fs::OpenOptions::new().write(true).open(&fifo).unwrap();
    (harness, producer)
}

#[test]
fn f_on_a_closed_pipe_prints_the_lines_and_exits() {
    let harness = Harness::spawn(
        Path::new("/bin/sh"),
        &[
            "-c",
            &format!(
                "printf 'a\\nb\\n' | exec '{}' --no-query -F",
                env!("CARGO_BIN_EXE_codeless")
            ),
        ],
        SIZE,
        Options {
            no_query: false,
            ..Options::default()
        },
    )
    .unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    let screen = harness.screen();
    assert_eq!(&screen.rows()[..2], ["a", "b"], "{screen}");
    assert_eq!(harness.modes().unwrap(), NOTHING_SET);
    let bytes = harness.output();
    assert!(!String::from_utf8_lossy(&bytes).contains("1049"));
}

#[test]
fn f_on_an_open_pipe_shows_nothing_until_it_closes() {
    use std::io::Write;
    let tmp = scratch("f-pipe-open");
    let dir = tmp.path();
    let (harness, mut producer) = on_a_fifo(dir);
    producer.write_all(b"only line\n").unwrap();
    producer.flush().unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        harness.output().is_empty(),
        "{}",
        String::from_utf8_lossy(&harness.output())
    );
    assert_eq!(harness.modes().unwrap(), NOTHING_SET);
    drop(producer);
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    assert_eq!(harness.screen().rows()[0], "only line");
    assert_eq!(harness.modes().unwrap(), NOTHING_SET);
}

#[test]
fn f_on_an_open_pipe_runs_the_viewer_once_a_screenful_has_arrived() {
    use std::io::Write;
    let tmp = scratch("f-pipe-screenful");
    let dir = tmp.path();
    let (harness, mut producer) = on_a_fifo(dir);
    producer.write_all(b"first\n\n").unwrap();
    producer.flush().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(harness.output().is_empty());
    let more: String = (2..=30).map(|n| format!("line {n}\n\n")).collect();
    producer.write_all(more.as_bytes()).unwrap();
    producer.flush().unwrap();
    harness
        .wait_for(|screen| screen.contains("first"), TIMEOUT)
        .unwrap();
    assert!(harness.modes().unwrap().alternate_screen);
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    drop(producer);
}

// The option descriptions say what is in effect.

fn description(dir: &Path, name: &str) -> String {
    let output = codeless(dir, &[], &["run", "config.list"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let list: Value = serde_json::from_slice(&output.stdout).unwrap();
    list["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["name"] == name)
        .unwrap_or_else(|| panic!("no option {name}"))["description"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn raw_control_says_coloured_input_is_shown_in_colour_whatever_it_is() {
    let tmp = scratch("describe-r");
    let dir = tmp.path();
    let text = description(dir, "view.raw_control");
    assert!(!text.contains("no effect"), "{text}");
    assert!(text.contains("coloured input"), "{text}");
    assert!(text.contains("whatever"), "{text}");
}

#[test]
fn quit_if_one_screen_is_no_longer_marked_not_in_effect() {
    let tmp = scratch("describe-f");
    let dir = tmp.path();
    let text = description(dir, "term.quit_if_one_screen");
    assert!(!text.contains("Not yet in effect"), "{text}");
}

// Coloured input (P58) in the viewer, with and without `-R`: `-R` is
// accepted and changes nothing, since coloured input is coloured
// whatever it says.

fn git_diff() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ansi/git-diff.txt")
}

/// The cell colour of the first character of `text` on the screen the
/// bytes in `output` draw, and whether it is bold.
fn style_of(output: &[u8], text: &str) -> (vt100::Color, bool) {
    let mut parser = vt100::Parser::new(SIZE.rows, SIZE.cols, 0);
    parser.process(output);
    let screen = parser.screen();
    for row in 0..SIZE.rows {
        let line = screen.contents_between(row, 0, row, SIZE.cols);
        if let Some(col) = line.find(text) {
            let col = u16::try_from(line[..col].chars().count()).unwrap();
            let cell = screen.cell(row, col).unwrap();
            return (cell.fgcolor(), cell.bold());
        }
    }
    panic!("`{text}` is not on the screen:\n{}", screen.contents());
}

#[test]
fn coloured_input_in_the_viewer_shows_the_fixtures_words_in_its_colours() {
    for flags in ["", "-R"] {
        let line = format!(
            "cat '{}' | exec '{}' --no-query {flags}",
            git_diff().display(),
            env!("CARGO_BIN_EXE_codeless"),
        );
        let harness = Harness::spawn(
            Path::new("/bin/sh"),
            &["-c", &line],
            SIZE,
            Options {
                no_query: false,
                ..Options::default()
            },
        )
        .unwrap();
        harness
            .wait_for(
                |screen| screen.contains("println!(\"hello, {name}\");"),
                TIMEOUT,
            )
            .unwrap();
        let output = harness.output();
        let default = vt100::Color::Default;
        let (header, header_bold) = style_of(&output, "diff --git");
        let (hunk, _) = style_of(&output, "@@ -1,7");
        let (removed, _) = style_of(&output, "-fn greet()");
        let (also_removed, _) = style_of(&output, "-    println");
        let (added, _) = style_of(&output, "fn greet(name");
        assert!(header_bold, "{flags}: the header is bold");
        assert_eq!(header, default, "{flags}: the header has no colour");
        assert_ne!(removed, default, "{flags}: removed lines are coloured");
        assert_eq!(removed, also_removed, "{flags}");
        assert_ne!(added, default, "{flags}");
        assert_ne!(added, removed, "{flags}: added and removed differ");
        assert_ne!(hunk, default, "{flags}");
        assert_ne!(hunk, removed, "{flags}");
        harness.send_keys("q").unwrap();
        assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    }
}

#[test]
fn coloured_input_parses_to_styled_lines_with_no_token_classes() {
    let tmp = scratch("colour-parse");
    let dir = tmp.path();
    for flags in [&[][..], &["-R"]] {
        let mut args = flags.to_vec();
        args.extend(["run", "doc.parse", "path=-"]);
        let output = common::codeless()
            .args(&args)
            .env("HOME", dir)
            .env("XDG_CONFIG_HOME", dir.join("xdg"))
            .env_remove("CODELESS")
            .stdin(fs::File::open(git_diff()).unwrap())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{flags:?}: {output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        let result: Value = serde_json::from_str(&text).unwrap();
        let blocks = result["document"]["blocks"].as_array().unwrap();
        assert!(blocks.iter().all(|block| block["kind"] == "line"));
        assert!(
            blocks
                .iter()
                .flat_map(|block| block["spans"].as_array().unwrap())
                .any(|span| span["style"]["fg"] == "red"),
            "{flags:?}"
        );
        assert!(!text.contains("token."), "{flags:?}: {text}");
    }
}

// Release 2, wrap-long-lines: `view.wrap` is in effect, so neither its
// description nor `-S`'s help says otherwise.

#[test]
fn wrap_is_no_longer_marked_not_in_effect() {
    let tmp = scratch("describe-wrap");
    let dir = tmp.path();
    let text = description(dir, "view.wrap");
    assert!(!text.contains("Not yet in effect"), "{text}");
    assert!(text.contains("source or text"), "{text}");
}

#[test]
fn the_help_of_s_does_not_say_it_is_not_in_effect() {
    let tmp = scratch("help-s");
    let dir = tmp.path();
    let output = codeless(dir, &[], &["--help"]);
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    let line = help
        .lines()
        .find(|line| line.trim_start().starts_with("-S"))
        .unwrap_or_else(|| panic!("no help for -S:\n{help}"));
    assert!(!line.contains("not in effect"), "{line:?}");
}
