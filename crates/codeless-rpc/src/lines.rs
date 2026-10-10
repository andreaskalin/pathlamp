//! Reading request lines with a length limit.

use std::io::{self, BufRead};

use codeless_command::Error;

/// What [`read_bounded_line`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// End of input, nothing read.
    Eof,
    /// A line, without its line ending, is in the buffer.
    Complete,
    /// The line was longer than the limit; it was discarded to its end
    /// and the buffer is empty.
    TooLong,
}

/// The response line for a request line over the limit: `id` is null.
pub fn request_too_large_response() -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": null,
        "error": Error::request_too_large(),
    })
    .to_string()
}

/// Reads the next line of `reader` into `line` (cleared first), without
/// its `\n` or `\r\n`. A line longer than `limit` bytes (the ending
/// not counted) is read to its end and dropped chunk by chunk, so the
/// buffer never holds more than `limit + 2` bytes.
pub fn read_bounded_line(
    reader: &mut impl BufRead,
    line: &mut Vec<u8>,
    limit: usize,
) -> io::Result<Line> {
    line.clear();
    let mut discarding = false;
    let mut seen = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(match (discarding, seen) {
                (true, _) => Line::TooLong,
                (false, true) => finish(line, limit),
                (false, false) => Line::Eof,
            });
        }
        seen = true;
        let end = chunk.iter().position(|&b| b == b'\n');
        let content = &chunk[..end.unwrap_or(chunk.len())];
        let used = end.map_or(chunk.len(), |i| i + 1);
        if !discarding {
            // Room for the content, plus a `\r` that is part of the ending.
            if line.len() + content.len() > limit + 1 {
                discarding = true;
                line.clear();
            } else {
                line.extend_from_slice(content);
            }
        }
        reader.consume(used);
        if end.is_some() {
            return Ok(if discarding {
                Line::TooLong
            } else {
                finish(line, limit)
            });
        }
    }
}

/// Drops a trailing `\r` and checks the length against `limit`.
fn finish(line: &mut Vec<u8>, limit: usize) -> Line {
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    if line.len() > limit {
        line.clear();
        return Line::TooLong;
    }
    Line::Complete
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Cursor, Read};

    use super::*;

    fn read(input: &[u8], limit: usize) -> Vec<(Line, Vec<u8>)> {
        let mut reader = BufReader::with_capacity(7, Cursor::new(input.to_vec()));
        let mut out = Vec::new();
        let mut line = Vec::new();
        loop {
            let found = read_bounded_line(&mut reader, &mut line, limit).unwrap();
            if found == Line::Eof {
                return out;
            }
            out.push((found, line.clone()));
        }
    }

    #[test]
    fn lines_come_without_their_endings() {
        let got = read(b"ab\ncd\r\n\nlast", 10);
        let lines: Vec<&[u8]> = got.iter().map(|(_, l)| l.as_slice()).collect();
        assert_eq!(lines, [&b"ab"[..], b"cd", b"", b"last"]);
        assert!(got.iter().all(|(found, _)| *found == Line::Complete));
    }

    #[test]
    fn a_line_of_exactly_the_limit_is_accepted_with_either_ending() {
        for ending in ["\n", "\r\n", ""] {
            let rest = if ending.is_empty() { "" } else { "next\n" };
            let input = format!("{}{ending}{rest}", "x".repeat(20));
            let got = read(input.as_bytes(), 20);
            assert_eq!(got[0], (Line::Complete, vec![b'x'; 20]), "{ending:?}");
            if !ending.is_empty() {
                assert_eq!(got[1], (Line::Complete, b"next".to_vec()));
            }
        }
    }

    #[test]
    fn one_byte_over_the_limit_is_too_long_and_the_next_line_reads() {
        for ending in ["\n", "\r\n"] {
            let input = format!("{}{ending}next\n", "x".repeat(21));
            let got = read(input.as_bytes(), 20);
            assert_eq!(got[0], (Line::TooLong, vec![]), "{ending:?}");
            assert_eq!(got[1], (Line::Complete, b"next".to_vec()));
            assert_eq!(got.len(), 2);
        }
    }

    #[test]
    fn a_too_long_line_at_end_of_input_is_reported_once() {
        let got = read(&[b'x'; 100], 20);
        assert_eq!(got, [(Line::TooLong, vec![])]);
    }

    /// 64 MiB of one line, then a short one, from a generator.
    struct Endless {
        left: usize,
        tail: Vec<u8>,
    }

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.left > 0 {
                let n = buf.len().min(self.left);
                buf[..n].fill(b'x');
                self.left -= n;
                return Ok(n);
            }
            let n = buf.len().min(self.tail.len());
            buf[..n].copy_from_slice(&self.tail[..n]);
            self.tail.drain(..n);
            Ok(n)
        }
    }

    #[test]
    fn memory_for_an_over_long_line_stays_near_the_limit() {
        let limit = 1024;
        let source = Endless {
            left: 64 << 20,
            tail: b"\nnext\n".to_vec(),
        };
        let mut reader = BufReader::with_capacity(8192, source);
        let mut line = Vec::new();
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, limit).unwrap(),
            Line::TooLong
        );
        assert!(line.capacity() <= 2 * (limit + 8192), "{}", line.capacity());
        assert_eq!(
            read_bounded_line(&mut reader, &mut line, limit).unwrap(),
            Line::Complete
        );
        assert_eq!(line, b"next");
        assert!(line.capacity() <= 2 * (limit + 8192));
    }
}
