//! Shared by the tests of what a click does to a selection: the bytes a
//! terminal sends, decoded by the real decoder into the loop's events, on
//! a viewer whose clock the test sets and which is inside tmux or not as
//! the test says.
//!
//! The 100 ms within which a press brings the focus back are by the
//! loop's clock. The loop is given the virtual client's clock, so that
//! [`Terminal::pass`] moves both.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use crossterm::event::Event as TermEvent;
use pathlamp_core::runtime::Clock;
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::input::{Decoder, Input, Token};
use pathlamp_tui::input::loop_event;
use pathlamp_tui::{Client, EventLoop, Size, Viewing, VirtualClock};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::mouse_common::*;

/// The reports of mode 1004.
pub const FOCUS_IN: &str = "\x1b[I";
pub const FOCUS_OUT: &str = "\x1b[O";

/// Line 2 is empty.
pub const TEXT: &str = "alpha one\n\ngamma three\ndelta four\nepsilon five\n";

/// Longer than a multi-click and than the time a press has to bring the
/// focus back.
pub const LATER: Duration = Duration::from_millis(500);

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

pub type Cell = (u16, u16);

/// A way to a selection, by its name.
pub type Selection = (&'static str, fn(&mut Terminal));

/// An SGR report of the left button pressed at `at`.
pub fn press((col, row): Cell) -> String {
    format!("\x1b[<0;{col};{row}M")
}

pub fn release((col, row): Cell) -> String {
    format!("\x1b[<0;{col};{row}m")
}

/// The pointer at `at` with the left button held.
pub fn motion((col, row): Cell) -> String {
    format!("\x1b[<32;{col};{row}M")
}

pub fn click_bytes(at: Cell) -> String {
    format!("{}{}", press(at), release(at))
}

struct SetClock(VirtualClock);

impl Clock for SetClock {
    fn now(&self) -> Instant {
        self.0.now()
    }

    fn sleep(&mut self, _until: Option<Instant>) {
        panic!("the loop waits for an event that no test sends");
    }
}

/// A viewer and the decoder of what its terminal sends.
pub struct Terminal {
    pub view: EventLoop,
    decoder: Decoder,
    _dir: TempDir,
}

impl Terminal {
    /// A viewer on `text` saved as `name`, 60 by 12 cells.
    pub fn new(text: &str, name: &str) -> Terminal {
        Terminal::in_environment(text, name, &[])
    }

    /// As [`new`](Self::new), in a tmux pane.
    pub fn in_tmux(text: &str, name: &str) -> Terminal {
        Terminal::in_environment(text, name, &[("TMUX", "/nowhere/tmux-1/default,1,0")])
    }

    fn in_environment(
        text: &str,
        name: &str,
        environment: &'static [(&'static str, &'static str)],
    ) -> Terminal {
        let (dir, path) = file(name, text);
        let mut session = Session::with_extensions(&[pathlamp_tui::register]);
        session
            .state_mut::<SendEnv>()
            .expect("core registers the send commands")
            .install(Box::new(move |wanted| {
                environment
                    .iter()
                    .find(|(name, _)| *name == wanted)
                    .map(|(_, value)| value.into())
            }));
        no_watch::unwatched(&mut session);
        let size = Size {
            width: 60,
            height: 12,
        };
        let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), size);
        view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
        read_whole(&mut view);
        view.draw().unwrap();
        let clock = view.front_end().virtual_clock();
        view.set_clock(SetClock(clock));
        Terminal {
            view,
            decoder: Decoder::default(),
            _dir: dir,
        }
    }

    /// One read of the terminal: what the decoder makes of `bytes` goes to
    /// the loop, which then turns once.
    pub fn read(&mut self, bytes: &str) {
        self.decoder.feed(bytes.as_bytes());
        let mut sent = false;
        for token in self.decoder.by_ref() {
            let input = match token {
                Token::Key(key) => Input::Event(TermEvent::Key(key)),
                Token::Paste(text) => Input::Event(TermEvent::Paste(text)),
                Token::PasteCut(text) => Input::PasteCut(text),
                Token::Mouse(event) => Input::Mouse(event),
                Token::FocusIn => Input::FocusIn,
                Token::FocusOut => Input::FocusOut,
                Token::Reply(_) | Token::Ignored => continue,
            };
            if let Some(event) = loop_event(input) {
                self.view.sender().send(event).unwrap();
                sent = true;
            }
        }
        if sent {
            self.view.turn().unwrap();
        }
    }

    /// `by` goes by.
    pub fn pass(&mut self, by: Duration) {
        self.view.front_end_mut().advance_clock(by);
    }

    /// A press and, in a read of its own, its release.
    pub fn click(&mut self, at: Cell) {
        self.read(&press(at));
        self.read(&release(at));
    }

    /// The reader left the pane and came back to it some time ago: the
    /// terminal has told of the focus, and the next click is an ordinary one.
    pub fn left_and_came_back(&mut self) {
        self.read(FOCUS_OUT);
        self.pass(LATER);
        self.read(FOCUS_IN);
        self.pass(LATER);
    }

    pub fn cell(&mut self, needle: &str) -> Cell {
        cell_of(&mut self.view, needle, 1)
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    /// The selection's text, or `None`.
    pub fn selected(&mut self) -> Option<String> {
        dispatch(&mut self.view, "sel.get", json!({}))
            .ok()
            .map(|got| got["text"].as_str().unwrap().to_owned())
    }

    /// The selection, the cursor, and the view with its screen, its history
    /// and the focus of its panes.
    pub fn marked(&mut self) -> Value {
        json!({
            "selection": dispatch(&mut self.view, "sel.get", json!({})).ok(),
            "cursor": self.ok("view.cursor", json!({})),
            "view": state(&mut self.view),
        })
    }

    /// Lines 3 and 4 of [`TEXT`], as `V` and `j` select them.
    pub fn select_lines(&mut self) {
        self.ok("view.cursor", json!({ "line": 3 }));
        self.ok("sel.start", json!({ "mode": "line" }));
        self.ok("view.cursor", json!({ "line": 4 }));
        assert_eq!(
            self.selected().as_deref(),
            Some("gamma three\ndelta four\n")
        );
    }

    /// Characters of line 3 of [`TEXT`], as `v` selects them.
    pub fn select_characters(&mut self) {
        self.ok("view.cursor", json!({ "line": 3 }));
        self.ok("view.column", json!({ "enabled": true }));
        self.ok("sel.start", json!({ "mode": "char" }));
        self.ok("view.cursor", json!({ "line": 3, "col": 4 }));
        assert_eq!(self.selected().as_deref(), Some("gamm"));
    }

    /// `three` to `delta` of [`TEXT`], dragged.
    pub fn select_by_drag(&mut self) {
        let from = cell_of(&mut self.view, "three", 0);
        let to = cell_of(&mut self.view, "delta", 4);
        self.read(&press(from));
        self.read(&motion(to));
        self.read(&release(to));
        assert_eq!(self.selected().as_deref(), Some("three\ndelta"));
        self.pass(LATER);
    }

    /// The ways to a selection the story names.
    pub fn selections() -> [Selection; 3] {
        [
            ("V", Terminal::select_lines),
            ("v", Terminal::select_characters),
            ("a drag", Terminal::select_by_drag),
        ]
    }
}
