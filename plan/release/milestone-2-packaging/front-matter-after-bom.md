# Front matter is found after a byte order mark

As a reader of a file written on Windows
I want its front matter left out as in any other file
so that it is not shown as a rule and a heading.

## Refinement

* **Found 2026-12-23** by the test writer of escaped-pipe-above-table; older.
* A file that starts with U+FEFF and then `---` / `a: 1` / `---`: the front
  matter is shown as a rule and a heading, `a: 1`. Without the mark it is
  recognised. `front_matter_end` in
  `crates/pathlamp-markdown/src/blocks.rs`.
* Look at the same time whether the mark hides anything else at the start of
  a file: the kind found for a file, `#!` in a script, a heading or a table
  on the first line, YAML and JSON data.

## Acceptance criteria

- [x] Front matter after a byte order mark is what it is without, with LF and
      CRLF; every place in the document counts the mark's bytes.
- [x] What else the mark hides at the start is right too, or a story of its
      own.

## Execution notes

* **Crates:** pathlamp-markdown, perhaps pathlamp-source. **Split roles**
  (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes (2026-12-23)

**Red:** front matter (`front_matter_mark.rs` in markdown and layout; it
starts after the mark, at byte 3, as every block does), `#!` after the mark
(`pathlamp-source/tests/detect.rs`), and CSV or TSV, where the mark is part
of the first field and a quoted first field is split at its comma
(`pathlamp-source/tests/table.rs`). The last two go beyond "Crates: markdown".

**Right today:** headings, lists, quotes, alerts, code, tables and footnotes
on the first line of markdown (table rows: cells-without-leading-pipe); mode
lines; JSON, JSON Lines and XML. There is no YAML data reader.

**Not in the red tests, for a story** (pathlamp-core): a markdown file
without an extension that starts with a byte order mark opens as plain text.
`sniff_markdown` in `crates/pathlamp-core/src/commands/doc.rs` compares the
first line with `---`, or looks for a `#` heading, with the mark still there.
Passing over one U+FEFF there is the whole fix; test it through `doc.open`,
with front matter and with a heading.

## Settled by the orchestrator (2026-12-24)

* Front matter after the mark starts at byte 3, column 2, like every block.
* `#!` and CSV after the mark are part of this story, as the tests have it.
* So is `sniff_markdown` in `crates/pathlamp-core/src/commands/doc.rs`: a file
  without an extension that starts with the mark and then `---` or a heading
  opens as plain text. Red test through `doc.open` by the implementer.

## Implementer's notes (2026-12-23)

One helper, `byte_order_mark_len` in `pathlamp-text`, passes over the mark for
front matter, the walk over a line's prefix (`prefix.rs`), `#!`, CSV and TSV,
and `sniff_markdown`. `pathlamp-data` keeps its own constant: it depends on no
other crate. One mark is passed over, not two.

In the probe described in cells-without-leading-pipe, all front matter found
after a mark, and the blocks after it, are what `main` gives without the mark,
three bytes on.

**Verified (orchestrator, 2026-12-24):** one branch with its neighbours
(cells-without-leading-pipe, front-matter-after-bom, smoke-test-busy): `xtask
red` passed; full `xtask ci` passed. The acceptance tests are unchanged by the
implementer; the diff was read by the orchestrator. `anchor_literal`'s search
and `code_end` stay: a paragraph above a table with definitions and then an
underline still reaches them.
