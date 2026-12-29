//! Where the pictures of the images are on the screen, how large, and which
//! images have none.

use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_tui::EventLoop;
use serde_json::json;

use crate::draw_common::*;
use crate::drawn_search_common::{cursor_mode, paragraphs, put, screen_row};
use crate::image_common::*;
use crate::inside;

/// 6 by 2 cells, which it fills.
fn red() -> (&'static str, Vec<u8>) {
    ("red.png", image("red.png", (60, 40)))
}

/// 10 by 3 cells.
fn green() -> (&'static str, Vec<u8>) {
    ("green.png", image("green.png", (100, 60)))
}

fn join_lines(view: &mut EventLoop, on: bool) {
    let value = json!({"name": "view.join_lines", "value": on});
    ok(view, "config.set", value);
    settle(view);
}

#[test]
fn an_image_alone_in_its_paragraph_is_its_picture() {
    for written in [
        "![a](red.png)",
        "![](red.png)",
        "![a *b*](red.png \"title\")",
        "![a](./red.png)",
        "![a][r]\n\n[r]: red.png",
        "[![a](red.png)](other.md)",
    ] {
        let mut v = showing(&format!("{written}\n"), &[red()], (60, 24));
        let view = &mut v.view;
        assert_eq!(
            images_on(view),
            [all_of("red.png", (1, 1), (6, 2))],
            "{written}"
        );
        assert_eq!(rows_with_text(view), [] as [&str; 0], "{written}");
    }
}

#[test]
fn in_a_paragraph_it_stands_between_the_rows_of_the_text_with_no_blank_row() {
    for image in ["![a](red.png)", "[![a](red.png)](other.md)"] {
        for (first, others, shown, col) in [
            ("", "", ["", ""], 0),
            ("- ", "  ", ["• ", "  "], 2),
            ("1. ", "   ", ["1. ", "   "], 3),
            ("> ", "> ", ["│ ", "│ "], 2),
            ("- > ", "  > ", ["• │ ", "  │ "], 4),
            ("[^1]: ", "    ", ["", ""], 0),
        ] {
            for join in [true, false] {
                let paragraph = inside(&format!("above\n{image}\nbelow"), first, others);
                let text = format!("start[^1]\n\n{paragraph}\nend\n");
                let mut v = showing(&text, &[red()], (60, 24));
                let view = &mut v.view;
                join_lines(view, join);
                let what = format!("{join}: {text:?}");
                let place = all_of("red.png", (col + 1, 4), (6, 2));
                assert_eq!(images_on(view), [place], "{what}");
                let room = shown[1].trim_end();
                let expected = [
                    "start[^1]",
                    "",
                    &format!("{}above", shown[0]),
                    room,
                    room,
                    &format!("{}below", shown[1]),
                    "",
                    "end",
                ];
                assert_eq!(rows_with_text(view), expected, "{what}");
            }
        }
    }
}

/// The first thing of an item, a quote or a note, where it is the block's own.
#[test]
fn alone_in_a_list_a_quote_and_a_footnote_it_stands_beside_what_is_drawn_there() {
    for (text, col, first) in [
        ("- ![a](red.png)\n", 2, "•"),
        ("- [ ] ![a](red.png)\n", 4, "• ☐"),
        ("> ![a](red.png)\n", 2, "│"),
        ("> - ![a](red.png)\n", 4, "│ •"),
    ] {
        let mut v = showing(text, &[red()], (60, 24));
        let view = &mut v.view;
        let place = all_of("red.png", (col + 1, 1), (6, 2));
        assert_eq!(images_on(view), [place], "{text:?}");
        assert_eq!(rows_with_text(view)[0], first, "{text:?}");
    }
    let mut v = showing("a[^1]\n\n[^1]: ![a](red.png)\n", &[red()], (60, 24));
    let shown = images_on(&mut v.view);
    assert_eq!(shown, [all_of("red.png", (1, 3), (6, 2))]);
}

#[test]
fn several_stand_one_below_the_other_and_a_file_may_be_there_twice() {
    let text = "![a](red.png)\n![b](green.png)\n\n![a](red.png)\n";
    let mut v = showing(text, &[red(), green()], (60, 24));
    assert_eq!(
        images_on(&mut v.view),
        [
            all_of("red.png", (1, 1), (6, 2)),
            all_of("green.png", (1, 3), (10, 3)),
            all_of("red.png", (1, 7), (6, 2)),
        ]
    );
}

/// Beside a formula and a diagram, drawn by the core as they are.
#[test]
fn it_is_shown_with_the_other_drawings_of_the_document() {
    let text = format!("$$x^2$$\n\n![a](red.png)\n\n{}\n$$y$$\n", fenced(AB));
    let mut v = showing(&text, &[red()], (60, 50));
    assert_eq!(files_on(&mut v.view), [FORMULA, "red.png", FORMULA]);
    assert_eq!(frames(&mut v.view).len(), 1);
}

/// What an image is where it has no picture is the text that says so
/// (image-without-a-picture), and nothing is read for it.
#[test]
fn elsewhere_an_image_is_its_text_and_its_file_is_not_read() {
    for text in [
        "see ![a](red.png) now\n",
        "# ![a](red.png)\n",
        "| x | ![a](red.png) |\n|---|---|\n| ![b](green.png) | y |\n",
        "![a](red.png) ![b](green.png)\n",
        "[![a](red.png)![b](green.png)](other.md)\n",
        "*![a](red.png)*\n",
        "<img src=\"red.png\" alt=\"a\">\n",
        "so <img src=\"red.png\" alt=\"a\"> it is\n",
    ] {
        let door = Door::default();
        let files = [red(), green()];
        let mut v = viewer_of(text, &files, (60, 24), &door);
        settle(&mut v.view);
        some_turns(&mut v.view);
        assert_eq!(images_on(&mut v.view), [], "{text:?}");
        let mut plain = as_text(text, &files, (60, 24));
        assert_eq!(rows(&mut v.view), rows(&mut plain.view), "{text:?}");
        let read = [door.of(Size), door.of(Picture)].concat();
        assert_eq!(read, [] as [&str; 0], "{text:?}");
    }
}

/// As large as it is, less where the text is too narrow or the pane too low:
/// three quarters of the rows. What is no whole cells is filled up with
/// nothing, and never stretched.
#[test]
fn a_picture_has_the_size_of_its_image_and_no_more_than_there_is_room_for() {
    // 22 rows of the document: at most 16 of a picture, and 58 columns.
    for (image_size, cells, pixels) in [
        ((60, 40), (6, 2), (60, 40)),
        ((3, 3), (1, 1), (3, 3)),
        ((95, 30), (10, 2), (95, 30)),
        ((61, 41), (7, 3), (61, 41)),
        ((580, 320), (58, 16), (580, 320)),
        ((1160, 200), (58, 5), (580, 100)),
        ((2320, 600), (58, 8), (580, 150)),
        ((400, 1280), (10, 16), (100, 320)),
        ((60, 1280), (2, 16), (15, 320)),
    ] {
        let files = [("blue.png", image("blue.png", image_size))];
        let mut v = showing("![a](blue.png)\n\nend\n", &files, (60, 24));
        let view = &mut v.view;
        let place = all_of("blue.png", (1, 1), cells);
        assert_eq!(images_on(view), [place], "{image_size:?}");
        let shown = [("blue.png".to_owned(), pixels)];
        assert_eq!(pixels_on(view), shown, "{image_size:?}");
        let end = usize::from(cells.1) + 1;
        assert_eq!(rows(view)[end], "end", "{image_size:?}");
    }
}

/// The columns of a list are not the image's.
#[test]
fn in_a_list_it_is_no_wider_than_the_text_there() {
    let files = [("blue.png", image("blue.png", (1120, 200)))];
    let mut v = showing("- so\n  - ![a](blue.png)\n", &files, (60, 24));
    let shown = [("blue.png".to_owned(), (540, 96))];
    assert_eq!(images_on(&mut v.view)[0].part, [0, 0, 54, 5]);
    let (now, right) = (pixels_on(&mut v.view), &shown[0]);
    assert_eq!(now[0].1.0, right.1.0);
    assert!(now[0].1.1.abs_diff(right.1.1) <= 1, "{now:?}");
}

/// Of the screen all but the breadcrumbs and the status line is the document's.
#[test]
fn it_is_seen_in_part_as_it_is_scrolled_out_and_in_again() {
    let text = format!(
        "{}![a](green.png)\n\n{}",
        paragraphs(0..3),
        paragraphs(3..30)
    );
    let mut v = showing(&text, &[green()], (60, 12));
    let view = &mut v.view;
    // On the rows 6 to 8 of the document, 10 of which are seen.
    let part = |top: u16| -> Vec<Shown> {
        let hidden = top.saturating_sub(6);
        let shown = 3u16.saturating_sub(hidden);
        let one = Shown {
            file: "green.png".into(),
            at: (1, 1 + 6u16.saturating_sub(top)),
            part: [0, hidden, 10, shown],
        };
        [one].into_iter().filter(|_| shown > 0).collect()
    };
    let tops: Vec<u16> = (0..=11).chain((0..11).rev()).collect();
    for at in tops {
        while top(view) < at.into() {
            key(view, "j");
        }
        while top(view) > at.into() {
            key(view, "k");
        }
        settle(view);
        assert_eq!(images_on(view), part(at), "{at} rows down");
    }
}

/// Off it is text, and on again there without another look at what is known.
#[test]
fn the_options_take_it_off_the_screen_and_put_it_back_with_the_place_kept() {
    let text = format!(
        "{}![a](green.png)\n\n{}",
        paragraphs(0..9),
        paragraphs(9..30)
    );
    for option in ["view.images", "view.draw"] {
        for mode in [false, true] {
            let mut v = showing(&text, &[green()], (60, 24));
            cursor_mode(&mut v.view, mode);
            // The paragraph under it, with the picture above on the screen.
            put(&mut v, 21, 10);
            let what = format!("{option}, the cursor mode {mode}");
            let view = &mut v.view;
            let before = images_on(view);
            assert_eq!(files_on(view), ["green.png"], "{what}: the premise");
            let screen = rows(view);
            let set = |view: &mut EventLoop, on: bool| {
                ok(view, "config.set", json!({"name": option, "value": on}));
                settle(view);
                assert_eq!(screen_row(view), 10, "{what}: {on}");
                assert_eq!(cursor(view), 21, "{what}: {on}");
            };
            set(view, false);
            assert_eq!(images_on(view), [], "{what}");
            let text = rows(view).iter().any(|row| row == "[image: a]");
            assert!(text, "{what}: {:#?}", rows(view));
            set(view, true);
            assert_eq!(images_on(view), before, "{what}");
            assert_eq!(rows(view), screen, "{what}");
        }
    }
}

#[test]
fn view_images_is_for_images_alone() {
    let text = format!("$$x^2$$\n\n![a](red.png)\n\n{}", fenced(AB));
    let mut v = showing(&text, &[red()], (60, 50));
    set_images(&mut v.view, false);
    settle(&mut v.view);
    assert_eq!(files_on(&mut v.view), [FORMULA]);
    assert_eq!(frames(&mut v.view).len(), 1);
}

/// `=`.
#[test]
fn as_written_there_is_no_picture_and_rendered_again_there_is() {
    let mut v = showing("a\n![a](red.png)\n", &[red()], (60, 24));
    let view = &mut v.view;
    let before = images_on(view);
    assert_eq!(before.len(), 1, "the premise");
    key(view, "=");
    settle(view);
    assert_eq!(images_on(view), []);
    assert!(rows(view).iter().any(|row| row.contains("![a](red.png)")));
    key(view, "=");
    settle(view);
    assert_eq!(images_on(view), before);
}

/// Another document has none, and the way back brings them.
#[test]
fn another_document_has_none_of_them() {
    let mut v = showing("a\n![a](red.png)\n", &[red()], (60, 24));
    let other = v.dir.path().join("other.md");
    let view = &mut v.view;
    let before = images_on(view);
    assert_eq!(before.len(), 1, "the premise");
    ok(view, "doc.open", json!({"path": other}));
    settle(view);
    assert_eq!(images_on(view), []);
    ok(view, "nav.back", json!({}));
    settle(view);
    assert_eq!(images_on(view), before);
}
