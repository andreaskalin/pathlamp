//! The part of the Windows console's handling that needs no Windows, so
//! that it is compiled and tested on every system: what the console
//! says it was given, in our own types, with its translation into what
//! a terminal would have sent ([`Translator`]), and raw mode over two
//! consoles' modes ([`RawMode`]). The calls are in [`crate::tty`].
//!
//! The rules of the translation:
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

use std::io;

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

/// Something with a console mode: the console's input buffer, or its
/// screen buffer.
pub trait Modal {
    fn mode(&self) -> io::Result<u32>;
    fn set_mode(&self, mode: u32) -> io::Result<()>;
}

// The mode flags raw mode changes, by their names in Windows' headers.
// Here rather than from `windows-sys`, which only exists on Windows;
// `crate::tty` checks there that they are the same.
pub(crate) const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
pub(crate) const ENABLE_LINE_INPUT: u32 = 0x0002;
pub(crate) const ENABLE_ECHO_INPUT: u32 = 0x0004;
pub(crate) const ENABLE_WINDOW_INPUT: u32 = 0x0008;
pub(crate) const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;
pub(crate) const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
pub(crate) const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
pub(crate) const DISABLE_NEWLINE_AUTO_RETURN: u32 = 0x0008;

/// What Windows answers to a mode with a flag it does not know.
pub(crate) const ERROR_INVALID_PARAMETER: i32 = 87;

/// `mode` of the input without line editing, echo and Ctrl-C as an
/// interrupt, and with keys as a terminal's sequences and resizes among
/// them.
fn raw_input(mode: u32) -> u32 {
    let cooked = ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT;
    (mode & !cooked) | ENABLE_WINDOW_INPUT | ENABLE_VIRTUAL_TERMINAL_INPUT
}

/// `mode` of the output with a terminal's sequences processed. A newline
/// does not go back to the first column, as in raw mode on a Unix, and,
/// by Microsoft's description of the same flag, the last cell of the
/// screen can be written without scrolling it.
fn raw_output(mode: u32) -> u32 {
    mode | ENABLE_PROCESSED_OUTPUT
        | ENABLE_VIRTUAL_TERMINAL_PROCESSING
        | DISABLE_NEWLINE_AUTO_RETURN
}

/// Raw mode on a console's `input` and `output`, until dropped.
pub struct RawMode<M: Modal> {
    input: M,
    output: M,
    /// The modes of the input and the output before, until given back.
    before: Option<(u32, u32)>,
}

impl<M: Modal> RawMode<M> {
    /// Puts both into raw mode. On an error both are as they were; the
    /// error is [`io::ErrorKind::Unsupported`] when the console does not
    /// know virtual terminal sequences.
    pub fn take(input: M, output: M) -> io::Result<RawMode<M>> {
        // Made before the first change, so that its drop undoes whatever
        // was changed when one fails: Windows sets an input mode it
        // refuses all the same.
        let (input_before, output_before) = (input.mode()?, output.mode()?);
        let raw = RawMode {
            before: Some((input_before, output_before)),
            input,
            output,
        };
        raw.output
            .set_mode(raw_output(output_before))
            .and_then(|()| raw.input.set_mode(raw_input(input_before)))
            .map_err(refusal)?;
        Ok(raw)
    }
}

impl<M: Modal> RawMode<M> {
    /// Gives both modes back, once; after an error it can be tried again.
    pub fn give_back(&mut self) -> io::Result<()> {
        let Some((input_before, output_before)) = self.before else {
            return Ok(());
        };
        // Each is given back whatever becomes of the other.
        let input = self.input.set_mode(input_before);
        let output = self.output.set_mode(output_before);
        input.and(output)?;
        self.before = None;
        Ok(())
    }
}

impl<M: Modal> Drop for RawMode<M> {
    fn drop(&mut self) {
        // There is nothing better to do with a failure while dropping.
        let _ = self.give_back();
    }
}

/// Whether `output` processes virtual terminal sequences, found by
/// turning that on for a moment; its mode is given back.
pub fn processes_sequences(output: &impl Modal) -> bool {
    let Ok(before) = output.mode() else {
        return false;
    };
    let taken = output.set_mode(raw_output(before));
    // Also after a refusal, which may have set it all the same.
    let _ = output.set_mode(before);
    taken.is_ok()
}

/// A console's `output` processing virtual terminal sequences, until
/// dropped, for output that is not raw: a newline still goes to the
/// first column.
pub struct Sequences<M: Modal> {
    output: M,
    before: u32,
}

impl<M: Modal> Sequences<M> {
    /// Turns it on. On an error the mode is as it was; the error is
    /// [`io::ErrorKind::Unsupported`] when the console knows none.
    pub fn take(output: M) -> io::Result<Sequences<M>> {
        // Made before the change, so that its drop undoes a mode that
        // was set although it was refused.
        let taken = Sequences {
            before: output.mode()?,
            output,
        };
        taken
            .output
            .set_mode(taken.before | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING)
            .map_err(refusal)?;
        Ok(taken)
    }
}

impl<M: Modal> Drop for Sequences<M> {
    fn drop(&mut self) {
        // There is nothing better to do with a failure while dropping.
        let _ = self.output.set_mode(self.before);
    }
}

/// `error` of setting a mode, or that it is unsupported when it says
/// that the console does not know one of the flags.
fn refusal(error: io::Error) -> io::Error {
    if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER) {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "this console does not process virtual terminal sequences",
        )
    } else {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Cooked input with the mouse, quick edit and its extended flag, as
    /// a shell has it.
    const COOKED_INPUT: u32 = 0x00f7;
    /// Processed output that wraps, as a shell has it.
    const COOKED_OUTPUT: u32 = 0x0003;

    /// A console with two modes. It refuses to set a mode with a flag of
    /// `unknown`, the input's only after setting it, as Windows does
    /// (`SetConsoleInputModeImpl` in Windows Terminal's sources).
    struct Console {
        input: u32,
        output: u32,
        unknown_input: u32,
        unknown_output: u32,
        error: i32,
    }

    impl Console {
        fn cooked() -> RefCell<Console> {
            RefCell::new(Console {
                input: COOKED_INPUT,
                output: COOKED_OUTPUT,
                unknown_input: 0,
                unknown_output: 0,
                error: 87,
            })
        }
    }

    enum Side<'a> {
        Input(&'a RefCell<Console>),
        Output(&'a RefCell<Console>),
    }

    impl Modal for Side<'_> {
        fn mode(&self) -> io::Result<u32> {
            Ok(match self {
                Side::Input(console) => console.borrow().input,
                Side::Output(console) => console.borrow().output,
            })
        }

        fn set_mode(&self, mode: u32) -> io::Result<()> {
            let (console, unknown) = match self {
                Side::Input(console) => {
                    let mut console = console.borrow_mut();
                    console.input = mode;
                    let unknown = console.unknown_input;
                    (console, unknown)
                }
                Side::Output(console) => {
                    let mut console = console.borrow_mut();
                    let unknown = console.unknown_output;
                    if mode & unknown == 0 {
                        console.output = mode;
                    }
                    (console, unknown)
                }
            };
            if mode & unknown == 0 {
                Ok(())
            } else {
                Err(io::Error::from_raw_os_error(console.error))
            }
        }
    }

    fn take(console: &RefCell<Console>) -> io::Result<RawMode<Side<'_>>> {
        RawMode::take(Side::Input(console), Side::Output(console))
    }

    fn modes(console: &RefCell<Console>) -> (u32, u32) {
        (console.borrow().input, console.borrow().output)
    }

    #[test]
    fn raw_mode_changes_its_own_flags_and_a_drop_gives_both_modes_back() {
        let console = Console::cooked();
        let raw = take(&console).unwrap();
        // Input: line, echo and processed input off, virtual terminal
        // and window input on, the rest as it was. Output: virtual
        // terminal processing on, a newline is only a newline.
        assert_eq!(modes(&console), (0x02f8, 0x000f));
        drop(raw);
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
    }

    #[test]
    fn a_console_without_virtual_terminal_sequences_is_unsupported_and_left_as_it_was() {
        for (unknown_input, unknown_output) in [(0, 0x0004), (0x0200, 0)] {
            let console = Console::cooked();
            console.borrow_mut().unknown_input = unknown_input;
            console.borrow_mut().unknown_output = unknown_output;
            let error = take(&console).err().expect("a refusal");
            assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
            assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
        }
    }

    #[test]
    fn another_failure_is_reported_as_it_is_and_the_first_change_undone() {
        let console = Console::cooked();
        console.borrow_mut().unknown_input = 0x0200;
        console.borrow_mut().error = 6;
        let error = take(&console).err().expect("a failure");
        assert_eq!(error.raw_os_error(), Some(6));
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
    }

    #[test]
    fn a_console_that_takes_the_mode_processes_sequences_and_keeps_its_own() {
        let console = Console::cooked();
        assert!(processes_sequences(&Side::Output(&console)));
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
        // On already, as a shell may have left it.
        console.borrow_mut().output = COOKED_OUTPUT | 0x0004;
        assert!(processes_sequences(&Side::Output(&console)));
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT | 0x0004));
    }

    #[test]
    fn a_console_that_refuses_the_mode_does_not_process_sequences() {
        let console = Console::cooked();
        console.borrow_mut().unknown_output = 0x0004;
        assert!(!processes_sequences(&Side::Output(&console)));
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
    }

    #[test]
    fn raw_mode_given_back_says_whether_it_worked_and_is_given_back_once() {
        let console = Console::cooked();
        let mut raw = take(&console).unwrap();
        // The console refuses for a while: the modes are still owed.
        console.borrow_mut().unknown_input = COOKED_INPUT;
        assert!(raw.give_back().is_err());
        console.borrow_mut().unknown_input = 0;
        raw.give_back().unwrap();
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
        // Somebody else's modes from here on are left alone.
        console.borrow_mut().input = 0x0001;
        console.borrow_mut().output = 0x0007;
        raw.give_back().unwrap();
        drop(raw);
        assert_eq!(modes(&console), (0x0001, 0x0007));
    }

    #[test]
    fn sequences_are_processed_until_dropped_and_newlines_stay_as_they_were() {
        let console = Console::cooked();
        let sequences = Sequences::take(Side::Output(&console)).unwrap();
        assert_eq!(modes(&console), (COOKED_INPUT, 0x0007));
        drop(sequences);
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
    }

    #[test]
    fn a_console_that_refuses_sequences_is_unsupported_and_left_as_it_was() {
        let console = Console::cooked();
        console.borrow_mut().unknown_output = 0x0004;
        let error = Sequences::take(Side::Output(&console))
            .err()
            .expect("a refusal");
        assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{error}");
        assert_eq!(modes(&console), (COOKED_INPUT, COOKED_OUTPUT));
    }
}
