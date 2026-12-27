//! The model itself: what it shows, and that it refuses what a terminal
//! does not take.

use crate::png;
use crate::terminal::{Shown, Terminal, fingerprint};

/// Cells of 10 by 20 pixels.
const CELL: (u32, u32) = (10, 20);

/// Four cells by three, in base64: `QUJD` is `ABC`.
fn small() -> Vec<u8> {
    png::noise(40, 60, 30, 1)
}

fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    data.chunks(3)
        .flat_map(|group| {
            let byte = |n: usize| usize::from(group.get(n).copied().unwrap_or(0));
            let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
            (0..4).map(move |n| match n <= group.len() {
                true => char::from(LETTERS[bits >> (18 - 6 * n) & 63]),
                false => '=',
            })
        })
        .collect()
}

fn command(keys: &str, payload: &str) -> String {
    format!("\x1b_G{keys};{payload}\x1b\\")
}

fn sent(id: u32) -> String {
    command(&format!("q=2,a=t,f=100,i={id},m=0"), &base64(&small()))
}

fn placed(placement: u32) -> String {
    let keys = format!("a=p,i=1,p={placement},x=10,y=20,w=30,h=40,c=3,r=2,C=1,q=2");
    format!("\x1b[4;6H\x1b_G{keys}\x1b\\")
}

#[track_caller]
fn reads(bytes: &[&str]) -> Terminal {
    let terminal = Terminal::after(CELL, bytes.concat().as_bytes());
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    terminal
}

/// The only fault of the last of `bytes` contains `what`.
#[track_caller]
fn refuses(bytes: &[&str], what: &str) {
    let (last, before) = bytes.split_last().unwrap();
    let mut terminal = reads(before);
    terminal.feed(last.as_bytes());
    assert_eq!(terminal.faults().len(), 1, "{:?}", terminal.faults());
    assert!(
        terminal.faults()[0].contains(what),
        "{:?}",
        terminal.faults()
    );
}

#[test]
fn a_picture_sent_and_placed_is_shown_at_its_cell() {
    let terminal = reads(&[&sent(1), &placed(1)]);
    let shown = Shown {
        picture: fingerprint(&small()),
        x: 5,
        y: 3,
        part: [1, 1, 3, 2],
    };
    assert_eq!(terminal.shown(), [shown]);
    assert!(terminal.has(&small()));
    assert_eq!(terminal.stored_bytes(), small().len());
    assert_eq!(terminal.transfers(), 1);
}

#[test]
fn a_picture_in_chunks_is_there_with_the_last_however_the_bytes_arrive() {
    let data = base64(&small());
    let (first, rest) = data.split_at(40);
    let bytes = [
        command("q=2,a=t,f=100,i=1,m=1", first),
        "\x1b[1;1Htext".to_owned(),
        command("m=0", rest),
    ]
    .concat();
    let mut terminal = Terminal::new(CELL);
    for (at, byte) in bytes.bytes().enumerate() {
        assert!(!terminal.has(&small()), "at {at}");
        terminal.feed(&[byte]);
    }
    assert!(terminal.has(&small()));
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    assert_eq!(terminal.cells().len(), 4);
}

#[test]
fn deleting_takes_a_placement_or_all_of_a_picture_with_or_without_its_data() {
    let two = [sent(1), placed(1), placed(2)].concat();
    let after = |keys: &str| {
        let terminal = reads(&[&two, &command(keys, "")]);
        (terminal.shown().len(), terminal.has(&small()))
    };
    assert_eq!(after("a=d,d=i,i=1,p=1,q=2"), (1, true));
    assert_eq!(after("a=d,d=I,i=1,p=1,q=2"), (1, true));
    assert_eq!(after("a=d,d=i,i=1,q=2"), (0, true));
    assert_eq!(after("a=d,d=I,i=1,q=2"), (0, false));
    assert_eq!(after("a=d,d=I,i=2,q=2"), (2, true));
    assert_eq!(after("a=d,d=a,q=2"), (0, true));
    assert_eq!(after("a=d,d=A,q=2"), (0, false));
}

#[test]
fn deleting_all_that_is_shown_keeps_the_data_of_what_is_not() {
    assert!(reads(&[&sent(1), &command("a=d,d=A,q=2", "")]).has(&small()));
}

#[test]
fn a_clear_and_a_new_alternate_screen_take_pictures_and_data() {
    for clear in ["\x1b[2J", "\x1b[?1049h"] {
        let terminal = reads(&[&sent(1), &placed(1), clear]);
        assert!(terminal.is_clean(), "{clear:?}");
    }
}

#[test]
fn a_picture_ended_early_or_cleared_while_half_sent_is_not_there() {
    let begun = command("q=2,a=t,f=100,i=1,m=1", &base64(&small())[..40]);
    let rest = command("m=0", &base64(&small())[40..]);
    let end = command("m=0", "");
    assert!(reads(&[&begun]).is_in_a_transfer());
    assert!(reads(&[&begun, &end]).is_clean());
    assert!(reads(&[&begun, "\x1b[2J", &rest]).is_clean());
}

#[test]
fn text_is_known_with_its_style_and_link() {
    let mut terminal =
        reads(&["\x1b[2;3H\x1b[0m\x1b[1m\x1b]8;;file:///a\x1b\\å\x1b]8;;\x1b\\\x1b[0mb"]);
    let glyph = &terminal.cells()[&(2, 1)];
    assert_eq!(
        (&*glyph.text, &*glyph.style, &*glyph.link),
        ("å", "1 ", "file:///a")
    );
    let glyph = &terminal.cells()[&(3, 1)];
    assert_eq!((&*glyph.text, &*glyph.style, &*glyph.link), ("b", "", ""));
    assert_eq!(terminal.printed(), 2);
    terminal.feed(b"\x1b[2;3Hc");
    assert_eq!((terminal.cells().len(), terminal.printed()), (2, 3));
}

#[test]
fn a_placement_against_the_rules_is_refused() {
    let place = |keys: &str| format!("\x1b[4;6H\x1b_Ga=p,q=2,i=1,{keys}\x1b\\");
    for (keys, what) in [
        ("p=1,x=10,y=20,w=30,h=40,C=1", "no size in cells"),
        ("p=1,x=0,y=0,w=40,h=60,c=0,r=0,C=1", "no size in cells"),
        ("p=1,c=4,r=3,C=1", "no part in pixels"),
        ("x=0,y=0,w=40,h=60,c=4,r=3,C=1", "no id of its own"),
        ("p=1,x=0,y=0,w=40,h=60,c=4,r=2,C=1", "not whole cells"),
        ("p=1,x=5,y=0,w=30,h=60,c=3,r=3,C=1", "not whole cells"),
        ("p=1,x=10,y=0,w=40,h=60,c=4,r=3,C=1", "outside the picture"),
        ("p=1,x=0,y=0,w=40,h=60,c=4,r=3", "moves the cursor"),
        ("p=1,x=0,y=0,w=40,h=60,c=4,r=3,C=1,U=1", "not a command"),
    ] {
        refuses(&[&sent(1), &place(keys)], what);
    }
    refuses(&[&placed(1)], "not there");
    refuses(&[&sent(1), &placed(1), &placed(1)], "without being deleted");
    let low = placed(1).replace("\x1b[4;6H", "\x1b[24;6H");
    refuses(&[&sent(1), &low], "outside the screen");
}

#[test]
fn a_picture_sent_against_the_rules_is_refused() {
    let data = base64(&small());
    let begun = command("q=2,a=t,f=100,i=1,m=1", &data[..40]);
    let end = command("m=0,q=2", "");
    let long = "A".repeat(4100);
    refuses(&[&command("q=2,a=t,f=100,i=1,m=1", &long)], "4100 bytes");
    refuses(&[&command("q=2,a=t,f=100,m=0", &data)], "with an id");
    refuses(
        &[&command("q=2,a=t,f=100,i=1,m=1", &data[..39])],
        "not base64",
    );
    refuses(
        &[&command("q=2,a=t,f=100,i=1,m=0", &data[..40])],
        "not whole",
    );
    refuses(&[&command("q=2,a=T,f=100,i=1,m=0", &data)], "not a command");
    refuses(&[&begun, &command("a=d,d=a,q=2", "")], "between the chunks");
    refuses(&[&begun, &sent(2)], "between the chunks");
    refuses(&[&end], "of no picture");
}

#[test]
fn a_command_that_asks_for_an_answer_is_refused() {
    let loud = |bytes: String| bytes.replace("q=2", "q=1");
    refuses(&[&loud(sent(1))], "asks for an answer");
    refuses(&[&sent(1), &loud(placed(1))], "asks for an answer");
    refuses(&[&command("a=d,d=a", "")], "asks for an answer");
}

#[test]
fn pictures_left_on_the_alternate_screen_are_a_fault() {
    let (enter, leave) = ("\x1b[?1049h", "\x1b[?1049l");
    refuses(&[enter, &sent(1), leave], "left with pictures");
    refuses(&[enter, &sent(1), &placed(1), enter], "entered again");
    reads(&[
        enter,
        &sent(1),
        &command("a=d,d=I,i=1,q=2", ""),
        enter,
        leave,
    ]);
}

/// What is cut off ends at the next string terminator, and is carried
/// out as far as it goes.
#[test]
fn a_command_cut_off_is_ended_by_what_comes_next() {
    let whole = command("q=2,a=t,f=100,i=1,m=1", &base64(&small())[..40]);
    let end = "\x1b\\\x1b_Gm=0,q=2\x1b\\";
    for at in 0..=whole.len() {
        let mut terminal = Terminal::after(CELL, &whole.as_bytes()[..at]);
        terminal.cut_off();
        terminal.feed(end.as_bytes());
        assert_eq!(terminal.faults(), [] as [&str; 0], "at {at}");
        assert!(terminal.is_clean(), "at {at}");
        // The next one is read as any other.
        terminal.feed(sent(2).as_bytes());
        assert_eq!(terminal.faults(), [] as [&str; 0], "at {at}");
        assert!(terminal.has(&small()), "at {at}");
    }
}

#[test]
fn a_command_cut_off_before_it_asked_for_silence_is_a_fault() {
    let mut terminal = Terminal::after(CELL, b"\x1b_Ga=t,f=10");
    terminal.cut_off();
    terminal.feed(b"\x1b\\");
    assert_eq!(terminal.faults().len(), 1);
    assert!(terminal.faults()[0].contains("answered"));
}

#[test]
fn a_placement_cut_off_may_be_shown() {
    let mut terminal = reads(&[&sent(1)]);
    terminal.feed(b"\x1b_Gq=2,a=p,i=1,p=7,x=1");
    terminal.cut_off();
    terminal.feed(b"\x1b\\");
    assert_eq!(terminal.shown().len(), 1);
}

/// It is asked before anything is sent, and is to be answered.
#[test]
fn the_question_whether_pictures_are_shown_is_no_fault_but_within_a_picture() {
    let question = b"\x1b_Gi=31,a=q,t=d,f=24,s=1,v=1;AAAA\x1b\\";
    let mut terminal = Terminal::after((10, 20), question);
    assert!(terminal.is_clean());
    assert_eq!(terminal.faults(), [] as [&str; 0]);
    terminal.feed(b"\x1b_Gq=2,a=t,f=100,i=7,m=1;AAAA\x1b\\");
    terminal.feed(question);
    assert!(!terminal.faults().is_empty());
}
