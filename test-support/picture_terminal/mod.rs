//! A model of a terminal that shows pictures: it reads the bytes a
//! terminal is sent and knows what is on the screen then.
//!
//! It is as strict as the strictest of kitty 0.45.0 and zellij 0.45.1,
//! as they behaved on 2026-12-26, and notes a fault ([`Terminal::faults`])
//! for what one of them, or the specification, does not take:
//!
//! * a source rectangle (`x,y,w,h`) without the size in cells (`c,r`), or
//!   one that is not as many whole cells, or not inside the picture;
//! * a placement placed again without being deleted before;
//! * a graphics command between the chunks of a picture;
//! * a chunk of more than 4096 bytes;
//! * a command that asks for an answer (no `q=2`): it would be typed at
//!   the shell after the end;
//! * pictures left on a screen that is left, and on the alternate screen
//!   when it is entered again: zellij shows the latter after the end.
//!
//! Clearing the screen takes the pictures and their data, and a picture
//! half sent then is never whole.
//!
//! No crate has this directory as part of it: a test takes it in with
//! `#[path]`.
#![allow(dead_code)]

pub mod png;

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use pathlamp_text::{WidthOptions, width_of};

/// Where a part of a picture is shown, and which: as
/// `pathlamp_term::pictures::Placement` says it, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shown {
    /// Of the PNG; see [`fingerprint`].
    pub picture: u64,
    pub x: u32,
    pub y: u32,
    /// Column, row, columns and rows of the part.
    pub part: [u32; 4],
}

/// Tells the PNGs of a test apart.
pub fn fingerprint(png: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    png.hash(&mut hasher);
    hasher.finish()
}

/// What a cell shows: the text, and the style and hyperlink set then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glyph {
    pub text: String,
    pub style: String,
    pub link: String,
}

struct Stored {
    fingerprint: u64,
    size: (u32, u32),
    png: Vec<u8>,
}

/// A picture of which more chunks are to come.
struct Transfer {
    id: u32,
    data: Vec<u8>,
    /// It cannot become whole any more.
    broken: bool,
}

/// The keys of a graphics command.
type Keys<'a> = BTreeMap<&'a str, &'a str>;

pub struct Terminal {
    cols: u32,
    rows: u32,
    /// The size of a cell in pixels.
    cell: (u32, u32),
    /// The start of a sequence whose end has not come.
    pending: Vec<u8>,
    /// What is pending was cut off: its end is not its own.
    cut: bool,
    /// Whoever wrote cannot know whether a picture was half sent.
    doubt: bool,
    cursor: (u32, u32),
    style: String,
    link: String,
    cells: BTreeMap<(u32, u32), Glyph>,
    printed: usize,
    alternate: bool,
    transfer: Option<Transfer>,
    stored: BTreeMap<u32, Stored>,
    placed: BTreeMap<(u32, u32), Shown>,
    commands: Vec<String>,
    faults: Vec<String>,
}

impl Terminal {
    /// 80 by 24 cells of `cell` pixels, on the main screen.
    pub fn new(cell: (u32, u32)) -> Terminal {
        Terminal {
            cols: 80,
            rows: 24,
            cell,
            pending: Vec::new(),
            cut: false,
            doubt: false,
            cursor: (0, 0),
            style: String::new(),
            link: String::new(),
            cells: BTreeMap::new(),
            printed: 0,
            alternate: false,
            transfer: None,
            stored: BTreeMap::new(),
            placed: BTreeMap::new(),
            commands: Vec::new(),
            faults: Vec::new(),
        }
    }

    /// What a terminal of cells of `cell` pixels makes of `bytes`.
    pub fn after(cell: (u32, u32), bytes: &[u8]) -> Terminal {
        let mut terminal = Terminal::new(cell);
        terminal.feed(bytes);
        terminal
    }

    /// The font size changed.
    pub fn set_cell(&mut self, cell: (u32, u32)) {
        self.cell = cell;
    }

    /// The parts of pictures on the screen, sorted.
    pub fn shown(&self) -> Vec<Shown> {
        let mut shown: Vec<Shown> = self.placed.values().copied().collect();
        shown.sort();
        shown
    }

    /// Whether the data of the picture `png` is there.
    pub fn has(&self, png: &[u8]) -> bool {
        self.has_fingerprint(fingerprint(png))
    }

    pub fn has_fingerprint(&self, fingerprint: u64) -> bool {
        self.stored.values().any(|s| s.fingerprint == fingerprint)
    }

    /// The PNG of a picture that is there, as it was sent.
    pub fn png(&self, fingerprint: u64) -> Option<&[u8]> {
        let mut stored = self.stored.values();
        let found = stored.find(|stored| stored.fingerprint == fingerprint)?;
        Some(&found.png)
    }

    /// How many bytes of pictures are there.
    pub fn stored_bytes(&self) -> usize {
        self.stored.values().map(|stored| stored.png.len()).sum()
    }

    /// Whether a picture is half sent.
    pub fn is_in_a_transfer(&self) -> bool {
        self.transfer.is_some()
    }

    /// Whether nothing of any picture is there.
    pub fn is_clean(&self) -> bool {
        self.stored.is_empty() && self.placed.is_empty() && self.transfer.is_none()
    }

    /// The text on the screen.
    pub fn cells(&self) -> &BTreeMap<(u32, u32), Glyph> {
        &self.cells
    }

    /// The text on row `y`, without the blanks between.
    pub fn row(&self, y: u32) -> String {
        let row = self.cells.iter().filter(|((_, row), _)| *row == y);
        row.map(|(_, glyph)| &*glyph.text).collect()
    }

    /// How many characters have been written, the same ones again too.
    pub fn printed(&self) -> usize {
        self.printed
    }

    /// The graphics commands so far, each as its keys, without chunks
    /// that go on with a picture.
    pub fn commands(&self) -> &[String] {
        &self.commands
    }

    /// How often sending a picture was begun.
    pub fn transfers(&self) -> usize {
        let begun = |command: &&String| keys(command).get("a") == Some(&"t");
        self.commands.iter().filter(begun).count()
    }

    pub fn faults(&self) -> &[String] {
        &self.faults
    }

    /// Whoever writes was cut off here, perhaps in the middle of a
    /// sequence; what comes next is from somebody who knows only that.
    pub fn cut_off(&mut self) {
        self.cut = self.pending.starts_with(b"\x1b_");
        self.doubt();
    }

    /// As [`Terminal::cut_off`], when it is not known where.
    pub fn doubt(&mut self) {
        self.doubt = true;
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        let mut input = std::mem::take(&mut self.pending);
        input.extend_from_slice(bytes);
        let mut at = 0;
        while at < input.len() {
            match self.take(&input[at..]) {
                Some(taken) => at += taken,
                None => break,
            }
        }
        self.pending = input.split_off(at);
    }

    fn fault(&mut self, what: impl Into<String>) {
        self.faults.push(what.into());
    }

    /// Takes the first character or sequence of `input`, and gives its
    /// length; `None` when it is not whole.
    fn take(&mut self, input: &[u8]) -> Option<usize> {
        if input[0] != 0x1b {
            return self.take_character(input);
        }
        match *input.get(1)? {
            // The first was cut off.
            0x1b => Some(1),
            b'[' => {
                let end = 2 + input[2..].iter().position(|b| !(0x20..0x40).contains(b))?;
                if input[end] == 0x1b {
                    return Some(end);
                }
                let parameters = String::from_utf8_lossy(&input[2..end]).into_owned();
                self.control(&parameters, input[end]);
                Some(end + 1)
            }
            b'_' | b']' | b'P' => {
                let is_osc = input[1] == b']';
                let mut end = 2;
                let after = loop {
                    let special = |b: &u8| *b == 0x1b || (is_osc && *b == 7);
                    end += input[end..].iter().position(special)?;
                    if input[end] == 7 {
                        break end + 1;
                    }
                    if *input.get(end + 1)? == b'\\' {
                        break end + 2;
                    }
                    end += 1;
                };
                match (input[1], &input[2..end]) {
                    (b'_', [b'G', command @ ..]) => self.graphics(command),
                    (b']', osc) => self.operating_system(&String::from_utf8_lossy(osc)),
                    _ => self.cut = false,
                }
                Some(after)
            }
            // Of a string: its end was handled with it.
            _ => Some(2),
        }
    }

    fn take_character(&mut self, input: &[u8]) -> Option<usize> {
        let length = match input[0] {
            0..0x80 => 1,
            0x80..0xe0 => 2,
            0xe0..0xf0 => 3,
            _ => 4,
        };
        let text = String::from_utf8_lossy(input.get(..length)?).into_owned();
        match text.chars().next()? {
            '\r' => self.cursor.0 = 0,
            '\n' => self.cursor.1 = (self.cursor.1 + 1).min(self.rows - 1),
            '\x08' => self.cursor.0 = self.cursor.0.saturating_sub(1),
            c if c.is_control() => {}
            c => {
                self.printed += 1;
                let width = width_of(c.encode_utf8(&mut [0; 4]), WidthOptions::default());
                if width == 0 {
                    // It belongs to the character before.
                    let before = (self.cursor.0.saturating_sub(1), self.cursor.1);
                    if let Some(glyph) = self.cells.get_mut(&before) {
                        glyph.text.push(c);
                    }
                    return Some(length);
                }
                let glyph = Glyph {
                    text: c.to_string(),
                    style: self.style.clone(),
                    link: self.link.clone(),
                };
                self.cells.insert(self.cursor, glyph);
                self.cursor.0 += width as u32;
            }
        }
        Some(length)
    }

    fn control(&mut self, parameters: &str, end: u8) {
        match (parameters, end) {
            (_, b'H') => {
                let mut numbers = parameters
                    .split(';')
                    .map(|n| n.parse().unwrap_or(1).max(1) - 1);
                let row = numbers.next().unwrap_or(0);
                self.cursor = (numbers.next().unwrap_or(0), row);
            }
            ("" | "0", b'm') => self.style.clear(),
            (_, b'm') => {
                self.style.push_str(parameters);
                self.style.push(' ');
            }
            ("2", b'J') => self.clear(),
            ("?1049", b'h') => {
                if self.alternate && !(self.stored.is_empty() && self.placed.is_empty()) {
                    self.fault("the alternate screen is entered again with pictures on it");
                }
                self.alternate = true;
                self.clear();
            }
            ("?1049", b'l') => {
                if self.alternate && !self.is_clean() {
                    self.fault("the alternate screen is left with pictures on it");
                }
                self.alternate = false;
                self.clear();
            }
            _ => {}
        }
    }

    /// The screen and the pictures on it.
    fn clear(&mut self) {
        self.cells.clear();
        self.placed.clear();
        self.stored.clear();
        if let Some(transfer) = &mut self.transfer {
            transfer.broken = true;
        }
    }

    fn operating_system(&mut self, osc: &str) {
        if let Some(link) = osc.strip_prefix("8;") {
            self.link = link.split_once(';').map_or("", |(_, uri)| uri).to_owned();
        }
    }

    fn graphics(&mut self, command: &[u8]) {
        let control = command.split(|b| *b == b';').next().unwrap_or_default();
        let payload = command.get(control.len() + 1..).unwrap_or_default();
        let control = String::from_utf8_lossy(control).into_owned();
        let keys = keys(&control);
        if std::mem::take(&mut self.cut) {
            return self.cut_graphics(&control, &keys);
        }
        if payload.len() > 4096 {
            self.fault(format!("a chunk of {} bytes: {control}", payload.len()));
        }
        if keys.get("a") == Some(&"q") && self.transfer.is_none() {
            // The question whether pictures are shown, which shows none and
            // is to be answered.
            return;
        }
        let goes_on = keys.keys().all(|key| ["m", "q"].contains(key));
        match (self.transfer.take(), goes_on) {
            (Some(transfer), true) => return self.chunk(transfer, &control, &keys, payload),
            (Some(_), false) => {
                self.fault(format!("between the chunks of a picture: {control}"));
            }
            (None, true) => {
                let ends = keys.get("m") == Some(&"0") && payload.is_empty();
                if !(std::mem::take(&mut self.doubt) && ends) {
                    self.fault(format!("a chunk of no picture: {control}"));
                }
                // zellij answers it.
                self.asks_nothing(&control, &keys);
                return;
            }
            (None, false) => {}
        }
        self.asks_nothing(&control, &keys);
        self.commands.push(control.clone());
        let known: &[&str] = match keys.get("a").copied() {
            Some("t") => &["a", "t", "f", "i", "q", "m", "s", "v"],
            Some("p") => &["a", "i", "p", "x", "y", "w", "h", "c", "r", "C", "z", "q"],
            Some("d") => &["a", "d", "i", "p", "q"],
            _ => &[],
        };
        if !keys.keys().all(|key| known.contains(key)) {
            return self.fault(format!("not a command pathlamp writes: {control}"));
        }
        match keys["a"] {
            "t" => self.begin(&control, &keys, payload),
            "p" => self.place(&control, &keys),
            _ => self.delete(&control, &keys),
        }
    }

    fn asks_nothing(&mut self, control: &str, keys: &Keys<'_>) {
        if keys.get("q") != Some(&"2") {
            self.fault(format!("asks for an answer: {control}"));
        }
    }

    /// A command without its end, which a terminal carries out all the
    /// same as far as it goes.
    fn cut_graphics(&mut self, control: &str, keys: &Keys<'_>) {
        let more = keys.get("m") == Some(&"1");
        if let Some(mut transfer) = self.transfer.take() {
            transfer.broken = true;
            self.transfer = more.then_some(transfer);
            return;
        }
        // What is cut off is an error, which both terminals answer unless
        // they have read that they are not to.
        if !(control.starts_with("q=2") || "q=2".starts_with(control)) {
            self.fault(format!("answered when it is cut off: {control}"));
        }
        let number = |key| number(keys, key).unwrap_or(0);
        match keys.get("a").copied() {
            Some("t") if more => {
                self.transfer = Some(Transfer {
                    id: number("i"),
                    data: Vec::new(),
                    broken: true,
                });
            }
            Some("p") => {
                if let Some(stored) = self.stored.get(&number("i")) {
                    let shown = Shown {
                        picture: stored.fingerprint,
                        x: self.cursor.0,
                        y: self.cursor.1,
                        part: [0; 4],
                    };
                    self.placed.insert((number("i"), number("p")), shown);
                }
            }
            _ => {}
        }
    }

    /// The first chunk of a picture.
    fn begin(&mut self, control: &str, keys: &Keys<'_>, payload: &[u8]) {
        let id = number(keys, "i").unwrap_or(0);
        if id == 0 || keys.get("f") != Some(&"100") || *keys.get("t").unwrap_or(&"d") != "d" {
            self.fault(format!("not a PNG with an id: {control}"));
        }
        // A picture sent again takes the place of the one before.
        self.stored.remove(&id);
        self.placed.retain(|(picture, _), _| *picture != id);
        let transfer = Transfer {
            id,
            data: Vec::new(),
            broken: false,
        };
        self.chunk(transfer, control, keys, payload);
    }

    fn chunk(&mut self, mut transfer: Transfer, control: &str, keys: &Keys<'_>, payload: &[u8]) {
        let more = keys.get("m") == Some(&"1");
        match base64(payload) {
            Some(data) if !more || payload.len().is_multiple_of(4) => transfer.data.extend(data),
            _ => self.fault(format!("a chunk that is not base64: {control}")),
        }
        if more {
            self.transfer = Some(transfer);
            return;
        }
        if transfer.broken {
            return;
        }
        match png::size_of_whole(&transfer.data) {
            Some(size) => {
                let stored = Stored {
                    fingerprint: fingerprint(&transfer.data),
                    size,
                    png: transfer.data,
                };
                self.stored.insert(transfer.id, stored);
            }
            // Ended early, on purpose.
            None if payload.is_empty() => {}
            None => self.fault(format!("the picture is not whole: {control}")),
        }
    }

    fn place(&mut self, control: &str, keys: &Keys<'_>) {
        let get = |key| number(keys, key);
        let (Some(id), Some(placement @ 1..)) = (get("i"), get("p")) else {
            return self.fault(format!("no picture or no id of its own: {control}"));
        };
        let rectangle = [get("x"), get("y"), get("w"), get("h")];
        let (Some(cols @ 1..), Some(rows @ 1..)) = (get("c"), get("r")) else {
            return self.fault(format!("no size in cells: {control}"));
        };
        let [Some(x), Some(y), Some(width), Some(height)] = rectangle else {
            return self.fault(format!("no part in pixels: {control}"));
        };
        let Some(stored) = self.stored.get(&id) else {
            return self.fault(format!("a picture that is not there: {control}"));
        };
        let (cell_width, cell_height) = self.cell;
        let shown = Shown {
            picture: stored.fingerprint,
            x: self.cursor.0,
            y: self.cursor.1,
            part: [x / cell_width, y / cell_height, cols, rows],
        };
        if x + width > stored.size.0 || y + height > stored.size.1 {
            self.fault(format!("a part outside the picture: {control}"));
        }
        if (width, height) != (cols * cell_width, rows * cell_height)
            || (x % cell_width, y % cell_height) != (0, 0)
        {
            self.fault(format!("a part that is not whole cells: {control}"));
        }
        if self.cursor.0 + cols > self.cols || self.cursor.1 + rows > self.rows {
            self.fault(format!("outside the screen: {control}"));
        }
        if keys.get("C") != Some(&"1") {
            self.fault(format!("moves the cursor, and may scroll: {control}"));
        }
        if self.placed.insert((id, placement), shown).is_some() {
            self.fault(format!("placed anew without being deleted: {control}"));
        }
    }

    fn delete(&mut self, control: &str, keys: &Keys<'_>) {
        let which = keys.get("d").copied().unwrap_or("a");
        let (id, placement) = (number(keys, "i"), number(keys, "p"));
        let matches = |(i, p): &(u32, u32)| match which {
            "a" | "A" => true,
            _ => Some(*i) == id && placement.is_none_or(|placement| placement == *p),
        };
        match (which, id) {
            ("a" | "A", None) | ("i" | "I", Some(_)) => {}
            _ => return self.fault(format!("not a deletion pathlamp writes: {control}")),
        }
        let gone: Vec<u32> = self
            .placed
            .keys()
            .filter(|k| matches(k))
            .map(|k| k.0)
            .collect();
        self.placed.retain(|key, _| !matches(key));
        // In capitals the data goes too, of what is not shown any more.
        // All of them (`A`) are those that were shown.
        let placed: Vec<u32> = self.placed.keys().map(|key| key.0).collect();
        self.stored.retain(|stored, _| match which {
            "A" => !gone.contains(stored),
            "I" => Some(*stored) != id || placed.contains(stored),
            _ => true,
        });
    }
}

fn keys(control: &str) -> Keys<'_> {
    control
        .split(',')
        .filter(|pair| !pair.is_empty())
        .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        .collect()
}

fn number(keys: &Keys<'_>, key: &str) -> Option<u32> {
    keys.get(key)?.parse().ok()
}

/// Strict, with padding only at the end.
fn base64(text: &[u8]) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(text.len() / 4 * 3);
    let body = text.strip_suffix(b"==").or(text.strip_suffix(b"="));
    let body = body.unwrap_or(text);
    if !text.len().is_multiple_of(4) {
        return None;
    }
    for group in body.chunks(4) {
        let mut bits = 0u32;
        for byte in group {
            let value = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = bits << 6 | u32::from(value);
        }
        bits <<= 6 * (4 - group.len());
        data.extend(&bits.to_be_bytes()[1..group.len()]);
    }
    Some(data)
}
