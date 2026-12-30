//! An image does not depend on the colour that formulas are drawn in: when the
//! terminal tells another, the picture of an image is the very one it was, which
//! the terminal has, and only the formulas are drawn again.

use pathlamp_term::pictures::Picture;
use pathlamp_term::query::Rgb;
use pathlamp_term::{Caps, CellSize};
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use serde_json::json;

use crate::draw_common::*;
use crate::image_common::*;

const INK: Rgb = Rgb { r: 1, g: 2, b: 3 };

/// The picture of the image and that of the formula, if they are on the screen.
fn both(view: &mut EventLoop) -> [Option<Picture>; 2] {
    let files = files_on(view);
    let size = view.view_mut().size().unwrap();
    let screen = render_screen(view.view_mut(), size);
    let mut placed: Vec<_> = screen.pictures().iter().collect();
    placed.sort_by_key(|one| (one.y, one.x));
    let of = |is_formula: bool| {
        let at = files.iter().position(|f| (f == FORMULA) == is_formula)?;
        Some(placed[at].picture.clone())
    };
    [of(false), of(true)]
}

fn shown() -> Viewer {
    let files = [("green.png", image("green.png", (100, 80)))];
    let mut v = showing(
        "![a](green.png)\n\n$$\n\\frac{a}{b}\n$$\n",
        &files,
        (60, 24),
    );
    assert!(both(&mut v.view).iter().all(Option::is_some), "the premise");
    v
}

fn tell(view: &mut EventLoop, caps: Caps, ink: Option<Rgb>) {
    view.front_end_mut().set_virtual_terminal(caps, ink);
}

#[test]
fn with_another_ink_an_image_is_the_picture_that_the_terminal_has() {
    let mut v = shown();
    let view = &mut v.view;
    let [image, formula] = both(view);
    tell(view, of_pictures(caps(true)), Some(INK));
    ok(view, "view.redraw", json!({}));
    assert_eq!(both(view)[0], image, "in the turn of the answer");
    settle(view);
    let after = both(view);
    assert_eq!(after[0], image);
    assert!(after[1].is_some() && after[1] != formula, "the premise");
}

/// The answer comes after the turn has asked for drawings.
#[test]
fn it_is_so_in_a_frame_just_after_the_answer() {
    let mut v = shown();
    let view = &mut v.view;
    let [image, _] = both(view);
    tell(view, of_pictures(caps(true)), Some(INK));
    view.draw().unwrap();
    assert_eq!(both(view), [image.clone(), None]);
    ok(view, "view.redraw", json!({}));
    settle(view);
    assert_eq!(both(view)[0], image);
}

#[test]
fn with_another_size_of_a_cell_it_is_another_picture() {
    let mut v = shown();
    let view = &mut v.view;
    let [image, _] = both(view);
    let of_cells = |width, height| Caps {
        cell_size: Some(CellSize { width, height }),
        ..of_pictures(caps(true))
    };
    tell(view, of_cells(20, 40), Some(INK));
    view.draw().unwrap();
    let size = view.view_mut().size().unwrap();
    assert!(render_screen(view.view_mut(), size).pictures().is_empty());
    ok(view, "view.redraw", json!({}));
    settle(view);
    let screen = render_screen(view.view_mut(), size);
    let pictures = screen.pictures();
    assert_eq!(pictures.len(), 2, "both are there again");
    assert!(
        pictures
            .iter()
            .all(|one| Some(&one.picture) != image.as_ref())
    );
}
