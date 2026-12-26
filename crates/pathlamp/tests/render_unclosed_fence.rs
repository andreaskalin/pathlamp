//! `pathlamp render` draws the code of an unclosed fence in a list item or
//! a footnote, also when blank lines follow it, as they do in a file that
//! was cut off.

mod common;

use std::fs;

/// What `pathlamp render` prints for a markdown file that holds `md`.
fn render(md: &str) -> String {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-unclosed-fence")
        .tempdir()
        .unwrap();
    let file = dir.path().join("t.md");
    fs::write(&file, md).unwrap();
    let output = common::pathlamp()
        .arg("render")
        .arg(&file)
        .args(["--width", "40"])
        // Never the user's configuration.
        .env("XDG_CONFIG_HOME", dir.path())
        .env_remove("PATHLAMP_CONFIG")
        .env_remove("PATHLAMP")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_code_lines_are_drawn() {
    for md in [
        "- ```\n  alpha\n  beta\n\n",
        "1. ~~~ sh\r\n   alpha\r\n   beta\r\n\r\ntext\r\n",
        "see[^n]\n\n[^n]: ```\n    alpha\n    beta\n\n",
    ] {
        let drawn = render(md);
        for line in ["alpha", "beta"] {
            assert!(drawn.contains(line), "no {line} for {md:?}:\n{drawn}");
        }
    }
}
