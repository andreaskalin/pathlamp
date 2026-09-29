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

impl Screen {
    pub(crate) fn of(screen: &vt100::Screen) -> Self {
        let (rows, cols) = screen.size();
        Self {
            size: Size { cols, rows },
            rows: screen
                .rows(0, cols)
                .map(|row| row.trim_end_matches(' ').to_string())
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
