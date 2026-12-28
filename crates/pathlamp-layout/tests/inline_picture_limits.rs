//! What the place of a picture within a line (markdown 6, room-in-a-line)
//! depends on besides its text: a label of a record that is too narrow for
//! it, the pictures a table that is cut was planned with, and what many of
//! them in one block cost.

mod common;
mod inline_common;
mod picture_common;

use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::cell::Cell;

use common::{doc, texts, width};
use inline_common::{Case, within_lines};
use pathlamp_layout::{
    Glyphs, LayoutOptions, TableStage, heights_pieces, layout, layout_pieces, layout_record,
    pieces_with_tables,
};
use picture_common::sized;

/// A global allocator that counts the bytes each thread asks for.
struct Counting;

thread_local! {
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

fn count(bytes: usize) {
    let _ = BYTES.try_with(|all| all.set(all.get() + bytes));
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        count(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        count(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The labels have half of the width at the most. One wider than that is its
/// source, and the column is as wide as that, not as the picture.
#[test]
fn a_label_of_a_record_too_narrow_for_a_picture_is_its_source() {
    let d = doc("| $a$ | b |\n|---|---|\n| $x$ | c |\n");
    let mut options = LayoutOptions::default();
    for ((id, _), cols) in within_lines(&d).into_iter().zip([12, 30]) {
        options.drawings.insert(id, sized(cols, 1));
    }
    let record = |width| layout_record(&d, "b1", 1, width, &options, Glyphs::Unicode);
    let l = record(60);
    assert_eq!(
        (l.lines[0].inline[0].width, l.lines[0].inline.len()),
        (12, 2)
    );
    // Both wider than their places.
    let l = record(22);
    assert_eq!(texts(&l), ["$a$ │ $x$", "b   │ c"]);
    assert!(l.lines.iter().all(|line| line.inline.is_empty()));
    // The value has room beside the label's source, not beside its picture.
    let l = record(38);
    assert_eq!(l.lines[0].inline[0].width, 12);
    assert_eq!(texts(&l)[0], "             │ $x$");
}

/// The plan of a table that is cut has the widths of its columns, and those
/// come from the pictures.
#[test]
fn the_pieces_of_a_table_are_for_its_pictures() {
    let mut md = String::from("so $a$ is\n\n| a | b |\n|---|---|\n");
    md.push_str(&"| c | so $y$ is |\n".repeat(400));
    let d = doc(&md);
    let ids: Vec<_> = within_lines(&d).into_iter().map(|(id, _)| id).collect();
    let none = LayoutOptions::default();
    let with = |nth: usize, cols| {
        let mut options = none.clone();
        options.drawings.insert(ids[nth].clone(), sized(cols, 1));
        options
    };
    let made = |options: &LayoutOptions| pieces_with_tables(&d, 40, options, Glyphs::Unicode);
    let are_for = |made: &LayoutOptions, options: &LayoutOptions| {
        pieces_with_tables(&d, 40, made, Glyphs::Unicode).are_for(40, options, Glyphs::Unicode)
    };
    assert!(made(&none).len() > 2, "the premise");
    assert!(are_for(&with(7, 20), &with(7, 20)));
    assert!(!are_for(&none, &with(7, 20)));
    assert!(!are_for(&with(7, 20), &none));
    assert!(!are_for(&with(7, 20), &with(7, 21)));
    // The paragraph above is not of it.
    assert!(are_for(&none, &with(0, 5)));
}

/// The bytes asked for go by the cells, not by the cells times the pictures of
/// the table.
#[test]
fn many_pictures_in_a_table_cost_as_much_each_as_a_few() {
    let bytes = |rows: usize| {
        let md = format!(
            "| a | b |\n|---|---|\n{}",
            "| so $x$ | $y$ |\n".repeat(rows)
        );
        let case = Case::all(&md, &vec![3; 2 * rows]);
        let options = case.with(&LayoutOptions::default());
        let before = BYTES.with(Cell::get);
        let l = layout(&case.document, 40, &options, Glyphs::Unicode);
        let asked = BYTES.with(Cell::get) - before;
        assert!(l.lines.iter().all(|line| width(line) <= 40));
        assert_eq!(
            l.lines.iter().map(|line| line.inline.len()).sum::<usize>(),
            2 * rows
        );
        asked
    };
    let (few, many) = (bytes(100), bytes(800));
    assert!(many < 12 * few, "{few} for 100 rows, {many} for 800");
}

/// Asked at every turn, and of the pieces on the screen: neither may go by the
/// pictures of all the table.
#[test]
fn a_piece_costs_no_more_for_the_pictures_of_the_others() {
    let bytes = |rows: usize| {
        let md = format!(
            "| a | b |\n|---|---|\n{}",
            "| so $x$ | $y$ |\n".repeat(rows)
        );
        let case = Case::all(&md, &vec![3; 2 * rows]);
        let options = case.with(&LayoutOptions::default());
        let (d, glyphs) = (&case.document, Glyphs::Unicode);
        let pieces = pieces_with_tables(d, 40, &options, glyphs);
        let asked = |f: &mut dyn FnMut()| {
            let before = BYTES.with(Cell::get);
            f();
            BYTES.with(Cell::get) - before
        };
        [
            asked(&mut || assert!(pieces.are_for(40, &options, glyphs))),
            asked(&mut || {
                let l = layout_pieces(d, &pieces, 40, &options, glyphs, 1..2, None);
                assert_eq!(l.lines[0].inline.len(), 2);
            }),
            asked(&mut || {
                heights_pieces(d, &pieces, 40, &options, glyphs, 1..2);
            }),
        ]
    };
    let (few, many) = (bytes(800), bytes(6400));
    for (what, (few, many)) in ["are_for", "layout", "heights"]
        .iter()
        .zip(few.into_iter().zip(many))
    {
        assert!(
            many <= few + few / 2,
            "{what}: {few} for 800 rows, {many} for 6,400"
        );
    }
}

/// The accents have no width, and as many bytes as the picture has columns. The
/// one that joins the last letter has the cell measured as it is laid out:
/// the word is of the picture and what follows it, as with letters.
#[test]
fn accents_before_a_picture_are_not_taken_for_its_blanks() {
    let md = "| *\u{301}\u{301}*$x$,abcdefg*\u{301}* | many words that are to be wrapped here |\n|---|---|\n| b | c |\n";
    let case = Case::all(md, &[4]);
    let options = LayoutOptions::default();
    let mut shrunk = 0;
    for width in 20..60 {
        if case.is_broken(width, &options) {
            continue;
        }
        let laid = case.assert_is_as_letters(width, &options);
        shrunk += usize::from(laid.tables[0].stage == TableStage::ShrinkWrap);
    }
    assert!(shrunk > 10, "the premise: {shrunk}");
}

/// The least cap is the one at which a row fills the width, and a picture wider
/// than the cap does its part: the words beside it need no wider column.
#[test]
fn the_columns_of_a_capped_table_are_as_narrow_as_the_pictures_beside_them_let() {
    let words = "word ".repeat(600);
    let md = format!("| {words}| $x$ |\n|---|---|\n{}", "b\n".repeat(4_000));
    let case = Case::all(&md, &[170]);
    let laid = case.layout(200, &LayoutOptions::default());
    let table = &laid.tables[0];
    assert_eq!(table.stage, TableStage::Scroll, "the premise");
    assert_eq!(laid.lines[0].inline[0].width, 170);
    // Without the picture's part it would be 97 at the least.
    let words = table.width - "  │  ".chars().count() - 170;
    assert!(words < 60, "{words}");
}

/// Half of the width is for the labels alone.
#[test]
fn a_value_of_a_record_has_a_picture_wider_than_a_label_may_be() {
    let case = Case::all("| a | b |\n|---|---|\n| $x$ | c |\n", &[25]);
    let options = case.with(&LayoutOptions::default());
    let l = layout_record(&case.document, "b1", 1, 38, &options, Glyphs::Unicode);
    assert_eq!(l.lines[0].inline.len(), 1);
    assert_eq!(l.lines[0].inline[0].width, 25);
}
