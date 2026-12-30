//! An image is its text until its size is known, and its room is empty until
//! its picture is there. Whatever comes, and however the pane is changed, the
//! reader stays where he is.

use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_tui::EventLoop;
use serde_json::json;

use crate::draw_common::*;
use crate::drawn_search_common::{cursor_mode, paragraphs, put, screen_row};
use crate::image_common::*;

/// 20 by 6 cells.
fn green() -> [(&'static str, Vec<u8>); 1] {
    [("green.png", image("green.png", (200, 120)))]
}

/// The image on line 13, between the paragraphs 5 and 6.
fn text() -> String {
    format!(
        "{}![alt](green.png)\n\n{}",
        paragraphs(0..6),
        paragraphs(6..40)
    )
}

fn has_text(view: &mut EventLoop) -> bool {
    rows(view).iter().any(|row| row == "[image: alt]")
}

/// Where the reader is: the line and the row of the screen of the cursor, and
/// what that row shows.
fn place(view: &mut EventLoop) -> (u64, u64, String) {
    let line = cursor(view);
    let (row, top) = rows_now(view);
    let row = row - top;
    let text = rows(view)[usize::try_from(row).unwrap()].clone();
    (line, row, text)
}

#[test]
fn it_is_its_text_then_an_empty_room_and_then_the_picture() {
    let door = Door::default();
    door.hold("green.png", Size);
    door.hold("green.png", Picture);
    let mut v = viewer_of(&text(), &green(), (60, 40), &door);
    let view = &mut v.view;
    turn_until(view, "a look at the size", |_| !door.of(Size).is_empty());
    some_turns(view);
    assert!(has_text(view), "{:#?}", rows(view));
    assert_eq!(rows(view)[14], "paragraph 6");
    door.let_go("green.png", Size);
    turn_until(view, "the room", |view| !has_text(view));
    let room = rows(view);
    assert_eq!(room[11..19], ["", "", "", "", "", "", "", ""]);
    assert_eq!(room[19], "paragraph 6");
    door.wait_for("green.png", Picture);
    some_turns(view);
    assert_eq!(images_on(view), [], "it is not decoded yet");
    assert_eq!(rows(view), room);
    door.let_go("green.png", Picture);
    settle(view);
    let place = all_of("green.png", (1, 13), (20, 6));
    assert_eq!(images_on(view), [place]);
    assert_eq!(rows(view), room);
}

/// Under the image and over it, with the image on the screen or above it.
#[test]
fn the_row_the_reader_stands_on_stays_when_the_size_comes() {
    for mode in [false, true] {
        for (line, row) in [(11, 8), (15, 8), (17, 14), (31, 6), (31, 14)] {
            let door = Door::default();
            door.hold("green.png", Size);
            let mut v = viewer_of(&text(), &green(), (60, 24), &door);
            turn_until(&mut v.view, "a look", |_| !door.of(Size).is_empty());
            cursor_mode(&mut v.view, mode);
            put(&mut v, line, row);
            let view = &mut v.view;
            let before = place(view);
            assert_eq!(before.0, line, "the premise");
            door.let_all_go();
            settle(view);
            let what = format!("line {line}, row {row}, the cursor mode {mode}");
            assert_eq!(place(view), before, "{what}");
            ok(view, "nav.goto", json!({"path": v.path, "line": 13}));
            settle(view);
            assert_eq!(files_on(view), ["green.png"], "{what}");
        }
    }
}

/// On the image itself he is then on a row of its room.
#[test]
fn on_the_text_of_the_image_the_reader_stays_on_that_row_of_the_screen() {
    for mode in [false, true] {
        let door = Door::default();
        door.hold("green.png", Size);
        let mut v = viewer_of(&text(), &green(), (60, 24), &door);
        turn_until(&mut v.view, "a look", |_| !door.of(Size).is_empty());
        cursor_mode(&mut v.view, mode);
        put(&mut v, 13, 8);
        let view = &mut v.view;
        door.let_all_go();
        settle(view);
        assert_eq!((cursor(view), screen_row(view)), (13, 8), "{mode}");
        let shown = images_on(view);
        assert_eq!(shown.len(), 1, "{mode}");
        let first = u64::from(shown[0].at.1) - 1;
        assert!((first..first + 6).contains(&8), "{mode}: {shown:?}");
    }
}

/// The room is for the pane there is now: its rows and its columns.
#[test]
fn another_size_of_the_terminal_is_another_size_of_the_picture() {
    // 600 by 1200 pixels, which fit no pane here.
    let files = [("blue.png", image("blue.png", (600, 1200)))];
    let mut v = showing("![a](blue.png)\n\nend\n", &files, (60, 24));
    let view = &mut v.view;
    for ((width, height), cells, pixels) in [
        ((60, 24), (16, 16), (160, 320)),
        ((60, 12), (7, 7), (70, 140)),
        ((60, 34), (24, 24), (240, 480)),
        ((12, 34), (10, 10), (100, 200)),
        ((60, 24), (16, 16), (160, 320)),
    ] {
        resize(view, width, height);
        settle(view);
        let what = format!("{width} by {height}");
        let place = all_of("blue.png", (1, 1), cells);
        assert_eq!(images_on(view), [place], "{what}");
        let shown = [("blue.png".to_owned(), pixels)];
        assert_eq!(pixels_on(view), shown, "{what}");
    }
}

#[test]
fn a_resize_keeps_the_place_while_the_new_picture_is_made_and_when_it_is_there() {
    // 40 by 20 cells at most, and lower than that in every pane here.
    let files = [("blue.png", image("blue.png", (400, 400)))];
    let text = text().replace("green", "blue");
    for mode in [false, true] {
        for (line, row) in [(11, 3), (17, 7), (31, 7)] {
            let door = Door::default();
            let mut v = viewer_of(&text, &files, (60, 24), &door);
            settle(&mut v.view);
            ok(&mut v.view, "view.cursor", json!({"line": 13}));
            assert_eq!(files_on(&mut v.view), ["blue.png"], "the premise");
            cursor_mode(&mut v.view, mode);
            put(&mut v, line, row);
            let view = &mut v.view;
            let before = place(view);
            for (width, height) in [(60, 20), (30, 20), (60, 24)] {
                door.hold("blue.png", Picture);
                resize(view, width, height);
                some_turns(view);
                let what = format!("line {line}, {mode}, {width} by {height}");
                assert_eq!(place(view), before, "{what}: on the way");
                door.let_all_go();
                settle(view);
                assert_eq!(place(view), before, "{what}");
            }
        }
    }
}

/// The columns of the document are what the pane leaves it.
#[test]
fn a_pane_that_is_opened_dragged_and_closed_has_the_picture_beside_it() {
    let files = [("blue.png", image("blue.png", (700, 100)))];
    let (over, under) = (paragraphs(0..10), paragraphs(10..40));
    let text = format!("# One\n\n{over}![a](blue.png)\n\n{under}");
    let mut v = showing(&text, &files, (80, 30));
    put(&mut v, 27, 12);
    let view = &mut v.view;
    let first = images_on(view);
    assert_eq!(first[0].part, [0, 0, 70, 5], "the premise");
    let before = place(view);
    let check = |view: &mut EventLoop, method: &str, params, left: u16, part, pixels| {
        ok(view, method, params);
        settle(view);
        let what = format!("{method}, {left} columns left of the document");
        let shown = images_on(view);
        assert_eq!(shown.len(), 1, "{what}");
        assert_eq!((shown[0].at.0, shown[0].part), (left + 1, part), "{what}");
        assert_eq!(pixels_on(view)[0].1, pixels, "{what}");
        assert_eq!((cursor(view), screen_row(view)), (before.0, before.1));
    };
    let toc = |width: u16| json!({"name": "toc", "width": width});
    let open = json!({"name": "toc", "focus": false});
    // A pane has at most two fifths of the terminal.
    check(view, "pane.open", open, 32, [0, 0, 46, 4], (460, 66));
    check(view, "pane.resize", toc(20), 20, [0, 0, 58, 5], (580, 83));
    check(view, "pane.resize", toc(8), 8, [0, 0, 70, 5], (700, 100));
    let close = json!({"name": "toc"});
    check(view, "pane.close", close, 0, [0, 0, 70, 5], (700, 100));
    assert_eq!(images_on(view), first);
}

/// A size asked for in the meantime is the last one's.
#[test]
fn many_sizes_one_after_the_other_end_as_the_last_of_them() {
    let files = [("blue.png", image("blue.png", (600, 1200)))];
    let mut v = showing("![a](blue.png)\n\nend\n", &files, (60, 24));
    let view = &mut v.view;
    for n in 0..30u16 {
        resize(view, 30 + n, 12 + n % 13);
    }
    resize(view, 60, 34);
    settle(view);
    let place = all_of("blue.png", (1, 1), (24, 24));
    assert_eq!(images_on(view), [place]);
}

/// A reload that changes nothing of an image shows it all the time.
#[test]
fn over_a_reload_the_pictures_stay_and_so_does_the_reader() {
    let mut v = showing(&text(), &green(), (60, 24));
    put(&mut v, 15, 12);
    let before = place(&mut v.view);
    let changed = format!("new\n\n{}", text());
    std::fs::write(&v.path, changed).unwrap();
    let view = &mut v.view;
    let shown = images_on(view);
    assert_eq!(shown.len(), 1, "the premise");
    ok(view, "doc.reload", json!({}));
    assert_eq!(images_on(view), shown, "in the frame of the reload");
    settle(view);
    assert_eq!(images_on(view), shown);
    let after = place(view);
    assert_eq!(
        (after.0, after.1, after.2),
        (before.0 + 2, before.1, before.2)
    );
}

/// The file has another image now: its new size has its new room.
#[test]
fn an_image_that_was_changed_is_shown_anew_after_a_reload() {
    let mut v = showing(&text(), &green(), (60, 24));
    put(&mut v, 15, 12);
    let view = &mut v.view;
    let before = place(view);
    let new = image("blue.png", (100, 40));
    write(&v.dir.path().join("green.png"), &new);
    ok(view, "doc.reload", json!({}));
    settle(view);
    let shown = images_on(view);
    assert_eq!(shown.len(), 1);
    assert_eq!(
        (shown[0].file.as_str(), shown[0].part),
        ("blue.png", [0, 0, 10, 2])
    );
    assert_eq!(place(view), before);
}

/// Off, its decoding is not wanted any more; on again, it waits for the reader
/// that is still at it.
#[test]
fn an_image_that_is_off_and_on_again_while_it_is_decoded_comes_all_the_same() {
    let door = Door::default();
    door.hold("green.png", Picture);
    let mut v = viewer_of(&text(), &green(), (60, 40), &door);
    let view = &mut v.view;
    turn_until(view, "its decoding", |_| !door.of(Picture).is_empty());
    set_images(view, false);
    set_images(view, true);
    some_turns(view);
    assert_eq!(images_on(view), [], "it is not decoded yet");
    door.let_all_go();
    turn_until(view, "its picture", |view| files_on(view) == ["green.png"]);
}
