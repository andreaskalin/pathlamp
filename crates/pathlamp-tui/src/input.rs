//! Terminal input: a thread that reads the terminal's events and
//! delivers them to the event loop.
//!
//! Keys come from the controlling terminal, never from standard input,
//! through `pathlamp_term::input::Reader`, which also takes the
//! terminal's replies to queries out of the stream. [`key`] turns a
//! crossterm key event into a key in its canonical notation
//! (`pathlamp_keymap`), [`event`] a terminal event into a loop
//! [`Event`]: keys, resizes and pastes, a paste as the terminal sent
//! it (the front end makes it safe, [`crate::prompt`]). A mouse
//! gesture is the loop's gesture ([`mouse`]), with the cells as the
//! terminal counts them: what is at a cell is asked when
//! the loop handles it ([`crate::mouse`]). A focus report is the loop's
//! too, and never a key. A reply that changed the
//! capabilities is a `view.redraw`: everything on the screen was drawn
//! for the old ones.

use std::io;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crossterm::event::{
    Event as TermEvent, KeyCode as TermKeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};
use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_keymap::{Key, KeyCode, Modifiers, parse};
use pathlamp_term::input::{Button, Input, MouseEvent, Reader, Wheel};
use serde_json::json;

use crate::{Event, Size};

/// The key `event` is, or `None` when it is a release or a key with no
/// notation. A repeat is a press. Shift is part of a printable
/// character (`G`, not `shift-g`) and kept on named keys; ctrl, alt and
/// shift are the only modifiers read.
pub fn key(event: &KeyEvent) -> Option<Key> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let modifiers = event.modifiers;
    let mut mods = Modifiers {
        ctrl: modifiers.contains(KeyModifiers::CONTROL),
        alt: modifiers.contains(KeyModifiers::ALT),
        shift: modifiers.contains(KeyModifiers::SHIFT),
    };
    let code = match event.code {
        TermKeyCode::Char(c) => {
            mods.shift = false;
            KeyCode::Char(c)
        }
        TermKeyCode::Enter => KeyCode::Enter,
        TermKeyCode::Esc => KeyCode::Esc,
        TermKeyCode::Tab => KeyCode::Tab,
        TermKeyCode::BackTab => {
            mods.shift = true;
            KeyCode::Tab
        }
        TermKeyCode::Backspace => KeyCode::Backspace,
        TermKeyCode::Delete => KeyCode::Delete,
        TermKeyCode::Insert => KeyCode::Insert,
        TermKeyCode::Home => KeyCode::Home,
        TermKeyCode::End => KeyCode::End,
        TermKeyCode::PageUp => KeyCode::PageUp,
        TermKeyCode::PageDown => KeyCode::PageDown,
        TermKeyCode::Up => KeyCode::Up,
        TermKeyCode::Down => KeyCode::Down,
        TermKeyCode::Left => KeyCode::Left,
        TermKeyCode::Right => KeyCode::Right,
        TermKeyCode::F(n) => KeyCode::F(n),
        _ => return None,
    };
    let key = Key { code, mods };
    if key.is_canonical() {
        return Some(key);
    }
    // `ctrl-Z` and `ctrl-i` have canonical spellings (`ctrl-z`, `tab`);
    // a key with none (a control character, `f25`) does not parse.
    parse(&key.to_string()).ok()
}

/// The loop event `event` is, or `None` when the loop does not use it.
pub fn event(event: TermEvent) -> Option<Event> {
    match event {
        TermEvent::Key(event) => key(&event).map(Event::Key),
        TermEvent::Resize(width, height) => Some(Event::Resize(Size { width, height })),
        TermEvent::Paste(text) => Some(Event::Paste(text)),
        _ => None,
    }
}

/// The gesture `event` is for the loop: the same button and cells, the
/// cells 1-based as the terminal counts them and column first.
pub fn mouse(event: MouseEvent) -> Mouse {
    let button = |button| match button {
        Button::Left => MouseButton::Left,
        Button::Middle => MouseButton::Middle,
        Button::Right => MouseButton::Right,
    };
    match event {
        MouseEvent::Press { .. } => Mouse::Press {
            at: None,
            brings_focus: false,
        },
        MouseEvent::Click {
            button: pressed,
            at,
        } => Mouse::Click {
            button: button(pressed),
            col: at.col,
            row: at.row,
        },
        MouseEvent::Drag {
            button: pressed,
            from,
            to,
        } => Mouse::Drag {
            button: button(pressed),
            from: (from.col, from.row),
            to: (to.col, to.row),
        },
        MouseEvent::Motion {
            button: pressed,
            from,
            to,
        } => Mouse::Motion {
            button: button(pressed),
            from: (from.col, from.row),
            to: (to.col, to.row),
        },
        MouseEvent::Wheel { direction, at } => Mouse::Wheel {
            down: direction == Wheel::Down,
            col: at.col,
            row: at.row,
        },
    }
}

/// The loop event `input` is, or `None` when the loop does not use it.
pub fn loop_event(input: Input) -> Option<Event> {
    match input {
        Input::PasteCut(text) => Some(Event::PasteCut(text)),
        Input::Mouse(read) => Some(Event::Mouse(mouse(read))),
        Input::Event(read) => event(read),
        Input::FocusIn => Some(Event::Focus {
            gained: true,
            at: None,
        }),
        Input::FocusOut => Some(Event::Focus {
            gained: false,
            at: None,
        }),
        Input::CapsChanged => Some(Event::Command {
            method: "view.redraw".into(),
            params: json!({}),
            reply: None,
        }),
    }
}

/// `event` with the time its bytes came, where the loop asks for it: a loop
/// that is busy handles it later.
fn stamped(mut event: Event, came: Instant) -> Event {
    if let Event::Focus { at, .. } | Event::Mouse(Mouse::Press { at, .. }) = &mut event {
        *at = Some(came);
    }
    event
}

/// Starts the input thread: it reads terminal events until the process
/// exits and sends the loop behind `sender` every one it uses. If
/// the terminal can no longer be read it asks the loop to close the
/// session, since no key could quit it any more, and ends.
///
/// The terminal is listened to before this returns, however late the
/// thread gets to run: a resize after it returns is never lost.
pub fn spawn(sender: Sender<Event>) -> io::Result<JoinHandle<()>> {
    let mut reader = Reader::open()?;
    thread::Builder::new()
        .name("pathlamp-tui-input".into())
        .spawn(move || {
            loop {
                match reader.read() {
                    // Once the loop is gone the thread reads on, dropping
                    // what it reads: the terminal is drained until exit.
                    Ok(read) => {
                        if let Some(next) = loop_event(read) {
                            let _ = sender.send(stamped(next, reader.came()));
                        }
                    }
                    Err(_) => {
                        let _ = sender.send(Event::Command {
                            method: "session.close".into(),
                            params: json!({}),
                            reply: None,
                        });
                        return;
                    }
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathlamp_term::input::Cell;

    #[test]
    fn a_mouse_gesture_read_from_the_terminal_is_the_loop_s_gesture() {
        let at = Cell { col: 7, row: 3 };
        let to = Cell { col: 12, row: 9 };
        let cases = [
            (
                MouseEvent::Click {
                    button: Button::Left,
                    at,
                },
                Mouse::Click {
                    button: MouseButton::Left,
                    col: 7,
                    row: 3,
                },
            ),
            (
                MouseEvent::Click {
                    button: Button::Middle,
                    at,
                },
                Mouse::Click {
                    button: MouseButton::Middle,
                    col: 7,
                    row: 3,
                },
            ),
            (
                MouseEvent::Click {
                    button: Button::Right,
                    at,
                },
                Mouse::Click {
                    button: MouseButton::Right,
                    col: 7,
                    row: 3,
                },
            ),
            (
                MouseEvent::Drag {
                    button: Button::Left,
                    from: at,
                    to,
                },
                Mouse::Drag {
                    button: MouseButton::Left,
                    from: (7, 3),
                    to: (12, 9),
                },
            ),
            (
                MouseEvent::Wheel {
                    direction: Wheel::Down,
                    at,
                },
                Mouse::Wheel {
                    down: true,
                    col: 7,
                    row: 3,
                },
            ),
            (
                MouseEvent::Wheel {
                    direction: Wheel::Up,
                    at,
                },
                Mouse::Wheel {
                    down: false,
                    col: 7,
                    row: 3,
                },
            ),
        ];
        for (read, expected) in cases {
            match loop_event(Input::Mouse(read)) {
                Some(Event::Mouse(gesture)) => assert_eq!(gesture, expected, "{read:?}"),
                other => panic!("{read:?} became {other:?}"),
            }
        }
    }

    #[test]
    fn a_focus_report_and_a_press_are_stamped_with_when_they_came() {
        let came = Instant::now();
        let press = MouseEvent::Press {
            button: Button::Left,
            at: Cell { col: 7, row: 3 },
        };
        for input in [Input::FocusIn, Input::FocusOut, Input::Mouse(press)] {
            match stamped(loop_event(input.clone()).unwrap(), came) {
                Event::Focus { at, .. } | Event::Mouse(Mouse::Press { at, .. }) => {
                    assert_eq!(at, Some(came), "{input:?}");
                }
                other => panic!("{input:?} became {other:?}"),
            }
        }
    }

    #[test]
    fn a_change_of_capabilities_is_a_redraw_for_the_loop() {
        match loop_event(Input::CapsChanged) {
            Some(Event::Command { method, reply, .. }) => {
                assert_eq!(method, "view.redraw");
                assert!(reply.is_none());
            }
            other => panic!("{other:?}"),
        }
    }
}
