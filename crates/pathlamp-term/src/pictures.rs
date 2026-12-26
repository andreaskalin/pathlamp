//! Pictures on the screen, with the kitty graphics protocol: the one
//! place that sends, places and deletes them.
//!
//! A client makes a [`Picture`], and gives every frame the whole list of
//! [`Placement`]s it shows ([`crate::frame::Frame::pictures`]). What
//! differs from the frame before is written with the frame; the pictures
//! themselves are sent between the frames, a piece at a time, by
//! [`send`], which the client's loop calls every turn.
//!
//! [`Engine`] is pure: it knows what the terminal has, and time and bytes
//! go in and out. The process has one, behind the terminal lock of
//! [`crate::lifecycle`].

use std::fmt;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Instant;

/// A PNG and its size in pixels, padded to whole cells by who made it.
/// Each one made has an id of its own in the terminal; a clone is the
/// same picture.
#[derive(Clone)]
pub struct Picture(Arc<Bitmap>);

struct Bitmap {
    png: Vec<u8>,
    width: u32,
    height: u32,
}

impl Picture {
    /// The picture `png` is, `width` by `height` pixels.
    pub fn new(png: Vec<u8>, width: u32, height: u32) -> Picture {
        Picture(Arc::new(Bitmap { png, width, height }))
    }

    /// The PNG, as it was given.
    pub fn png(&self) -> &[u8] {
        &self.0.png
    }

    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.0.width
    }

    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.0.height
    }
}

/// The same picture, not one that looks the same.
impl PartialEq for Picture {
    fn eq(&self, other: &Picture) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Picture {}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Picture({}x{}, {} bytes)",
            self.width(),
            self.height(),
            self.png().len()
        )
    }
}

/// A part of a picture, in cells from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
}

/// A part of a picture at a place on the screen. A picture may have
/// several: a popup is cut out of it by placing the parts round it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub picture: Picture,
    /// The column and row, both zero-based, of the part's top left cell.
    pub x: u16,
    pub y: u16,
    pub part: Part,
}

/// When [`send`] wants to be called next. A loop must not sleep past it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// More waits to be sent.
    Now,
    /// Nothing waits to be sent, but there is something to write then.
    At(Instant),
    /// Nothing, until another frame is drawn.
    Idle,
}

/// What the terminal has of the pictures, and what it is still to get.
#[derive(Debug, Default)]
pub struct Engine {}

impl Engine {
    /// An engine for a terminal that has no pictures.
    pub fn new() -> Engine {
        Engine::default()
    }

    /// One turn: writes on `out` what waits, until 64 kB are written or
    /// 8 ms have passed by `clock`, which is read after every chunk, and
    /// flushes it.
    pub fn send(&mut self, out: &mut dyn Write, clock: &dyn Fn() -> Instant) -> io::Result<Next> {
        let _ = (out, clock);
        Ok(Next::Idle)
    }

    /// The bytes that take every picture away, whatever was cut off
    /// before them; none when no picture was sent. The engine is then as
    /// a new one.
    pub fn restore(&mut self) -> Vec<u8> {
        Vec::new()
    }
}

/// One turn of [`Engine::send`] on standard output, holding the terminal
/// lock. Writes nothing while the terminal is not entered.
pub fn send() -> io::Result<Next> {
    Ok(Next::Idle)
}
