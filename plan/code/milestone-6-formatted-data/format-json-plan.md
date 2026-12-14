# JSON into rows: the tokenizer and the plan

## Refinement

As a developer of the formatted view
I want JSON text turned into rows that each name the part of the text
they show
so that the layout can draw them and nothing ever has to guess where a
row came from.

* Split off format-json-layout on 2026-12-14: this is the part that
  needs none of the layout's types. It is pure text in, data out.
* The rows are the contract between this story and the layout
  (format-json-layout), the copy (format-copy-source) and XML
  (format-xml-layout), which adds a second producer of the same rows.

## Adjusted (2026-12-14, against the code)

* **What exists and is reused.** Nothing formats or tokenizes JSON
  with offsets today: `serde_json` (a workspace dependency) parses to
  values and gives no source positions. It is the oracle of the
  property tests, as a dev-dependency (`pathlamp-source` already has
  it so). Positions are byte offsets into `TextStore::text()`, which
  is always valid UTF-8 (an invalid byte is U+FFFD already,
  `crates/pathlamp-text/src/store.rs`).
* **Where it lives.** A new pure crate `crates/pathlamp-data/`
  (question 1 in [notes.md](notes.md); the orchestrator writes the
  crate table row first). It depends on nothing of the workspace. If
  Andreas prefers no new crate, the same files are a module
  `crates/pathlamp-layout/src/format/`.
* **Proposed shape** (the orchestrator pins the names before
  format-json-layout's red commits; change them here if the code
  wants otherwise, not there):

  ```rust
  pub enum Kind { Json, JsonLines }            // format-xml-layout adds Xml
  impl Kind {
      /// By the detected language (`json`), the extension (`.jsonl`,
      /// `.ndjson`), or, with neither, the first character of `text`.
      pub fn of(path: &str, language: Option<&str>, text: &str) -> Option<Kind>;
  }
  pub struct Stopped { pub offset: usize, pub message: String }
  /// One pass over the whole text: is it valid, and at what depth
  /// does each line start.
  pub fn plan(text: &str, kind: Kind) -> Result<Plan, Stopped>;
  impl Plan {
      pub fn kind(&self) -> Kind;
      /// The rows of source line `line` (from 1), whose text without
      /// its terminator is `text[range]`.
      pub fn rows(&self, text: &str, line: usize, range: Range<usize>) -> Vec<Row>;
      /// How many rows `rows` would give, without building them.
      pub fn row_count(&self, text: &str, line: usize, range: Range<usize>) -> usize;
      /// The bytes of the longest line that splits into 2+ rows; 0
      /// when none does (what `format.auto_min_line` is compared with).
      pub fn longest_split_line(&self) -> usize;
  }
  pub struct Row { pub depth: usize, pub pieces: Vec<Piece>, pub broken: bool }
  pub struct Piece { pub range: Range<usize>, pub class: Class, pub space_before: bool }
  pub enum Class { Key, String, Number, Constant, Punctuation, Plain }
  ```

* **The rules of a row.**
  * Tokens: `{ } [ ] : ,`, strings, numbers, `true`, `false`, `null`.
    White space between tokens is in no piece.
  * A new row starts after `{` and `[` (unless the container closes on
    the same source line with nothing but white space inside: `{}`
    and `[]` stay one piece row), after `,`, and before the `}` or
    `]` of a container that is not empty. A key, its colon and the
    first token of its value share a row (`"a": {`); the value's
    first piece has `space_before`.
  * **A row never spans two source lines; every source line gives at
    least one row** (an empty line: one row without pieces). So the
    plan keeps one number per line, the depth it starts at, and a
    line's rows depend on that line's text and that number only.
  * `depth` counts open containers; a closing bracket has its
    opener's depth.
  * A string is one piece over its source bytes, quotes included:
    never unescaped, never re-escaped.
  * **Validity** is the JSON grammar (RFC 8259) for one value, with
    white space around it and one leading U+FEFF allowed. Anything
    else is `Stopped` at the first offending byte, with a message in
    our own words (`expected , or }`): the message never quotes the
    file, so it needs no sanitising.
  * **JSON Lines**: every line that is not blank is checked alone as
    one value and starts at depth 0; `plan` never fails; a line that
    does not check gives one row with `broken: true` and one `Plain`
    piece over the whole line. A JSON Lines plan stores nothing per
    line, so it costs nothing for a large log.
  * **No recursion.** A file of a million `[` must not overflow the
    stack: the nesting is a counter and a small stack of container
    kinds on the heap.
* **Stale in the draft:** "a map from every formatted position to the
  source offset" is not a second map: a piece is its source range, and
  the layout's position map carries it to the cells
  (format-json-layout).
* **Files touched:** `crates/pathlamp-data/` (new: `Cargo.toml`,
  `src/lib.rs`, `src/kind.rs`, `src/json.rs`, `src/plan.rs`,
  `tests/json.rs`, `tests/json_props.rs`, `tests/purity.rs` as
  `crates/pathlamp-layout/tests/purity.rs` checks for I/O modules),
  the workspace `Cargo.toml` (member and dependency line).
* **Split roles:** no. The crate is new and pure; the source mapping
  of the layout is format-json-layout's.

* **Contracts written 2026-12-14 (P97)**: the crate table row of
  `pathlamp-data` and the pure-crate lists in `docs/architecture.md`
  and `CLAUDE.md`. Left to this story, because `xtask/tests/release.rs`
  checks the list against the workspace: `pathlamp-data` in
  `docs/releasing.md`'s list of published crates, before
  `pathlamp-layout`.

## Acceptance criteria

- [x] `plan` accepts exactly what `serde_json` accepts as one JSON
      value (property test over generated values, written compact and
      indented, with white space and line ends put between tokens),
      and for invalid text stops at an offset inside the text with a
      message (unit tests: truncated, a stray byte, a trailing comma,
      two values).
- [x] The rows of a text, their pieces joined (a space where
      `space_before`), parse to the same value as the text (property
      test, red first).
- [x] Every byte of the text that is not white space between tokens is
      in exactly one piece, pieces are in source order, and no row
      holds bytes of two source lines (property test, red first).
- [x] `row_count` equals `rows(..).len()` for every line (property
      test).
- [x] A text of 100 000 nested `[` and their `]` gets a plan without
      a stack overflow.
- [x] JSON Lines: a broken line is one `broken` row over the whole
      line, the lines around it are formatted, and `plan` is `Ok`.
- [x] `Kind::of`: `json` by language; `.jsonl` and `.ndjson`; with no
      language, by the first character that is not white space.
- [x] The crate does no I/O (the purity test).

## Execution notes

* **Depends on:** the crate table row in `docs/architecture.md`
  (orchestrator); nothing else.
* **Points:** 5.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* **Crate** `crates/pathlamp-data` as proposed, no runtime dependency;
  `proptest` and `serde_json` as dev-dependencies. The public API is
  exactly the proposed shape (`Kind`, `plan`, `Plan::{kind, rows,
  row_count, longest_split_line}`, `Row`, `Piece`, `Class`, `Stopped`),
  no change. Files: `src/{lib,kind,json,plan}.rs`, `tests/{kind,json,
  json_props,purity}.rs`, `tests/common/mod.rs`.
* **Plan** stores one `u32` per line (the start depth) for JSON and
  nothing for JSON Lines. `longest_split_line` is computed in `plan`
  by one more pass over the lines (for JSON Lines this validates each
  line once at plan time; `rows` and `row_count` validate the line again
  when asked, so they depend on the line's text only).
* **Lines** are split as the text store does: `\n`, `\r\n` and a lone
  `\r` end a line; a terminator at the very end starts no new line.
  `rows` for a `line` past the plan's lines starts at depth 0.
* **Key class**: a string is `Key` when the next token on the same line
  is `:`. A key whose colon is on the next source line is `String`
  (rows never span lines, and the plan keeps only the depth).
* **Empty container** (`[ ]`, `{ }`): one row with two pieces, no space
  between. Across lines (`[` at the end of a line, `]` on a later one)
  the closer starts its own row at the opener's depth.
* **Validator** is iterative (a `Vec<bool>` of container kinds). It
  follows RFC 8259 and, like serde_json, rejects lone surrogates in
  `\u` escapes. It differs from serde_json in two ways, on purpose:
  one leading U+FEFF is allowed, and there is no nesting limit
  (serde_json stops at 128) or numeric range check (`1e999` is valid
  text). The mutation property test therefore uses small numbers.
* **Stop offsets**: truncated text stops at `text.len()`; a bad literal
  (`tru`) at its first byte; a bad escape at the character after the
  backslash; a missing `\u` low surrogate at the offset after the high
  one. Messages are fixed phrases (`expected , or }`, ...).
* **`Kind::of`**: the extension `.jsonl`/`.ndjson` first (case
  insensitive, wins over the language); then a given language (`json`,
  case insensitive, is `Json`, any other is `None`); with no language,
  the extension `.json`, and last the first character that is not
  white space (or U+FEFF): `{` or `[` is `Json`.
* **Red commits**: `red: pathlamp-data crate with Kind::of tests and the
  purity test` (criterion Kind::of; the purity test passes already, it
  cannot be red), and `red: JSON plan and rows tests` for all the other
  criteria in one group. One later commit changed the property test's
  numbers (an oracle artifact found at 3000 cases).
* Not run here: `cargo xtask red` (the orchestrator does).
