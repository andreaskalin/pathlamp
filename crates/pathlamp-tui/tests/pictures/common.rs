//! Pictures, a client for a terminal that shows them, and that terminal.
#![allow(dead_code)]

use pathlamp_core::runtime::{Again, FrontEnd};
use pathlamp_term::pictures::{Part, Picture, Placement};
use pathlamp_term::{Caps, CellSize, ColorDepth, Images, Overrides, detect};
use pathlamp_tui::{Client, Screen};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::terminal::{Shown, Terminal, fingerprint, png};

pub const CELL: CellSize = CellSize {
    width: 10,
    height: 20,
};

/// Of a terminal without pictures, that has all the rest.
pub fn plain_caps() -> Caps {
    let overrides = Overrides {
        color: Some(ColorDepth::Rgb),
        osc8: Some(true),
        synchronized_output: Some(true),
        ..Overrides::default()
    };
    let caps = detect(&|_| None, &overrides).caps;
    assert_eq!(caps.images, Images::None);
    caps
}

/// Of a terminal with pictures and cells of [`CELL`].
pub fn picture_caps() -> Caps {
    Caps {
        images: Images::Kitty,
        cell_size: Some(CELL),
        ..plain_caps()
    }
}

/// A picture of `cols` by `rows` cells, whose PNG has `length` bytes of
/// noise.
pub fn picture(cols: u16, rows: u16, length: usize) -> Picture {
    let width = u32::from(cols) * u32::from(CELL.width);
    let height = u32::from(rows) * u32::from(CELL.height);
    // The length is in the seed: pictures of one size differ by it.
    let png = png::noise(width, height, length, length as u64);
    Picture::new(png, width, height)
}

/// All of `picture`, with its top left corner at (`x`, `y`).
pub fn whole(picture: &Picture, x: u16, y: u16) -> Placement {
    Placement {
        picture: picture.clone(),
        x,
        y,
        part: Part {
            x: 0,
            y: 0,
            cols: (picture.width() / u32::from(CELL.width)) as u16,
            rows: (picture.height() / u32::from(CELL.height)) as u16,
        },
    }
}

/// What the terminal shows for `placements`, sorted.
pub fn expected(placements: &[Placement]) -> Vec<Shown> {
    let mut shown: Vec<Shown> = placements
        .iter()
        .map(|placement| Shown {
            picture: fingerprint(placement.picture.png()),
            x: placement.x.into(),
            y: placement.y.into(),
            part: [
                placement.part.x.into(),
                placement.part.y.into(),
                placement.part.cols.into(),
                placement.part.rows.into(),
            ],
        })
        .collect();
    shown.sort();
    shown
}

/// A screen of 40 by 10 cells with `text` on its first row, which shows
/// `placements`.
pub fn screen(text: &str, placements: &[Placement]) -> Screen {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 10));
    buffer.set_string(0, 0, text, ratatui::style::Style::default());
    let mut screen = Screen::from(buffer);
    for placement in placements {
        screen.show_picture(placement.clone());
    }
    screen
}

/// The terminal a virtual client writes to, which reads on from where it
/// was.
pub struct Reader {
    pub terminal: Terminal,
    /// The redraws read, and the bytes sent after the last of them.
    redraws: usize,
    sent: usize,
}

impl Reader {
    pub fn new() -> Reader {
        Reader {
            terminal: Terminal::new((CELL.width.into(), CELL.height.into())),
            redraws: 0,
            sent: 0,
        }
    }

    /// Reads what the client has written since; how much that was.
    #[track_caller]
    pub fn read(&mut self, client: &Client) -> usize {
        let before = self.redraws;
        let made = client.redraw_count();
        let kept = client.redraws();
        let forgotten = made - kept.len();
        assert!(forgotten <= before, "redraws were forgotten unread");
        let mut read = 0;
        if let Some(last) = before.checked_sub(forgotten + 1) {
            let rest = &kept[last].sent[self.sent..];
            self.terminal.feed(rest);
            self.sent += rest.len();
            read += rest.len();
        }
        for redraw in &kept[before - forgotten..] {
            self.terminal.feed(&redraw.bytes);
            self.terminal.feed(&redraw.sent);
            self.sent = redraw.sent.len();
            read += redraw.bytes.len() + redraw.sent.len();
        }
        self.redraws = made;
        assert_eq!(self.terminal.faults(), [] as [&str; 0]);
        read
    }
}

/// Lets `client` send until it has nothing more to send, and the time pass
/// to when it wants to go on.
#[track_caller]
pub fn send_all(client: &mut Client) {
    let clock = client.virtual_clock();
    for _ in 0..10_000 {
        match client.between_frames().unwrap() {
            Again::Now => {}
            Again::At(at) => clock.advance(at.saturating_duration_since(clock.now())),
            Again::Idle => return,
        }
    }
    panic!("sending never ends");
}
