//! A picture is followed as the text of its image is: `Tab`, a hint and a click
//! lead to the link round it, or to the image itself if there is none. It is one
//! link however many rows it has, at the first of them that is seen, and none of
//! it is underlined.

use pathlamp_tui::view::{render, render_screen};
use pathlamp_tui::{EventLoop, Size, Viewing};
use ratatui::style::Modifier;
use serde_json::{Value, json};

use crate::draw_common::*;
use crate::drawn_search_common::{paragraphs, run, screen_row};
use crate::image_common::*;

const SCREEN: (u16, u16) = (60, 24);

/// 10 by 4 cells.
fn green() -> [(&'static str, Vec<u8>); 1] {
    [("green.png", image("green.png", (100, 80)))]
}

/// Each with the link round it, whose file it leads to.
const LINKED: [&str; 5] = [
    "[![a](green.png)](other.md)\n",
    "[ ![](green.png) ](other.md)\n",
    "- [![a](green.png)](other.md)\n",
    "> above\n> [![a](green.png)](other.md)\n> below\n",
    "[![a][r]][s]\n\n[r]: green.png\n[s]: other.md\n",
];

/// The same with none.
const ALONE: [&str; 4] = [
    "![a](green.png)\n",
    "- ![](green.png)\n",
    "> above\n> ![a](green.png)\n> below\n",
    "![a][r]\n\n[r]: green.png\n",
];

fn shown(text: &str) -> Viewer {
    let mut v = showing(text, &green(), SCREEN);
    let there = images_on(&mut v.view);
    assert_eq!(there.len(), 1, "the premise: {text:?}");
    assert_eq!(there[0].part, [0, 0, 10, 4], "the premise: {text:?}");
    v
}

/// The cells of the only picture on the screen, 1-based.
fn cells(view: &mut EventLoop) -> Vec<(u16, u16)> {
    let shown = images_on(view).remove(0);
    let [_, _, cols, rows] = shown.part;
    let (x, y) = shown.at;
    let of_row = |row| (0..cols).map(move |col| (x + col + 1, y + row + 1));
    (0..rows).flat_map(of_row).collect()
}

/// What a follow of the focus leads to, with the name of the file only: the
/// directories of two viewers differ.
fn follow(view: &mut EventLoop) -> Value {
    let mut went = ok(view, "view.follow", json!({}));
    for at in ["/path", "/location/path"] {
        if let Some(Value::String(path)) = went.pointer_mut(at) {
            *path = path.rsplit('/').next().unwrap().to_owned();
        }
    }
    went
}

/// What `text` leads to where its image is text.
fn followed_as_text(text: &str) -> Value {
    let mut plain = as_text(text, &green(), SCREEN);
    key(&mut plain.view, "tab");
    follow(&mut plain.view)
}

#[test]
fn tab_and_a_follow_lead_to_the_link_round_it_or_to_the_image() {
    for text in LINKED {
        let mut v = shown(text);
        key(&mut v.view, "tab");
        follow(&mut v.view);
        assert_eq!(current(&mut v.view), "other.md", "{text:?}");
    }
    for text in ALONE {
        let right = followed_as_text(text);
        assert_eq!(right["kind"], "image", "the premise: {right}");
        let mut v = shown(text);
        key(&mut v.view, "tab");
        assert_eq!(follow(&mut v.view), right, "{text:?}");
    }
}

#[test]
fn it_is_one_stop_of_tab_among_the_other_links() {
    let text = "[one](third.md)\n\n![a](green.png)\n\n[two](other.md)\n";
    for (moves, back, right) in [(1, 0, "third.md"), (3, 0, "other.md"), (3, 2, "third.md")] {
        let mut v = shown(text);
        for _ in 0..moves {
            key(&mut v.view, "tab");
        }
        for _ in 0..back {
            ok(
                &mut v.view,
                "view.goto",
                json!({"target": "link", "direction": "prev"}),
            );
        }
        follow(&mut v.view);
        assert_eq!(current(&mut v.view), right, "{moves} on and {back} back");
    }
    let mut v = shown(text);
    presses(&mut v.view, "tab", 2);
    assert_eq!(screen_row(&mut v.view), 2, "the first row of the picture");
    assert_eq!(follow(&mut v.view)["kind"], "image");
}

/// Neither for the focus nor for being a link: the picture has its look.
#[test]
fn nothing_of_it_is_underlined_or_marked_with_the_focus_on_it() {
    for text in LINKED.into_iter().chain(ALONE) {
        let mut v = shown(text);
        let before = images_on(&mut v.view);
        for _ in 0..2 {
            // Which looks at every cell under it.
            assert_eq!(images_on(&mut v.view), before, "{text:?}");
            let underlined = underlined(&mut v.view, &before[0]);
            assert_eq!(underlined, [], "{text:?}");
            key(&mut v.view, "tab");
        }
    }
}

/// The underlined cells of the rows of `shown`.
fn underlined(view: &mut EventLoop, shown: &Shown) -> Vec<(u16, u16)> {
    let size = view.view_mut().size().unwrap();
    let buffer = render(view.view_mut(), size);
    let rows = shown.at.1..shown.at.1 + shown.part[3];
    let cells = rows.flat_map(|y| (0..size.width).map(move |x| (x, y)));
    let is = |at: &(u16, u16)| buffer[*at].modifier.contains(Modifier::UNDERLINED);
    cells.filter(is).collect()
}

#[test]
fn a_click_on_any_cell_of_it_leads_there_and_one_beside_it_nowhere() {
    let text = "above\n[![a](green.png)](other.md)\nbelow\n";
    let all = cells(&mut shown(text).view);
    assert_eq!(all.len(), 40);
    // The corners, and one within.
    for at in [all[0], all[9], all[14], all[30], all[39]] {
        let mut v = shown(text);
        click(&mut v.view, at.0, at.1);
        assert_eq!(current(&mut v.view), "other.md", "{at:?}");
    }
    for at in [
        (1, all[0].1),
        (12, all[0].1),
        (13, all[39].1),
        (30, all[14].1),
    ] {
        let mut v = shown(text);
        click(&mut v.view, at.0, at.1);
        assert_eq!(current(&mut v.view), "doc.md", "{at:?}");
    }
}

/// In a list and a quote the cells are others.
#[test]
fn a_click_leads_there_in_any_container() {
    for text in LINKED {
        let mut v = shown(text);
        let cells = cells(&mut v.view);
        click(&mut v.view, cells[25].0, cells[25].1);
        assert_eq!(current(&mut v.view), "other.md", "{text:?}");
    }
}

/// The status line is then as where the image is text, and as there no link
/// is chosen: the click moved the cursor.
#[test]
fn a_click_on_an_image_without_a_link_does_what_one_on_its_text_does() {
    let text = "![a](green.png)\n";
    let mut plain = as_text(text, &green(), SCREEN);
    let (col, row) = cell_of(&mut plain.view, "[image", 3);
    let mut v = shown(text);
    let cell = cells(&mut v.view)[25];
    let said = |v: &mut Viewer, at: (u16, u16)| {
        click(&mut v.view, at.0, at.1);
        let after = status(&mut v.view);
        // Before it is the directory, which no other viewer has, cut to fit.
        let from_the_name = after[after.find("doc.md").unwrap()..].to_owned();
        let refused = dispatch(&mut v.view, "view.follow", json!({}));
        (from_the_name, refused.expect_err("no link is chosen"))
    };
    let right = said(&mut plain, (col, row));
    assert!(right.0.contains("image"), "the premise: {right:?}");
    assert_eq!(right.1["data"]["kind"], "view.no_link", "{right:?}");
    assert_eq!(said(&mut v, cell), right);
}

fn label_cells(view: &mut EventLoop) -> Vec<(u16, u16, String)> {
    let size: Size = view.view_mut().size().unwrap();
    let buffer = render(view.view_mut(), size);
    let mut found = Vec::new();
    for y in 1..size.height - 1 {
        for x in 0..size.width {
            let cell = &buffer[(x, y)];
            if cell.modifier.contains(Modifier::BOLD | Modifier::REVERSED) {
                found.push((x, y, cell.symbol().to_owned()));
            }
        }
    }
    found
}

/// The label is on the first cell of the picture, which is then not over it.
#[test]
fn it_has_one_hint_which_is_seen_and_leads_there() {
    for (text, to) in [
        ("so\n\n[![a](green.png)](other.md)\n", Some("other.md")),
        ("so\n\n![a](green.png)\n", None),
    ] {
        let mut v = shown(text);
        let view = &mut v.view;
        let at = images_on(view)[0].at;
        let hints = ok(view, "hints.show", json!({}));
        let labels = hints["labels"].as_array().unwrap();
        assert_eq!(labels.len(), 1, "{text:?}: {hints}");
        let label = labels[0]["label"].as_str().unwrap().to_owned();
        assert_eq!(label_cells(view), [(at.0, at.1, label.clone())], "{text:?}");
        let screen = render_screen(
            view.view_mut(),
            Size {
                width: 60,
                height: 24,
            },
        );
        for picture in screen.pictures() {
            let part = picture.part;
            let covers = (picture.x..picture.x + part.cols).contains(&at.0)
                && (picture.y..picture.y + part.rows).contains(&at.1);
            assert!(!covers, "{text:?}: the label is under {part:?}");
        }
        ok(view, "hints.type", json!({"key": label}));
        settle(view);
        assert_eq!(label_cells(view), [], "{text:?}");
        match to {
            Some(file) => assert_eq!(current(view), file, "{text:?}"),
            None => assert_eq!(images_on(view).len(), 1, "{text:?}: all of it again"),
        }
    }
}

/// Of a picture whose first rows are above the screen the first that is seen is
/// the one of the link.
#[test]
fn a_picture_that_is_seen_in_part_has_its_link_on_its_first_row_there() {
    let text = format!(
        "{}[![a](green.png)](other.md)\n\n{}",
        paragraphs(0..3),
        paragraphs(3..30)
    );
    // It is on the rows 6 to 9 of the document.
    for (top_row, row) in [(0, 6), (5, 1), (7, 0), (9, 0)] {
        for by_hint in [false, true] {
            let mut v = showing(&text, &green(), SCREEN);
            let view = &mut v.view;
            scroll_to(view, top_row);
            assert_eq!(top(view), top_row, "the premise");
            let part = images_on(view).remove(0).part;
            assert_eq!(u64::from(part[3]), 4.min(10 - top_row), "the premise");
            let what = format!("{top_row} rows down");
            if by_hint {
                let hints = ok(view, "hints.show", json!({}));
                let labels = hints["labels"].as_array().unwrap();
                assert_eq!(labels.len(), 1, "{what}");
                let cells = label_cells(view);
                assert_eq!((cells[0].0, cells[0].1), (1, row + 1), "{what}");
                ok(view, "hints.type", json!({"key": labels[0]["label"]}));
            } else {
                key(view, "tab");
                assert_eq!(top(view), top_row, "{what}: nothing scrolls");
                run(view, "view.follow");
            }
            assert_eq!(current(view), "other.md", "{what}");
        }
    }
    // Under the screen and over it there is none.
    let mut v = showing(&text, &green(), SCREEN);
    scroll_to(&mut v.view, 10);
    let hints = dispatch(&mut v.view, "hints.show", json!({}));
    assert!(hints.is_err(), "{hints:?}");
}

/// Each of two that lead to the same file is a link of its own.
#[test]
fn two_pictures_are_two_links() {
    let text = "[![a](green.png)](other.md)\n[![a](green.png)](third.md)\n";
    for (moves, file) in [(1, "other.md"), (2, "third.md")] {
        let mut v = showing(text, &green(), SCREEN);
        assert_eq!(images_on(&mut v.view).len(), 2, "the premise");
        presses(&mut v.view, "tab", moves);
        run(&mut v.view, "view.follow");
        assert_eq!(current(&mut v.view), file, "{moves}");
    }
}
