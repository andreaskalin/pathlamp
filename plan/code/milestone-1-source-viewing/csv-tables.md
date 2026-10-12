# CSV and TSV as tables

As a reader
I want a CSV or TSV file opened as a document containing one table
so that I can browse delimited data with the same tools I use for
markdown tables.

## Refinement

* A delimited file is a document of kind `table`
  (`docs/architecture.md`, document kinds) whose only content is one
  `table` block, the same block type markdown tables use. Layout, the
  wide-table cascade and the record view therefore apply unchanged.
* Built by `codeless-source`, the crate for files that are not
  markdown. It does not pass through the markdown parser.
* Parsing uses the `csv` crate (Unlicense OR MIT; the crate markless
  uses, `research/markless.md` section 2). The dependency is recorded
  in `THIRD-PARTY.md`.
* Delimiter chosen by extension: `.csv` selects comma, `.tsv` selects
  tab. The first row becomes the table's header row.
* Rows with fewer fields than the header are padded with empty cells;
  rows with more extend the table by unnamed columns. No row is
  dropped.
* Malformed quoting (an unterminated quote) does not panic; the file
  still parses into a table block.
* Out of scope: sniffing a delimiter from file content when the
  extension is missing or wrong.

## Adjusted 2026-10-12 (orchestrator, against the code as built)

* `codeless-source` is pure: it gets the decoded text (`TextStore`)
  and parses from memory, as `codeless_source::parse` does. Reading
  the file stays in core (`doc.rs`, `parse_text`), which routes by
  extension (`.csv`, `.tsv`, any case) before the markdown and source
  checks. `fs.classify` and `codeless-fs`'s classes say `table` for
  the same files, so the directory view and `doc.open` agree.
* The table block has the shape markdown's has (read
  `codeless-markdown`'s table code and its tests first): the same
  children, `alignments` (all default) and `widths` computed the same
  way, so layout, the cascade and the record view need no change.
* Source ranges: a cell's range covers its field as written in the
  file, quotes included; its text is the field's value, unquoted and
  with `""` read as `"`. A row's range covers its record without the
  terminator. An empty cell added as padding has an empty range at the
  end of its row. Property test: every cell range lies inside its
  row's range, rows are in order and do not overlap, and for an
  unquoted field the text equals the source slice.
* The `csv` crate gives no file offsets per field; `csv-core` (same
  repository, same licence) does the same state machine a byte at a
  time and may be used instead of, or with, `csv`. Whichever is used
  is recorded in `THIRD-PARTY.md`, and `cargo deny check` passes. No
  hand-written quote parser.
* A line break inside a quoted field is part of the field; in the
  cell's text it is shown as a space (a table cell is one line).
* An empty file is a `table` document with no blocks. A file with only
  a header has a table with no body rows.
* Walk through `codeless data.csv` in a terminal: the table is drawn,
  `x` opens the record view, a wide file takes the cascade.
* Out of scope, noted for the backlog if it shows: a very large file
  (the whole table is one block and is laid out at once).

## Acceptance criteria

- [x] `codeless run doc.parse path=data.csv` returns a document of
      kind `table` containing exactly one table block, with rows and columns matching its comma-separated
      fields.
- [x] A `.tsv` file parses using tab as the delimiter.
- [x] The first row becomes the table's header row.
- [x] A quoted field containing a comma (`"a,b"`) parses as one
      field, not two.
- [x] Malformed quoting in a CSV file does not panic; the file still
      parses into a table block.

## Execution notes

* **Crates:** codeless-source, codeless-model.
* **Commands:** doc.parse (kind `table`).
* **Depends on:** source-documents, markdown/milestone-3.
* **Model:** sonnet.

## As built (2026-10-12)

* `crates/codeless-source/src/table.rs` (`is_table`, `parse_table`),
  on `csv-core` alone; routed in core's `parse_text` before markdown;
  `codeless-fs` has `Class::Table`, and `fs.classify` says `table`.
* An empty cell, written or padded, has no span, as in a markdown
  table; the ruling about an empty range has nothing to attach to. The
  model has no range per row; the property test checks the cells.
* Blank lines are not records (`csv-core` skips them). A quote in the
  middle of a field is text. An unterminated quote takes the rest of
  the file into one field.
* Walked through by the orchestrator in `tmux`: the table, the record
  view of the cursor's row, and sideways scrolling of a 30-column file
  with the first column frozen all work as for a markdown table.
* Mutants on the diff: 28, none missed (2 loop).

