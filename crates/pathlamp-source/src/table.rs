//! Delimited text to a `table` document.

use csv_core::{ReadFieldResult, Reader, ReaderBuilder};
use pathlamp_model::{Alignment, Block, BlockKind, Document, DocumentKind, INITIAL_REVISION};
use pathlamp_model::{Span, SpanKind};
use pathlamp_text::{Range, TextStore, WidthOptions, byte_order_mark_len, width_of};

/// Bytes of a field's value read per call of the CSV reader.
const CHUNK: usize = 4096;

/// The most cells that a table's records are filled up with, for each byte
/// of the table: a record of very many fields over very many records of one
/// is a small file that misses their product. An ordinary file is far below:
/// with ten columns, every record may be one field. The markdown parser has
/// the same rule for the rows of its tables, with a number of its own.
const FILLED_PER_BYTE: usize = 8;

/// One field: where it is written, with its quotes, and its value.
struct Field {
    start: usize,
    end: usize,
    value: String,
}

/// The delimiter of a delimited file, by extension.
fn delimiter(path: &str) -> Option<u8> {
    let ext = std::path::Path::new(path).extension()?.to_str()?;
    if ext.eq_ignore_ascii_case("csv") {
        Some(b',')
    } else if ext.eq_ignore_ascii_case("tsv") {
        Some(b'\t')
    } else {
        None
    }
}

/// Whether `path` names a delimited file, which opens as a `table`
/// document: `.csv` or `.tsv`, in any case.
pub fn is_table(path: &str) -> bool {
    delimiter(path).is_some()
}

/// A document of kind `table` for the delimited `text`: one `table`
/// block whose rows are the records, the first being the header. A cell
/// is one `text` span over its field as written, quotes included, whose
/// text is the field's value, line breaks shown as spaces; an empty cell
/// has no span. The header row has a cell for every column of the widest
/// record. The other rows are filled up to it too, unless that takes more
/// than [`FILLED_PER_BYTE`] cells for each byte of the table; then each has
/// the fields it has written, empty ones too. An empty file has no block.
/// The delimiter comes from the extension of `path`.
pub fn parse_table(path: &str, text: TextStore) -> Document {
    let delimiter = delimiter(path).unwrap_or(b',');
    let records = records(text.text(), delimiter);
    let columns = records.iter().map(Vec::len).max().unwrap_or(0);
    let mut blocks = Vec::new();
    if let (Some(first), Some(last)) = (
        records.first().and_then(|r| r.first()),
        records.last().and_then(|r| r.last()),
    ) {
        let pos = |offset| {
            text.offset_to_pos(offset)
                .expect("field bound is a boundary")
        };
        let source = Range {
            start: pos(first.start),
            end: pos(last.end),
        };
        // A field that is written has a cell either way, so only the
        // records after the header can miss any.
        let missing: usize = records[1..].iter().map(|r| columns - r.len()).sum();
        let fill = missing <= FILLED_PER_BYTE * (last.end - first.start);
        let rows = records
            .iter()
            .enumerate()
            .map(|(i, record)| {
                let mut row: Vec<Vec<Span>> = record
                    .iter()
                    .map(|field| {
                        if field.value.is_empty() {
                            return Vec::new();
                        }
                        let range = Range {
                            start: pos(field.start),
                            end: pos(field.end),
                        };
                        vec![Span::new(SpanKind::Text, range, field.value.clone())]
                    })
                    .collect();
                if fill || i == 0 {
                    row.resize(columns, Vec::new());
                }
                row
            })
            .collect();
        let widths = natural_widths(&records, columns);
        let mut block = Block::new(
            BlockKind::Table {
                alignments: vec![Alignment::None; columns],
                widths,
            },
            source,
        );
        block.rows = rows;
        blocks.push(block);
    }
    Document::new(
        path,
        DocumentKind::Table,
        path,
        INITIAL_REVISION,
        text,
        blocks,
    )
}

/// The display width of the widest value in each of the `columns`, in one
/// pass over the fields: `records` need not have them all.
fn natural_widths(records: &[Vec<Field>], columns: usize) -> Vec<usize> {
    let mut widths = vec![0; columns];
    for record in records {
        for (widest, field) in widths.iter_mut().zip(record) {
            *widest = (*widest).max(width_of(&field.value, WidthOptions::default()));
        }
    }
    widths
}

/// The records of `text`; blank lines are not records, and a byte order
/// mark is no part of the first field. Neither is one more before the first
/// record, which the CSV reader leaves out of the value: it does so with the
/// first input it is given.
fn records(text: &str, delimiter: u8) -> Vec<Vec<Field>> {
    let bytes = text.as_bytes();
    let mut reader = ReaderBuilder::new().delimiter(delimiter).build();
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut at = byte_order_mark_len(text);
    loop {
        if record.is_empty() {
            at = after_blank_lines(bytes, at);
            if at >= bytes.len() {
                break;
            }
        }
        let start = if records.is_empty() && record.is_empty() {
            after_blank_lines(bytes, at + byte_order_mark_len(&text[at..]))
        } else {
            at
        };
        let (field, next, record_end) = field(&mut reader, bytes, at, start);
        at = next;
        record.push(field);
        if record_end {
            records.push(std::mem::take(&mut record));
        }
    }
    records
}

/// The first offset from `at` on that is not of a line end.
fn after_blank_lines(bytes: &[u8], at: usize) -> usize {
    let blank = bytes[at..]
        .iter()
        .take_while(|b| matches!(b, b'\r' | b'\n'));
    at + blank.count()
}

/// The field that is read from `at` on and starts at `start`, the offset
/// after it and whether it ends its record.
fn field(reader: &mut Reader, bytes: &[u8], mut at: usize, start: usize) -> (Field, usize, bool) {
    let mut value = Vec::new();
    let mut chunk = [0; CHUNK];
    loop {
        let (result, consumed, written) = reader.read_field(&bytes[at..], &mut chunk);
        value.extend_from_slice(&chunk[..written]);
        at += consumed;
        match result {
            ReadFieldResult::OutputFull | ReadFieldResult::InputEmpty => {}
            ReadFieldResult::Field { record_end } => {
                // A field read from input that was cut off by the end of
                // the text consumed no delimiter or terminator.
                let end = if consumed > 0 { at - 1 } else { at };
                let field = Field {
                    start,
                    end,
                    value: one_line(&value),
                };
                return (field, at, record_end);
            }
            ReadFieldResult::End => {
                let field = Field {
                    start,
                    end: at,
                    value: one_line(&value),
                };
                return (field, at, true);
            }
        }
    }
}

/// A field's value with each line break shown as one space.
fn one_line(value: &[u8]) -> String {
    let text = String::from_utf8_lossy(value);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push(' ');
            }
            '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}
