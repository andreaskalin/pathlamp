# Parsing incremental blame

As an implementer of a later story
I want a pure parser for `git blame --incremental` output
so that the blame view and its tests never depend on running a git
subprocess.

## Refinement

* Lives in `codeless-git` as a pure function over bytes or lines in,
  structured data out — no subprocess spawning here. Takes the exact
  text `git blame --incremental` writes to stdout and returns a stream
  of parsed entries.
* One incremental-blame block starts with a header line
  `<sha> <src-line> <result-line> <num-lines>`, optionally followed by
  metadata lines (`author`, `author-mail`, `author-time`, `author-tz`,
  `committer`, `committer-mail`, `committer-time`, `committer-tz`,
  `summary`, `previous <sha> <path>`, `filename`). A block ends where
  the next header line, or the end of input, begins.
* Git prints a commit's metadata in full only the first time it
  appears; later blocks for the same commit carry only the header
  line. The parser must remember metadata already seen by commit id
  and attach it to every later block for that id — an implementer who
  parses each block in isolation will silently lose author and time
  for repeated commits, the pitfall this story exists to catch.
* Output type: an ordered sequence of line ranges, each with the
  owning commit id, the resolved author, and the absolute committer
  timestamp (no relative formatting here — that is a rendering
  concern for the blame-view story).
* A boundary commit (root commit with no parent) is represented
  distinctly from a missing commit; the parser does not error on it.
* Malformed or truncated input (a header line with the wrong field
  count, a stream cut off mid-block) is reported as a parse error
  with enough context (byte offset or block index) to reproduce it,
  not a panic.
* Out of scope: running git, `.git-blame-ignore-revs` discovery, and
  the document/gutter shape — all in the blame-view story.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** The crate is git-crate's (wave 1):
  this story fills `crates/codeless-git/src/blame.rs` and `date.rs`.
  The document types are `codeless_model`'s (`Document::new`,
  `DocumentKind`, `Block::new(BlockKind::Line, range)`, `Span::new`
  with `.class`), the text store `codeless_text::TextStore::from_bytes`
  (lossy UTF-8, as every file is read). Nothing parses git output
  anywhere today. The pattern for a pure parser with property tests:
  `crates/codeless-keymap` and `codeless-markdown`'s tests
  (`proptest` is in the workspace).
* **What the story got wrong or left open.**
  * It stops at "line ranges with commit, author, timestamp" and
    leaves the document to blame-view. The document's shape is the
    milestone's question 3, and building it is pure, so it belongs
    here: `blame_document(path, file_text, ranges) -> Document` of
    kind `blame` (a new `DocumentKind::Blame`, anticipated by the
    kinds line of `docs/architecture.md`), id `git:blame:<path>`, text
    the annotated lines `<8-char id> <author> <YYYY-MM-DD> │ <line>`,
    one `line` block per file line in file order, spans classed
    `blame.id`, `blame.author`, `blame.date`, `rule` (the separator)
    and a plain span for the code (its range is what blame-view's
    highlighting takes). The author column is padded to the widest
    author in the file and cut at 20 characters (by graphemes,
    `codeless_text` has them). A line that is not committed (git
    prints the all-zero id with author `Not Committed Yet`) shows
    `00000000` and that author, as git does.
  * The timestamp: the author time and zone (`author-time`,
    `author-tz`), as `git blame` shows, not the committer's; the
    date `YYYY-MM-DD` in that zone from a civil-date function in
    `date.rs` (epoch seconds and a `±HHMM` zone in; no `time` or
    `chrono`, the stack has neither; property test against a
    reference such as the known dates of a few hundred epochs).
    Question 4.
  * `--incremental` prints blocks in the order commits are found, not
    in line order; the result is sorted by result line, and the
    "every line exactly once" criterion holds over the sorted ranges.
    A `boundary` line in a block marks a boundary commit; `previous
    <sha> <path>` is kept per commit (blame-view does not use it yet;
    "blame the parent" is `git.show` in this milestone).
  * The parse error names the line number of the input (1-based) and
    the line's text, not a byte offset.
  * The `GitCall` of blame belongs to blame-view, with `call.rs`
    (commit-show's); this story runs nothing and builds no arguments.
* **Files touched:** `crates/codeless-git/src/lib.rs`, `blame.rs`,
  `date.rs` (new), `crates/codeless-model/src/lib.rs`
  (`DocumentKind::Blame`; the matching lists in core are blame-view's).
  Tests beside the code and in `crates/codeless-git/tests/`.
* **Split roles:** none (pure; nothing reaches a terminal).
* **Points 5**, unchanged: the document builder and the date function
  take what the shape question removed from blame-view.
* **Model:** sonnet.

## Adjusted (2026-11-15, re-checked against the code)

The 2026-10-28 adjustment holds except for the following, all in
`blame_document`.

* **The spans must cover the whole line.** A `line` block whose spans
  are all of kind `text` is laid out by
  `crates/codeless-layout/src/fallback.rs::line_spans`, which shows
  the spans' text only: what lies between two spans is not drawn. So
  the padding and the separating spaces belong to a span (the gutter
  spans end with their space, or the spaces are spans without a
  class), every span is `SpanKind::Text` (a line of mixed kinds is
  laid out as a paragraph and wrapped softly), and the code span is
  the last one, present and empty on an empty line.
* **The author column is measured as it is drawn.** Layout shows a raw
  ESC as `^[`, two cells, and a CJK name takes two cells a character,
  so a column padded by graphemes does not line up. `blame_document`
  sanitises the author (`codeless_text::sanitise`) and pads and cuts
  it by display width (`codeless_text::width_of`), at most 20 cells.
  Checked with git 2.43: git keeps a raw ESC inside an author name.
  Layout still sanitises every run; this is for the column, and so
  that the gutter's text never holds a control character.
* **Ranges and text come from two reads.** Git blames the file on
  disk, and the text is read separately (blame-view), so they can
  disagree. `blame_document` does not panic: a line no range covers
  gets a blank gutter of the same width, and a range past the last
  line is dropped.
* **`DocumentKind::Blame` changes the generated reference.** The kind
  is in the schema `rpc.discover` gives, so `cargo xtask docs` is run
  and `docs/commands.md` (generated) changes. commit-show changes the
  same file in parallel: after the second merge the orchestrator runs
  `cargo xtask docs` again instead of merging the file by hand. No
  `match` on the kind is exhaustive today, so nothing else needs the
  variant to compile.
* **Fixtures are git's own output.** Git 2.43 prints the uncommitted
  block with `summary Version of <file> from <file>` and a `previous`
  line, and the boundary marker as a bare `boundary` line; the
  fixtures are captured from a real run, not written from the
  grammar.
* **Files touched now:** `crates/codeless-git/src/blame.rs`, `date.rs`
  (git-crate made them; `lib.rs` is not edited),
  `crates/codeless-git/tests/`, `crates/codeless-model/src/lib.rs`
  (the variant), `docs/commands.md` (generated).
* **Acceptance criteria:** the `blame_document` criterion is restated
  and two are added (the column, and ranges that do not fit the text).
* **Split roles:** none. The crate is pure and nothing it does reaches
  a terminal without layout; the end-to-end sanitising test is
  blame-view's, written first by its test agent.
* **Points 5**, unchanged. **Model:** sonnet.

## Acceptance criteria

- [ ] Parsing a fixture with two commits, one of them repeated,
      yields full metadata (author, timestamp) attached to every
      block for the repeated commit, not just its first appearance.
- [ ] Parsing a boundary commit's block succeeds and marks it as a
      boundary, distinct from an unresolved commit id; a block with
      the all-zero id is marked uncommitted.
- [ ] A header line with a missing field returns a parse error naming
      the input line (its number and text), not a panic; so does input
      cut off inside a block.
- [ ] The parsed line ranges for a fixture, whose blocks are not in
      line order, come out sorted by result line and cover every
      source line exactly once, with no gap and no overlap.
- [ ] Property test: for any well-formed sequence of blocks built
      from the grammar (including repeated commits), the parser's
      total line count equals the sum of each block's `num-lines`.
- [ ] `blame_document` on a three-line fixture gives a document of
      kind `blame` with three `line` blocks whose text is
      `<id> <author> <date> │ <line>`, the author column padded to the
      widest author, the gutter spans classed `blame.id`,
      `blame.author`, `blame.date` and `rule`, and the code span's
      range covering exactly the file's line. Every span is of kind
      `text`, the spans of a line cover it from its first byte to its
      last with no gap, and an empty line has an empty code span
      (restated 2026-11-15).
- [ ] An author name with a raw ESC byte is in the document's text in
      its caret form, and with it and a CJK author in one fixture the
      `│` of every line is at the same display column
      (`codeless_text::width_of`); an author wider than 20 cells is
      cut to 20 (added 2026-11-15).
- [ ] `blame_document` with ranges that cover fewer lines than the
      text has gives those lines a blank gutter of the same width, and
      with a range past the last line drops it; neither panics (added
      2026-11-15).
- [ ] Property test: the civil date of any epoch second and zone
      offset agrees with a reference computation (round trip through
      days-from-civil), and `1970-01-01` and `2038-01-19` come out
      right.

## Execution notes

* **Crates:** codeless-git, codeless-model (one variant).
* **Commands:** none.
* **Depends on:** git-crate.
* **Model:** sonnet.

## As built

* `date.rs`: `parse_zone` (`±HHMM` to minutes east), `civil_date`
  (Hinnant's `civil_from_days`), `format_date`.
* `blame.rs`: `parse_incremental(&[u8]) -> Result<Vec<BlameRange>,
  ParseError>`, sorted by first line. `BlameRange` holds the commit
  id, `CommitKind` (`Normal`, `Boundary`, `Uncommitted`), the range,
  the author, mail, author time and zone (minutes), committer time,
  summary and `previous`. Metadata is kept per commit id, so a block
  that is only a header and `filename` gets it. The boundary mark is
  also per commit, so a boundary commit's later blocks are boundary.
  `ParseError` has the 1-based input line, its text and a message; a
  block's end is its `filename` line, and input that ends before it
  errors on the last line.
* `blame_document(path, &TextStore, &[BlameRange]) -> Document`: kind
  `blame`, id `git:blame:<path>`, five `text` spans a line (`blame.id`,
  `blame.author`, `blame.date`, `rule`, code). The id is 8 characters
  (`00000000` for an uncommitted line); the author column is sanitised
  and cut/padded by display width, at most 20 cells; the first range
  that covers a line wins; an empty file has no lines (no blocks).
* `DocumentKind::Blame` added. `cargo xtask docs` changed no file:
  the generated reference does not list document kinds.
* Fixtures in `crates/codeless-git/tests/fixtures/` are git 2.43's own
  output (see the header of `tests/parse.rs`).
