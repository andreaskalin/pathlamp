//! How pictures are sent: a piece a turn, so that the loop goes on, and
//! what a frame does to a picture that is half sent.

use std::time::Duration;

use pathlamp_term::pictures::{Next, Placement};
use pathlamp_theme::{Color, Style};

use crate::bench::{Bench, actions, graphics, part, picture, text, whole};

/// The most a turn writes, and the time after which it begins no other
/// chunk.
const TURN_BYTES: usize = 64 * 1024;
const TURN_TIME: Duration = Duration::from_millis(8);

/// A chunk with its keys, at most.
const CHUNK: u32 = 4096 + 100;

/// How long after a new picture a cell is written again.
const REPAINT: Duration = Duration::from_millis(100);

/// How long no frame may cut off a picture, or have to, before the next
/// one is begun.
const PAUSE: Duration = Duration::from_millis(100);

const MB: usize = 1024 * 1024;

// A turn.

#[test]
fn a_turn_writes_at_most_64_kb_and_nearly_that_when_the_terminal_is_fast() {
    let mut bench = Bench::new();
    let photo = picture(40, 20, MB);
    bench.show(&[whole(&photo, 0, 0)]);
    let mut turns = 0;
    loop {
        let (bytes, next) = bench.send();
        assert!(bytes.len() <= TURN_BYTES, "{} bytes", bytes.len());
        turns += 1;
        if next != Next::Now {
            break;
        }
        assert!(bytes.len() > TURN_BYTES * 9 / 10, "{} bytes", bytes.len());
        assert_eq!(bench.terminal.shown(), []);
    }
    assert!((22..=25).contains(&turns), "{turns} turns for 1.4 MB");
    bench.shows(&[whole(&photo, 0, 0)]);
    assert_eq!(bench.terminal.transfers(), 1);
}

#[test]
fn a_turn_begins_no_chunk_after_8_ms() {
    let photo = picture(40, 20, MB);
    // From 50 kB/s, where a chunk takes ten times as long, to 5 MB/s,
    // where 64 kB take a little longer.
    for per_byte in [20_000, 2000, 1000, 200] {
        let mut bench = Bench::new();
        bench.per_byte = Duration::from_nanos(per_byte);
        bench.show(&[whole(&photo, 0, 0)]);
        for _ in 0..5 {
            let start = bench.now.get();
            let (bytes, next) = bench.send();
            assert!(!bytes.is_empty(), "nothing is sent");
            assert_eq!(next, Next::Now);
            let took = bench.now.get() - start;
            let longest = TURN_TIME + bench.per_byte * CHUNK;
            assert!(took <= longest, "{took:?} at {per_byte} ns a byte");
        }
    }
}

/// The loop of a viewer: a turn of sending, then a frame if a key came.
#[test]
fn a_key_is_answered_in_the_next_frame_while_3_mb_are_sent_to_a_slow_terminal() {
    let photo = picture(40, 20, 3 * MB);
    let shown = [whole(&photo, 0, 2)];
    let mut bench = Bench::new();
    // 1 MB/s: more than four seconds.
    bench.per_byte = Duration::from_micros(1);
    let start = bench.now.get();
    bench.show(&shown);
    let mut answered = 0;
    loop {
        // The key comes as the turn begins, the worst moment.
        let pressed = bench.now.get();
        let (_, next) = bench.send();
        if next != Next::Now {
            break;
        }
        answered += 1;
        let answer = format!("key {answered}");
        bench.frame(|frame| {
            frame.pictures(&shown)?;
            text(frame, &answer)
        });
        assert_eq!(bench.terminal.row(0), answer);
        let took = bench.now.get() - pressed;
        assert!(took <= Duration::from_millis(15), "{took:?}");
    }
    assert!(answered > 300, "{answered} keys");
    assert!(bench.now.get() - start > Duration::from_secs(4));
    bench.shows(&shown);
    assert_eq!(bench.terminal.transfers(), 1, "the text ended a transfer");
}

#[test]
fn a_picture_is_placed_as_soon_as_it_is_whole_whatever_waits_after_it() {
    let mut bench = Bench::new();
    let (formula, photo) = (picture(10, 5, 900), picture(40, 20, MB));
    let shown = [whole(&formula, 0, 0), whole(&photo, 30, 0)];
    bench.show(&shown);
    let (bytes, next) = bench.send();
    assert_eq!(next, Next::Now);
    assert_eq!(actions(&bytes), "tpt", "{:?}", graphics(&bytes));
    bench.shows(&shown[..1]);
    bench.send_all();
    bench.shows(&shown);
}

/// Only base64 of a picture is written.
#[test]
fn nothing_in_a_picture_reaches_the_terminal_as_a_sequence() {
    let mut bench = Bench::new();
    let hostile = b"\x1b\\\x1b[2J\x1b]0;pwned\x07\x1b_Ga=d\x1b\\";
    let png = crate::png::with_data(100, 40, hostile);
    let photo = pathlamp_term::pictures::Picture::new(png, 100, 40);
    bench.frame(|frame| {
        text(frame, "text")?;
        frame.pictures(&[whole(&photo, 0, 2)])
    });
    let (bytes, _) = bench.send();
    bench.shows(&[whole(&photo, 0, 2)]);
    assert!(!bytes.contains("pwned") && !bytes.contains("\x1b[2J"));
    assert_eq!(bench.terminal.cells().len(), 4);
}

// A frame while a picture is half sent.

/// A formula on the screen and a photo half sent; the two placements.
fn half_sent(bench: &mut Bench) -> [Placement; 2] {
    let (formula, photo) = (picture(10, 5, 900), picture(40, 12, MB));
    let shown = [whole(&formula, 0, 0), whole(&photo, 30, 10)];
    bench.show_and_send(&shown[..1]);
    bench.show(&shown);
    assert_eq!(bench.send().1, Next::Now);
    assert_eq!(bench.send().1, Next::Now);
    assert!(bench.terminal.is_in_a_transfer());
    shown
}

fn up(placement: &Placement, rows: u16) -> Placement {
    Placement {
        y: placement.y - rows,
        ..placement.clone()
    }
}

#[test]
fn a_scroll_while_a_picture_is_half_sent_moves_the_others_in_that_frame() {
    let mut bench = Bench::new();
    let [formula, photo] = half_sent(&mut bench);
    // One row: the formula has lost its first, and the photo is higher.
    let shown = [
        part(&formula.picture, (0, 0), (0, 1), (10, 4)),
        up(&photo, 1),
    ];
    let frame = bench.show(&shown);
    assert_eq!(actions(&frame), "dp", "{:?}", graphics(&frame));
    bench.shows(&shown[..1]);
    // The picture comes afterwards, from its start, where it is now, but
    // not at once: the next frame may well cut it off again.
    let due = bench.now.get() + PAUSE;
    assert_eq!(bench.send(), (String::new(), Next::At(due)));
    bench.pass(PAUSE - Duration::from_millis(1));
    assert_eq!(bench.send(), (String::new(), Next::At(due)));
    bench.pass(Duration::from_millis(1));
    let (bytes, _) = bench.send();
    assert!(actions(&bytes).starts_with('t'), "{:?}", graphics(&bytes));
    bench.send_all();
    bench.shows(&shown);
}

#[test]
fn a_picture_that_moves_while_it_is_half_sent_is_not_begun_again() {
    let mut bench = Bench::new();
    let [formula, photo] = half_sent(&mut bench);
    let shown = [formula, up(&photo, 3)];
    let begun = bench.terminal.transfers();
    let frame = bench.show(&shown);
    assert_eq!(graphics(&frame), [] as [&str; 0]);
    bench.send_all();
    bench.shows(&shown);
    assert_eq!(bench.terminal.transfers(), begun);
}

/// Thirty frames a second for `time`, on a line of 1 MB/s, each showing
/// what `shown` gives for its number, and a loop that sleeps when nothing
/// is to be sent; how often it was told to go on at once.
fn scroll(bench: &mut Bench, time: Duration, shown: impl Fn(u16) -> Vec<Placement>) -> usize {
    bench.per_byte = Duration::from_micros(1);
    let end = bench.now.get() + time;
    let mut turns = 0;
    for n in 0.. {
        let next_frame = bench.now.get() + Duration::from_millis(33);
        if next_frame > end {
            break;
        }
        bench.show(&shown(n));
        while bench.now.get() < next_frame {
            match bench.send().1 {
                Next::Now => turns += 1,
                Next::At(due) => {
                    assert!(due > bench.now.get(), "no time to sleep");
                    bench.now.set(due.min(next_frame));
                }
                Next::Idle => bench.now.set(next_frame),
            }
        }
    }
    bench.per_byte = Duration::ZERO;
    turns
}

/// A reader who holds a key: the large picture would be begun and thrown
/// away in every frame, and fill the line.
#[test]
fn a_picture_that_waits_while_another_moves_is_not_begun_again_and_again() {
    let mut bench = Bench::new();
    let (small, large) = (picture(10, 5, 900), picture(40, 12, MB));
    let shown = |n: u16| vec![whole(&small, 0, n % 10), whole(&large, 30, 10)];
    let turns = scroll(&mut bench, Duration::from_secs(10), shown);
    let begun = bench.terminal.transfers();
    assert!(begun <= 4, "{begun} transfers were begun");
    // It sleeps while it waits.
    assert!(turns <= 20, "{turns} turns at once");
    assert!(!bench.terminal.has(large.png()));
    // The moving ends, and the picture comes.
    let last = shown(0);
    bench.show(&last);
    bench.send_all();
    bench.shows(&last);
}

/// Nothing has to be placed or deleted for it before it is whole.
#[test]
fn a_picture_that_is_alone_is_sent_once_however_it_moves_meanwhile() {
    let mut bench = Bench::new();
    let large = picture(40, 12, MB);
    let shown = |n: u16| vec![whole(&large, 30, n % 10)];
    scroll(&mut bench, Duration::from_secs(2), shown);
    assert!(bench.terminal.has(large.png()), "not whole after 2 s");
    assert_eq!(bench.terminal.transfers(), 1);
}

#[test]
fn a_picture_that_goes_while_it_is_half_sent_is_not_shown() {
    let mut bench = Bench::new();
    let [formula, photo] = half_sent(&mut bench);
    bench.show(std::slice::from_ref(&formula));
    bench.send_all();
    bench.shows(std::slice::from_ref(&formula));
    let shown = [formula, photo];
    bench.show(&shown);
    bench.send_all();
    bench.shows(&shown);
}

#[test]
fn a_clear_while_a_picture_is_half_sent_sends_everything_again() {
    let mut bench = Bench::new();
    let shown = half_sent(&mut bench);
    bench.show_anew(&shown);
    assert_eq!(bench.terminal.shown(), []);
    bench.send_all();
    bench.shows(&shown);
}

// The cell that is written again.

/// A frame with `paint` and a new picture, which is sent; when the cell
/// is due.
#[track_caller]
fn new_picture(
    bench: &mut Bench,
    paint: impl FnOnce(&mut pathlamp_term::frame::Frame<'_>) -> std::io::Result<()>,
) -> std::time::Instant {
    let formula = picture(10, 5, 900);
    bench.frame(|frame| {
        paint(frame)?;
        frame.pictures(&[whole(&formula, 0, 5)])
    });
    let (_, next) = bench.send();
    let due = bench.now.get() + REPAINT;
    assert_eq!(next, Next::At(due));
    due
}

/// Nothing is written before `due`, and then a cell with what it shows
/// already ([`Bench::send`] checks that), once.
#[track_caller]
fn is_written_again(bench: &mut Bench, due: std::time::Instant) {
    bench.pass(REPAINT - Duration::from_millis(1));
    assert_eq!(bench.send(), (String::new(), Next::At(due)));
    bench.pass(Duration::from_millis(1));
    let printed = bench.terminal.printed();
    assert_eq!(bench.send().1, Next::Idle);
    assert!(bench.terminal.printed() > printed, "no cell is written");
    bench.pass(REPAINT);
    assert_eq!(bench.send(), (String::new(), Next::Idle));
}

#[test]
fn a_cell_is_written_again_100_ms_after_a_new_picture() {
    let mut bench = Bench::new();
    let due = new_picture(&mut bench, |frame| text(frame, "a title"));
    is_written_again(&mut bench, due);
}

#[test]
fn a_cell_written_again_keeps_its_style_its_link_and_its_width() {
    let style = Style {
        fg: Some(Color::Red),
        bold: true,
        ..Style::default()
    };
    for title in ["linked", "漢字", "e\u{301}t"] {
        let mut bench = Bench::new();
        bench.caps.osc8 = true;
        let due = new_picture(&mut bench, |frame| {
            frame.put_link(3, 1, title, &style, "https://example.org/")
        });
        let glyph = &bench.terminal.cells()[&(3, 1)];
        assert_eq!(glyph.link, "https://example.org/", "the test is of no use");
        is_written_again(&mut bench, due);
    }
}

#[test]
fn a_cell_written_again_shows_what_the_last_frame_put_there() {
    let mut bench = Bench::new();
    let shown = [whole(&picture(10, 5, 900), 0, 5)];
    bench.frame(|frame| {
        text(frame, "old")?;
        frame.pictures(&shown)
    });
    bench.send();
    // The text changes before the time has come, after the list is given.
    bench.pass(REPAINT / 2);
    bench.frame(|frame| {
        frame.pictures(&shown)?;
        text(frame, "new")
    });
    bench.pass(REPAINT);
    bench.send_all();
    assert_eq!(bench.terminal.row(0), "new");
    bench.shows(&shown);
}

// How much the terminal keeps.

#[test]
fn pictures_not_shown_for_long_are_deleted_when_64_mb_are_passed() {
    let mut bench = Bench::new();
    let size = 9 * MB;
    // Nine, one at a time, of which the first is shown throughout and
    // the second again after the fourth.
    let photos: Vec<_> = (0..9).map(|n| picture(20, 10, size + n)).collect();
    let shown = |n: usize| [whole(&photos[0], 0, 0), whole(&photos[n], 30, 0)];
    for n in 1..=4 {
        bench.show_and_send(&shown(n));
    }
    // 45 MB, 60 of them on the wire: nothing has gone.
    for photo in &photos[..=4] {
        assert!(bench.terminal.has(photo.png()));
    }
    let begun = bench.terminal.transfers();
    bench.show_and_send(&shown(1));
    assert_eq!(bench.terminal.transfers(), begun, "sent again");
    for n in 5..9 {
        bench.show_and_send(&shown(n));
        let stored = bench.terminal.stored_bytes();
        assert!(stored <= 64 * MB, "{stored} bytes");
    }
    // The longest not shown went first, and is sent again.
    assert!(!bench.terminal.has(photos[2].png()));
    bench.show_and_send(&shown(2));
}

/// What is shown stays, however much it is.
#[test]
fn pictures_that_are_shown_are_never_deleted_for_their_size() {
    let mut bench = Bench::new();
    let photos: Vec<_> = (0..3).map(|n| picture(10, 5, 24 * MB + n)).collect();
    let shown: Vec<_> = (0..3u16)
        .map(|n| whole(&photos[usize::from(n)], 20 * n, 0))
        .collect();
    bench.show_and_send(&shown);
    bench.show(&shown);
    assert_ne!(bench.send_all(), Next::Now);
    bench.shows(&shown);
    assert_eq!(bench.terminal.transfers(), 3);
}
