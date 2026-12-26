# Milestone 6 — Formatted data: notes

Working notes of [the milestone](../milestone-6-formatted-data.md):
the adjustment against the code, and later review findings, mutants
and demo results. Each story file carries its own adjustments.

## Adjusted (2026-12-14, against the code)

Each story carries its own section. What applies to the milestone:

* **Where formatting plugs in (the design the stories are adjusted
  to; question 1).** Formatting is a second way to lay out a `line`
  block of a source or text document, beside wrapping, in
  `pathlamp-layout`:
  * A source document is one `line` block per source line
    (`pathlamp_source::parse`, `Document::from_text`). Today
    `crates/pathlamp-layout/src/fallback.rs` (`lay_out`, then
    `source_lines`) lays such a block out as its source text, broken
    hard at the width when `LayoutOptions::wrap_lines` is on. A
    formatted view lays the same block out as **rows**: one value to a
    row, an indent in front that is a prefix (cells with no source, as
    a list marker's are), the white space between tokens dropped (as
    white space at a wrap point is). The position map
    (`crates/pathlamp-layout/src/map.rs`) needs no new kind of unit:
    prefix units and units with a source range are what it has.
  * The rows of a line come from a **plan**: the result of one pass
    over the whole text that checks it is valid and records, for each
    source line, the nesting depth it starts at. The plan is given to
    the layout in `LayoutOptions` (a new field `format`), so "a
    block's lines depend only on the block, the text, the width and
    the options" still holds, and the height pass
    (`crates/pathlamp-layout/src/heights.rs`) and the viewer's window
    (`crates/pathlamp-tui/src/window.rs`) keep working by block.
  * **A row never spans two source lines, and every source line gives
    at least one row.** So a line that is already one value stays one
    row, an indented file looks as it did (re-indented to two spaces),
    and the viewer's logic by source line (`locate`, `hold_line`,
    `cursor_source_line`, the gutter's "number on the first row only")
    is the logic it already has for a wrapped long line.
  * The plan is independent of the width, so the **core** computes it
    once per document and revision (`crates/pathlamp-core/src/format.rs`,
    new; later as a job), and the **client** decides per view whether
    to lay out with it (`view.format`, registered by `pathlamp-tui` as
    `view.wrap` is, in `crates/pathlamp-tui/src/wrap.rs`).
  * The tokenizers and the plan are pure and need none of the layout's
    types. They go into a new pure crate, `pathlamp-data` (question 1),
    which the layout, the core (for the outline) and the viewer's copy
    use.
* **What is free.** Because the rows are layout over the same text,
  everything that works in source offsets needs no change: search hits
  and marks (`crates/pathlamp-tui/src/search_marks.rs`), the column
  cursor, the selection (`selection.rs`: "a selection lives in source
  positions"), the editor handoff, token colours from the highlighter
  (`tokens.rs` paints by source range through the position map). In
  particular **a selection already copies the original text**:
  `sel.yank` takes `doc.text` of the source range
  (`crates/pathlamp-tui/src/yank.rs`, `selection::range_text`).
* **What is not free, found while reading the code.**
  * **A minified file is not highlighted.** A line longer than the
    option `source.long_line_threshold` (20 000 bytes,
    `crates/pathlamp-config/src/lib.rs`) is `guarded` and never given
    to the highlighter (P49). The demo file (one line, 40 KB) is such
    a line. So the formatter gives its rows token classes itself
    (`token.string`, `token.number`, `token.constant`, …), from its own
    tokens; format-json-layout has the criterion.
  * **The contents pane works by source line.** `Toc` in
    `crates/pathlamp-tui/src/toc.rs` keeps each heading's `line` and
    follows the cursor's source line; `view.goto target=heading`
    steps by line (`motion.rs`, `outline_target`). In a one-line file
    every key is on line 1, so the pane would neither follow nor step.
    New story: [outline-by-offset](outline-by-offset.md).
  * **The outline must not go through the symbol index.** JSON keys as
    symbols would land in the project index, and `sym.definition
    name=version` would list every `package.json`. format-outline
    answers `doc.outline` from the data's structure, beside the symbol
    path, and adds nothing to `sym.*`.
  * **`G` and the status line count source lines.** `G` (`view.goto
    target=line` without a value) puts the cursor on the first row of
    the last source line (`motion.rs`, `go_to_line`), and the status
    line shows `line/total percent%` in source lines
    (`status.rs`, `percent_of_line`). In a one-line file `G` goes to
    the top and the position is always `1/1 100%`. This is so today for
    a one-line file that wraps; formatting makes it the common case
    (question 3).
  * **One row-rich block is laid out whole.** The window lays out whole
    top-level blocks, so a one-line file is one block and all its rows
    are built at once, at every change of width. That is fine for the
    demo's 40 KB (a few thousand rows) and not for 50 MB (millions of
    rows). format-large-job gets a cap on the length of one line
    (question 4). A file of many lines (an indented file, JSON Lines)
    has no such limit: the window lays out the lines near the screen.
    Not verified by running: reading the code, a 50 MB one-line file
    is as heavy today when it wraps (625 000 rows in one block);
    format-large-job's budget test will show it, and if the original
    view breaks the budget that is a bug story for release 2, not
    work of this milestone.
* **Stale in the draft.** `nav.outline` does not exist; the command is
  `doc.outline`. `view.format`'s "`on`/`off` parameter as other view
  toggles have" is `enabled?`, as `view.wrap` and `view.column` have.
  `.jsonl` and `.ndjson` are not in `pathlamp-source`'s extension
  table, so such a file is a `source` document without a language
  today. Every story file had its acceptance checklist glued into
  the "Depends on" line; the checklists are back under "Acceptance
  criteria", rewritten.
* **Dependencies.** No new dependency is needed. `serde_json` gives no
  source offsets, so the JSON tokenizer is written here (small:
  six punctuation tokens, strings, numbers, three literals);
  `serde_json` is a dev-dependency for the property tests, as it is in
  `pathlamp-source` already. No XML parser is in `Cargo.lock`; the
  recommendation is to write the XML tokenizer too (question 5).
* **Split roles** (layout's source mapping): format-json-layout and
  format-xml-layout. None of the others touches the mapping, the
  sanitiser or the main loop. format-copy-source adds a second way for
  text to reach the clipboard and has a mandatory test that it is
  sanitised as `doc.text` is. format-large-job starts a job and is
  checked with `cargo xtask stress`.
* **Waves** (no file edited by two stories in one wave).
  1. format-json-plan (new crate `crates/pathlamp-data/`, the
     workspace `Cargo.toml`) and outline-by-offset
     (`crates/pathlamp-tui/src/toc.rs`, `motion.rs`).
  2. format-json-layout (`crates/pathlamp-layout/src/lib.rs`,
     `fallback.rs`, `heights.rs`, `builder.rs`, new `format.rs`, its
     `Cargo.toml`).
  3. view-format-command (`crates/pathlamp-core/src/format.rs` new,
     `session.rs`, `lib.rs`, `commands/doc.rs`;
     `crates/pathlamp-config/src/lib.rs`: it registers **every**
     `format.*` option, each "Not yet in effect." until its story
     removes that sentence, a one-line edit that is the one exception
     to the rule of this list, as the registration list of
     `commands/mod.rs` is; `crates/pathlamp-tui/src/format.rs` new,
     `view.rs`, `status.rs`; `docs/user-guide.md`,
     `docs/configuration.md`). Alone: every later story needs it.
  4. format-auto (`crates/pathlamp-core/src/format.rs`,
     `crates/pathlamp-tui/src/view.rs`, `format.rs`, `fixtures/`),
     format-xml-layout (`crates/pathlamp-data/src/xml.rs` new,
     `lib.rs`, `kind.rs`, `plan.rs`; the class table of
     `crates/pathlamp-layout/src/format.rs`; new test files in
     `pathlamp-data`, `pathlamp-layout` and `pathlamp-tui`) and
     format-key (`crates/pathlamp-keymap/profiles/base.toml`,
     `labels.toml`), once Andreas has named the key.
  5. format-large-job (`crates/pathlamp-core/src/format.rs`,
     `crates/pathlamp-tui/src/format.rs`, `view.rs`, a new
     `tests/format_budget.rs`) and format-copy-source
     (`crates/pathlamp-tui/src/yank.rs`, `selection.rs`,
     `crates/pathlamp-data/src/shown.rs` new, `lib.rs`).
  6. format-outline (`crates/pathlamp-data/src/outline.rs` new,
     `lib.rs`; `crates/pathlamp-core/src/commands/doc.rs`,
     `format.rs`) and format-jsonl (`fixtures/`, new test files,
     `crates/pathlamp-data/src/kind.rs`).
* **Contracts, written by the orchestrator before the first dispatch**
  (proposed text; the questions below may change it).
  * `docs/architecture.md`, crate table, a new row above
    `pathlamp-layout`: "`pathlamp-data` | Formatted data: JSON, JSON
    Lines and XML text into rows that each show a range of the text,
    the nesting depth of every line, and the keys and elements for an
    outline. Pure: no I/O, no model, no width | —". `pathlamp-layout`'s
    "May depend on" becomes "model, text, data"; `pathlamp-tui`'s gains
    "data (the text a copy shows, code 6)". The list of pure crates
    there and in `CLAUDE.md` gains `data`. `docs/releasing.md`'s list
    of published crates gains `pathlamp-data`, before
    `pathlamp-layout`. The "Layout" section gains one sentence: "A
    `line` block of a source or text document is laid out as the rows
    of formatted data when the options carry a plan
    (`LayoutOptions::format`): one value to a row, indented by depth,
    each row mapping to the part of the line it shows."
  * `docs/command-api.md`, the namespace table: `view` gains
    `format`.
  * `docs/command-signatures.md`, a new row: "`view.format` |
    `enabled?` | `{kind, enabled, formatted, reason?, job?}`: whether
    the document shown is laid out as formatted data. `kind` is
    `json`, `jsonl` or `xml`. Omitted `enabled` flips it. A view
    starts as the option `format.auto` says; the choice is kept while
    the same document is shown, also when it is reloaded. `formatted`
    is whether the view shows the rows now; when it was asked for and
    does not, `reason` says why and the message line too: `invalid`
    (the text is not valid; the message names the line and column
    where the check stopped), `pending` (the plan is being made as a
    job, `job`, and the view switches when it is done) or `too_long`
    (a line is longer than the option `format.max_line`). The file is
    never changed, and every position stays a position in the file.
    1002 `view.not_data` for a document that is not JSON, JSON Lines
    or XML; 1006 `view.no_client` | code 6, view-format-command;
    format-large-job".
  * The row of `view.info` gains: "`format?`: for a document of
    formatted data, what `view.format` returns without `job`; absent
    for any other".
  * The row of `doc.outline` gains: "A JSON document's headings are
    its keys, and an XML document's its elements, down to the option
    `format.outline_depth`: `level` the depth, `text` the key or the
    element's name, `kind` `section`; whether a view shows it
    formatted makes no difference. They are not symbols: `sym.*` does
    not list them (code 6, format-outline)".
  * The row of `sel.yank` gains: "In a formatted view (`view.format`)
    `target=line` is the row the cursor is on, not the whole source
    line; `target=selection` is the file's text of the range with the
    option `format.copy` at `source`, and the rows as shown, indent
    included, at `shown`" (question 8).
  * Options, registered in `crates/pathlamp-config/src/lib.rs` and
    described in `docs/configuration.md`:
    `format.auto` (`minified` | `always` | `never`, default
    `minified`): "Whether a JSON, JSON Lines or XML document is shown
    formatted when it opens: `minified` when one of its lines is
    longer than `format.auto_min_line` and would be split into rows;
    `always`; `never`. `view.format` flips it for the document shown."
    `format.auto_min_line` (bytes, at least 1, default 200, question
    13). `format.copy` (`source` | `shown`, default `source`).
    `format.max_line` (bytes, at least 1, default 1 048 576, measured
    by format-large-job, question 4). `format.outline_depth` (1 to 16,
    default 3, question 9).
  * No new event: the job's command is `doc.format`, so it ends with
    `doc.finished`, as the highlighting job (`doc.highlight`) does. No
    change to the document model.
* **Points 24 → 42, 8 stories → 11.** format-json-layout 5 → 6, with
  format-json-plan 5 split off (new); view-format-command 3 → 5, with
  format-auto 3 split off (new); format-copy-source 2 → 3;
  format-large-job 3 → 5; format-jsonl 2; format-xml-layout 5 → 6;
  format-outline 3, with outline-by-offset 3 split off (new);
  format-key 1. Models: opus for the two split-role stories; haiku for
  format-key; sonnet for the rest.

* **Open questions for Andreas** (recommended defaults in brackets):
  1. **How formatting is built.** Background: the draft said "a
     transform in the layout, like wrapping", to be placed at
     adjustment. Two ways fit the code. (A) As described above: the
     layout turns each source line into rows; a new pure crate
     `pathlamp-data` holds the JSON and XML tokenizers. The file's
     lines stay the viewer's lines, so nothing else in the viewer
     changes; the price is that one very long line is laid out whole
     (question 4). (B) The core rebuilds the document with one block
     per row. A file of any size then scrolls like an indented file of
     that size, but the document model gets a new field (`indent` on a
     block, a contract change) and the viewer's window
     (`crates/pathlamp-tui/src/window.rs`), which finds its place by
     source line, must learn that many blocks share one line: a change
     in the most delicate part of the viewer. [A, with the new crate
     named `pathlamp-data`; if a new crate is too much, the same code
     as a module `format` inside `pathlamp-layout`, with no change to
     the crate table.] **Blocks every story but outline-by-offset.**
  2. **The key for `view.format`** (the ⚠️ of the milestone file;
     story format-key). Free, unmodified, in the base, vi, emacs and
     less profiles are among others `=`, `J`, `P`, `z`. [`=`: vim's
     key for "reindent"; `J` (JSON) is the second choice, but the key
     formats XML too.] **Blocks format-key only.**
  3. **Line numbers and the position in a formatted one-line file.**
     Background: with design A a formatted file keeps the file's line
     numbers, so `:120`, the gutter, the editor handoff and
     `path:line` all mean the file's line. In a file of one line the
     gutter then shows `1` once, the status line says `1/1 100%`
     wherever the reader is, `50 %` does nothing, and `G` goes to the
     top (it goes to the first row of the last line; `End` goes to the
     last row). The last two are how a wrapped one-line file behaves
     today. [Keep the file's line numbers. File one bug story in
     release 2: `G` goes to the last row of the last line, as `less`
     does. Leave the status line as it is for now and note a wish:
     "in a file of few lines and many rows, show the position by
     rows".] Not blocking.
  4. **The longest line that is formatted.** Background: one source
     line becomes one block, laid out whole (see above). The option
     `format.max_line` caps it; a longer line shows the original with
     the message `not formatted: a line of N bytes is longer than
     format.max_line`. So a 50 MB file on one line is not formatted
     (the draft's story promised it would be, as a job); a 50 MB JSON
     Lines log or indented file is. [Cap 1 MiB, which is about 50 000
     rows, unless format-large-job's budget test measures that it
     must be lower; the reader can raise it. Formatting any size is
     design B of question 1, or a later story that windows inside a
     block, which would help wrapped long lines too.] Not blocking
     before format-large-job.
  5. **The XML tokenizer: written here, or a crate.** Background: the
     story left it to the adjustment. No XML parser is in the build.
     `xmlparser` (MIT OR Apache-2.0, pure Rust, no dependencies, gives
     tokens with their offsets) would do; its maintainer has moved on
     to `roxmltree`, so it gets few releases (from memory, not checked
     today). Formatting needs only the tokens and that the tags
     balance, a few hundred lines with property tests, and the JSON
     tokenizer is written here anyway. [Write it here; no new
     dependency. If the story passes 8 points, stop and take
     `xmlparser` after `cargo deny check` and a line in
     `THIRD-PARTY.md`.] Blocks only format-xml-layout's brief.
  6. **Which files count as JSON or XML.** Background:
     `pathlamp-source` knows `.json`, `.jsonc` and `.xml` by
     extension. Agents' output often comes on standard input
     (`curl … | pathlamp`) or in a file without an extension, which
     opens as plain text. [By extension: `.json`; `.jsonl` and
     `.ndjson` as JSON Lines; `.xml`, `.svg`, `.xsd`, `.xsl`, `.xslt`,
     `.plist`, `.rss`, `.atom` as XML; never `.html`. A document with
     no detected language (standard input, no extension) is looked at:
     JSON when its first character that is not white space is `{` or
     `[`, XML when it is `<`, and only if the whole text then checks
     as valid. `.jsonc` is checked as strict JSON: with a comment in
     it, it is "invalid" and shown as written.] Not blocking.
  7. **Plain output.** Background: `pathlamp render FILE`, and
     `pathlamp FILE` when the output is not a terminal, print the file
     as `cat` does; scripts rely on that. [Never formatted there,
     whatever `format.auto` says.] Not blocking.
  8. **Copying.** Background: a selection already copies the file's
     text; that is `format.copy = source`. (a) `format.copy = shown`,
     copying the indented text, is the one new piece of work in
     format-copy-source. [Build it in this milestone: pasting readable
     JSON into an issue or a chat is a common wish.] (b) `y y`
     (`sel.yank target=line`) copies the cursor's source line, which
     in a one-line file is the whole file, and above 74 994 bytes
     `clip.copy` refuses it. [In a formatted view it copies the row
     the cursor is on.] Not blocking before format-copy-source.
  9. **What the outline lists.** Background: `t` on a JSON file could
     list thousands of keys. [Keys down to depth 3
     (`format.outline_depth`); an object or array that is an element
     of an array is listed as `[0]`, `[1]`, … and counts as a level,
     other elements are not listed; at most 2 000 entries, and then a
     last entry `… N more`; XML: elements by name down to the same
     depth, same cap; JSON Lines: no outline. Every entry has `kind`
     `section`, the kind TOML tables have.] Not blocking before
     format-outline.
  10. **`view.format` on a document that is not data** (markdown, Rust)
      [error 1002 `view.not_data` with the message `not JSON or XML`,
      as other commands with nothing to do]; and `view.info` reports
      the state as an object `format` (`kind`, `enabled`, `formatted`,
      `reason?`) instead of the draft's one field `formatted` [yes].
      Not blocking.
  11. **Small choices of look.** A space is shown after the colon of a
      key (`"a": 1` for `"a":1`), a cell that maps to nothing in the
      file [yes]. A JSON Lines line that does not parse is shown as
      written behind a `!` in the first column [yes]. Records of a
      JSON Lines file are separated by one blank row [yes, as the
      draft says]. Indent is two spaces, with no option [yes].
      Nesting deeper than 64 indents no further [yes]. Not blocking.
  12. **How long the reader's choice lasts.** [`view.format` holds for
      the document shown, also across reloads (an agent rewriting the
      file does not undo it); another document starts from
      `format.auto` again; nothing is remembered between sessions.]
      Not blocking.
  13. **When a file counts as minified** (`format.auto_min_line`).
      Background: the draft said "a line too long to read; default to
      be measured". A long line alone is not enough: an indented file
      with one long string must not be reformatted. [A file is
      minified when some line is longer than `format.auto_min_line`
      **and** formatting would split that line into two or more rows;
      default 200 bytes, about two rows of a 100-column terminal;
      format-auto checks the number against real files (a lock file,
      a compact API answer, GeoJSON with coordinate arrays) and writes
      what it found here.] Not blocking before format-auto.

  **Measured by format-auto (2026-12-14), at the default 200 bytes**
  (`fixtures/data/`, longest line in bytes; every one of these lines
  splits into 2+ rows, so the measure is the longest line):
  `package-lock.json` (indented) 117, left as written; `long-string.json`
  (indented, one string line) 416, left as written (the line does not
  split); `api-answer.json` (compact) 359, formatted; `long-log.jsonl`
  255, formatted; `mid-log.jsonl` 173, left as written; `short-log.jsonl`
  22, left as written; `route.geojson` (indented, one coordinate line)
  811, formatted. Findings: 200 separates lock-file lines (about 120)
  from compact one-line files; a JSON Lines log with records of 150 to
  200 bytes is left as written, as is a compact one-line file shorter
  than 200 bytes (readable on two rows of a terminal); GeoJSON with a
  long coordinate line in an indented file is formatted, which no
  threshold can avoid. The default is kept.

  Only 1 blocks the first dispatch; 2 blocks format-key. The rest are
  defaults the orchestrator can dispatch on; 4, 8, 9 and 13 each
  matter to one story (format-large-job, format-copy-source,
  format-outline, format-auto).
* **Known limits to say in the user guide** (view-format-command
  writes the section): search runs on the file's text, so a pattern
  typed as the formatted view shows it (`"a": 1`) does not match
  `"a":1`; a fenced `json` block inside a markdown file is not
  formatted; `.jsonc` comments (question 6).

## Open after format-xml-layout (2026-12-14)

* **Question 14 for Andreas: an invalid `.xml` file opens silently.**
  An invalid `.json` file opens with `view.format` on and the message
  "not formatted: invalid JSON at L:C" (format-auto's `claimed` rule in
  `crates/pathlamp-tui/src/format.rs`: the file says by its name or
  language that it is data). An invalid `.xml` file opens as written
  with no message, until the reader presses `=`; then the message
  shows. The XML test `invalid_xml_is_shown_as_written_with_the_message`
  (`crates/pathlamp-tui/tests/format_xml.rs`, written in the split-role
  red step) pins this, so the implementer kept `claimed` JSON-only.
  [Make XML behave as JSON: change that test and extend `claimed`, a
  small cleanup story.]
  **Decided 2026-12-16 (Andreas): as JSON**; story format-xml-claimed.
* The XML check is lenient (no entity check, `<` accepted inside an
  attribute value, `--` inside comments, repeated attribute names), as
  the story's "valid" allows; a red test needs the `<` case.

## Measured by format-large-job (2026-12-14)

One-line JSON of records `{"id":N,"name":"item N","tags":["a","b"],
"ok":true,"score":1.5}`, 100 columns by 30 rows, virtual client, an
otherwise idle machine; times are one run each.

* **The plan** (`pathlamp_data::plan`, one pass): 1 MiB one line
  32 ms debug, 3.5 ms release; 20 MB of JSON Lines 27 ms debug, 11 ms
  release (it stores nothing per line). An indented 24 MiB file: the
  turn that starts the job costs 107 ms debug, 11 ms release (it copies
  the text for the worker and finds the longest line), the slowest turn
  while the job runs and when the view switches 2.4 ms debug, 0.5 ms
  release. `INLINE_BYTES` = 256 KiB (plan about 8 ms debug).
* **The layout of one formatted line** (the turn `view.format` takes
  with no job, or the turn that switches after one), by size of the
  line, debug / release: 64 KiB 76 / 15 ms; 256 KiB 300 / 61 ms;
  512 KiB 600 / 112 ms; 1 MiB 1196 / 223 ms. Linear. A scroll
  afterwards is 1 ms / 0.13 ms. **The default cap of 1 MiB therefore
  breaks a frame, in release too**; about 128 KiB gives 150 ms debug /
  28 ms release (the budget test's cap). The default is unchanged
  (contract); question for Andreas below.
* **The same line as written, wrapped (the possible existing bug):**
  open of a one-line file, debug / release: 64 KiB 33 / 11 ms; 256 KiB
  118 / 28 ms; 1 MiB 467 / 109 ms; 4 MiB 1.9 s / 0.46 s; 16 MiB 7.9 s /
  1.9 s. Turning wrap on or off costs the same again. A scroll is 1.7 ms.
  So a file with a line of 1 MiB or more breaks the frame budget as
  written, formatted or not: a bug story for release 2.
* JSON Lines of 20 MiB: `view.format` 47 ms debug / 12 ms release,
  scroll 1-2 ms.

## Mutants, 2026-12-15 (first part)

Run on `main` 0f194cb1 in the `verify-main` worktree, `-j 2`,
`--timeout 600`, `CARGO_PROFILE_DEV_DEBUG=0`, an empty
`XDG_CONFIG_HOME`, `--in-diff` over the lines still in `main` that came
from the 11 stories' own commits (50 commits, `git blame` at HEAD),
each crate with its own tests and the `pathlamp` binary's.

* `pathlamp-data`: 526 of 608 mutants tested before the run was
  interrupted at about 16:00 (the orchestrator paused its script so no
  crate would start in the evening; the harness took the pause for an
  end and stopped it): 402 caught, 57 missed, 37 timeouts, 29
  unviable. The last 82 are left for `cargo mutants --iterate`.
* `pathlamp-layout`, `pathlamp-config`, `pathlamp-core` (with
  `tree-sitter`), `pathlamp-tui`: not started.
* **Orphans:** the run left 25 `pathlamp serve --headless` processes
  behind (parent init, each spinning at 95 % of a CPU and ignoring
  SIGTERM; mutants whose tests were killed on timeout, with the exit
  path broken by the mutant). They held the load at about 33 all day,
  slowed every timing and made a budget test fail. The orchestrator
  stopped them by PID (SIGKILL) at 14:30 and reaped new ones every
  five minutes after. release 2 test-server-dies-with-test (merged
  2026-12-15) makes a test's server die with the test's thread; the
  rest of this run counts the orphans after it.
* **The 37 timeouts** each held a slot for 600 s, about three hours of
  the run. The rest uses `--timeout 300`: a missed mutant runs every
  test of the crate, and that took at most 106 s under the day's load
  (`outcomes.json`; caught mutants: 99 % under 173 s, the slowest 591 s).

The survivors are read when the run is complete.

## Orphaned servers after a mutants run (2026-12-17)

Before release 2's test-server-dies-with-test: code 6's milestone-end
run (2026-12-15) left 25 `pathlamp serve` processes behind. After it:
the whole run of 2026-12-17 (code 6's reruns of `pathlamp-data`,
`-layout`, `-core`, `-tui`, and ext 3's `pathlamp-ext`, `-rpc`,
`-platform`, `-term`, `-core`, `-tui` and `pathlamp`, 06:37 to 10:21)
left none.

## Demo, 2026-12-26

Andreas ran the demo on 0.2.0, from his laptop: JSON, JSON Lines and XML opened formatted, `=`, the contents pane, a copy of the source text through zellij and et, an indented file left as written. All as specified ("fantastic", "marvellous").
