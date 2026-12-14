# A long line is laid out in pieces

As a reader who opens a log or a minified file of several megabytes
on one line
I want the layout to be able to lay out only the part of the line
near the screen
so that the viewer does not have to lay out the whole line to show
its first rows.

## Refinement

* **Split 2026-12-14** from
  [long-line-layout-cost](long-line-layout-cost.md) when that story
  was adjusted against the code; its "Adjusted" section has what
  exists, the measurements and the open questions (1 to 3 are about
  this half). This is the layout half, in the pure crate
  `pathlamp-layout`; the viewer half uses it.
* **Why pieces by bytes, not rows by range:** where a row starts in a
  hard-wrapped line depends on every cell before it (wide characters,
  tabs, replaced control characters), so finding a row range costs a
  pass over the line. A cut every 16 KiB of bytes costs nothing to
  find, and each piece is laid out with no knowledge of the others.
* **Nothing changes for a line of up to `PIECE_BYTES`**, which is
  every line of an ordinary file.

## Design

A new module `crates/pathlamp-layout/src/pieces.rs`, public from
`lib.rs`:

* `PIECE_BYTES`: 16 * 1024.
* `Pieces`, made by `pieces(document, options)`: the document's
  top-level blocks as pieces, in order. A block is one piece, except
  a `line` block that is laid out as its source text (`fallback.rs`:
  the last arm of `lay_out`, so not a directory entry, not a line of
  `text` spans, and not formatted, which is why the options are an
  argument) whose source is longer than `PIECE_BYTES`: that one is
  several. Only the cut blocks are stored, so the table of a file of
  a million short lines is small. It answers: the number of pieces;
  piece `i` (its block index, its byte range, its source line, the
  column of its start in characters from the start of the line,
  whether it starts its block); the pieces of a block; the piece of a
  source offset.
* **Where a line is cut:** piece `k` of a line starts at the first
  grapheme boundary at or after `k * PIECE_BYTES` bytes into it. Two
  printable ASCII bytes side by side are always a boundary, which is
  the common case and needs no scan; otherwise the boundary comes from
  the grapheme segmentation `pathlamp-text` already has (a small pure
  helper there if it lacks one). A piece is never empty; the pieces
  of a block cover its source exactly.
* **The start columns** are counted once when the table is made, one
  pass over each cut line with the standard library's character
  count. `Builder` (`builder.rs`) is seeded with a piece's position
  (`last_pos`), so that laying out a piece never counts from the
  start of the line.
* `source_lines` (`fallback.rs`) lays out a byte range of the block;
  a piece's rows have the block's id (`Line::block` is unchanged) and
  are hard-wrapped on their own when the layout wraps lines, one row
  when it does not. The blank lines above a block (`spacing`) belong
  to its first piece.
* `layout_pieces(document, &pieces, width, options, glyphs, range,
  previous)` and `heights_pieces(document, &pieces, width, options,
  glyphs, range)`: as `layout_window` and `heights_range`, with a
  range of pieces. `assemble` reuses a kept piece's lines by its
  block id and byte range. A piece's `BlockHeight` has `first_text`
  only when the piece starts its block (a step to the next block
  must not stop inside a line); the printable-ASCII measure
  (`heights.rs`, `plain_line`) reads the piece's bytes only.
* `layout`, `layout_blocks`, `layout_window`, `layout_block` and the
  three `heights` functions keep their signatures and lay out or
  measure a cut block as all its pieces in order, so the viewer and
  `pathlamp render` work unchanged on this story alone (at today's
  cost) and show what the viewer half will show.

* **Decided 2026-12-14 (P98):** seams accepted when a long line wraps;
  with wrapping off, one row per piece. Questions 3 and 4 as
  recommended.

## Acceptance criteria

- [ ] A property test: for documents with lines longer than
      `PIECE_BYTES` (ASCII, wide and combining characters, tabs,
      control characters, `\n`, `\r\n` and lone `\r` endings; short
      lines between them), wrapped and not, the pieces of every block
      cover its source exactly and in order, none is empty, every cut
      is a grapheme boundary of the line, and a document with no such
      line has one piece per block.
- [ ] A property test: on such documents `layout` equals the layouts
      of `layout_pieces` over any split of the pieces into ranges,
      put together (lines and position map), with and without a
      previous window to reuse; and `heights_pieces` gives each
      piece's count of lines, its widest line, and `first_text` only
      for a piece that starts its block.
- [ ] The layout's map properties hold on such documents
      (`crates/pathlamp-layout/tests/props.rs`, `source_wrap.rs`,
      `position_map.rs`: every cell maps to a source offset and back),
      for the whole layout and for a window of pieces that starts and
      ends inside a line; every row's `source` positions (line and
      column) equal what the store's `offset_to_pos` gives.
- [ ] Run text is sanitised in every piece (the existing sanitising
      property, on such documents).
- [ ] A cost test with no wall-clock limit that depends on the machine
      (a ratio of times or a count of work, as
      `crates/pathlamp-layout/tests/long_line_linear.rs` does): laying
      out and measuring one piece near the end of a line costs the
      same for a line of 1 MiB and of 8 MiB.
- [ ] A line of up to `PIECE_BYTES` bytes, a formatted line, a line of
      `text` spans, a directory entry and every markdown block are
      laid out as before (the existing suite passes unchanged, apart
      from tests of a single line longer than `PIECE_BYTES`, whose
      expected rows change as question 1 says).
- [ ] Docs: the module documentation of `pathlamp-layout` (`lib.rs`,
      `heights.rs`, `fallback.rs`) describes pieces; the sentence on
      `view.wrap` in `docs/configuration.md` and the user guide's
      section on long lines say what a line longer than 16 KiB looks
      like, as questions 1 and 2 were answered.

## Execution notes

* **Depends on:** Andreas's answers to questions 1 to 3 in
  [long-line-layout-cost](long-line-layout-cost.md) (what a cut looks
  like wrapped, and with wrapping off; the piece size). The criteria
  above are written for the recommended defaults.
* **Crates:** pathlamp-layout (pure, no I/O); pathlamp-text only for
  a grapheme boundary helper, if needed.
* **Files:** `crates/pathlamp-layout/src/pieces.rs` (new), `lib.rs`
  (`assemble`, `build_block`, the exports), `fallback.rs`
  (`source_lines`), `builder.rs` (the seeded position), `heights.rs`
  (`measure`, `plain_line`); tests under
  `crates/pathlamp-layout/tests/` (a new `pieces.rs`, generators in
  `common`, `props.rs`, `source_wrap.rs`, `map_compact.rs`).
* **Contract:** `docs/architecture.md` does not name the layout's
  window functions, so the new public functions extend no contract.
  No new run class, no change to `Line` or the document model.
* **Points:** 5.
* **Split roles:** yes (the layout's source mapping): one agent writes
  the failing properties and the cost test, the orchestrator checks
  them red, a second agent implements without editing them.
* **Model:** opus.

## As built

* `pieces.rs`: `Pieces` stores the number of blocks and, for each cut
  block only, the index of its first piece and the offset and column
  of each piece's start; `piece`, `of_block` and `of_offset` are
  binary searches over the cut blocks. `cut_starts` takes a mark as the
  cut when the bytes on both sides are printable ASCII and otherwise
  walks the graphemes from the previous piece's start, so making the
  table is one pass over each cut line (the columns by `chars().count()`
  between starts). A block is cut when `fallback::is_formatted` holds
  and the options have no plan (`is_source_line`): the last arm of the
  fallback, as the story says.
* `fallback.rs`: the last arm lays a `line` block out piece by piece
  (`source_piece`, one hard-wrapped logical line per piece), so
  `layout`, `layout_window` and the other whole-block functions give
  the rows `layout_pieces` gives, with no second code path.
* `builder.rs`: `Builder::set_position` seeds the position cache with a
  piece's start, so a piece never counts columns from the start of its
  line.
* `heights.rs`: a printable ASCII line longer than `PIECE_BYTES` is
  measured piece by piece from its length (`plain_measure`);
  `heights_pieces` measures a piece of a cut line from its own bytes,
  or lays that piece alone out, and drops `first_text` for a piece that
  does not start its block.
* `layout_pieces` reuses the lines of a kept piece from the previous
  window by their top-level block and the piece their source starts in
  (`Pieces::in_block`); tables and code blocks of an uncut block come
  with its one piece.
* Measured (release build, a line of 8 MiB of a 64-byte pattern, width
  100): `pieces()` 0.3 ms for ASCII and 16 ms for a line with wide and
  combining characters (the column count); one piece near the end laid
  out in 1 to 2 ms and measured in 4 µs (ASCII) or 1.5 ms; the whole
  line laid out in 0.5 to 0.8 s, as before.
* Docs: the module docs of `lib.rs`, `heights.rs`, `fallback.rs` and
  `pieces.rs`, the `wrap_lines` option, and a paragraph under "Long
  lines" in `docs/configuration.md`. The user guide has no section on
  long lines to update.
