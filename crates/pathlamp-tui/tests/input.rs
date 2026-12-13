//! Terminal input as loop events: crossterm's key events become
//! `pathlamp_keymap` keys in their canonical form, resizes become
//! resizes, and everything else is dropped.

use crossterm::event::{
    Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyEventState, KeyModifiers,
};
use pathlamp_keymap::{Key, parse};
use pathlamp_tui::input;
use pathlamp_tui::{Event, Size};

fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
    KeyEvent {
        code,
        modifiers,
        kind: KeyEventKind::Press,
        state: KeyEventState::NONE,
    }
}

fn key(notation: &str) -> Option<Key> {
    Some(parse(notation).unwrap())
}

const NONE: KeyModifiers = KeyModifiers::NONE;
const CTRL: KeyModifiers = KeyModifiers::CONTROL;
const ALT: KeyModifiers = KeyModifiers::ALT;
const SHIFT: KeyModifiers = KeyModifiers::SHIFT;

#[test]
fn printable_characters_keep_their_case_and_drop_shift() {
    assert_eq!(input::key(&press(KeyCode::Char('q'), NONE)), key("q"));
    assert_eq!(input::key(&press(KeyCode::Char('G'), SHIFT)), key("G"));
    assert_eq!(input::key(&press(KeyCode::Char('?'), SHIFT)), key("?"));
    assert_eq!(input::key(&press(KeyCode::Char('é'), NONE)), key("é"));
    assert_eq!(input::key(&press(KeyCode::Char(' '), NONE)), key("space"));
}

#[test]
fn ctrl_and_alt_are_kept_and_ctrl_letters_are_lowercase() {
    assert_eq!(input::key(&press(KeyCode::Char('z'), CTRL)), key("ctrl-z"));
    assert_eq!(
        input::key(&press(KeyCode::Char('Z'), CTRL | SHIFT)),
        key("ctrl-z")
    );
    assert_eq!(input::key(&press(KeyCode::Char('v'), ALT)), key("alt-v"));
    assert_eq!(
        input::key(&press(KeyCode::Char('x'), CTRL | ALT)),
        key("ctrl-alt-x")
    );
}

#[test]
fn named_keys_keep_every_modifier() {
    let cases = [
        (KeyCode::Enter, NONE, "enter"),
        (KeyCode::Esc, NONE, "esc"),
        (KeyCode::Tab, NONE, "tab"),
        (KeyCode::BackTab, SHIFT, "shift-tab"),
        (KeyCode::Backspace, NONE, "backspace"),
        (KeyCode::Delete, NONE, "delete"),
        (KeyCode::Insert, NONE, "insert"),
        (KeyCode::Home, NONE, "home"),
        (KeyCode::End, CTRL, "ctrl-end"),
        (KeyCode::PageUp, NONE, "pgup"),
        (KeyCode::PageDown, NONE, "pgdn"),
        (KeyCode::Up, NONE, "up"),
        (KeyCode::Down, SHIFT, "shift-down"),
        (KeyCode::Left, ALT, "alt-left"),
        (KeyCode::Right, NONE, "right"),
        (KeyCode::F(1), NONE, "f1"),
        (KeyCode::F(24), SHIFT, "shift-f24"),
    ];
    for (code, modifiers, notation) in cases {
        assert_eq!(
            input::key(&press(code, modifiers)),
            key(notation),
            "{notation}"
        );
    }
}

#[test]
fn keys_without_a_notation_are_dropped() {
    for code in [
        KeyCode::Null,
        KeyCode::CapsLock,
        KeyCode::F(25),
        KeyCode::Char('\u{7}'),
        KeyCode::Char('\u{a0}'),
    ] {
        assert_eq!(input::key(&press(code, NONE)), None, "{code:?}");
    }
}

#[test]
fn releases_are_dropped_and_repeats_are_presses() {
    let mut event = press(KeyCode::Char('j'), NONE);
    event.kind = KeyEventKind::Release;
    assert_eq!(input::key(&event), None);
    event.kind = KeyEventKind::Repeat;
    assert_eq!(input::key(&event), key("j"));
}

#[test]
fn terminal_events_become_loop_events() {
    let resized = input::event(TermEvent::Resize(100, 30));
    assert!(
        matches!(
            resized,
            Some(Event::Resize(Size {
                width: 100,
                height: 30
            }))
        ),
        "{resized:?}"
    );
    let keyed = input::event(TermEvent::Key(press(KeyCode::Char('q'), NONE)));
    assert!(
        matches!(keyed, Some(Event::Key(k)) if Some(k) == key("q")),
        "{keyed:?}"
    );
    let pasted = input::event(TermEvent::Paste("one\n\x1b[2J".into()));
    assert!(
        matches!(&pasted, Some(Event::Paste(text)) if text == "one\n\x1b[2J"),
        "a paste goes to the loop as the terminal sent it: {pasted:?}"
    );
    for dropped in [
        TermEvent::FocusGained,
        TermEvent::Key(press(KeyCode::Null, NONE)),
    ] {
        assert!(input::event(dropped).is_none());
    }
}

mod mouse {
    use pathlamp_core::runtime::{Mouse, MouseButton};
    use pathlamp_term::input::{Button, Cell, MouseEvent, Wheel};
    use pathlamp_tui::input;

    const AT: Cell = Cell { col: 7, row: 3 };

    #[test]
    fn a_click_keeps_its_button_and_its_cell_as_the_terminal_counts_it() {
        for (button, expected) in [
            (Button::Left, MouseButton::Left),
            (Button::Middle, MouseButton::Middle),
            (Button::Right, MouseButton::Right),
        ] {
            assert_eq!(
                input::mouse(MouseEvent::Click { button, at: AT }),
                Mouse::Click {
                    button: expected,
                    col: 7,
                    row: 3,
                }
            );
        }
        let far = Cell {
            col: u16::MAX,
            row: 1,
        };
        assert_eq!(
            input::mouse(MouseEvent::Click {
                button: Button::Left,
                at: far,
            }),
            Mouse::Click {
                button: MouseButton::Left,
                col: u16::MAX,
                row: 1,
            }
        );
    }

    #[test]
    fn a_drag_keeps_where_it_began_and_where_it_ended_column_first() {
        assert_eq!(
            input::mouse(MouseEvent::Drag {
                button: Button::Left,
                from: AT,
                to: Cell { col: 12, row: 9 },
            }),
            Mouse::Drag {
                button: MouseButton::Left,
                from: (7, 3),
                to: (12, 9),
            }
        );
    }

    #[test]
    fn a_wheel_tick_is_down_or_up_at_its_cell() {
        for (direction, down) in [(Wheel::Down, true), (Wheel::Up, false)] {
            assert_eq!(
                input::mouse(MouseEvent::Wheel { direction, at: AT }),
                Mouse::Wheel {
                    down,
                    col: 7,
                    row: 3,
                }
            );
        }
    }
}
