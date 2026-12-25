//! The hyperlinks the viewer writes on Windows (OSC 8), on the virtual
//! client: web links only. Windows Terminal opens what is clicked
//! through the shell, so a link to a file is text in a link's style, and
//! is followed inside the viewer (P115). These tests only exist on
//! Windows, and run on the Windows CI job.
#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, UnderlineStyle, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

const WEB: &str = "https://example.com/setup.exe";

/// The texts of the links of [`document`] that lead to a file.
const FILE_LINKS: [&str; 5] = ["relative", "absolute", "folder", "own", "spelled"];

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            underline: Some(UnderlineStyle::Single),
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// `doc.md`, with a link of each kind, in a directory whose name has a
/// space and a non-ASCII character; and what its links lead to.
fn document() -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("cl-links \u{e5} ")
        .tempdir()
        .unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("sub")).unwrap();
    fs::write(dir.join("there.md"), "the target text\n").unwrap();
    let plain = plain(&dir.join("there.md"));
    let encoded = plain.replace(' ', "%20");
    let document = dir.join("doc.md");
    fs::write(
        &document,
        format!(
            "The cursor's line, where a link is drawn bold.\n\n\
             [relative](there.md)\n\n\
             [absolute](<{plain}>)\n\n\
             [folder](sub)\n\n\
             [own](file:///{encoded})\n\n\
             [spelled](<FILE://localhost/{plain}>)\n\n\
             [web]({WEB})\n"
        ),
    )
    .unwrap();
    let document = document.to_str().unwrap().to_owned();
    (temp, document)
}

/// `path` as `C:/...`.
fn plain(path: &Path) -> String {
    let canonical = fs::canonicalize(path).unwrap();
    let text = canonical.to_str().unwrap();
    text.strip_prefix(r"\\?\").unwrap().replace('\\', "/")
}

fn viewing(path: &str) -> EventLoop {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 100,
        height: 30,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps()), size);
    event_loop.open(path, Glyphs::Unicode).unwrap();
    event_loop.draw().unwrap();
    event_loop
}

/// The bytes of the first frame.
fn first_frame(event_loop: &EventLoop) -> String {
    String::from_utf8(event_loop.front_end().redraws()[0].bytes.clone()).unwrap()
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
fn only_the_web_link_is_a_hyperlink() {
    let (_dir, path) = document();
    let out = first_frame(&viewing(&path));
    assert_eq!(
        hyperlinks(&out),
        [(WEB.to_owned(), "web".to_owned())],
        "{out:?}"
    );
}

#[test]
fn a_link_to_a_file_is_written_in_the_style_of_a_link() {
    let (_dir, path) = document();
    let out = first_frame(&viewing(&path));
    let web = style_of(&out, "web");
    assert!(!web.is_empty(), "a link has a style: {out:?}");
    for text in FILE_LINKS {
        assert_eq!(style_of(&out, text), web, "{text}: {out:?}");
    }
}

fn call(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job is a turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {}", e.message()));
        }
    }
}

#[test]
fn following_the_relative_link_still_opens_the_file() {
    let (_dir, path) = document();
    let mut view = viewing(&path);
    call(&mut view, "nav.follow", json!({"link": "l1"}));
    let screen = call(&mut view, "view.render", json!({}));
    let lines = screen["lines"].as_array().unwrap();
    assert!(
        lines
            .iter()
            .any(|line| line.as_str().unwrap().contains("the target text")),
        "{screen}"
    );
}
