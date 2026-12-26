//! A CSV file with a wide header over short records, too many to be filled
//! up: the record view of one has all the header's names, and scrolled
//! sideways, the first column stays and each cell is under its column.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

/// Forty columns, the first five called `c0` to `c4`, over a record of
/// three fields and so many records `x` that their missing cells are too
/// many to be filled in.
fn csv() -> String {
    format!(
        "c0,c1,c2,c3,c4{}\nr0,r1,r2\n{}",
        ",h".repeat(35),
        "x\n".repeat(400)
    )
}

fn viewer(height: u16) -> (EventLoop, tempfile::TempDir) {
    viewing_file("data.csv", &csv(), Size { width: 40, height }, false)
}

fn line(view: &mut EventLoop, row: usize) -> String {
    screen(view)[row].clone()
}

#[test]
fn the_record_of_a_short_row_has_all_the_names_of_the_header() {
    let (mut view, _tmp) = viewer(50);
    key(&mut view, "j");
    key(&mut view, "j");
    let shown = ok(&mut view, "view.record", json!({"enabled": true}));
    assert_eq!(shown["row"], 1);
    let lines = screen(&mut view);
    let fields: Vec<(&str, &str)> = lines[1..41]
        .iter()
        .map(|line| {
            let (name, value) = line.split_once('│').expect("a field's line");
            (name.trim(), value.trim())
        })
        .collect();
    let names = ["c0", "c1", "c2", "c3", "c4"].into_iter().chain(["h"; 35]);
    let values = ["r0", "r1", "r2"].into_iter().chain([""; 37]);
    assert_eq!(fields, names.zip(values).collect::<Vec<_>>());
}

#[test]
fn the_first_column_is_frozen_and_a_short_row_stays_under_the_header() {
    let (mut view, _tmp) = viewer(12);
    assert!(line(&mut view, 1).starts_with(" c0 │ c1 │ c2 │ c3 │"));
    assert!(line(&mut view, 3).starts_with(" r0 │ r1 │ r2"));
    ok(&mut view, "view.hscroll", json!({"offset": 5}));
    assert!(line(&mut view, 1).starts_with(" c0 │ c2 │ c3 │"));
    assert!(line(&mut view, 3).starts_with(" r0 │ r2"));
    ok(&mut view, "view.hscroll", json!({"offset": 40}));
    assert!(line(&mut view, 3).starts_with(" r0 │"));
}
