//! SGR mouse reports (`CSI < Cb ; Cx ; Cy M` or `m`), parsed.
//!
//! STUB: filled in by the implementation commits.

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

/// A cell on the screen, 1-based as the terminal counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub col: u16,
    pub row: u16,
}

/// Which way a wheel turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wheel {
    Up,
    Down,
}

/// What one report says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseReport {
    Press(Button, Cell),
    Motion(Button, Cell),
    Release(Button, Cell),
    Wheel(Wheel, Cell),
}

/// What the mouse did, a gesture at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEvent {
    Click {
        button: Button,
        at: Cell,
    },
    Drag {
        button: Button,
        from: Cell,
        to: Cell,
    },
    Wheel {
        direction: Wheel,
        at: Cell,
    },
}

/// Parses one complete SGR mouse report.
pub fn parse_sgr_mouse(_bytes: &[u8]) -> Option<MouseReport> {
    None
}

/// Folds reports into gestures.
#[derive(Debug, Default)]
pub struct MouseAggregator;

impl MouseAggregator {
    pub fn feed(&mut self, _report: MouseReport) -> Option<MouseEvent> {
        None
    }
}
