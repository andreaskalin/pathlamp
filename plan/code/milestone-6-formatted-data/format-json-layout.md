# JSON formatted, with every line mapped to the file

## Refinement

As a reader of JSON a program wrote on one line
I want it shown indented, one value per line
so that I can read its structure.

* The draft of 2026-12-13, kept for the record: a pure formatter with
  a map from every formatted position to the source offset; two spaces
  of indent; `{}` and `[]` stay as they are; strings never re-escaped;
  plugged into the layout "the way wrapping does"; invalid JSON shows
  the original and a message; property tests.

## Adjusted (2026-12-14, against the code)

**Split on 2026-12-14**: the tokenizer and the rows are
[format-json-plan.md](format-json-plan.md). This story is the layout:
a `line` block drawn as that plan's rows, and the position map that
comes out. The command and the message for invalid text are
view-format-command's.

* **What exists and is reused.**
  * `crates/pathlamp-layout/src/fallback.rs`: `lay_out` sends a `line`
    block of token spans (a source document's) or without spans (a
    text document's) to `source_lines`, between
    `b.set_hard_wrap(b.wraps_lines())` and `set_hard_wrap(false)`.
    That is the place: with a plan in the options, such a block goes
    to the new `format::lay_out` instead. A `line` block with an
    `entry` (a directory's) or with `text` spans (coloured input,
    `is_text_line`) is never formatted.
  * `crates/pathlamp-layout/src/builder.rs`: `Builder::push(g, range,
    class, link)` sanitises, expands tabs and records the unit; every
    grapheme of a piece goes through it, so **a formatted row is
    sanitised exactly as a source line is** (hard rule). `Prefix` is
    text with no source at the start of a line (`prefix_parts`); an
    `Item` has `mapped: bool`, so a cell with no source inside a line
    exists too (`code.rs` uses it for the gutter, `unmapped`).
  * `crates/pathlamp-layout/src/map.rs`: nothing new is needed. A
    prefix unit has `source: None`; `to_source` of its cells is
    `None`; white space that is in no unit "maps to the text that
    follows", the rule wrapping already has.
  * `LayoutOptions` (`lib.rs`) is cloned per block (`build_block`) and
    compared for reuse (`DocView::keep` in
    `crates/pathlamp-tui/src/window.rs`), so the new field is
    `format: Option<Arc<pathlamp_data::Plan>>`: cheap to clone, equal
    by value.
  * `crates/pathlamp-layout/src/heights.rs`: `measure` has a fast path
    (`plain_line`) that reads a printable-ASCII line's height off its
    bytes. With a plan it must count rows instead
    (`Plan::row_count`, and for each row the cells of its indent and
    pieces against the width), or the viewer's window and its lines
    disagree.
* **What the story got wrong or left open.**
  * **The wrap of a formatted row is new builder work.** A row wider
    than the width (a long string) is broken hard, as a source line
    is, and its continuation rows hang at the row's indent. The
    builder has prefixes only with the soft wrap (`set_wrap`, which
    drops white space at the break) and the hard wrap only without
    prefixes (`set_hard_wrap`). The story adds the combination. With
    `wrap_lines` off (chopped, `view.hscroll`), a row is one line
    however wide.
  * **Highlighting does not "keep working" by itself for the files
    this is for.** Token colours are painted by the client from the
    highlighter's spans, by source range, so on a line the
    highlighter read they follow the rows for free. But a line longer
    than `source.long_line_threshold` (20 000 bytes) is never
    highlighted (P49), and that is every minified file of size. So a
    formatted row's runs carry a class from the piece: `Key` and
    `String`, `Number`, `Constant` give the `token.*` class the
    highlighter gives the same text on a short line (find it with a
    test on `crates/pathlamp-highlight`; `token.string`,
    `token.number`, `token.constant` exist in the themes);
    `Punctuation` and `Plain` give `text`.
  * **The indent**: two spaces per depth, at most 64 levels, class
    `prefix` (the class a hanging indent has). The space after a
    key's colon (`space_before`) is one unmapped cell of class `text`
    (question 11 in [notes.md](notes.md)).
  * **Lines and blocks.** Every row of a source line is a `Line` of
    that line's block; `Line::source` runs from the row's first piece
    to its last; a row without pieces (an empty source line) is as an
    empty line is today. A JSON Lines record is followed by one blank
    row (a spacer with no source, as `spacing::blank_lines` makes
    them above blocks) unless it is the last line; a `broken` row is
    the line as written behind a `!` and a space (class
    `format.broken`, unmapped).
  * **"Invalid JSON shows the original"** is not the layout's: the
    core has no plan for invalid text (view-format-command), so the
    layout is never asked.
* **Files touched:** `crates/pathlamp-layout/src/lib.rs`
  (`LayoutOptions::format`, its default `None`, the crate docs'
  class table), `fallback.rs` (the branch), `format.rs` (new),
  `builder.rs` (hard wrap with a hanging prefix; an unmapped cell
  inside a line), `heights.rs`, `Cargo.toml` (`pathlamp-data`;
  `serde_json` as a dev-dependency); tests
  `crates/pathlamp-layout/tests/format_json.rs`,
  `format_json_props.rs`, `format_heights.rs`.
* **Split roles: yes** (layout's source mapping). The first agent
  writes the tests below as `red:` commits against the pinned API
  (`LayoutOptions::format`, `pathlamp_data::plan`); the second
  implements and may not edit them.

## Acceptance criteria

- [ ] A one-line JSON document laid out with its plan gives one value
      per row, indented two spaces per depth; `{}` and `[]` stay on
      their row; a snapshot of a small document at width 80.
- [ ] **Every row maps to the part of the file it shows** (property
      test, red first): for a generated JSON text, each cell with a
      source shows the character at that offset (`to_source`), cells
      of the indent and of the space after a colon map to nothing,
      every byte of every piece is shown exactly once and in source
      order over the whole layout, and `to_cell(to_source(c))` is `c`
      or a cell to its left on the same line.
- [ ] **Formatting changes no value** (property test): the text of
      the layout's lines at a very large width parses to the same
      value as the source.
- [ ] At a narrow width a row wider than the width is broken at the
      width and its continuation rows start at the row's indent; with
      `wrap_lines` off it is one line.
- [ ] `heights` and `heights_range` give, for every block, the number
      of lines `layout` gives it, at several widths, wrapped and
      chopped (property test); `layout_window` over a range equals
      that range of the full layout.
- [ ] A control character and a tab inside a JSON string are drawn as
      in an unformatted line (sanitised, expanded), and the map
      accounts for them.
- [ ] A formatted row's string, number and literal runs have the
      `token.*` classes the highlighter gives them on a short line.
- [ ] JSON Lines: each line's rows, one blank row between records, a
      broken line as written behind `!`.
- [ ] With `LayoutOptions::format` at `None` every existing layout
      test passes unchanged.

## Execution notes

* **Depends on:** format-json-plan.
* **Points:** 6.
* **Split roles:** yes (layout's source mapping).
* **Model:** opus.

## As built

* **`format.rs`** (new, `crates/pathlamp-layout/src/`): `lay_out`
  draws a `line` block as `Plan::rows`. Each row is one logical line of
  the builder; every grapheme of a piece goes through `Builder::push`
  (sanitised, tabs expanded, mapped). The indent is a `Prefix` of
  `2 * min(depth, 64)` spaces, class `prefix`, on the first line and on
  every continuation line. A broken JSON Lines row has `! ` (class
  `format.broken`) on its first line and two spaces (class `prefix`) on
  its continuation lines. A row without pieces is `begin`/`end` over the
  block's source, the empty line it is today.
* **The space after a colon** is drawn only for a piece that is not the
  first of its row (`k > 0 && space_before`): a line that starts after a
  colon in an indented file has no leading space.
* **JSON Lines blank row**: it goes *above* every line after the first
  and belongs to that line's block (as `spacing::blank_lines` makes
  blank lines above blocks), with an empty source at the line's start.
  So "no blank after the last record" needs no look ahead, and a window
  or height of one block is self-contained.
* **Builder** (`builder.rs`): `Wrapping` has a `Breaking` (`Soft`,
  `Hard`, `Never`); `set_hanging(first, next, wrap)` breaks hard behind
  prefixes (`Hard`), or not at all (`Never`, chopped, one line behind
  `first`); `end` uses `hard_wrap_items` for both. `push_unmapped(g, at,
  class)` adds an item with `mapped: false` and source `at..at` (the
  offset of what follows, where a continuation line it starts starts).
  `Builder::format()` gives the options' plan.
* **Fallback** (`fallback.rs`): `is_formatted(block)` (a `line` block,
  no entry, children or rows, spans none or all `token`); with a plan
  such a block goes to `format::lay_out` in the branch that lays out
  source text.
* **Heights** (`heights.rs`): with a plan and a formattable block,
  `format::measure` counts lines from the rows when the line is printable
  ASCII (cells = piece bytes + spaces; per row `ceil(cells / room)`,
  room = `max(width - prefix, 1)`, as `hard_wrap_items` fills it); any
  other line is laid out by the builder and summarised. A unit test in
  `format.rs` checks the fast count against the builder at widths 0..12,
  where the indent fills or passes the width.
* **Complexity**: layout and height of a formatted line are linear in
  its bytes (one `Plan::rows` pass, one push per grapheme, one hard-wrap
  pass per row; `Builder::pos` resolves increasing offsets from the
  last one). Rows are still built whole per block, as the notes'
  "one row-rich block" says.
* Nothing changed in `pathlamp-data`; no contract changed.
