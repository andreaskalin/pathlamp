//! The hyperlinks of `pathlamp render` on Windows: those of the viewer
//! (`windows_links` in pathlamp-tui), web links only (P115). On the built
//! binary. These tests only exist on Windows, and run on the Windows CI
//! job.
#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

const WEB: &str = "https://example.com/setup.exe";

/// The texts of the links of the document that lead to a file.
const FILE_LINKS: [&str; 5] = ["relative", "absolute", "folder", "own", "spelled"];

/// `path` as `C:/...`.
fn plain(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap();
    let text = canonical.to_str().unwrap();
    text.strip_prefix(r"\\?\").unwrap().replace('\\', "/")
}

/// Each hyperlink of `out`, its URI and its text.
fn hyperlinks(out: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for part in out.split("\x1b]8;").skip(1) {
        let (opener, rest) = part.split_once("\x1b\\").unwrap();
        let uri = opener.split_once(';').unwrap().1;
        if !uri.is_empty() {
            let text = rest.split('\x1b').next().unwrap();
            found.push((uri.to_owned(), text.to_owned()));
        }
    }
    found
}

/// The SGR parameters in force where the run of text `word` starts.
#[track_caller]
fn style_of(out: &str, word: &str) -> Vec<String> {
    let mut params: Vec<String> = Vec::new();
    let mut rest = out;
    while !rest.is_empty() {
        if let Some(osc) = rest.strip_prefix("\x1b]") {
            rest = osc.split_once("\x1b\\").unwrap().1;
        } else if let Some(csi) = rest.strip_prefix("\x1b[") {
            let end = csi.find(|c: char| c.is_ascii_alphabetic()).unwrap();
            if csi[end..].starts_with('m') {
                match &csi[..end] {
                    "0" | "" => params.clear(),
                    set => params.push(set.to_owned()),
                }
            }
            rest = &csi[end + 1..];
        } else {
            let end = rest.find('\x1b').unwrap_or(rest.len());
            if rest[..end].trim_end() == word {
                return params;
            }
            rest = &rest[end..];
        }
    }
    panic!("no run {word:?} in {out:?}");
}

#[test]
fn render_writes_a_hyperlink_for_the_web_link_only() {
    let temp = tempfile::Builder::new()
        .prefix("cl-links \u{e5} ")
        .tempdir()
        .unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("sub")).unwrap();
    fs::write(dir.join("there.md"), "x\n").unwrap();
    let plain = plain(&dir.join("there.md"));
    let encoded = plain.replace(' ', "%20");
    let document = dir.join("doc.md");
    fs::write(
        &document,
        format!(
            "[relative](there.md)\n\n\
             [absolute](<{plain}>)\n\n\
             [folder](sub)\n\n\
             [own](file:///{encoded})\n\n\
             [spelled](<FILE://localhost/{plain}>)\n\n\
             [web]({WEB})\n"
        ),
    )
    .unwrap();

    // Never the configuration of the machine that runs the tests.
    let output = common::pathlamp()
        .args(["render", document.to_str().unwrap(), "--color=always"])
        .env("TERM", "xterm-kitty")
        .env_remove("TMUX")
        .env("APPDATA", dir.join("no-appdata"))
        .env("XDG_CONFIG_HOME", dir.join("no-config"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let out = String::from_utf8(output.stdout).unwrap();

    assert_eq!(
        hyperlinks(&out),
        [(WEB.to_owned(), "web".to_owned())],
        "{out:?}"
    );
    let web = style_of(&out, "web");
    assert!(!web.is_empty(), "a link has a style: {out:?}");
    for text in FILE_LINKS {
        assert_eq!(style_of(&out, text), web, "{text}: {out:?}");
    }
}
