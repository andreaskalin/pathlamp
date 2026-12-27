//! What a view far below the header of a table shows and says of it (release
//! 5, large-tables-open, criterion 6): the first column stays when it is
//! scrolled sideways, the header and the rule under it are where they were
//! when the reader comes back, and the source line of a row is right where
//! what it is counted from is not in the window: a record whose cells are all
//! empty, far below the last with text, and a row of a record that is taller
//! than the screen.
//!
//! All is said in numbers and words here, and compared with a view of the
//! whole document as well ([`Pair`]).

use serde_json::{Value, json};

use super::{Pair, Size};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

/// The records under the header.
const RECORDS: usize = 1_500;

fn records(csv: bool, of: impl Fn(usize) -> String) -> String {
    let header = match csv {
        true => "key,b,c,d,e,f,g,h\n".to_owned(),
        false => format!(
            "| key | b | c | d | e | f | g | h |\n|{}\n",
            "---|".repeat(8)
        ),
    };
    let records: String = (1..=RECORDS).map(of).collect();
    header + &records
}

/// Eight columns, wider than the screen together, with the number of the
/// record in each cell.
fn wide(csv: bool) -> String {
    records(csv, |row| {
        let cells: Vec<String> = ('b'..='h').map(|c| format!("cell-{c}{row:04}")).collect();
        match csv {
            true => format!("r{row:04}x,{}\n", cells.join(",")),
            false => format!("| r{row:04}x | {} |\n", cells.join(" | ")),
        }
    })
}

fn wide_pair(csv: bool) -> Pair {
    let name = if csv { "wide.csv" } else { "wide.md" };
    Pair::new(name, &wide(csv), SIZE)
}

fn line(value: usize) -> Value {
    json!({"target": "line", "value": value})
}

/// The lines above the first record.
fn above(csv: bool) -> usize {
    if csv { 1 } else { 2 }
}

fn cursor(pair: &mut Pair) -> Value {
    pair.windowed.ok("view.info", json!({}))["cursor"].clone()
}

fn status(pair: &mut Pair) -> String {
    pair.windowed.rows().pop().unwrap()
}

/// The rows of the document on the screen.
fn body(pair: &mut Pair) -> Vec<String> {
    let rows = pair.windowed.rows();
    rows[1..rows.len() - 1].to_vec()
}

#[test]
fn the_first_column_stays_when_a_table_is_scrolled_sideways_far_below_its_header() {
    for csv in [true, false] {
        let mut pair = wide_pair(csv);
        pair.both("view.goto", line(1_000 + above(csv)));
        // A column is 13 cells wide with its bar and padding, the first 7
        // and its bar.
        pair.both("view.hscroll", json!({"count": 26}));
        for first in [None, Some(1_400), Some(900)] {
            if let Some(record) = first {
                pair.both("view.goto", line(record + above(csv)));
            }
            let shown = body(&mut pair);
            assert_eq!(shown.len(), 10);
            for row in &shown {
                let key = row.trim_start().get(..6).unwrap_or_default().to_owned();
                let number = key.trim_matches(['r', 'x']);
                assert!(number.parse::<usize>().is_ok_and(|n| n > 800), "{shown:#?}");
                assert!(row.contains(&format!("cell-d{number}")), "{shown:#?}");
                assert!(!row.contains("cell-b"), "{shown:#?}");
                assert_eq!(
                    row.matches("cell-").count(),
                    row.matches(number).count() - 1
                );
            }
        }
        pair.both("view.hscroll", json!({"offset": 0}));
        let back = body(&mut pair);
        assert!(back.iter().all(|row| row.contains("cell-b")), "{back:#?}");
    }
}

#[test]
fn the_header_and_its_rule_are_there_when_the_reader_comes_back_from_far_below() {
    for csv in [true, false] {
        let mut pair = wide_pair(csv);
        let rule = |shown: &[String]| shown.iter().filter(|row| row.contains("─┼─")).count();
        let first = body(&mut pair);
        assert_eq!((first[0].contains("key"), rule(&first)), (true, 1));
        pair.both("view.goto", json!({"target": "bottom"}));
        let last = body(&mut pair);
        assert_eq!(rule(&last), 0, "{last:#?}");
        assert!(last[9].contains(&format!("r{RECORDS}x")), "{last:#?}");
        pair.both("view.goto", json!({"target": "top"}));
        assert_eq!(body(&mut pair), first);
        // The rule under it says the line of the header.
        pair.both("view.cursor", json!({"line": 1}));
        assert_eq!(cursor(&mut pair), json!(1));
        for expected in [1, above(csv) + 1] {
            pair.both("view.scroll", json!({"unit": "line", "count": 1}));
            assert_eq!(cursor(&mut pair), json!(expected), "{}", status(&mut pair));
        }
    }
}

#[test]
fn the_status_line_says_the_line_and_the_percent_far_below_the_header() {
    for csv in [true, false] {
        let mut pair = wide_pair(csv);
        let lines = RECORDS + above(csv);
        for at in [lines / 2, lines - 200, 700] {
            pair.both("view.goto", line(at));
            assert_eq!(cursor(&mut pair), json!(at));
            let status = status(&mut pair);
            assert!(status.contains(&format!("{at}/{lines}")), "{status}");
        }
        pair.both("view.goto", json!({"target": "bottom"}));
        let status = status(&mut pair);
        assert!(status.contains("100%"), "{status}");
    }
}

/// In the record view the names are those of the header, which the window does
/// not hold.
#[test]
fn a_record_far_below_the_header_has_its_names() {
    for csv in [true, false] {
        let mut pair = wide_pair(csv);
        pair.both("view.goto", line(1_000 + above(csv)));
        pair.both("view.record", json!({"enabled": true}));
        for (steps, record) in [(0, 1_000), (400, 1_400), (-1_100, 300)] {
            if steps != 0 {
                pair.both("view.record_step", json!({ "count": steps }));
            }
            let shown = body(&mut pair);
            assert!(shown[0].contains("key"), "{shown:#?}");
            assert!(shown[0].contains(&format!("r{record:04}x")), "{shown:#?}");
            assert_eq!(cursor(&mut pair), json!(record + above(csv)));
        }
    }
}

/// The first record has text, and the last; the 1 498 between them have none,
/// and in one of the files every tenth is followed by a blank line.
#[test]
fn a_record_without_text_far_below_the_last_with_text_has_its_own_line() {
    for (csv, blanks) in [(true, false), (true, true), (false, false)] {
        let text = records(csv, |row| {
            let empty = match (row == 1 || row == RECORDS, csv) {
                (false, true) => ",,,,,,,".to_owned(),
                (false, false) => format!("|{}", "  |".repeat(8)),
                (true, true) => format!("r{row},,,,,,,end"),
                (true, false) => format!("| r{row} |{} end |", "  |".repeat(6)),
            };
            let blank = if blanks && row % 10 == 0 { "\n" } else { "" };
            format!("{empty}\n{blank}")
        });
        let name = if csv { "empty.csv" } else { "empty.md" };
        let mut pair = Pair::new(name, &text, SIZE);
        // No blank line is asked for: those are lines 12, 23, 34 and so on.
        let is_blank = |at: usize| text.lines().nth(at - 1) == Some("");
        for at in [40, 400, 733, 1_100, 1_450, 900, 60] {
            let at = if is_blank(at) { at + 1 } else { at };
            pair.both("view.goto", line(at));
            assert_eq!(cursor(&mut pair), json!(at), "{name}, blanks {blanks}");
            let status = status(&mut pair);
            assert!(status.contains(&format!("{at}/")), "line {at}: {status}");
        }
        pair.both("view.goto", line(733));
        for count in [7, 60, -9, 300, -500] {
            pair.both("view.scroll", json!({"unit": "line", "count": count}));
        }
        pair.both("mark.set", json!({"name": "a"}));
        pair.both("view.goto", json!({"target": "top"}));
        pair.both("mark.jump", json!({"name": "a"}));
        pair.both("view.column", json!({"enabled": true}));
    }
}

/// Every tenth record is 60 source lines long, and drawn on more rows than
/// the screen has, so that windows begin and end beside such ones; each of
/// its lines is gone to, and scrolled away from.
#[test]
fn a_line_of_a_record_taller_than_the_screen_is_shown_and_said() {
    let field = |row: usize| -> String {
        let lines = (0..60).map(|i| format!("w{row:04}-{i:02} oak elm yew ash larch"));
        lines.collect::<Vec<_>>().join("\n")
    };
    let text = records(true, |row| match row % 10 {
        5 => format!("r{row:04}x,\"{}\",,,,,,\n", field(row)),
        _ => format!("r{row:04}x,short,,,,,,\n"),
    });
    let mut pair = Pair::new("tall.csv", &text, SIZE);
    pair.both("view.wrap", json!({"enabled": true}));
    for (record, of_it) in [
        (805, 0),
        (805, 31),
        (805, 59),
        (1_005, 44),
        (15, 3),
        (1_495, 58),
    ] {
        let word = format!("w{record:04}-{of_it:02}");
        let at = 1 + text.lines().position(|line| line.contains(&word)).unwrap();
        pair.both("view.goto", line(at));
        assert_eq!(cursor(&mut pair), json!(at), "{word}");
        let shown = body(&mut pair);
        assert!(shown.iter().any(|row| row.contains(&word)), "{shown:#?}");
        for count in [4, -9, 40, -70] {
            pair.both("view.scroll", json!({"unit": "line", "count": count}));
        }
        pair.both("search.start", json!({ "pattern": word }));
        assert_eq!(cursor(&mut pair), json!(at), "{word}, searched for");
    }
}
