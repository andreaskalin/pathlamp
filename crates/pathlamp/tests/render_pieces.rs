//! `pathlamp render` of files large enough to be laid out in pieces prints
//! what it did when they were laid out whole, byte for byte, plain and in
//! colour; and `-F` decides as before (release 5, table-rows-as-pieces,
//! criterion 4). As a black box.
//!
//! The output is too much to be written out: it is pinned as a digest. The
//! plain lines are compared with `layout` first, so that a failure shows the
//! first line that is otherwise. A change that is meant to draw or colour
//! otherwise takes the new digests from the failure of the test.

mod common;

use pathlamp_core::Session;
use pathlamp_layout::{Glyphs, LayoutOptions, layout, plain_lines};
use pathlamp_model::Document;
use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::json;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn scratch() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pathlamp-render-pieces-")
        .tempdir()
        .unwrap()
}

/// `pathlamp render` of `path` at `width`, with the colours and hyperlinks
/// of a capable terminal if `color`.
fn render(path: &Path, width: usize, color: bool) -> String {
    let output = common::pathlamp()
        .args(["render", "--no-query", "--width", &width.to_string()])
        .args(["--color", if color { "always" } else { "never" }])
        .arg(path)
        .env("LANG", "C.UTF-8")
        .env("TERM", "xterm-kitty")
        .env("COLORTERM", "truecolor")
        .env_remove("COLUMNS")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap()
}

/// FNV-1a: the same on every platform and with every compiler.
fn digest(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The lines of `path` as `layout` has them.
fn laid_out(path: &Path, width: usize) -> Vec<String> {
    let command = if path.is_dir() {
        "dir.open"
    } else {
        "doc.parse"
    };
    let mut parsed = Session::new()
        .dispatch(command, json!({ "path": path }))
        .unwrap();
    let document: Document = serde_json::from_value(parsed["document"].take()).unwrap();
    let options = LayoutOptions::default();
    plain_lines(&layout(&document, width, &options, Glyphs::Unicode))
}

/// What is printed of `path` at each width, plain and in colour, is what
/// `pins` say: its lines and the digests of both.
fn assert_prints_as_before(path: &Path, pins: &[(usize, usize, u64, u64)]) {
    let mut got = Vec::new();
    for &(width, ..) in pins {
        let plain = render(path, width, false);
        let whole = laid_out(path, width);
        for (i, (line, want)) in plain.lines().zip(&whole).enumerate() {
            assert_eq!(line, want, "line {i} at {width}");
        }
        assert_eq!(plain.lines().count(), whole.len(), "lines at {width}");
        let coloured = render(path, width, true);
        assert_ne!(plain, coloured);
        got.push((width, whole.len(), digest(&plain), digest(&coloured)));
    }
    let shown = |pins: &[(usize, usize, u64, u64)]| -> String {
        let one = |(width, lines, plain, colour): &(usize, usize, u64, u64)| {
            format!("({width}, {lines}, {plain:#018x}, {colour:#018x}),\n")
        };
        pins.iter().map(one).collect()
    };
    assert!(
        got == pins,
        "printed:\n{}pinned:\n{}",
        shown(&got),
        shown(pins)
    );
}

/// Records of a delimited file: ordinary ones, short ones, ones without
/// text, line breaks and delimiters in quotes, blank lines between them.
fn records(delimiter: char, count: usize) -> String {
    let mut text = ["id", "name", "note", "amount", "date", "state"].join(&delimiter.to_string());
    text.push('\n');
    for i in 0..count {
        let fields = match i % 97 {
            13 => vec![i.to_string()],
            // Some pieces of them, one after the other.
            _ if (700..1_000).contains(&i) => vec![String::new(); 6],
            29 => vec![
                i.to_string(),
                format!("\"two\nlines{delimiter} and \"\"more\"\"\""),
            ],
            _ => vec![
                i.to_string(),
                format!("name {i}"),
                "Västerås\u{301} 日本 of words".to_owned(),
                format!("{i}.50"),
                "2026-12-27".to_owned(),
                "open".to_owned(),
            ],
        };
        text.push_str(&fields.join(&delimiter.to_string()));
        text.push('\n');
        if i % 50 == 7 {
            text.push_str("\n\n");
        }
    }
    text
}

fn written(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// At widths where the table is natural, shrunk and scrolled.
const WIDTHS: [usize; 3] = [120, 60, 30];

fn pins(of: [(usize, u64, u64); 3]) -> Vec<(usize, usize, u64, u64)> {
    let all = WIDTHS.into_iter().zip(of);
    all.map(|(width, (lines, plain, colour))| (width, lines, plain, colour))
        .collect()
}

#[test]
fn a_csv_file_of_many_pieces_prints_as_before() {
    let dir = scratch();
    let path = written(dir.path(), "many.csv", &records(',', 2_000));
    assert_prints_as_before(
        &path,
        &pins([
            (2002, 0xf70e_7bce_a2e1_ff10, 0xe597_166a_74c7_bda0),
            (5383, 0xeaa9_9352_25f3_91c4, 0x78d5_12ae_0efd_d07f),
            (2002, 0xf70e_7bce_a2e1_ff10, 0xe597_166a_74c7_bda0),
        ]),
    );
}

#[test]
fn a_tsv_file_of_many_pieces_prints_as_before() {
    let dir = scratch();
    let path = written(dir.path(), "many.tsv", &records('\t', 1_000));
    assert_prints_as_before(
        &path,
        &pins([
            (1002, 0x31fd_d7db_3d97_6254, 0xfb0b_5c02_13a2_6c50),
            (2379, 0x71d6_a634_b848_b03c, 0x7ccf_dd19_f63a_6313),
            (1002, 0x31fd_d7db_3d97_6254, 0xfb0b_5c02_13a2_6c50),
        ]),
    );
}

/// Tables of many pieces, small ones and one in a list, with links and
/// emphasis in the cells, beside code that is highlighted.
#[test]
fn a_markdown_file_with_tables_among_other_blocks_prints_as_before() {
    let mut md = "# Head\n\nSome *words* of a [link](https://example.org/a).\n\n".to_owned();
    let row = "| **bold** `code` | [link](https://example.org/b) | words å and 日本 |\n";
    let table = |rows: usize| "| a | b | c |\n|:--|:-:|--:|\n".to_owned() + &row.repeat(rows);
    let code = "```rust\nfn main() { let x = \"text\"; } // note\n```\n";
    for (i, rows) in [600, 3, 171, 170, 400].into_iter().enumerate() {
        write!(md, "## Part {i}\n\n{}\n{code}\nwords\n\n", table(rows)).unwrap();
    }
    let within = table(300).trim_end().replace('\n', "\n  ");
    write!(md, "- {within}\n\n{}", table(200)).unwrap();
    let dir = scratch();
    let path = written(dir.path(), "tables.md", &md);
    assert_prints_as_before(
        &path,
        &pins([
            (1913, 0x8e1f_5e5c_c674_e08f, 0xb1a7_be51_ed23_8158),
            (1913, 0x2c08_969a_155a_765f, 0x71b7_8adc_0c6a_e600),
            (3762, 0x7ccf_70fe_d7f1_6815, 0xf8ad_7fcc_aa25_6c70),
        ]),
    );
}

/// Many lines, and one of more than 16 KiB with tokens across its cuts.
#[test]
fn a_source_file_prints_as_before() {
    let mut text = String::new();
    for i in 0..1_500 {
        writeln!(
            text,
            "fn f{i}() -> &'static str {{ \"text {i}\" }} // å {i}"
        )
        .unwrap();
        if i == 700 {
            let items: String = (0..4_000).map(|n| format!("\"s{n}\", ")).collect();
            writeln!(text, "const LONG: &[&str] = &[{items}];").unwrap();
        }
    }
    let dir = scratch();
    let path = written(dir.path(), "long.rs", &text);
    assert_prints_as_before(
        &path,
        &pins([
            (1792, 0x576f_e9e2_5e92_6183, 0xe2d2_e2d7_12f9_b67f),
            (2084, 0x4a78_55f1_33b2_801d, 0xd2f8_25cc_c0da_b445),
            (4166, 0x8e80_6319_4cf8_e3f5, 0x7039_1d12_cd52_dbc3),
        ]),
    );
}

#[test]
fn a_directory_prints_as_before() {
    let dir = scratch();
    let listed = dir.path().join("listed");
    std::fs::create_dir(&listed).unwrap();
    for i in 0..700 {
        written(&listed, &format!("file-{i:03}.md"), "x\n");
    }
    std::fs::create_dir(listed.join("inner")).unwrap();
    assert_prints_as_before(
        &listed,
        &pins([
            (701, 0x67b5_ac1a_ef17_3b3e, 0xb959_ae82_feb9_1db5),
            (701, 0x67b5_ac1a_ef17_3b3e, 0xb959_ae82_feb9_1db5),
            (701, 0x67b5_ac1a_ef17_3b3e, 0xb959_ae82_feb9_1db5),
        ]),
    );
}

const TIMEOUT: Duration = Duration::from_secs(20);
const SIZE: Size = Size {
    cols: 124,
    rows: 24,
};

/// A CSV table of `rows` records of 30 fields: more than 512 cells from 17
/// on, so more than a piece on less than a screen.
fn thirty_fields(rows: usize) -> String {
    let line = |field: &str| vec![field; 30].join(",") + "\n";
    line("h") + &line("x").repeat(rows)
}

fn with_f(path: &Path) -> Harness {
    let binary = Path::new(env!("CARGO_BIN_EXE_pathlamp"));
    let args = ["-F", path.to_str().unwrap()];
    Harness::spawn(binary, &args, SIZE, Options::default()).unwrap()
}

/// The header, the divider and 21 records are one line fewer than the
/// screen: they are printed on it.
#[test]
fn f_prints_a_table_of_more_than_a_piece_that_is_just_under_a_screen() {
    let dir = scratch();
    let path = written(dir.path(), "under.csv", &thirty_fields(21));
    let harness = with_f(&path);
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{}", harness.screen());
    let screen = harness.screen();
    let want = laid_out(&path, usize::from(SIZE.cols));
    assert_eq!(want.len(), 23);
    assert_eq!(&screen.rows()[..23], &want[..], "{screen}");
    assert!(!harness.modes().unwrap().alternate_screen);
}

/// One record more fills the screen, and many more are pieces beyond it:
/// the viewer shows them.
#[test]
fn f_opens_the_viewer_for_a_table_of_a_screen_or_more() {
    let dir = scratch();
    for rows in [22, 400] {
        let path = written(dir.path(), "over.csv", &thirty_fields(rows));
        let harness = with_f(&path);
        harness
            .wait_for(|screen| screen.contains("x │ x"), TIMEOUT)
            .unwrap();
        assert!(harness.modes().unwrap().alternate_screen, "{rows} records");
        harness.send_keys("q").unwrap();
        assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
    }
}
