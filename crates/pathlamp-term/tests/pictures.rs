//! Whether the terminal shows pictures, and how large its cells are:
//! what is asked, and what the replies settle. The replies come as
//! bytes, through the decoder, as they do from a terminal.

use std::time::{Duration, Instant};

use pathlamp_term::input::{Decoder, Token};
use pathlamp_term::query::{Engine, Query, QueryState};
use pathlamp_term::{Caps, CapsReport, CellSize, Images, Overrides, Source, Sources, detect};
use proptest::prelude::*;

const TIMEOUT: Duration = Duration::from_millis(1000);

/// The queries that have nothing to do with pictures, without DA1.
const OTHERS: &str = "\x1b[>c\x1b[>0q\x1b[?u\x1b[?2026$p\x1b]11;?\x1b\\\x1b]10;?\x1b\\";
const DA1: &str = "\x1b[c";
const CELL_SIZE: &str = "\x1b[16t";

const DA1_REPLY: &str = "\x1b[?62;22c";
/// Cells 9 pixels wide and 20 high: the height comes first.
const SIZE_REPLY: &str = "\x1b[6;20;9t";
const CELL: CellSize = CellSize {
    width: 9,
    height: 20,
};

fn env(vars: &[(&str, &str)], overrides: &Overrides) -> CapsReport {
    let lookup = |name: &str| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.to_string())
    };
    detect(&lookup, overrides)
}

const XTERM: &[(&str, &str)] = &[("TERM", "xterm-256color")];

/// The graphics queries in `asked`: what is between `ESC _ G` and the
/// string terminator.
fn graphics_queries(asked: &str) -> Vec<&str> {
    asked
        .split("\x1b_G")
        .skip(1)
        .map(|rest| rest.split_once("\x1b\\").expect("ends in ST").0)
        .collect()
}

/// The value of `key` in a graphics query.
fn control<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    let data = query.split(';').next().unwrap();
    data.split(',')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)
}

/// `asked` without what it asks about pictures.
fn without_pictures(asked: &str) -> String {
    let mut rest = asked.replace(CELL_SIZE, "");
    for query in graphics_queries(asked) {
        rest = rest.replace(&format!("\x1b_G{query}\x1b\\"), "");
    }
    rest
}

/// An engine and the decoder that feeds it, at a time that moves only
/// when told to.
struct Terminal {
    engine: Engine,
    decoder: Decoder,
    now: Instant,
    /// Every query sent.
    asked: String,
    /// The keys the decoder made of what it was sent.
    keys: Vec<Token>,
}

impl Terminal {
    /// With the batch still to be sent.
    fn unasked(report: CapsReport) -> Terminal {
        Terminal {
            engine: Engine::new(report, Query::standard(), TIMEOUT),
            decoder: Decoder::default(),
            now: Instant::now(),
            asked: String::new(),
            keys: Vec::new(),
        }
    }

    /// With the batch sent.
    fn asked(vars: &[(&str, &str)], overrides: &Overrides) -> Terminal {
        let mut terminal = Terminal::unasked(env(vars, overrides));
        assert!(terminal.send().is_some());
        terminal
    }

    fn xterm() -> Terminal {
        Terminal::asked(XTERM, &Overrides::default())
    }

    /// An xterm that answered both, and DA1.
    fn with_pictures() -> Terminal {
        let mut terminal = Terminal::xterm();
        let ok = terminal.ok();
        terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]);
        assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
        terminal
    }

    /// What goes out before the next frame.
    fn send(&mut self) -> Option<String> {
        let bytes = self.engine.send(self.now)?;
        let text = String::from_utf8(bytes).unwrap();
        self.asked.push_str(&text);
        Some(text)
    }

    /// The id the graphics query was sent with; without a graphics
    /// query, some id.
    fn id(&self) -> String {
        graphics_queries(&self.asked)
            .first()
            .and_then(|query| control(query, "i"))
            .unwrap_or("31")
            .to_owned()
    }

    /// The answer of a terminal that shows pictures.
    fn ok(&self) -> String {
        format!("\x1b_Gi={};OK\x1b\\", self.id())
    }

    /// Takes `replies`; whether any changed the capabilities.
    fn reply(&mut self, replies: &[&str]) -> bool {
        self.bytes(replies.concat().as_bytes())
    }

    fn bytes(&mut self, bytes: &[u8]) -> bool {
        self.decoder.feed(bytes);
        let mut changed = false;
        for token in self.decoder.by_ref() {
            match token {
                Token::Reply(reply) => changed |= self.engine.answer(reply, self.now),
                Token::Ignored => {}
                other => self.keys.push(other),
            }
        }
        changed
    }

    fn wait(&mut self, time: Duration) {
        self.now += time;
    }

    fn report(&self) -> CapsReport {
        self.engine.report(self.now)
    }

    fn caps(&self) -> Caps {
        self.report().caps
    }

    fn sources(&self) -> Sources {
        self.report().sources
    }

    fn pictures(&self) -> (Images, Option<CellSize>) {
        let caps = self.caps();
        (caps.images, caps.cell_size)
    }
}

/// How many bytes `text`, which is Base64, stands for.
fn decoded_length(text: &str) -> usize {
    assert_eq!(text.len() % 4, 0, "{text:?}");
    text.len() / 4 * 3 - text.bytes().rev().take_while(|byte| *byte == b'=').count()
}

#[test]
fn the_batch_asks_about_pictures_and_the_cell_size_before_da1() {
    let terminal = Terminal::xterm();
    let asked = &terminal.asked;
    assert_eq!(graphics_queries(asked).len(), 1, "{asked:?}");
    assert_eq!(asked.matches(CELL_SIZE).count(), 1, "{asked:?}");
    assert!(asked.ends_with(DA1), "the fence is last: {asked:?}");
    assert_eq!(
        without_pictures(asked),
        [OTHERS, DA1].concat(),
        "and the rest as without pictures"
    );
}

/// A query a terminal must answer: `a=q` with an id, without which
/// there is no reply, not told to be quiet, and with the pixels it says
/// it has, without which the answer is an error.
#[test]
fn the_graphics_query_is_one_that_is_answered() {
    let terminal = Terminal::xterm();
    let queries = graphics_queries(&terminal.asked);
    let query = queries.first().expect("asked");
    assert_eq!(control(query, "a"), Some("q"), "{query:?}");
    let id: u32 = control(query, "i").expect("an id").parse().unwrap();
    assert_ne!(id, 0);
    assert!(matches!(control(query, "q"), None | Some("0")), "{query:?}");
    assert!(matches!(control(query, "t"), None | Some("d")), "{query:?}");
    let number =
        |key, default| control(query, key).map_or(default, |value| value.parse::<usize>().unwrap());
    let pixels = number("s", 0) * number("v", 0);
    assert!(pixels > 0, "{query:?}");
    let (_, data) = query.split_once(';').expect("pixels");
    assert_eq!(
        decoded_length(data),
        pixels * number("f", 32) / 8,
        "{query:?}"
    );
}

#[test]
fn nothing_is_known_of_pictures_until_the_terminal_has_answered() {
    let terminal = Terminal::xterm();
    assert_eq!(terminal.pictures(), (Images::None, None));
    let sources = terminal.sources();
    assert_eq!(
        (sources.images, sources.cell_size),
        (Source::Default, Source::Default)
    );
    // The control: the first reply settles something.
    let mut terminal = terminal;
    assert!(terminal.reply(&[SIZE_REPLY]));
}

/// No environment variable stands for a reply, not even one that names
/// kitty.
#[test]
fn the_environment_of_kitty_alone_shows_no_pictures() {
    let vars = &[("TERM", "xterm-kitty"), ("KITTY_WINDOW_ID", "1")];
    let mut terminal = Terminal::asked(vars, &Overrides::default());
    assert_eq!(terminal.pictures(), (Images::None, None));
    let ok = terminal.ok();
    terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
}

#[test]
fn both_replies_before_da1_in_either_order_show_pictures() {
    for size_first in [false, true] {
        let mut terminal = Terminal::xterm();
        let ok = terminal.ok();
        let changed = if size_first {
            terminal.reply(&[SIZE_REPLY, &ok, DA1_REPLY])
        } else {
            terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY])
        };
        assert!(changed, "size first: {size_first}");
        assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
        let sources = terminal.sources();
        assert_eq!(
            (sources.images, sources.cell_size),
            (Source::Query, Source::Query)
        );
    }
}

#[test]
fn an_answered_batch_is_over_and_a_batch_without_the_two_replies_is_too() {
    const COLOURS: &str = "\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\";
    let mut terminal = Terminal::with_pictures();
    assert_eq!(terminal.report().query.state, QueryState::Pending);
    terminal.reply(&[COLOURS]);
    assert_eq!(terminal.report().query.state, QueryState::Answered);
    // DA1 is the fence for them: nobody waits for them after it.
    let mut terminal = Terminal::xterm();
    terminal.reply(&[DA1_REPLY, COLOURS]);
    assert_eq!(terminal.report().query.state, QueryState::Answered);
    assert_eq!(terminal.engine.deadline(terminal.now), None);
}

/// The pictures are in it, so whoever draws them has to hear of it. Without
/// any nothing is drawn otherwise for it, and a change has all drawn anew.
#[test]
fn the_colour_of_the_text_is_a_change_where_there_are_pictures_and_only_there() {
    const TEXT: &str = "\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\";
    let mut terminal = Terminal::with_pictures();
    assert!(terminal.reply(&[TEXT]));
    assert!(!terminal.reply(&[TEXT]), "it was asked for once");
    let mut terminal = Terminal::xterm();
    assert!(!terminal.reply(&[TEXT]));
    let ok = terminal.ok();
    assert!(terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]));
    let told = terminal.report().query.foreground;
    assert!(told.is_some(), "known when the pictures are");
}

#[test]
fn one_reply_alone_shows_no_pictures() {
    let mut terminal = Terminal::xterm();
    let ok = terminal.ok();
    terminal.reply(&[&ok, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::None, None));
    assert_eq!(terminal.sources().images, Source::Default);

    // The cell size is known all the same.
    let mut terminal = Terminal::xterm();
    terminal.reply(&[SIZE_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::None, Some(CELL)));
    let sources = terminal.sources();
    assert_eq!(
        (sources.images, sources.cell_size),
        (Source::Default, Source::Query)
    );
}

#[test]
fn a_reply_after_da1_counts_for_nothing() {
    let mut terminal = Terminal::xterm();
    let ok = terminal.ok();
    terminal.reply(&[SIZE_REPLY, DA1_REPLY]);
    assert!(!terminal.reply(&[&ok]));
    assert_eq!(terminal.pictures(), (Images::None, Some(CELL)));

    let mut terminal = Terminal::xterm();
    terminal.reply(&[&ok, DA1_REPLY]);
    assert!(!terminal.reply(&[SIZE_REPLY]));
    assert_eq!(terminal.pictures(), (Images::None, None));
}

#[test]
fn a_reply_after_the_deadline_counts_for_nothing() {
    let mut terminal = Terminal::xterm();
    let ok = terminal.ok();
    terminal.reply(&[SIZE_REPLY]);
    terminal.wait(TIMEOUT);
    assert!(!terminal.reply(&[&ok, DA1_REPLY]));
    assert_eq!(terminal.pictures(), (Images::None, Some(CELL)));
}

#[test]
fn an_answer_that_is_not_ok_shows_no_pictures() {
    let id = Terminal::xterm().id();
    let other = id.parse::<u32>().unwrap() + 1;
    for body in [
        format!("i={id};EINVAL:unknown format"),
        format!("i={id};ENOTSUPPORTED:OK"),
        format!("i={id};"),
        format!("i={id}"),
        // To a question nobody asked.
        format!("i={other};OK"),
        ";OK".to_owned(),
        "OK".to_owned(),
        String::new(),
    ] {
        let mut terminal = Terminal::xterm();
        let reply = format!("\x1b_G{body}\x1b\\");
        terminal.reply(&[&reply, SIZE_REPLY, DA1_REPLY]);
        assert_eq!(terminal.pictures(), (Images::None, Some(CELL)), "{body:?}");
        assert_eq!(terminal.sources().images, Source::Default, "{body:?}");
        assert_eq!(terminal.keys, [], "{body:?}");
    }
}

#[test]
fn an_answer_to_another_id_does_not_stand_in_the_way_of_the_right_one() {
    let mut terminal = Terminal::xterm();
    let ok = terminal.ok();
    let other = terminal.id().parse::<u32>().unwrap() + 1;
    let wrong = format!("\x1b_Gi={other};ENOENT:no such picture\x1b\\");
    terminal.reply(&[&wrong, &ok, SIZE_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
}

#[test]
fn a_size_with_a_zero_or_that_cannot_be_read_is_no_size() {
    for size in [
        "\x1b[6;0;9t",
        "\x1b[6;20;0t",
        "\x1b[6;0;0t",
        "\x1b[6;;t",
        "\x1b[6;20t",
        "\x1b[6t",
        "\x1b[6;99999999;9t",
        // The size of the window in pixels, and of the screen in cells.
        "\x1b[4;480;720t",
        "\x1b[8;24;80t",
    ] {
        let mut terminal = Terminal::xterm();
        let ok = terminal.ok();
        terminal.reply(&[&ok, size, DA1_REPLY]);
        assert_eq!(terminal.pictures(), (Images::None, None), "{size:?}");
        let sources = terminal.sources();
        assert_eq!(
            (sources.images, sources.cell_size),
            (Source::Default, Source::Default),
            "{size:?}"
        );
        assert_eq!(terminal.keys, [], "{size:?}");
    }
    // The control: a size that is one.
    Terminal::with_pictures();
}

#[test]
fn an_override_beats_both_replies() {
    let none = Overrides {
        images: Some(Images::None),
        ..Overrides::default()
    };
    let mut terminal = Terminal::asked(XTERM, &none);
    let ok = terminal.ok();
    terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::None, Some(CELL)));
    assert_eq!(terminal.sources().images, Source::Override);

    let other = CellSize {
        width: 5,
        height: 7,
    };
    let size = Overrides {
        cell_size: Some(other),
        ..Overrides::default()
    };
    let mut terminal = Terminal::asked(XTERM, &size);
    let ok = terminal.ok();
    terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(other)));
    let sources = terminal.sources();
    assert_eq!(
        (sources.images, sources.cell_size),
        (Source::Query, Source::Override)
    );
}

#[test]
fn an_override_for_pictures_holds_without_a_reply() {
    let kitty = Overrides {
        images: Some(Images::Kitty),
        ..Overrides::default()
    };
    let mut terminal = Terminal::asked(XTERM, &kitty);
    terminal.reply(&["\x1b_Gi=31;EINVAL:no\x1b\\", DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::Kitty, None));
    assert_eq!(terminal.sources().images, Source::Override);
}

#[test]
fn a_reply_before_the_batch_is_sent_and_one_to_no_batch_count_for_nothing() {
    let replies = ["\x1b_Gi=31;OK\x1b\\", SIZE_REPLY, DA1_REPLY];
    let mut terminal = Terminal::unasked(env(XTERM, &Overrides::default()));
    assert!(!terminal.reply(&replies));
    assert_eq!(terminal.pictures(), (Images::None, None));

    // `--no-query`.
    let mut terminal = Terminal::unasked(env(XTERM, &Overrides::default()));
    terminal.engine = Engine::skipped(env(XTERM, &Overrides::default()));
    assert_eq!(terminal.send(), None);
    assert!(!terminal.reply(&replies));
    assert_eq!(terminal.pictures(), (Images::None, None));
}

/// tmux and GNU screen take a graphics sequence for a title. `TERM`
/// tells of them where `TMUX` does not: over ssh from within tmux.
#[test]
fn tmux_and_screen_are_asked_everything_but_what_concerns_pictures() {
    const TMUX: (&str, &str) = ("TMUX", "/nonexistent/tmux-1000/default,1,0");
    let cases: &[&[(&str, &str)]] = &[
        &[("TERM", "xterm-256color"), TMUX],
        &[("TERM", "xterm-kitty"), TMUX],
        &[("TERM", "tmux-256color"), TMUX],
        &[("TERM", "tmux")],
        &[("TERM", "tmux-256color")],
        &[("TERM", "tmux-direct")],
        &[("TERM", "screen")],
        &[("TERM", "screen-256color")],
        &[("TERM", "screen.xterm-256color")],
        // GNU screen with another TERM set in it.
        &[("TERM", "xterm-256color"), ("STY", "4711.pts-1.host")],
        // zellij in tmux, or tmux in zellij: tmux may be the outer one.
        &[("TERM", "xterm-256color"), TMUX, ("ZELLIJ", "0")],
        &[("TERM", "screen-256color"), ("ZELLIJ", "0")],
    ];
    for vars in cases {
        let mut terminal = Terminal::asked(vars, &Overrides::default());
        assert_eq!(terminal.asked, [OTHERS, DA1].concat(), "{vars:?}");
        // Replies come to what nobody asked, and a resize asks nothing.
        terminal.reply(&["\x1b_Gi=31;OK\x1b\\", SIZE_REPLY, DA1_REPLY]);
        assert_eq!(terminal.pictures(), (Images::None, None), "{vars:?}");
        terminal.engine.resized();
        assert_eq!(terminal.send(), None, "{vars:?}");
    }
    // The control: zellij alone, and an empty variable, which is unset.
    let asked: &[&[(&str, &str)]] = &[
        &[("TERM", "xterm-256color"), ("ZELLIJ", "0")],
        &[("TERM", "xterm-256color"), ("TMUX", "")],
    ];
    for vars in asked {
        let terminal = Terminal::asked(vars, &Overrides::default());
        assert_eq!(graphics_queries(&terminal.asked).len(), 1, "{vars:?}");
        assert_eq!(terminal.asked.matches(CELL_SIZE).count(), 1, "{vars:?}");
    }
}

/// Sends `bytes` in reads that end at `cuts`.
fn in_reads(terminal: &mut Terminal, bytes: &[u8], cuts: &[prop::sample::Index]) {
    let mut ends: Vec<usize> = cuts.iter().map(|cut| cut.index(bytes.len() + 1)).collect();
    ends.push(bytes.len());
    ends.sort_unstable();
    let mut start = 0;
    for end in ends {
        terminal.bytes(&bytes[start..end]);
        start = end;
    }
}

/// What looks like one of the two replies and is none, or is one by
/// chance: a graphics sequence with any bytes in it, and a report ending
/// in `t` with any parameters.
fn malformed() -> impl Strategy<Value = Vec<u8>> {
    let not_escape = any::<u8>().prop_filter("ends the string", |byte| *byte != 0x1b);
    prop_oneof![
        prop::collection::vec(not_escape, 0..40).prop_map(|body| [
            &b"\x1b_G"[..],
            &body,
            b"\x1b\\"
        ]
        .concat()),
        "i=[0-9]{0,12}(,[a-zA-Z]=?[0-9]{0,3}){0,3};?(OK|ok|E[A-Z]{0,8})?:?[ -~]{0,20}"
            .prop_map(|body| format!("\x1b_G{body}\x1b\\").into_bytes()),
        "[<=>?]?[0-9;:]{0,30}[ !$]{0,2}".prop_map(|body| format!("\x1b[{body}t").into_bytes()),
        "6;[0-9]{0,8}(;[0-9]{0,8}){0,3}".prop_map(|body| format!("\x1b[{body}t").into_bytes()),
    ]
}

proptest! {
    /// Whole or in pieces, in either order, the two replies are read as
    /// what they are, whatever the size, and never as keys.
    #[test]
    fn the_two_replies_in_pieces_are_read_whole_and_are_never_keys(
        width in prop_oneof![1 => Just(0u16), 9 => any::<u16>()],
        height in prop_oneof![1 => Just(0u16), 9 => any::<u16>()],
        size_first in any::<bool>(),
        cuts in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
    ) {
        let mut terminal = Terminal::xterm();
        let ok = terminal.ok();
        let size = format!("\x1b[6;{height};{width}t");
        let replies = if size_first {
            [&size, &ok, DA1_REPLY].concat()
        } else {
            [&ok, &size, DA1_REPLY].concat()
        };
        in_reads(&mut terminal, replies.as_bytes(), &cuts);
        prop_assert_eq!(&terminal.keys, &[]);
        let expected = if width == 0 || height == 0 {
            (Images::None, None)
        } else {
            (Images::Kitty, Some(CellSize { width, height }))
        };
        prop_assert_eq!(terminal.pictures(), expected);
    }

    /// Whatever stands where a reply should, in pieces or not, is never
    /// a key; a key typed after it is one, and a size with a zero is
    /// none.
    #[test]
    fn a_malformed_reply_is_never_a_key(
        sent in prop::collection::vec(malformed(), 1..4),
        cuts in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
    ) {
        let mut terminal = Terminal::xterm();
        in_reads(&mut terminal, &sent.concat(), &cuts);
        prop_assert_eq!(&terminal.keys, &[]);
        let (images, size) = terminal.pictures();
        prop_assert!(size.is_none_or(|size| size.width > 0 && size.height > 0));
        prop_assert!(images == Images::None || size.is_some());
        terminal.bytes(b"q");
        prop_assert_eq!(terminal.keys.len(), 1, "{:?}", terminal.keys);
    }
}

#[test]
fn a_reply_broken_off_by_the_next_one_is_no_key_and_the_next_one_counts() {
    let mut terminal = Terminal::xterm();
    let ok = terminal.ok();
    let broken = ok.strip_suffix("\x1b\\").unwrap();
    terminal.reply(&[broken, SIZE_REPLY, "\x1b[6;20", &ok, DA1_REPLY]);
    assert_eq!(terminal.keys, []);
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
}

/// Cells after the font has grown: 12 pixels wide and 26 high.
const LARGER_REPLY: &str = "\x1b[6;26;12t";
const LARGER: CellSize = CellSize {
    width: 12,
    height: 26,
};

#[test]
fn after_a_resize_the_cell_size_alone_is_asked_for_again_and_the_reply_counts() {
    let mut terminal = Terminal::with_pictures();
    assert_eq!(terminal.send(), None, "nothing more is asked by itself");
    // Long after the batch is over.
    terminal.wait(100 * TIMEOUT);
    terminal.engine.resized();
    assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
    assert_eq!(terminal.send(), None, "once for a resize");
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));

    assert!(terminal.reply(&[LARGER_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(LARGER)));
    let sources = terminal.sources();
    assert_eq!(
        (sources.images, sources.cell_size),
        (Source::Query, Source::Query)
    );
    // And after the next one.
    terminal.wait(100 * TIMEOUT);
    terminal.engine.resized();
    assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
    assert!(terminal.reply(&[SIZE_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
}

#[test]
fn without_an_answer_after_a_resize_the_cell_size_stays() {
    // Nothing, a size that is none, and what is no size at all.
    for reply in ["", "\x1b[6;0;12t", "\x1b[6;26;0t", "\x1b[6;26t"] {
        let mut terminal = Terminal::with_pictures();
        terminal.engine.resized();
        assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
        assert!(!terminal.reply(&[reply]), "{reply:?}");
        terminal.wait(100 * TIMEOUT);
        assert_eq!(
            terminal.pictures(),
            (Images::Kitty, Some(CELL)),
            "{reply:?}"
        );
    }
}

#[test]
fn two_resizes_before_a_frame_ask_once() {
    let mut terminal = Terminal::with_pictures();
    terminal.engine.resized();
    terminal.engine.resized();
    assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
    assert_eq!(terminal.send(), None);
}

#[test]
fn of_two_resizes_before_a_reply_the_last_reply_counts() {
    let mut terminal = Terminal::with_pictures();
    for _ in 0..2 {
        terminal.engine.resized();
        assert_eq!(terminal.send().as_deref(), Some(CELL_SIZE));
    }
    terminal.reply(&["\x1b[6;30;14t"]);
    assert!(terminal.reply(&[LARGER_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(LARGER)));
    // Both have come: a third was not asked for.
    assert!(!terminal.reply(&[SIZE_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(LARGER)));
}

#[test]
fn a_cell_size_nobody_asked_for_is_dropped() {
    let mut terminal = Terminal::with_pictures();
    assert!(!terminal.reply(&[LARGER_REPLY]));
    // Not asked yet: the question goes out before the next frame.
    terminal.engine.resized();
    assert!(!terminal.reply(&[LARGER_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
    // The control: asked for, it counts, and once.
    assert!(terminal.send().is_some());
    assert!(terminal.reply(&[LARGER_REPLY]));
    assert!(!terminal.reply(&[SIZE_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(LARGER)));
}

#[test]
fn a_resize_asks_nothing_where_no_reply_showed_pictures() {
    let ok = Terminal::xterm().ok();
    for replies in [
        &[DA1_REPLY][..],
        &[&ok, DA1_REPLY],
        &[SIZE_REPLY, DA1_REPLY],
    ] {
        let mut terminal = Terminal::xterm();
        terminal.reply(replies);
        terminal.engine.resized();
        assert_eq!(terminal.send(), None, "{replies:?}");
    }
    // Pictures by an override are not pictures by a query.
    let kitty = Overrides {
        images: Some(Images::Kitty),
        ..Overrides::default()
    };
    let mut terminal = Terminal::asked(XTERM, &kitty);
    terminal.reply(&[&ok, SIZE_REPLY, DA1_REPLY]);
    terminal.engine.resized();
    assert_eq!(terminal.send(), None);

    let mut skipped = Terminal::xterm();
    skipped.engine = Engine::skipped(env(XTERM, &Overrides::default()));
    skipped.engine.resized();
    assert_eq!(skipped.send(), None, "--no-query");
    // The control.
    let mut terminal = Terminal::with_pictures();
    terminal.engine.resized();
    assert!(terminal.send().is_some());
}

#[test]
fn a_resize_before_the_batch_is_sent_changes_nothing_about_it() {
    let mut terminal = Terminal::unasked(env(XTERM, &Overrides::default()));
    terminal.engine.resized();
    let batch = terminal.send().unwrap();
    assert_eq!(batch, Terminal::xterm().asked);
    assert_eq!(batch.matches(CELL_SIZE).count(), 1, "{batch:?}");
    assert_eq!(terminal.send(), None);
}

#[test]
fn a_cell_size_by_override_stays_after_a_resize() {
    let size = Overrides {
        cell_size: Some(CELL),
        ..Overrides::default()
    };
    let mut terminal = Terminal::asked(XTERM, &size);
    let ok = terminal.ok();
    terminal.reply(&[&ok, LARGER_REPLY, DA1_REPLY]);
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
    terminal.engine.resized();
    terminal.send();
    assert!(!terminal.reply(&[LARGER_REPLY]));
    assert_eq!(terminal.pictures(), (Images::Kitty, Some(CELL)));
    assert_eq!(terminal.sources().cell_size, Source::Override);
}
