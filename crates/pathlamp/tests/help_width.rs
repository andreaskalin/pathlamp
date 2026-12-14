//! `--help` wraps to the terminal's width, read from `COLUMNS` (no
//! terminal here), and at most 100 columns.

mod common;

use std::process::Stdio;

/// The standard output of `pathlamp ARGS` with `COLUMNS` set.
fn help(columns: &str, args: &[&str]) -> String {
    let output = common::pathlamp()
        .args(args)
        .env("COLUMNS", columns)
        .env_remove("PATHLAMP")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn longest_line(text: &str) -> usize {
    text.lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
}

#[test]
fn help_fits_a_narrow_terminal() {
    for args in [&["--help"][..], &["help", "run"], &["run", "--help"]] {
        let text = help("80", args);
        assert!(longest_line(&text) <= 80, "{args:?}: {text}");
    }
}

#[test]
fn help_is_capped_at_100_columns_on_a_wide_terminal() {
    let text = help("200", &["--help"]);
    assert!(longest_line(&text) <= 100, "{text}");
    assert!(
        longest_line(&text) > 80,
        "the help does not use the width: {text}"
    );
}
