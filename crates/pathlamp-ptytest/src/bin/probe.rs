//! `pathlamp-pty-probe`: a fixture for the harness's own tests, standing
//! in for pathlamp where pathlamp cannot yet react to keys, resizes or
//! signals. It writes plain text only, one line per event:
//!
//! * `size COLSxROWS` at start and after every `SIGWINCH`;
//! * `key a`, `key ^C`, `csi 1;5A`, `esc x`, `byte ff` for input,
//!   reassembling escape sequences however they are split across reads;
//! * `tstp: stopping` on `SIGTSTP`, then it stops itself, and prints
//!   `resumed` once continued; `cont` on every `SIGCONT`.
//!
//! `q` ends it with status 0. It accepts `--no-query`, which the harness
//! passes by default, and ignores it.

use std::io::{self, Read, Write};
use std::process::ExitCode;

use pathlamp_platform::signals::{self, Signal};
use pathlamp_platform::tty;

fn main() -> ExitCode {
    if std::env::args().skip(1).any(|arg| arg != "--no-query") {
        eprintln!("usage: pathlamp-pty-probe [--no-query]");
        return ExitCode::from(2);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pathlamp-pty-probe: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let _raw = tty::raw_mode()?;
    // Listen before the first report, so no resize can fall between.
    let listener = signals::listen(&[Signal::Winch, Signal::Tstp, Signal::Cont])?;
    report_size()?;
    std::thread::spawn(move || report_signals(listener));
    let mut decoder = Decoder::default();
    let mut stdin = io::stdin().lock();
    let mut buffer = [0; 64];
    loop {
        let n = stdin.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        for &byte in &buffer[..n] {
            if decoder.state == State::Ground && byte == b'q' {
                return Ok(());
            }
            if let Some(event) = decoder.feed(byte) {
                say(&event)?;
            }
        }
    }
}

fn report_size() -> io::Result<()> {
    let size = tty::size()?;
    say(&format!("size {}x{}", size.cols, size.rows))
}

fn report_signals(listener: signals::Listener) -> io::Result<()> {
    for signal in listener {
        match signal {
            Signal::Winch => report_size()?,
            Signal::Tstp => {
                say("tstp: stopping")?;
                signals::stop_self()?;
                say("resumed")?;
            }
            Signal::Cont => say("cont")?,
            Signal::Hup | Signal::Int | Signal::Quit | Signal::Term | Signal::Kill => {}
        }
    }
    Ok(())
}

/// One line; raw mode has no output processing, so the line ends in
/// an explicit carriage return.
fn say(line: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    write!(stdout, "{line}\r\n")?;
    stdout.flush()
}

#[derive(Debug, Default, PartialEq)]
enum State {
    #[default]
    Ground,
    Escape,
    Csi(String),
}

/// Turns input bytes into event lines, keeping a partial escape
/// sequence across calls.
#[derive(Default)]
struct Decoder {
    state: State,
}

impl Decoder {
    fn feed(&mut self, byte: u8) -> Option<String> {
        match std::mem::take(&mut self.state) {
            State::Ground if byte == 0x1b => {
                self.state = State::Escape;
                None
            }
            State::Ground => Some(format!("key {}", visible(byte))),
            State::Escape if byte == b'[' => {
                self.state = State::Csi(String::new());
                None
            }
            State::Escape => Some(format!("esc {}", visible(byte))),
            State::Csi(mut params) => match byte {
                0x20..=0x3f => {
                    params.push(char::from(byte));
                    self.state = State::Csi(params);
                    None
                }
                0x40..=0x7e => Some(format!("csi {params}{}", char::from(byte))),
                _ => Some(format!("csi {params} broken by {}", visible(byte))),
            },
        }
    }
}

/// A byte as printable text: itself, `^X` for a control, `byte ff` above
/// ASCII.
fn visible(byte: u8) -> String {
    match byte {
        0x20..=0x7e => char::from(byte).to_string(),
        0x7f => "^?".into(),
        0x00..=0x1f => format!("^{}", char::from(byte + 0x40)),
        _ => format!("byte {byte:02x}"),
    }
}
