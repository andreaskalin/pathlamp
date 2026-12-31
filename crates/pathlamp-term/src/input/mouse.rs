//! SGR mouse reports (`CSI < Cb ; Cx ; Cy M` or `m`, modes 1000, 1002
//! and 1006 of [`crate::mouse`]), parsed, and folded into gestures.
//! Pure: bytes in, events out.
//!
//! [`parse_sgr_mouse`] reads one complete report into a
//! [`MouseReport`]: a press, a motion with a button held, a release or
//! a wheel turn. The modifier bits of the button code (shift, alt,
//! ctrl) are dropped: no event depends on them, Ctrl and the wheel
//! included. A report it does not know, such as a horizontal wheel, a
//! button code outside the table, a coordinate of 0 or one beyond
//! `u16`, or anything not exactly one report, is `None`.
//!
//! A [`MouseAggregator`] folds the reports into [`MouseEvent`]s: a
//! press and its release at the same cell are a click, and a release
//! at another cell a drag from the press to the release. Each motion
//! with the button held is a motion from the press cell to the
//! pointer, so that a client can follow a drag before it ends. A press
//! alone is no event, but for the first after the focus came and one after
//! a press that was never let go. The
//! [`Decoder`](super::Decoder) owns one, so the state of a gesture
//! lives with the one place every byte of input goes through; the
//! reports are the unit that is parsed, so a report split over reads
//! is complete before it is parsed.
//!
//! Coordinates. The terminal counts cells from 1, the top left cell
//! being column 1, row 1. pathlamp counts lines and columns from 1 as
//! well (`Pos` in `docs/architecture.md`), so the conversion is the
//! identity and a [`Cell`] stays 1-based. A cell is a place on the
//! screen, not in a document: the client maps it to a document
//! position through its own layout, and subtracts 1 where its drawing
//! library counts from 0.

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
    /// The mouse moved with the button held.
    Motion(Button, Cell),
    Release(Button, Cell),
    Wheel(Wheel, Cell),
}

/// What the mouse did, a gesture at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEvent {
    /// Pressed, the first time since the focus came: the press that may
    /// have brought it. What becomes of it is still to come. No other
    /// press is told, but one after a press that nothing came of, whose
    /// release was lost.
    Press {
        button: Button,
        at: Cell,
    },
    /// Pressed and released at one cell.
    Click {
        button: Button,
        at: Cell,
    },
    /// Pressed at `from` and released at `to`, another cell.
    Drag {
        button: Button,
        from: Cell,
        to: Cell,
    },
    Wheel {
        direction: Wheel,
        at: Cell,
    },
    /// The mouse moved to `to` with `button` held since the press at
    /// `from`; the release is still to come.
    Motion {
        button: Button,
        from: Cell,
        to: Cell,
    },
}

/// Bits 4, 8 and 16 of the button code: shift, alt and ctrl.
const MODIFIERS: u16 = 0b1_1100;

/// Parses one complete SGR mouse report; see the module documentation.
pub fn parse_sgr_mouse(bytes: &[u8]) -> Option<MouseReport> {
    let body = bytes.strip_prefix(b"\x1b[<")?;
    let (&last, params) = body.split_last()?;
    let released = match last {
        b'M' => false,
        b'm' => true,
        _ => return None,
    };
    let mut numbers = params.split(|byte| *byte == b';').map(number);
    let code = numbers.next()??;
    let at = Cell {
        col: cell_number(numbers.next()??)?,
        row: cell_number(numbers.next()??)?,
    };
    if numbers.next().is_some() {
        return None;
    }
    let code = code & !MODIFIERS;
    let low = code & 3;
    if code & 64 != 0 {
        let direction = match (code, released) {
            (64, false) => Wheel::Up,
            (65, false) => Wheel::Down,
            _ => return None,
        };
        return Some(MouseReport::Wheel(direction, at));
    }
    let button = match low {
        0 => Button::Left,
        1 => Button::Middle,
        2 => Button::Right,
        _ => return None,
    };
    match (code & !3, released) {
        (0, false) => Some(MouseReport::Press(button, at)),
        (0, true) => Some(MouseReport::Release(button, at)),
        (32, false) => Some(MouseReport::Motion(button, at)),
        _ => None,
    }
}

/// A decimal number of at most five digits that fits `u16`.
fn number(digits: &[u8]) -> Option<u16> {
    if digits.is_empty() || digits.len() > 5 || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// A coordinate: `None` for 0, as cells are counted from 1.
fn cell_number(number: u16) -> Option<u16> {
    (number >= 1).then_some(number)
}

/// Folds reports into gestures; see the module documentation.
///
/// Holds the button pressed and the cell it was pressed at, from the
/// press to the release. A second press before a release (its release
/// was lost) starts over; motion or a release of another button than
/// the one held, or with none held, is nothing. So is the release after
/// a [`focus`](Self::focus) report.
#[derive(Debug, Default)]
pub struct MouseAggregator {
    held: Option<(Button, Cell)>,
    /// The focus came, and no button was pressed since.
    came: bool,
    /// Nothing has come of the last press: no click and no drag, and no
    /// focus report that forgot it. It may be held no more.
    unsettled: bool,
}

impl MouseAggregator {
    /// The terminal reports that the focus came (`gained`) or went. A
    /// press that is held is forgotten: its release may have gone to
    /// another pane, and zellij never tells of it, so that the next one is
    /// that of another click. The first press after the focus came is told
    /// ([`MouseEvent::Press`]).
    pub fn focus(&mut self, gained: bool) {
        self.held = None;
        self.came = gained;
        self.unsettled = false;
    }

    /// The gesture `report` completes or carries on, if it does.
    pub fn feed(&mut self, report: MouseReport) -> Option<MouseEvent> {
        match report {
            MouseReport::Wheel(direction, at) => Some(MouseEvent::Wheel { direction, at }),
            MouseReport::Press(button, at) => {
                self.held = Some((button, at));
                let lost = std::mem::replace(&mut self.unsettled, true);
                let told = std::mem::take(&mut self.came) || lost;
                told.then_some(MouseEvent::Press { button, at })
            }
            MouseReport::Motion(button, to) => {
                let (_, from) = self.held.filter(|(held, _)| *held == button)?;
                Some(MouseEvent::Motion { button, from, to })
            }
            MouseReport::Release(button, to) => {
                let (held, from) = self.held.take()?;
                if held != button {
                    return None;
                }
                self.unsettled = false;
                Some(if from == to {
                    MouseEvent::Click { button, at: to }
                } else {
                    MouseEvent::Drag { button, from, to }
                })
            }
        }
    }
}
