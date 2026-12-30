//! A search that leads into the source of an image, its alternative text or its
//! file, shows it as its text, as one that leads into a formula does: marked,
//! until `search.clear` or an abort. No other image is opened by it.

use pathlamp_tui::EventLoop;
use serde_json::json;

use crate::draw_common::*;
use crate::drawn_search_common::{
    cursor_mode, find, found, location, marks, paragraphs, put, reload, run, screen_row, typed,
};
use crate::image_common::*;

fn files() -> [(&'static str, Vec<u8>); 2] {
    ["green.png", "blue.png"].map(|name| (name, image(name, (100, 100))))
}

/// The paragraph on the lines 25 to 29, with others over and under it.
fn text() -> String {
    let paragraph = "Red words\n![Alpha one](green.png)\nGreen words\n\
                     [![Gamma two](blue.png)](other.md)\nBlue words\n";
    format!("{}{paragraph}\n{}", paragraphs(0..12), paragraphs(12..40))
}

/// All of the document is on the screen.
const WHOLE: u16 = 140;

fn shown(height: u16) -> Viewer {
    showing(&text(), &files(), (60, height))
}

/// Which of the two are their text; the other is its picture.
#[track_caller]
fn opened(view: &mut EventLoop) -> [bool; 2] {
    settle(view);
    let pictures = files_on(view);
    let rows = rows(view);
    [("green.png", "Alpha one"), ("blue.png", "Gamma two")].map(|(file, alt)| {
        let is_text = rows
            .iter()
            .any(|row| row.contains(&format!("[image: {alt}]")));
        let is_picture = pictures.iter().any(|shown| shown == file);
        assert!(is_text != is_picture, "{alt}: {pictures:?}, {rows:#?}");
        is_text
    })
}

/// The marked texts.
fn marked(view: &mut EventLoop) -> Vec<String> {
    marks(view).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn every_way_to_a_match_in_the_alternative_text_opens_that_image_alone() {
    for (word, line, open) in [("Alpha", 26, [true, false]), ("Gamma", 28, [false, true])] {
        for way in 0..5 {
            let mut v = shown(WHOLE);
            let view = &mut v.view;
            assert_eq!(opened(view), [false, false], "the premise");
            match way {
                0 => drop(find(view, word)),
                1 => found(view, word),
                2 => {
                    key(view, "/");
                    typed(view, word);
                }
                3 | 4 => {
                    found(view, word);
                    run(view, "search.clear");
                    assert_eq!(opened(view), [false, false], "{word}: cleared");
                    let from = if way == 3 { 3 } else { 60 };
                    ok(view, "view.cursor", json!({"line": from}));
                    let next = way == 3;
                    run(view, if next { "search.next" } else { "search.prev" });
                }
                _ => unreachable!(),
            }
            let what = format!("{word}, {way}");
            assert_eq!(opened(view), open, "{what}");
            assert_eq!(marked(view), [word], "{what}");
            assert_eq!(location(view).0, line, "{what}");
        }
    }
}

/// The paragraph is then laid out as if that image had no picture.
#[test]
fn an_image_that_is_open_stands_in_its_text_and_the_other_stays() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "Alpha");
    assert_eq!(opened(view), [true, false]);
    let shown = rows(view);
    let first = shown.iter().position(|row| row.contains("Red")).unwrap();
    let expected = [
        "Red words [image: Alpha one] Green words",
        "",
        "",
        "",
        "",
        "",
        "Blue words",
    ];
    assert_eq!(shown[first..first + 7], expected);
}

/// It is not in the text that is shown, but it is in what is searched.
#[test]
fn a_match_in_the_name_of_its_file_opens_it_too() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    found(view, "blue\\.png");
    assert_eq!(opened(view), [false, true]);
    run(view, "search.clear");
    assert_eq!(opened(view), [false, false]);
}

#[test]
fn a_match_beside_them_opens_none_and_marks_no_picture() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    let before = images_on(view);
    for word in ["Red", "Green", "Blue"] {
        found(view, word);
        assert_eq!(opened(view), [false, false], "{word}");
        assert_eq!(marked(view), [word], "{word}");
        assert_eq!(images_on(view), before, "{word}");
    }
    ok(view, "view.cursor", json!({"line": 21}));
    // The words of the images match, and are not seen.
    found(view, "Red|Alpha|Gamma");
    assert_eq!(opened(view), [false, false]);
    assert_eq!(marked(view), ["Red"]);
}

/// `n` goes into one and on into the other; both are open then.
#[test]
fn from_one_to_the_next_and_a_clear_closes_them_with_the_place_kept() {
    for mode in [false, true] {
        let mut v = shown(24);
        cursor_mode(&mut v.view, mode);
        let view = &mut v.view;
        found(view, "Alpha|Gamma");
        assert_eq!(marks_of(view, "Alpha"), 1, "{mode}");
        key(view, "n");
        settle(view);
        assert_eq!(opened(view), [true, true], "{mode}");
        assert_eq!(location(view).0, 28, "{mode}");
        run(view, "search.clear");
        settle(view);
        assert!(!rows(view).concat().contains("[image: "), "{mode}");
        assert_eq!(files_on(view).last().unwrap(), "blue.png", "{mode}");
        assert_eq!(cursor(view), 28, "{mode}");
        let picture = images_on(view).pop().unwrap();
        let first = u64::from(picture.at.1) - 1;
        assert_eq!(screen_row(view), first, "{mode}: on the second picture");
    }
}

fn marks_of(view: &mut EventLoop, word: &str) -> usize {
    settle(view);
    marked(view).iter().filter(|text| *text == word).count()
}

#[test]
fn a_search_given_up_shows_the_screen_as_it_was() {
    for mode in [false, true] {
        let mut v = shown(24);
        cursor_mode(&mut v.view, mode);
        put(&mut v, 21, 6);
        let view = &mut v.view;
        let before = (images_on(view), rows(view), cursor(view), screen_row(view));
        assert_eq!(before.0.len(), 2, "the premise");
        key(view, "/");
        typed(view, "Gamma");
        assert!(opened(view)[1], "the premise");
        key(view, "esc");
        settle(view);
        let after = (images_on(view), rows(view), cursor(view), screen_row(view));
        assert_eq!(after, before, "{mode}");
    }
}

/// A letter more leads elsewhere.
#[test]
fn as_the_line_is_typed_only_that_with_the_match_there_is_now_is_open() {
    let mut v = shown(WHOLE);
    let view = &mut v.view;
    key(view, "/");
    typed(view, "a one");
    assert_eq!(opened(view), [true, false]);
    presses(view, "backspace", 3);
    typed(view, "two");
    assert_eq!(opened(view), [false, true]);
    presses(view, "backspace", 5);
    typed(view, "words");
    assert_eq!(opened(view), [false, false]);
}

#[test]
fn over_a_reload_the_one_that_is_open_stays_open() {
    let mut v = shown(WHOLE);
    found(&mut v.view, "Gamma");
    assert_eq!(opened(&mut v.view), [false, true]);
    reload(&mut v, &format!("new\n\n{}", text()));
    assert_eq!(opened(&mut v.view), [false, true]);
    run(&mut v.view, "search.clear");
    assert_eq!(opened(&mut v.view), [false, false]);
}

/// Its picture comes while it is open.
#[test]
fn an_image_whose_size_comes_while_a_search_is_in_it_stays_open() {
    use pathlamp_core::ImageStep::Size;
    let door = Door::default();
    for file in ["green.png", "blue.png"] {
        door.hold(file, Size);
    }
    let mut v = viewer_of(&text(), &files(), (60, WHOLE), &door);
    let view = &mut v.view;
    turn_until(view, "a look", |_| !door.of(Size).is_empty());
    found(view, "Alpha");
    door.let_all_go();
    assert_eq!(opened(view), [true, false]);
    assert_eq!(marked(view), ["Alpha"]);
    run(view, "search.clear");
    assert_eq!(opened(view), [false, false]);
}
