//! A snapshot of the modelled screen.

use std::fmt;

use crate::Size;

/// The screen as plain text: one string per row, in order, with
/// trailing spaces removed. Every row is present, blank ones as empty
/// strings, so two snapshots compare equal exactly when they show the
/// same text at the same size. Attributes are not part of it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    size: Size,
    rows: Vec<String>,
}

/// The UTF-8 bytes of U+FFFD, which `vt100` neither draws nor advances
/// the cursor for, losing a column that every real terminal shows.
const REPLACEMENT: [u8; 3] = [0xEF, 0xBF, 0xBD];

/// A private-use character, one column wide and the same length in
/// UTF-8, drawn in the model in place of U+FFFD and mapped back by
/// [`Screen::of`]. A child that writes it itself shows as U+FFFD.
const STAND_IN: char = '\u{F8FF}';
const STAND_IN_BYTES: [u8; 3] = [0xEF, 0xA3, 0xBF];

/// `bytes` with every U+FFFD replaced by the stand-in, for the model.
/// A U+FFFD cut off at the end is kept in `pending` and put in front
/// of the next call's bytes.
pub(crate) fn give_replacement_a_column(pending: &mut Vec<u8>, bytes: &[u8]) -> Vec<u8> {
    let mut input = std::mem::take(pending);
    input.extend_from_slice(bytes);
    let keep = (1..REPLACEMENT.len())
        .rev()
        .find(|&n| input.ends_with(&REPLACEMENT[..n]))
        .unwrap_or(0);
    let complete = input.len() - keep;
    pending.extend_from_slice(&input[complete..]);
    let mut out = Vec::with_capacity(complete);
    let mut at = 0;
    while at < complete {
        if input[at..complete].starts_with(&REPLACEMENT) {
            out.extend_from_slice(&STAND_IN_BYTES);
            at += REPLACEMENT.len();
        } else {
            out.push(input[at]);
            at += 1;
        }
    }
    out
}

impl Screen {
    pub(crate) fn of(screen: &vt100::Screen) -> Self {
        let (rows, cols) = screen.size();
        Self {
            size: Size { cols, rows },
            rows: screen
                .rows(0, cols)
                .map(|row| row.trim_end_matches(' ').replace(STAND_IN, "\u{fffd}"))
                .collect(),
        }
    }

    /// The size of the screen in cells.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The text of every row, top to bottom.
    pub fn rows(&self) -> &[String] {
        &self.rows
    }

    /// Whether any single row contains `text`.
    pub fn contains(&self, text: &str) -> bool {
        self.rows.iter().any(|row| row.contains(text))
    }
}

/// The snapshot format: each row followed by a newline.
impl fmt::Display for Screen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for row in &self.rows {
            writeln!(f, "{row}")?;
        }
        Ok(())
    }
}
