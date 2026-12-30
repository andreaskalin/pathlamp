//! The bitmap of an image is as many cells as its room, each of the size that
//! the terminal has now (markdown 6, images-in-the-terminal).

#![cfg(feature = "pictures")]

mod images_common;

use images_common::{CELL, Client, look, paragraphs, pixels, png};

/// Each file with its size in pixels.
const FILES: [(&str, (u32, u32)); 7] = [
    ("a.png", (10, 20)),
    ("b.png", (3, 3)),
    ("c.png", (95, 30)),
    ("d.png", (1601, 907)),
    ("e.png", (333, 2999)),
    ("f.png", (1000, 1)),
    ("g.png", (1, 1000)),
];

#[track_caller]
fn assert_whole_cells(client: &mut Client, cell: (u16, u16), what: &str) {
    let sizes = client.finish();
    assert_eq!(sizes.len(), FILES.len(), "{what}");
    for (name, _) in FILES {
        let bitmap = client.bitmap(name).expect("it is decoded");
        let (cols, rows) = sizes[&client.at(name)];
        assert_eq!((bitmap.cols, bitmap.rows), (cols, rows), "{name}, {what}");
        let right = (
            u32::from(cols) * u32::from(cell.0),
            u32::from(rows) * u32::from(cell.1),
        );
        assert_eq!(pixels(&bitmap), right, "{name}, {what}");
    }
}

/// The small ones have the same cells and the same pixels in the second size as
/// in the first, and yet another bitmap.
#[test]
fn a_bitmap_is_its_room_in_cells_of_the_size_there_is_now() {
    let files = FILES.map(|(name, (width, height))| (name, png(width, height)));
    let mut client = Client::of(&paragraphs(FILES.map(|file| file.0)), &files);
    assert_whole_cells(&mut client, CELL, "at first");
    for cell in [(11, 23), (9, 17), CELL] {
        client.session.show_pictures(Some(look(cell, 200)));
        assert_whole_cells(&mut client, cell, &format!("in cells of {cell:?}"));
    }
}

#[test]
fn it_is_so_in_every_width_and_height_of_the_pane() {
    let files = FILES.map(|(name, (width, height))| (name, png(width, height)));
    let mut client = Client::of(&paragraphs(FILES.map(|file| file.0)), &files);
    for (width, height) in [(82, 40), (37, 40), (5, 40), (61, 7), (61, 1)] {
        client.width = width;
        client.session.show_images(Some(height));
        assert_whole_cells(&mut client, CELL, &format!("{width} by {height}"));
    }
}
