//! What the Windows console says it was given, in our own types, and
//! its translation into what a terminal would have sent: bytes, and
//! resizes. Platform-free and pure, so it is compiled and tested on
//! every system; only the reading of the records is Windows'.
//!
//! The rules:
//!
//! * a key that goes down with a character gives the character, as many
//!   times as its repeat count says;
//! * a key that comes up gives nothing, except the Alt key, whose
//!   release carries the character typed with Alt and the keypad;
//! * a key without a character (unit 0) gives nothing;
//! * a character outside the first plane comes as two UTF-16 units, so
//!   two records, and the first is kept until the second comes, also
//!   over calls; a unit without its partner gives U+FFFD, and what
//!   follows it is kept;
//! * escape sequences come as their characters and pass as they are.

/// The virtual key code of the Alt keys (`VK_MENU`).
pub const VK_MENU: u16 = 0x12;

/// A key record (`KEY_EVENT_RECORD`), as far as the translation needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// The key went down (`bKeyDown`), else it came up.
    pub down: bool,
    /// How many times (`wRepeatCount`).
    pub repeat: u16,
    /// One UTF-16 unit of the character, 0 for none (`UnicodeChar`).
    pub unit: u16,
    /// Which key (`wVirtualKeyCode`).
    pub virtual_key: u16,
}

/// One input record of the console (`INPUT_RECORD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record {
    Key(Key),
    /// The window or its buffer changed size. The new size is asked for
    /// with [`crate::tty::size`].
    Resize,
    /// Anything else: focus, menu, mouse.
    Other,
}

/// What records translate to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    /// UTF-8. One run of records may give several of these in a row.
    Bytes(Vec<u8>),
    Resize,
}

/// Records in, [`Output`] out, in order.
#[derive(Debug, Default)]
pub struct Translator {
    /// The first half of a character whose second has not come yet.
    first_half: Option<u16>,
}

impl Translator {
    /// What `records`, which follow those of the earlier calls, give.
    pub fn feed(&mut self, records: &[Record]) -> Vec<Output> {
        let mut outputs = Vec::new();
        let mut text = String::new();
        for record in records {
            match record {
                Record::Key(key) => {
                    for _ in 0..times(key) {
                        self.push(key.unit, &mut text);
                    }
                }
                Record::Resize => {
                    end_run(&mut text, &mut outputs);
                    outputs.push(Output::Resize);
                }
                Record::Other => {}
            }
        }
        end_run(&mut text, &mut outputs);
        outputs
    }

    /// Adds what `unit` completes to `text`: nothing for the first half
    /// of a character, which is kept.
    fn push(&mut self, unit: u16, text: &mut String) {
        if (0xd800..0xdc00).contains(&unit) {
            if self.first_half.replace(unit).is_some() {
                text.push(char::REPLACEMENT_CHARACTER);
            }
            return;
        }
        let units = self.first_half.take().into_iter().chain([unit]);
        text.extend(char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
    }
}

/// How many times `key` gives its character.
fn times(key: &Key) -> u16 {
    match key {
        Key { unit: 0, .. } => 0,
        Key { down: true, .. } => key.repeat,
        Key {
            virtual_key: VK_MENU,
            ..
        } => 1,
        Key { .. } => 0,
    }
}

/// Moves `text`, unless it is empty, to the end of `outputs`.
fn end_run(text: &mut String, outputs: &mut Vec<Output>) {
    if !text.is_empty() {
        outputs.push(Output::Bytes(std::mem::take(text).into_bytes()));
    }
}
