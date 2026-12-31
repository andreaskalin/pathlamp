//! `pathlamp render` on a markdown file with a NUL: what goes to the
//! terminal is what the same bytes give as a plain text file, `^@` for the
//! NUL and never the byte itself.

mod common;

use std::fs;
use std::path::Path;

/// The standard output of `pathlamp render` of `text` saved as `name`.
fn render(dir: &Path, name: &str, text: &str, options: &[&str]) -> String {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    let output = common::command(Path::new(env!("CARGO_BIN_EXE_pathlamp")))
        .arg("render")
        .args(options)
        .arg(&path)
        .env("XDG_CONFIG_HOME", dir)
        .env("XDG_STATE_HOME", dir)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_line_with_a_nul_is_printed_as_from_a_text_file() {
    let dir = tempfile::tempdir().unwrap();
    for (text, expected) in [
        ("#\0a\n", "#^@a\n"),
        ("-\0a\n", "-^@a\n"),
        ("1.\0a\n", "1.^@a\n"),
        ("\0\0\0\0a\n", "^@^@^@^@a\n"),
    ] {
        assert_eq!(render(dir.path(), "t.txt", text, &[]), expected, "{text:?}");
        assert_eq!(render(dir.path(), "t.md", text, &[]), expected, "{text:?}");
    }
    assert_eq!(render(dir.path(), "t.md", "a\n\0\nb\n", &[]), "a ^@ b\n");
}

#[test]
fn no_nul_byte_is_printed_with_colour_or_without() {
    let dir = tempfile::tempdir().unwrap();
    let text = "# Head\0ing\n\nte\0xt [li\0nk](no\0where \"ti\0tle\") ![al\0t](p\0.png) \
                `co\0de`\n\n```ru\0st\nfn\0\n```\n\n| a\0 |\n|---|\n| \0 |\n";
    for options in [&["--color=never"], &["--color=always"]] {
        let printed = render(dir.path(), "t.md", text, options);
        assert!(!printed.contains('\0'), "{printed:?}");
        assert!(printed.contains("^@"), "{printed:?}");
    }
}
