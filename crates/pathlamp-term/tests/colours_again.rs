//! The terminal's colours are asked for again when it is taken over again
//! (after `fg`), where it shows pictures: they are drawn in the colour of the
//! text, and the theme goes by the background. A resize asks for the size of a
//! cell alone.

use std::time::{Duration, Instant};

use pathlamp_term::input::{Decoder, Token};
use pathlamp_term::query::{Engine, Query, Rgb};
use pathlamp_term::{Background, CapsReport, CellSize, Overrides, Source, detect};

const TIMEOUT: Duration = Duration::from_millis(1000);

const CELL_SIZE: &str = "\x1b[16t";
const TEXT: &str = "\x1b]10;?\x1b\\";
const BACKGROUND: &str = "\x1b]11;?\x1b\\";

const PICTURES: &str = "\x1b_Gi=31;OK\x1b\\\x1b[6;20;9t\x1b[?62;22c";
const SIZE_REPLY: &str = "\x1b[6;20;9t";
const LARGER_REPLY: &str = "\x1b[6;26;12t";

const DARK: &str = "\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\";
const LIGHT: &str = "\x1b]11;rgb:efef/f1f1/f5f5\x1b\\";
const WHITISH: &str = "\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\";
const BLACKISH: &str = "\x1b]10;rgb:4c4c/4f4f/6969\x1b\\";

fn rgb(r: u8, g: u8, b: u8) -> Option<Rgb> {
    Some(Rgb { r, g, b })
}

/// An engine, the decoder that feeds it, and a time that is moved.
struct Terminal {
    engine: Engine,
    decoder: Decoder,
    now: Instant,
}

impl Terminal {
    /// One with the environment `vars`, whose batch was answered by `replies`.
    fn answered(
        vars: &[(&str, &str)],
        overrides: &Overrides,
        timeout: Duration,
        replies: &str,
    ) -> Terminal {
        let of = |name: &str| {
            let found = vars.iter().find(|(var, _)| *var == name);
            found.map(|(_, value)| (*value).to_owned())
        };
        let mut terminal = Terminal {
            engine: Engine::new(detect(&of, overrides), Query::standard(), timeout),
            decoder: Decoder::default(),
            now: Instant::now(),
        };
        assert!(terminal.send().is_some());
        terminal.reply(replies);
        terminal
    }

    /// One with pictures that told both colours, long ago.
    fn new() -> Terminal {
        Terminal::with_timeout(TIMEOUT)
    }

    fn with_timeout(timeout: Duration) -> Terminal {
        let replies = [DARK, WHITISH, PICTURES].concat();
        let vars = [("TERM", "xterm-256color")];
        let mut terminal = Terminal::answered(&vars, &Overrides::default(), timeout, &replies);
        assert_eq!(terminal.engine.owed_until(terminal.now), None);
        terminal.wait(100 * timeout);
        terminal
    }

    fn send(&mut self) -> Option<String> {
        let bytes = self.engine.send(self.now)?;
        Some(String::from_utf8(bytes).unwrap())
    }

    /// Takes `replies`, none of which may be a key; whether any was a change.
    #[track_caller]
    fn reply(&mut self, replies: &str) -> bool {
        self.decoder.feed(replies.as_bytes());
        let mut changed = false;
        for token in self.decoder.by_ref() {
            match token {
                Token::Reply(reply) => changed |= self.engine.answer(reply, self.now),
                other => panic!("typed: {other:?}"),
            }
        }
        changed
    }

    fn wait(&mut self, time: Duration) {
        self.now += time;
    }

    /// Taken over again, and asked.
    #[track_caller]
    fn resume(&mut self) {
        self.engine.resumed();
        let asked = self.send();
        assert_eq!(asked, Some([CELL_SIZE, TEXT, BACKGROUND].concat()));
    }

    fn report(&self) -> CapsReport {
        self.engine.report(self.now)
    }

    fn colours(&self) -> (Option<Rgb>, Background) {
        let report = self.report();
        (report.query.foreground, report.caps.background)
    }
}

const OLD: (Option<Rgb>, Background) = (
    Some(Rgb {
        r: 0xcd,
        g: 0xd6,
        b: 0xf4,
    }),
    Background::Dark,
);

#[test]
fn after_fg_the_colours_are_asked_for_in_one_write_and_after_a_resize_not() {
    let mut terminal = Terminal::new();
    terminal.resume();
    assert_eq!(terminal.send(), None, "once");
    terminal.engine.resized();
    assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
    // Both before one frame.
    terminal.engine.resumed();
    terminal.engine.resized();
    let asked = terminal.send();
    assert_eq!(asked, Some([CELL_SIZE, TEXT, BACKGROUND].concat()));
}

#[test]
fn an_answer_is_a_change_only_if_the_colour_is_another() {
    let mut terminal = Terminal::new();
    terminal.resume();
    let same = [SIZE_REPLY, WHITISH, DARK].concat();
    assert!(!terminal.reply(&same), "nothing has changed");
    assert_eq!(terminal.colours(), OLD);
    assert_eq!(terminal.engine.owed_until(terminal.now), None);
    terminal.resume();
    assert!(!terminal.reply(SIZE_REPLY));
    assert!(terminal.reply(BLACKISH), "the ink");
    assert!(terminal.reply(LIGHT), "the background");
    let blackish = rgb(0x4c, 0x4f, 0x69);
    assert_eq!(terminal.colours(), (blackish, Background::Light));
    assert_eq!(
        terminal.report().query.background,
        rgb(0xef, 0xf1, 0xf5),
        "as it was told last"
    );
}

/// The reader's own choice of the background, and one that the terminal never
/// told, are not asked about.
#[test]
fn a_background_that_was_not_learnt_by_asking_is_not_asked_for_again() {
    let light = Overrides {
        background: Some(Background::Light),
        ..Overrides::default()
    };
    let silent = [WHITISH, PICTURES].concat();
    let told = [DARK, WHITISH, PICTURES].concat();
    for (overrides, replies, other) in [(light, told, DARK), (Overrides::default(), silent, LIGHT)]
    {
        let vars = [("TERM", "xterm-256color")];
        let mut terminal = Terminal::answered(&vars, &overrides, TIMEOUT, &replies);
        // Until then the first answer may still come.
        terminal.wait(TIMEOUT);
        let before = terminal.report();
        assert_ne!(before.sources.background, Source::Query);
        terminal.engine.resumed();
        assert_eq!(terminal.send(), Some([CELL_SIZE, TEXT].concat()));
        assert!(!terminal.reply(other), "nobody asked");
        assert_eq!(terminal.report().caps, before.caps);
    }
}

#[test]
fn a_cell_size_by_override_leaves_the_colours_to_be_asked_for() {
    let overrides = Overrides {
        cell_size: Some(CellSize {
            width: 5,
            height: 7,
        }),
        ..Overrides::default()
    };
    let replies = [DARK, WHITISH, PICTURES].concat();
    let vars = [("TERM", "xterm-256color")];
    let mut terminal = Terminal::answered(&vars, &overrides, TIMEOUT, &replies);
    terminal.engine.resumed();
    assert_eq!(terminal.send(), Some([TEXT, BACKGROUND].concat()));
    assert!(terminal.reply(BLACKISH));
}

#[test]
fn a_terminal_without_pictures_is_asked_nothing_after_fg() {
    let replies = [DARK, WHITISH, "\x1b[?62;22c"].concat();
    let vars = [("TERM", "xterm-256color")];
    let mut terminal = Terminal::answered(&vars, &Overrides::default(), TIMEOUT, &replies);
    terminal.engine.resumed();
    assert_eq!(terminal.send(), None);
}

#[test]
fn a_terminal_that_tells_the_cell_size_only_keeps_its_colours_and_is_asked_after_a_resize() {
    let mut terminal = Terminal::new();
    terminal.resume();
    assert!(terminal.reply(LARGER_REPLY));
    assert_eq!(terminal.colours(), OLD);
    for wait in [Duration::ZERO, 2 * TIMEOUT] {
        terminal.wait(wait);
        terminal.engine.resized();
        assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
        terminal.reply(SIZE_REPLY);
        assert_eq!(terminal.colours(), OLD);
    }
    terminal.resume();
    assert!(terminal.reply(BLACKISH), "the next time it does");
}

/// One that is late, or comes again, changes nothing; [`Terminal::reply`] sees
/// that it is no key.
#[test]
fn an_answer_that_is_late_or_comes_again_counts_for_nothing() {
    let mut terminal = Terminal::new();
    terminal.resume();
    terminal.reply(&[SIZE_REPLY, WHITISH, DARK].concat());
    assert!(!terminal.reply(&[BLACKISH, LIGHT].concat()), "again");
    terminal.resume();
    terminal.wait(TIMEOUT);
    assert!(!terminal.reply(&[BLACKISH, LIGHT].concat()), "late");
    assert_eq!(terminal.colours(), OLD);
}

/// The first two answers are to the question before.
#[test]
fn of_two_questions_the_answers_to_the_last_count() {
    let mut terminal = Terminal::new();
    terminal.resume();
    terminal.resume();
    terminal.reply(&[BLACKISH, LIGHT].concat());
    terminal.reply(&[WHITISH, DARK].concat());
    assert_eq!(terminal.colours(), OLD);
    assert!(!terminal.reply(BLACKISH), "two were asked");
}

/// Through a multiplexer the colours come from further away than the size of
/// a cell. They are waited for before the terminal is given back, and a part
/// of one is no key meanwhile; but no longer than a second, also where the
/// time for answers is longer: a terminal may never tell them.
#[test]
fn the_colours_are_waited_for_after_the_cell_size_but_not_for_long() {
    for (timeout, wait) in [(TIMEOUT / 2, TIMEOUT / 2), (60 * TIMEOUT, TIMEOUT)] {
        let mut terminal = Terminal::with_timeout(timeout);
        terminal.resume();
        terminal.reply(SIZE_REPLY);
        let until = Some(terminal.now + wait);
        assert_eq!(terminal.engine.owed_until(terminal.now), until);
        assert_eq!(terminal.engine.deadline(terminal.now), until);
        terminal.reply(WHITISH);
        assert_eq!(terminal.engine.owed_until(terminal.now), until);
        terminal.wait(wait);
        assert_eq!(terminal.engine.owed_until(terminal.now), None);
        assert_eq!(terminal.engine.deadline(terminal.now), None);
    }
    // Late, but within the time for answers.
    let mut terminal = Terminal::with_timeout(60 * TIMEOUT);
    terminal.resume();
    terminal.wait(5 * TIMEOUT);
    assert!(terminal.reply(BLACKISH));
}
