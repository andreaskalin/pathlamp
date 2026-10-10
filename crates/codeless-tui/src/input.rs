//! Terminal input: a thread that reads the terminal's events and
//! delivers them to the event loop.
//!
//! Keys come from the controlling terminal, never from standard input,
//! through `codeless_term::input::Reader`, which also takes the
//! terminal's replies to queries out of the stream. [`key`] turns a
//! crossterm key event into a key in its canonical notation
//! (`codeless_keymap`), [`event`] a terminal event into a loop
//! [`Event`]: keys and resizes; pastes are not used yet and are
//! dropped. A reply that changed the capabilities is a `view.redraw`:
//! everything on the screen was drawn for the old ones.

use std::io;
use std::sync::mpsc::Sender;
use std::thread::{self, JoinHandle};

use codeless_core::runtime::Mouse;
use codeless_keymap::{Key, KeyCode, Modifiers, parse};
use codeless_term::input::{Input, MouseEvent, Reader};
use crossterm::event::{
    Event as TermEvent, KeyCode as TermKeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};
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
        _ => None,
    }
}

/// The gesture `event` is for the loop.
pub fn mouse(_event: MouseEvent) -> Mouse {
    Mouse::Wheel {
        down: false,
        col: 0,
        row: 0,
    }
}

/// The loop event `input` is, or `None` when the loop does not use it.
fn loop_event(input: Input) -> Option<Event> {
    match input {
        Input::Mouse(_) => None,
        Input::Event(read) => event(read),
        Input::CapsChanged => Some(Event::Command {
            method: "view.redraw".into(),
            params: json!({}),
            reply: None,
        }),
    }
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
        .name("codeless-tui-input".into())
        .spawn(move || {
            loop {
                match reader.read() {
                    // Once the loop is gone the thread reads on, dropping
                    // what it reads: the terminal is drained until exit.
                    Ok(read) => {
                        if let Some(next) = loop_event(read) {
                            let _ = sender.send(next);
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
