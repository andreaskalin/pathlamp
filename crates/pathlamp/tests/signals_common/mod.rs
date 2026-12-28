//! What the tests of the signals that end the viewer share: the viewer on a
//! terminal whose settings before its start are known, and a strict reading
//! of what it wrote.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;
use std::time::Duration;

use pathlamp_ptytest::{ExitStatus, Harness, Modes, Options, Signal, Size};

/// Generous, so a loaded machine does not fail a test; every wait ends as
/// soon as its condition holds.
pub const TIMEOUT: Duration = Duration::from_secs(60);

pub const SIZE: Size = Size { cols: 80, rows: 24 };

/// A screen of which one frame is far more than a terminal's buffer holds:
/// 64 kB on Linux, less on macOS.
pub const LARGE: Size = Size {
    cols: 500,
    rows: 300,
};

/// The modes a shell expects to find.
pub const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// `lines` lines as wide as [`LARGE`], or nearly, no two alike at any place.
pub fn wide_text(lines: usize) -> String {
    let mut text = String::new();
    let mut noise = 1u32;
    for n in 1..=lines {
        write!(text, "line {n:04} ").unwrap();
        for _ in 0..47 {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            write!(text, "{noise:09x} ").unwrap();
        }
        text.push('\n');
    }
    text
}

/// The viewer, and the settings of its terminal before it was started.
pub struct Viewer {
    pub harness: Harness,
    pub before: String,
}

/// Starts `pathlamp ARGS` with `env` on a terminal of `size` with a setting
/// that is not the system's own; without a core dump. The process of the
/// harness is the viewer's.
pub fn start(args: &[&str], env: &[(String, String)], size: Size) -> Viewer {
    let script = "ulimit -c 0; /bin/stty -ixon; echo waiting; read go; exec \"$0\" \"$@\"";
    let mut all = vec!["-c", script, env!("CARGO_BIN_EXE_pathlamp")];
    all.extend(args);
    let options = Options {
        no_query: false,
        env: env.to_vec(),
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &all, size, options).unwrap();
    harness
        .wait_for(|screen| screen.contains("waiting"), TIMEOUT)
        .unwrap();
    let before = harness.settings().unwrap();
    harness.send_keys("\r").unwrap();
    Viewer { harness, before }
}

impl Viewer {
    /// Waits until `text` is on the screen.
    #[track_caller]
    pub fn wait_for(&self, text: &str) {
        self.harness
            .wait_for(|screen| screen.contains(text), TIMEOUT)
            .unwrap();
    }

    /// The settings and the modes of the terminal are what they were before
    /// the start, and what was written for that is whole.
    #[track_caller]
    pub fn assert_given_back(&self) {
        assert_eq!(self.harness.settings().unwrap(), self.before);
        assert_eq!(self.harness.modes().unwrap(), RESTORED);
        let pieces = pieces(&self.harness.output()).unwrap();
        let mut modes = BTreeMap::new();
        let (mut pushed, mut popped, mut left) = (0, 0, 0);
        for (at, piece) in pieces.iter().enumerate() {
            let Piece::Control(sequence) = piece else {
                continue;
            };
            match sequence.as_str() {
                "22;2t" => pushed += 1,
                "23;2t" => popped += 1,
                "?1049l" => left = at,
                _ => {}
            }
            if let Some(numbers) = sequence.strip_prefix('?') {
                let on = numbers.ends_with('h');
                if on || numbers.ends_with('l') {
                    for number in numbers[..numbers.len() - 1].split(';') {
                        modes.insert(number.to_owned(), on);
                    }
                }
            }
        }
        for taken in ["1049", "2004", "1000"] {
            assert!(modes.contains_key(taken), "{taken} was never on");
        }
        // The cursor is on in a shell; everything else is off.
        let wrong: Vec<_> = modes
            .iter()
            .filter(|(n, on)| **on != (*n == "25"))
            .collect();
        assert!(wrong.is_empty(), "left so: {wrong:?}");
        assert_eq!((pushed, popped), (1, 1), "titles pushed and popped");
        let after: Vec<_> = pieces[left..]
            .iter()
            .filter(|piece| matches!(piece, Piece::Text(_)))
            .collect();
        assert!(after.is_empty(), "on the shell's screen: {after:?}");
    }
}

/// `status` is that of a process that ended by itself after `signal`: 128
/// plus its number, or, after SIGQUIT, by that signal.
#[track_caller]
pub fn assert_ended_for(signal: Signal, status: &ExitStatus) {
    if signal == Signal::Quit {
        let told = status.signal();
        assert!(
            told.is_some_and(|told| told.starts_with("Quit")),
            "not ended by SIGQUIT: {status:?}"
        );
    } else {
        assert_eq!(status.signal(), None, "ended by a signal");
        assert_eq!(status.exit_code() as i32, signal.exit_status());
    }
}

/// What a terminal is sent, cut into its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Text, line ends among it.
    Text(String),
    /// `ESC [`, without those two.
    Control(String),
    /// `ESC ]`, `ESC _` or `ESC P` with its end, without the end.
    String(String),
}

/// Cuts `output` into its parts; an error for a sequence that is not whole,
/// also at the end, and for the end of a string where none is open, which is
/// what pathlamp begins with when it does not know what was cut off.
pub fn pieces(output: &[u8]) -> Result<Vec<Piece>, String> {
    let mut pieces = Vec::new();
    let mut at = 0;
    let wrong = |what: &str, at: usize| {
        let around = &output[at.saturating_sub(40)..output.len().min(at + 60)];
        Err(format!("{what} at byte {at}: {}", around.escape_ascii()))
    };
    while at < output.len() {
        let rest = &output[at..];
        let length = if rest[0] != 0x1b {
            let length = rest.iter().position(|b| *b == 0x1b).unwrap_or(rest.len());
            let Ok(text) = std::str::from_utf8(&rest[..length]) else {
                return wrong("a character is cut off", at);
            };
            if text.chars().any(|c| c.is_control() && !"\r\n".contains(c)) {
                return wrong("a control character", at);
            }
            pieces.push(Piece::Text(text.to_owned()));
            length
        } else {
            match rest.get(1) {
                Some(b'[') => {
                    let end = rest[2..].iter().position(|b| !(0x20..0x40).contains(b));
                    let Some(end) = end.filter(|end| (0x40..0x7f).contains(&rest[2 + end])) else {
                        return wrong("a sequence is cut off", at);
                    };
                    let sequence = String::from_utf8_lossy(&rest[2..=2 + end]);
                    pieces.push(Piece::Control(sequence.into_owned()));
                    end + 3
                }
                Some(b']' | b'_' | b'P') => {
                    let end = rest[2..].iter().position(|b| [0x1b, 7].contains(b));
                    let Some(end) = end.map(|end| 2 + end) else {
                        return wrong("a string is cut off", at);
                    };
                    let whole = if rest[end] == 7 {
                        rest[1] == b']'
                    } else {
                        rest.get(end + 1) == Some(&b'\\')
                    };
                    if !whole {
                        return wrong("a string is cut off", at);
                    }
                    let content = String::from_utf8_lossy(&rest[1..end]);
                    pieces.push(Piece::String(content.into_owned()));
                    end + if rest[end] == 7 { 1 } else { 2 }
                }
                _ => return wrong("no sequence pathlamp writes in one piece", at),
            }
        };
        at += length;
    }
    Ok(pieces)
}
