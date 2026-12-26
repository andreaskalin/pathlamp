//! A drawing in a list and in a quote is copied as the file has it
//! (markdown 6, mermaid-copy), the prefixes of its lines included. By
//! characters it begins at its opening fence, as the block does; by lines,
//! with `target=line` too, it is whole lines of the file, so the first one
//! has its prefix as the others have.

mod draw_common;
mod drawn_copy_common;
mod mouse_select_common;

use draw_common::{mouse_common, *};
use drawn_copy_common::*;
use mouse_select_common::{copied, drag};
use serde_json::json;

/// [`AB`] in its fences, each line after `prefix`, the first after `first`.
fn inside(first: &str, prefix: &str) -> String {
    let lines = fenced(AB);
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { prefix }))
        .collect()
}

/// Each with `above` in the line over the diagram, or in none.
fn texts() -> Vec<String> {
    vec![
        format!("> above\n>\n{}>\n> below\n", inside("> ", "> ")),
        format!("- above\n\n{}\n- below\n", inside("  ", "  ")),
        format!("{}- below\n", inside("- ", "  ")),
        format!("> above\n>\n{}> - below\n", inside("> - ", ">   ")),
        format!("above\n\n{}", inside("> ", "> ").trim_end()),
        // Two in one list, one right after the other.
        format!("{}{}", inside("- ", "  "), inside("- ", "  ")),
        format!("> above\n>\n{}", inside("> ", "> ")).replace('\n', "\r\n"),
        // Its fence is indented, and in nothing.
        format!("above\n\n{}\nbelow\n", inside("  ", "  ")),
    ]
}

#[test]
fn by_characters_it_is_the_block_as_the_file_has_it() {
    for text in texts() {
        let mut v = copying(&text);
        for (n, block) in blocks(&text).into_iter().enumerate() {
            put(&mut v, (line_of(&text, block.start) + 1, 1));
            let rows = rows_to_stand_on(&mut v, n);
            while row(&mut v) > rows.start {
                step_up(&mut v);
            }
            for at in rows {
                assert_eq!(row(&mut v), at, "{text}");
                ok(&mut v.view, "sel.start", json!({"mode": "char"}));
                assert_selected(&mut v, &text, block.clone(), &format!("row {at}: {text}"));
                ok(&mut v.view, "sel.clear", json!({}));
                down(&mut v);
            }
        }
    }
}

#[test]
fn by_lines_it_is_whole_lines_of_the_file() {
    for text in texts() {
        let mut v = copying(&text);
        for (n, block) in blocks(&text).into_iter().enumerate() {
            let whole = whole_lines(&text, block.clone());
            put(&mut v, (line_of(&text, block.start) + 1, 1));
            let rows = rows_to_stand_on(&mut v, n);
            while row(&mut v) > rows.start {
                step_up(&mut v);
            }
            for at in rows {
                let what = format!("row {at}: {text}");
                assert_eq!(row(&mut v), at, "{what}");
                ok(&mut v.view, "sel.yank", json!({"target": "line"}));
                let line = text[whole.clone()].trim_end();
                assert_eq!(copied().last().unwrap(), line, "target=line, {what}");
                ok(&mut v.view, "sel.start", json!({"mode": "line"}));
                assert_selected(&mut v, &text, whole.clone(), &what);
                ok(&mut v.view, "sel.clear", json!({}));
                down(&mut v);
            }
            select(
                &mut v,
                "line",
                (line_of(&text, block.start) + 1, 1),
                (line_of(&text, block.start) + 1, 1),
            );
            assert_copies_it(&mut v, &text);
            assert_eq!(copied().last().unwrap(), &text[whole]);
        }
    }
}

#[test]
fn from_the_text_above_it_is_that_text_and_the_block() {
    for text in texts().into_iter().filter(|text| text.contains("above")) {
        let mut v = copying(&text);
        let block = blocks(&text)[0].clone();
        let above = text.find("above").unwrap();
        let code = line_of(&text, block.start) + 1;
        let col = above + 1;
        select(&mut v, "char", (1, col), (code, 1));
        assert_selected(&mut v, &text, above..block.end, &text);
        select(&mut v, "line", (1, col), (code, 1));
        assert_selected(&mut v, &text, whole_lines(&text, 0..block.end), &text);
        ok(&mut v.view, "sel.clear", json!({}));
        ok(&mut v.view, "view.column", json!({"enabled": false}));
        let from = cell_of(&mut v.view, "above", 0);
        let to = cell_of(&mut v.view, "Alpha", 0);
        drag(&mut v.view, from, to);
        assert_selected(&mut v, &text, above..block.end, &text);
        key(&mut v.view, "y");
        assert_eq!(copied().last().unwrap(), &text[above..block.end]);
    }
}

/// The line, from 1, that the offset `at` of `text` is on.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

fn step_up(v: &mut Viewer) {
    ok(
        &mut v.view,
        "view.goto",
        json!({"target": "row", "direction": "prev"}),
    );
}
