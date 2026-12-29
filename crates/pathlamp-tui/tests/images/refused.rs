//! An image whose file may not be opened, or is none that can be shown, is its
//! text: nothing is fetched and nothing hangs. One that had a picture is its
//! text again when its file is gone, wherever the reader stands.

use std::net::TcpListener;
use std::time::Instant;

use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_tui::EventLoop;
use serde_json::json;

use crate::draw_common::*;
use crate::drawn_search_common::{cursor_mode, paragraphs, screen_row};
use crate::image_common::*;

fn red() -> Vec<u8> {
    image("red.png", (60, 40))
}

/// Checks that `target` is text where a file beside it has its picture.
#[track_caller]
fn assert_is_text(v: &mut Viewer, target: &str) {
    settle(&mut v.view);
    some_turns(&mut v.view);
    let view = &mut v.view;
    let right = all_of("red.png", (1, 1), (6, 2));
    assert_eq!(images_on(view), [right], "{target}");
    assert_eq!(rows(view)[3], "[image: not shown]", "{target}");
    assert_eq!(rows(view)[5], "end", "{target}");
}

fn text_with(target: &str) -> String {
    format!("![shown](red.png)\n\n![not shown]({target})\n\nend\n")
}

#[test]
fn one_that_is_missing_or_no_file_or_no_image_is_its_text() {
    let files = [
        ("red.png", red()),
        ("folder.png/red.png", red()),
        ("text.png", b"no image\n".to_vec()),
        ("empty.png", Vec::new()),
        ("damaged.png", damaged(60, 40)),
        ("cut.png", red()[..600].to_vec()),
        (".git/HEAD", b"ref: refs/heads/main\n".to_vec()),
    ];
    for target in [
        "missing.png",
        "no/such/folder.png",
        "folder.png",
        "text.png",
        "empty.png",
        "damaged.png",
        "cut.png",
        "doc.md",
    ] {
        let mut v = showing(&text_with(target), &files, (60, 24));
        assert_is_text(&mut v, target);
    }
}

/// Neither by its path nor by a link of the file system.
#[test]
fn one_outside_the_project_is_its_text() {
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("out.png");
    write(&file, &red());
    let absolute = file.to_str().unwrap().to_owned();
    let url = format!("file://{absolute}");
    let above = format!("{}{absolute}", "../".repeat(20));
    for target in [&absolute, &url, &above] {
        let mut v = showing(&text_with(target), &[("red.png", red())], (60, 24));
        assert_is_text(&mut v, target);
    }
    #[cfg(unix)]
    for (link, to) in [("file.png", file.as_path()), ("folder", outside.path())] {
        let target = if link == "folder" {
            "folder/out.png"
        } else {
            link
        };
        let (link, to) = (link.to_owned(), to.to_owned());
        let mut v = with(target, move |dir| {
            std::os::unix::fs::symlink(to, dir.join(link)).unwrap();
        });
        assert_is_text(&mut v, target);
    }
}

/// A viewer of `target`, for which `make` has made what there is.
fn with(target: &str, make: impl FnOnce(&std::path::Path) + 'static) -> Viewer {
    let setup = beside(&[("red.png", red())], (60, 24), &Door::default());
    let prepare = setup.prepare.unwrap();
    let setup = Setup {
        size: setup.size,
        caps: of_pictures(caps(true)),
        prepare: Some(Box::new(move |dir, session| {
            prepare(dir, session);
            make(dir);
        })),
        ..Setup::default()
    };
    viewer(&text_with(target), setup)
}

/// Nobody writes to it, and who opens it waits for ever.
#[cfg(unix)]
#[test]
fn a_named_pipe_is_its_text_and_holds_nothing_up() {
    let begun = Instant::now();
    let mut v = with("pipe.png", |dir| {
        let made = std::process::Command::new("mkfifo")
            .arg(dir.join("pipe.png"))
            .status();
        assert!(made.unwrap().success());
    });
    assert_is_text(&mut v, "pipe.png");
    key(&mut v.view, "G");
    assert!(begun.elapsed() < TIMEOUT);
}

/// Nobody is asked for one on the network.
#[test]
fn one_on_the_network_is_its_text_and_nothing_is_fetched() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let address = server.local_addr().unwrap();
    for target in [
        format!("http://{address}/a.png"),
        format!("https://{address}/a.png"),
        format!("//{address}/a.png"),
        format!("ftp://{address}/a.png"),
        "data:image/png;base64,iVBORw0KGgo=".to_owned(),
    ] {
        let mut v = showing(&text_with(&target), &[("red.png", red())], (60, 24));
        assert_is_text(&mut v, &target);
        // With the reader's eyes on its link too.
        presses(&mut v.view, "tab", 2);
        some_turns(&mut v.view);
        let asked = server.accept().map(|_| ());
        let kind = asked.map_err(|error| error.kind());
        assert_eq!(kind, Err(std::io::ErrorKind::WouldBlock), "{target}");
    }
}

/// A read that never ends leaves its image the text, and all else is shown and
/// answered.
#[test]
fn a_file_that_is_never_read_to_its_end_holds_up_no_other_and_no_key() {
    let door = Door::default();
    door.hold("green.png", Size);
    door.hold("blue.png", Picture);
    let text = "![a](green.png)\n\n![b](blue.png)\n\n![c](red.png)\n\nend\n";
    let files = ["green.png", "blue.png", "red.png"].map(|name| (name, image(name, (60, 40))));
    let mut v = viewer_of(text, &files, (60, 24), &door);
    let view = &mut v.view;
    turn_until(view, "the picture of the third", |view| {
        files_on(view) == ["red.png"]
    });
    // Neither has an end, so both are text.
    turn_until(view, "the text of the others", |view| {
        rows(view)[..3] == ["[image: a]", "", "[image: b]"]
    });
    let before = cursor(view);
    key(view, "j");
    ok(view, "view.cursor", json!({"line": 7}));
    assert_ne!(cursor(view), before);
    door.let_all_go();
    turn_until(view, "all three pictures", |view| {
        files_on(view) == ["green.png", "blue.png", "red.png"]
    });
}

/// The cursor on row `n` of the picture, whose first row is row `first` of the
/// document.
fn stand(view: &mut EventLoop, first: u64, n: u64) {
    ok(view, "view.cursor", json!({"index": first + n}));
    let at = ok(view, "view.cursor", json!({}));
    assert_eq!(at["index"], first + n, "the premise");
}

/// It is gone, or is no image any more, at a reload; or it cannot be decoded.
#[test]
fn a_picture_that_turns_to_text_under_the_cursor_leaves_it_on_its_row_of_the_screen() {
    // The picture is on the rows 12 to 17 of the document.
    let text = format!(
        "{}![alt](green.png)\n\n{}",
        paragraphs(0..6),
        paragraphs(6..40)
    );
    let files = [("green.png", image("green.png", (200, 120)))];
    for mode in [false, true] {
        for n in [0, 3, 5] {
            for gone in [true, false] {
                let mut v = showing(&text, &files, (60, 24));
                let file = v.dir.path().join("green.png");
                let view = &mut v.view;
                cursor_mode(view, mode);
                scroll_to(view, 6);
                stand(view, 12, n);
                let row = screen_row(view);
                assert_eq!(files_on(view), ["green.png"], "the premise");
                if gone {
                    std::fs::remove_file(&file).unwrap();
                } else {
                    write(&file, &damaged(200, 120));
                }
                ok(view, "doc.reload", json!({}));
                settle(view);
                let what = format!("row {n}, the cursor mode {mode}, gone {gone}");
                assert_eq!(images_on(view), [], "{what}");
                assert_eq!((cursor(view), screen_row(view)), (13, row), "{what}");
                let shown = rows(view)[usize::try_from(row).unwrap()].clone();
                assert_eq!(shown, "[image: alt]", "{what}");
                // Put back, it is a picture again.
                write(&file, &files[0].1);
                ok(view, "doc.reload", json!({}));
                settle(view);
                assert_eq!(files_on(view), ["green.png"], "{what}");
                assert_eq!((cursor(view), screen_row(view)), (13, row), "{what}");
            }
        }
    }
}

/// Its header is right, so it has a room until it is decoded.
#[test]
fn one_that_cannot_be_decoded_turns_to_text_under_the_cursor() {
    let door = Door::default();
    door.hold("green.png", Picture);
    let text = format!(
        "{}![alt](green.png)\n\n{}",
        paragraphs(0..6),
        paragraphs(6..40)
    );
    let mut v = viewer_of(&text, &[("green.png", damaged(200, 120))], (60, 24), &door);
    let view = &mut v.view;
    turn_until(view, "its room", |view| rows(view)[19] == "paragraph 6");
    scroll_to(view, 6);
    stand(view, 12, 4);
    let row = screen_row(view);
    door.let_all_go();
    settle(view);
    assert_eq!(rows(view)[usize::try_from(row).unwrap()], "[image: alt]");
    assert_eq!((cursor(view), screen_row(view)), (13, row));
}
