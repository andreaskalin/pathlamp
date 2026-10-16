//! `codeless render` in colour: the global `--color` flag (decision
//! P41), `NO_COLOR`, and highlighted code, as a black box.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Size};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// `codeless ARGS` in the repository, with no configuration and no
/// terminal variables beyond `env`.
fn codeless(env: &[(&str, &str)], args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    output
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

/// A fixture file in a directory of this test process.
fn fixture(name: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("codeless-render-color-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

const INLINES: &str =
    "# Title\n\nSome *soft* and **loud** text with [a link](https://example.com).\n";

const CODE: &str = "# Code\n\n```rust\nfn main() { let s = \"hi\"; }\n```\n";

/// Every SGR sequence's parameters, in order; panics on an escape
/// sequence that is not a well-formed SGR one.
fn sgr_parameters(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('\x1b') {
        let after = &rest[at + 1..];
        assert!(after.starts_with('['), "not a CSI at {:?}", &rest[at..]);
        let end = after
            .find(|c: char| !(c.is_ascii_digit() || c == ';' || c == ':' || c == '['))
            .unwrap_or_else(|| panic!("unterminated: {:?}", &rest[at..]));
        assert_eq!(&after[end..end + 1], "m", "not SGR: {:?}", &rest[at..]);
        found.push(after[1..end].to_owned());
        rest = &after[end + 1..];
    }
    found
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

/// Whether one SGR parameter list sets a foreground colour.
fn sets_colour(parameters: &str) -> bool {
    parameters.split(';').any(|p| {
        p.parse::<u8>()
            .is_ok_and(|n| (30..=38).contains(&n) || (90..=97).contains(&n))
    })
}

fn colour_codes(text: &str) -> Vec<String> {
    sgr_parameters(text)
        .into_iter()
        .filter(|p| sets_colour(p))
        .collect()
}

#[test]
fn always_colours_the_heading_even_when_piped() {
    let text = stdout(&codeless(&[], &["render", "README.md", "--color=always"]));
    // heading.1 is cyan and bold (and underlined, but without TERM the
    // terminal is not trusted with underline); no TERM gives 16 colours.
    assert!(text.contains("\x1b[1;36mcodeless\x1b[0m"), "{text:?}");
    let plain = stdout(&codeless(&[], &["render", "README.md", "--color=never"]));
    assert_eq!(strip(&text), plain);
}

#[test]
fn never_writes_no_escape_sequence_and_is_the_plain_rendering() {
    let env = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];
    let never = codeless(&env, &["render", "README.md", "--color=never"]);
    assert!(!never.stdout.contains(&0x1b));
    let plain = codeless(&[], &["render", "README.md"]);
    assert_eq!(never.stdout, plain.stdout);
}

#[test]
fn auto_piped_is_never() {
    let env = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];
    let auto = codeless(&env, &["render", "README.md", "--color=auto"]);
    let never = codeless(&env, &["render", "README.md", "--color=never"]);
    assert_eq!(auto.stdout, never.stdout);
    let default = codeless(&env, &["render", "README.md"]);
    assert_eq!(default.stdout, never.stdout);
}

#[test]
fn always_beats_a_monochrome_term_and_no_color_with_16_colours() {
    for env in [[("TERM", "vt100")], [("NO_COLOR", "1")]] {
        let text = stdout(&codeless(&env, &["render", "README.md", "--color=always"]));
        let codes = colour_codes(&text);
        assert!(!codes.is_empty(), "{env:?}: {text:?}");
        assert!(
            codes.iter().all(|c| !c.contains("38;")),
            "{env:?}: 16 colours only, {codes:?}"
        );
    }
}

#[test]
fn a_depth_value_colours_piped_output_at_that_depth() {
    let env = [("TERM", "xterm-256color")];
    for depth in ["16", "256", "rgb"] {
        let text = stdout(&codeless(
            &env,
            &["render", "README.md", &format!("--color={depth}")],
        ));
        assert!(!colour_codes(&text).is_empty(), "--color={depth}: {text:?}");
    }
    let none = stdout(&codeless(&env, &["render", "README.md", "--color=none"]));
    assert!(colour_codes(&none).is_empty(), "{none:?}");
    assert!(none.contains("\x1b[1;4mcodeless\x1b[0m"), "{none:?}");
    let piped = stdout(&codeless(&env, &["render", "README.md", "--color=256"]));
    assert!(piped.contains("\x1b[1;4;36mcodeless\x1b[0m"), "{piped:?}");
}

#[test]
fn caps_reports_a_depth_value_as_an_override_and_always_as_detected() {
    let env = [("TERM", "xterm-256color")];
    let caps = stdout(&codeless(&env, &["caps", "--color=256"]));
    assert!(caps.lines().any(|l| l == "color: 256 (override)"), "{caps}");
    let caps = stdout(&codeless(&env, &["caps", "--color=always"]));
    assert!(caps.lines().any(|l| l == "color: 256 (env)"), "{caps}");
    let caps = stdout(&codeless(&env, &["caps", "--color=never"]));
    assert!(
        caps.lines().any(|l| l == "color: none (override)"),
        "{caps}"
    );
}

/// `text` without its OSC 8 sequences. On a terminal that has
/// hyperlinks a link is one (`render_hyperlinks.rs`); the checks here
/// are on the SGR sequences alone.
fn without_hyperlinks(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("\x1b]8;;") {
        plain.push_str(&rest[..at]);
        let end = rest[at..].find("\x1b\\").expect("a terminated OSC 8");
        rest = &rest[at + end + 2..];
    }
    plain.push_str(rest);
    plain
}

/// `codeless render FILE` on a terminal (auto), with `NO_COLOR=1`, and
/// what it wrote.
fn render_on_a_terminal(file: &Path, no_color: bool) -> String {
    let codeless = env!("CARGO_BIN_EXE_codeless");
    let file = file.to_str().unwrap();
    let mut args = vec![];
    if no_color {
        args.push("NO_COLOR=1");
    }
    args.extend([codeless, "render", file, "--width", "70"]);
    let harness = Harness::spawn(
        "/usr/bin/env",
        &args,
        Size { cols: 80, rows: 24 },
        Options {
            term: "xterm-kitty".into(),
            no_query: false,
            ..Options::default()
        },
    )
    .unwrap();
    let status = harness.wait_exit(Duration::from_secs(10)).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    String::from_utf8(harness.output()).unwrap()
}

#[test]
fn auto_on_a_terminal_colours() {
    let file = fixture("auto.md", INLINES);
    let text = render_on_a_terminal(&file, false);
    assert!(
        !colour_codes(&without_hyperlinks(&text)).is_empty(),
        "{text:?}"
    );
}

#[test]
fn no_color_on_a_terminal_keeps_bold_italic_and_underline_without_colour() {
    let file = fixture("no-color.md", INLINES);
    let text = render_on_a_terminal(&file, true);
    assert!(
        colour_codes(&without_hyperlinks(&text)).is_empty(),
        "{text:?}"
    );
    assert!(
        text.contains("\x1b[1mloud\x1b[0m"),
        "strong is bold: {text:?}"
    );
    assert!(
        text.contains("\x1b[4m\x1b]8;;https://example.com\x1b\\a link\x1b]8;;\x1b\\\x1b[0m"),
        "a link is underlined, and a hyperlink on a kitty: {text:?}"
    );
    assert!(
        text.contains("\x1b[3msoft\x1b[0m"),
        "emphasis is italic: {text:?}"
    );
}

#[test]
fn highlighted_code_is_well_formed_sgr_around_its_tokens() {
    let file = fixture("code.md", CODE);
    let file = file.to_str().unwrap();
    let text = stdout(&codeless(&[], &["render", file, "--color=always"]));
    sgr_parameters(&text);
    let plain = stdout(&codeless(&[], &["render", file, "--color=never"]));
    assert_eq!(strip(&text), plain);

    let mut screen = vt100::Parser::new(24, 80, 0);
    screen.process(text.replace('\n', "\r\n").as_bytes());
    let screen = screen.screen();
    let row = plain.lines().position(|l| l.contains("fn main")).unwrap();
    let line = plain.lines().nth(row).unwrap();
    let col_of = |needle: &str| {
        let byte = line.find(needle).unwrap();
        u16::try_from(line[..byte].chars().count()).unwrap()
    };
    let row = u16::try_from(row).unwrap();
    let fg = |col: u16| screen.cell(row, col).unwrap().fgcolor();
    // token.keyword is magenta (5), token.string green (2).
    let keyword = col_of("fn");
    assert_eq!(fg(keyword), vt100::Color::Idx(5));
    assert_eq!(fg(keyword + 1), vt100::Color::Idx(5));
    // code.block is white (7): the space after `fn` is code, not keyword.
    assert_eq!(fg(keyword + 2), vt100::Color::Idx(7), "the space after fn");
    let string = col_of("\"hi\"");
    for col in string..string + 4 {
        assert_eq!(fg(col), vt100::Color::Idx(2), "column {col}");
    }
    let let_ = col_of("let");
    assert_eq!(fg(let_), vt100::Color::Idx(5));
}

/// More code blocks than a subscription queues events: every block is
/// highlighted, the last as the first (the render's own consumer of
/// `doc.progressed` must not lose events to the bus bound).
#[test]
fn blocks_past_the_event_queue_bound_are_highlighted_like_the_first() {
    const BLOCKS: usize = 1030;
    const { assert!(BLOCKS > codeless_command::MAX_QUEUED_EVENTS) };
    let mut text = String::new();
    for i in 0..BLOCKS {
        text.push_str(&format!(
            "Block {i}.\n\n```rust\nfn f{i}() {{ let s = \"hi\"; }}\n```\n\n"
        ));
    }
    let file = fixture("many-blocks.md", &text);
    let output = codeless(
        &[],
        &[
            "render",
            "--no-query",
            "--width",
            "100",
            "--color",
            "always",
            file.to_str().unwrap(),
        ],
    );
    let rendered = stdout(&output);
    let line_of = |i: usize| {
        let name = format!("f{i}");
        let line = rendered
            .lines()
            .find(|l| l.contains(&name))
            .unwrap_or_else(|| panic!("no line with {name}"));
        sgr_parameters(line)
    };
    let first = line_of(0);
    assert!(
        first.iter().any(|p| p == "35"),
        "the first block is not highlighted"
    );
    assert_eq!(line_of(BLOCKS - 1), first);
}

// Coloured input (P58): `git diff --color | codeless -`.

const GIT_DIFF: &[u8] = include_bytes!("../../../fixtures/ansi/git-diff.txt");

/// `codeless ARGS` with `stdin` piped in, as `codeless` does it.
fn codeless_piped(env: &[(&str, &str)], args: &[&str], stdin: &[u8]) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .args(args)
        .current_dir(repo_root())
        .env_clear()
        .env("XDG_CONFIG_HOME", repo_root().join("target/no-config"))
        .env("LANG", "C.UTF-8")
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    output
}

#[test]
fn piped_coloured_input_parses_to_spans_with_its_colours() {
    let output = codeless_piped(&[], &["run", "doc.parse", "path=-"], GIT_DIFF);
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let document = &result["document"];
    assert_eq!(document["kind"], "text");
    let removed = &document["blocks"][5]["spans"][0];
    assert_eq!(removed["text"], "-fn greet() {", "{document}");
    assert_eq!(removed["style"]["fg"], "red");
    let header = &document["blocks"][0]["spans"][0];
    assert_eq!(header["style"]["bold"], true, "{document}");
}

#[test]
fn piped_coloured_input_gives_doc_text_sanitised() {
    let output = codeless_piped(&[], &["run", "doc.text", "path=-"], GIT_DIFF);
    assert!(!output.stdout.contains(&0x1b), "{output:?}");
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let text = result["text"].as_str().unwrap();
    assert!(text.contains("^[[31m-fn greet() {^[[m"), "{text:?}");
}

/// Coloured output with every kind of sequence that is not SGR in it,
/// each between two letters: CSI (erase, cursor position, a private
/// mode, one with an intermediate byte), OSC 0, 52 and 8 ended by BEL
/// or `ESC \`, DCS, APC, PM, SOS, and the two-byte escapes `ESC 7`,
/// `ESC 8` and `ESC c`.
const NON_SGR: &[u8] = b"\x1b[1mstart\x1b[0m a\x1b[2Jb\x1b[10;20Hc\x1b[?25ld\
    \x1b]0;evil title\x07e\x1b]52;c;ZXZpbA==\x1b\\f\x1b]8;;http://evil.example/\x1b\\g\
    \x1bPq#0;2;0;0;0\x1b\\h\x1b_apc payload\x1b\\i\x1b^pm payload\x1b\\j\
    \x1bXsos payload\x1b\\k\x1b7l\x1b8m\x1bcn\x1b[2 qo\n";

#[test]
fn render_never_of_sequences_other_than_sgr_is_the_text_alone() {
    let output = codeless_piped(&[], &["render", "-", "--color=never"], NON_SGR);
    assert!(!output.stdout.contains(&0x1b), "{output:?}");
    assert_eq!(stdout(&output), "start abcdefghijklmno\n");
}

#[test]
fn render_always_of_sequences_other_than_sgr_writes_sgr_alone() {
    let env = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];
    let output = codeless_piped(&env, &["render", "-", "--color=always"], NON_SGR);
    let text = stdout(&output);
    // Panics on any escape sequence that is not SGR.
    sgr_parameters(&text);
    assert_eq!(strip(&text), "start abcdefghijklmno\n");
    for payload in ["evil", "ZXZpbA==", "payload", "^["] {
        assert!(!text.contains(payload), "{payload:?} in {text:?}");
    }
}

#[test]
fn a_line_of_sequences_alone_renders_as_an_empty_line() {
    let input = b"\x1b[1mx\x1b[0m\n\x1b[2K\x1b[0m\ny\n";
    let output = codeless_piped(&[], &["render", "-", "--color=never"], input);
    assert_eq!(stdout(&output), "x\n\ny\n");
}

/// `count` byte strings of up to 300 bytes, dense in escape sequence
/// bytes, from a fixed seed: the same cases on every run.
fn byte_soup(count: usize) -> Vec<Vec<u8>> {
    const ALPHABET: &[u8] = b"\x1b\x1b\x1b[[]P\\_^X;;0123456789m?>\x07\n\r\t a\xc3\xa9\xff\x9b";
    let mut state: u64 = 0x5eed_c0de;
    let mut next = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state >> 33
    };
    (0..count)
        .map(|_| {
            let len = usize::try_from(next() % 300).unwrap();
            let mut bytes = b"\x1b[1mhead\x1b[0m\n".to_vec();
            bytes.extend(
                (0..len).map(|_| ALPHABET[usize::try_from(next()).unwrap() % ALPHABET.len()]),
            );
            bytes
        })
        .collect()
}

#[test]
fn render_never_of_escape_dense_bytes_writes_no_escape_or_control() {
    for (i, input) in byte_soup(24).iter().enumerate() {
        let output = codeless_piped(&[], &["render", "-", "--color=never"], input);
        let text = stdout(&output);
        assert!(
            text.chars()
                .all(|c| c == '\n' || !(c.is_control() || ('\u{80}'..='\u{9f}').contains(&c))),
            "case {i}: {text:?}"
        );
        assert_eq!(text.lines().next(), Some("head"), "case {i}: {text:?}");
    }
}

#[test]
fn render_always_of_escape_dense_bytes_writes_sgr_alone() {
    for (i, input) in byte_soup(24).iter().enumerate() {
        let output = codeless_piped(&[], &["render", "-", "--color=always"], input);
        let text = stdout(&output);
        // Panics on any escape sequence that is not SGR.
        sgr_parameters(&text);
        let plain = codeless_piped(&[], &["render", "-", "--color=never"], input);
        assert_eq!(strip(&text), stdout(&plain), "case {i}");
    }
}

#[test]
fn render_of_cut_sequences_still_shows_the_rest_of_the_line() {
    let input = b"\x1b[1mok\x1b[0m \x1b[31\nnext line\x1b\n\x1b[32mlast\x1b";
    let never = codeless_piped(&[], &["render", "-", "--color=never"], input);
    assert_eq!(stdout(&never), "ok\nnext line\nlast\n");
    let always = codeless_piped(&[], &["render", "-", "--color=always"], input);
    let text = stdout(&always);
    sgr_parameters(&text);
    assert_eq!(strip(&text), "ok\nnext line\nlast\n");
}

// Criterion 5: `--color=none` keeps the input's attributes and drops its
// colours, `never` writes no escape sequence, `always` and the depth
// values write the colours (P41).

/// `text` as a terminal of 24 rows and 80 columns shows it.
fn screen_of(text: &str) -> vt100::Parser {
    let mut screen = vt100::Parser::new(24, 80, 0);
    screen.process(text.replace('\n', "\r\n").as_bytes());
    screen
}

/// The cells where `needle` is shown on the screen of `text`.
fn cells_of<'a>(screen: &'a vt100::Parser, text: &str, needle: &str) -> Vec<&'a vt100::Cell> {
    let plain = strip(text);
    let (row, line) = plain
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} not in {plain:?}"));
    let col = line[..line.find(needle).unwrap()].chars().count();
    let row = u16::try_from(row).unwrap();
    (col..col + needle.chars().count())
        .map(|c| {
            screen
                .screen()
                .cell(row, u16::try_from(c).unwrap())
                .unwrap()
        })
        .collect()
}

const MAN: &[u8] = b"\x1b[1mNAME\x1b[0m\n  \x1b[4mfile\x1b[24m and \x1b[1;31mbold red\x1b[0m\n";

#[test]
fn none_keeps_the_inputs_bold_and_underline_and_drops_its_colour() {
    let env = [("TERM", "xterm-256color")];
    let output = codeless_piped(&env, &["render", "-", "--color=none"], MAN);
    let text = stdout(&output);
    assert!(colour_codes(&text).is_empty(), "{text:?}");
    let screen = screen_of(&text);
    let name = cells_of(&screen, &text, "NAME");
    assert!(name.iter().all(|c| c.bold()), "NAME is bold: {text:?}");
    let file = cells_of(&screen, &text, "file");
    assert!(
        file.iter().all(|c| c.underline()),
        "file is underlined: {text:?}"
    );
    let bold_red = cells_of(&screen, &text, "bold red");
    assert!(
        bold_red
            .iter()
            .all(|c| c.bold() && c.fgcolor() == vt100::Color::Default),
        "bold, not red: {text:?}"
    );
    let and = cells_of(&screen, &text, " and ");
    assert!(and.iter().all(|c| !c.bold() && !c.underline()), "{text:?}");
}

#[test]
fn never_writes_no_escape_sequence_for_coloured_input() {
    let env = [("TERM", "xterm-kitty"), ("COLORTERM", "truecolor")];
    let output = codeless_piped(&env, &["render", "-", "--color=never"], MAN);
    assert!(!output.stdout.contains(&0x1b), "{output:?}");
    assert_eq!(stdout(&output), "NAME\n  file and bold red\n");
    let output = codeless_piped(&env, &["render", "-", "--color=never"], GIT_DIFF);
    assert!(!output.stdout.contains(&0x1b), "{output:?}");
    assert!(stdout(&output).lines().any(|l| l == "-fn greet() {"));
}

#[test]
fn always_writes_the_colours_of_the_git_diff() {
    let output = codeless_piped(&[], &["render", "-", "--color=always"], GIT_DIFF);
    let text = stdout(&output);
    sgr_parameters(&text);
    let never = codeless_piped(&[], &["render", "-", "--color=never"], GIT_DIFF);
    assert_eq!(strip(&text), stdout(&never));
    let screen = screen_of(&text);
    let fg = |needle: &str| -> Vec<vt100::Color> {
        cells_of(&screen, &text, needle)
            .iter()
            .map(|c| c.fgcolor())
            .collect()
    };
    // Without TERM: 16 colours; red is 1, green 2, cyan 6.
    assert!(
        fg("-fn greet() {")
            .iter()
            .all(|c| *c == vt100::Color::Idx(1)),
        "{text:?}"
    );
    assert!(
        fg("+fn greet(name: &str) {")
            .iter()
            .all(|c| *c == vt100::Color::Idx(2)),
        "{text:?}"
    );
    assert!(
        fg("@@ -1,7 +1,7 @@")
            .iter()
            .all(|c| *c == vt100::Color::Idx(6)),
        "{text:?}"
    );
    let header = cells_of(&screen, &text, "diff --git a/greet.rs b/greet.rs");
    assert!(header.iter().all(|c| c.bold()), "{text:?}");
    assert!(
        fg(" fn main() {")
            .iter()
            .all(|c| *c == vt100::Color::Default),
        "{text:?}"
    );
}

#[test]
fn depth_values_write_indexed_and_true_colours_of_the_input() {
    let input = b"\x1b[38;5;208morange\x1b[0m \x1b[38;2;250;130;10mtrue\x1b[0m\n";
    let env = [("TERM", "xterm-256color")];
    let rgb = stdout(&codeless_piped(
        &env,
        &["render", "-", "--color=rgb"],
        input,
    ));
    let screen = screen_of(&rgb);
    assert!(
        cells_of(&screen, &rgb, "orange")
            .iter()
            .all(|c| c.fgcolor() == vt100::Color::Idx(208)),
        "{rgb:?}"
    );
    assert!(
        cells_of(&screen, &rgb, "true")
            .iter()
            .all(|c| c.fgcolor() == vt100::Color::Rgb(250, 130, 10)),
        "{rgb:?}"
    );
    let sixteen = stdout(&codeless_piped(&env, &["render", "-", "--color=16"], input));
    let codes = colour_codes(&sixteen);
    assert!(!codes.is_empty(), "{sixteen:?}");
    assert!(
        codes.iter().all(|c| !c.contains("38;")),
        "16 colours only: {codes:?}"
    );
}
