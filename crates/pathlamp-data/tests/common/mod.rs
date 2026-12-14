#![allow(dead_code)]

use std::ops::Range;

use pathlamp_data::{Plan, Row};

/// The lines of `text` as ranges without their terminator: `\n`, `\r\n`
/// and a lone `\r` end a line, and a terminator at the very end starts
/// no new line (as the text store counts).
pub fn lines(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                out.push(start..i);
                i += 1;
                start = i;
            }
            b'\r' => {
                out.push(start..i);
                i += if bytes.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            _ => i += 1,
        }
    }
    if start < bytes.len() || out.is_empty() {
        out.push(start..bytes.len());
    }
    out
}

/// Every row of the text, line by line.
pub fn all_rows(plan: &Plan, text: &str) -> Vec<(usize, Vec<Row>)> {
    lines(text)
        .into_iter()
        .enumerate()
        .map(|(i, range)| (i + 1, plan.rows(text, i + 1, range)))
        .collect()
}

/// A row as text: its pieces, a space where `space_before`.
pub fn row_text(text: &str, row: &Row) -> String {
    let mut out = String::new();
    for (i, piece) in row.pieces.iter().enumerate() {
        if i > 0 && piece.space_before {
            out.push(' ');
        }
        out.push_str(&text[piece.range.clone()]);
    }
    out
}

/// `depth|text` of every row of the whole text.
pub fn shown(plan: &Plan, text: &str) -> Vec<String> {
    all_rows(plan, text)
        .iter()
        .flat_map(|(_, rows)| rows.iter())
        .map(|row| format!("{}|{}", row.depth, row_text(text, row)))
        .collect()
}
