# Long lines

As a reader
I want a file with pathologically long lines to open without stalling
so that a minified bundle or a generated single-line JSON file is at
least readable, instead of freezing the viewer.

## Refinement

* A length threshold (in bytes, checked before any tokenising) marks a
  `line` block as "guarded": beyond it, `source-highlighting`'s
  classification step is skipped entirely for that line, and it is
  returned as one unclassified `token` span rather than many small
  ones. This bounds the cost per line independently of the
  highlighter's own behaviour.
* Guarded status is a field on the `line` block, not inferred by
  clients from span count, so a client can show a visual cue ("line
  too long to highlight") without re-measuring the line itself.
* Wrapping a guarded (or any very long) line into on-screen pieces is
  the layout track's existing job (`docs/architecture.md`, Layout:
  wide tables already cascade to wrapping and scrolling); this story
  only guarantees the source document does not hand the layout track
  one pathological span it cannot subdivide — the guarded line is
  still one span of plain text, which layout already knows how to
  wrap at width like any other long run of text.
* The threshold is a config option with a sane built-in default, not
  hard-coded, so a project with legitimately long but meaningful lines
  (e.g. a data file someone still wants highlighted) can raise it.
* Out of scope: detecting "minified" as a file property (there is no
  such classification); the guard is purely per-line length, which
  covers minified files, generated single-line files and any other
  pathological line without needing to name the cause.

## Adjusted 2026-10-12 (orchestrator, against the code as built; P49)

These rulings replace what the refinement and the criteria say where
they differ. Highlighting is no longer part of parsing: it is a job in
core (`crates/codeless-core/src/highlight.rs`) that publishes tokens as
`doc.progressed`, and `codeless_source::parse` gives every non-empty
line one `token` span with no class already.

* **Model** (`docs/architecture.md`, approved by Andreas): a `line`
  block longer than the threshold serialises `"guarded": true`; the
  field is absent otherwise. Nothing else in the block differs: it
  still has its one `token` span over the whole line.
* **Option** `source.long_line_threshold`: bytes, an integer of at
  least 1, default 20 000. A line is guarded when its text, without
  the terminator, is longer than the threshold.
* **Pure crate**: `codeless-source` takes the threshold as a parameter
  of `parse`; core reads the option when it parses (`doc.parse`,
  `doc.open`, reload). A change of the option applies to documents
  parsed afterwards.
* **The job**: a guarded line of a `source` document, and a line of a
  markdown code block longer than the threshold, is not given to the
  highlighter. The highlighter sees an empty line in its place, so its
  state carries to the next line, and no token is published for the
  line. `codeless render --color` follows, since it consumes the same
  job.
* The criteria read so: "a single unclassified span" is the document's
  one `token` span plus no tokens from the job for that line;
  "highlighted normally" is `guarded` absent and tokens from the job
  inside that line; the wall-clock ceiling is on `doc.parse` and on
  the job finishing for the 200 000-byte fixture.
* **Not in this story:** a visual cue in the viewer, and any change to
  layout. Walk through the result in a terminal with a 200 kB and a
  5 MB one-line file (`.js`, `.json`), in the viewer and in `render`,
  and report how long opening, scrolling, `G` and a search take. If
  the viewer stalls, that is a separate main-loop story: report the
  numbers, do not fix it here.

## Acceptance criteria

- [x] A fixture line at 200,000 bytes (well over the default
      threshold) parses with `guarded: true` and a single unclassified
      span, in well under the per-frame time budget (measured against
      a wall-clock ceiling in the test).
- [x] A fixture line just under the threshold is highlighted normally
      (`guarded: false`, multiple classified spans).
- [x] `codeless run config.set name=source.long_line_threshold
      value=1000` then reparsing a 1,500-byte line marks it guarded,
      showing the option is honoured.
- [x] A file mixing ordinary and guarded lines parses successfully as
      one document; only the guarded lines lose classification.
- [x] Property test: for lines from 0 to well past the threshold, the
      guarded span's `source` range always covers the full line, so no
      byte of a guarded line is ever silently dropped.

## Execution notes

* **Crates:** codeless-model, codeless-source, codeless-config, codeless-core.
* **Commands:** doc.parse (existing, extended), config.get / config.set
  (existing, for `source.long_line_threshold`).
* **Depends on:** source-highlighting.
* **Model:** sonnet.

## As built (2026-10-12)

* `guarded` is a field of `Block` (serialised only when true), set by
  `codeless_source::parse(path, text, long_line_threshold)`; no match
  on `BlockKind::Line` changed. Option `source.long_line_threshold`
  (`NonZeroU64`, default 20 000).
* Core reads the option wherever it parses a file (`doc.parse`,
  `doc.blocks`, `doc.open`, `nav.*`, `mark.*`, `dir.enter`). The job
  (`highlight.rs`, `Unit::guarded`) hands the highlighter an empty line
  for a guarded one; for a markdown code block it compares the line
  with the threshold as it is when the job starts, so a `config.set`
  between the parse and the job can make the two differ.
* The `config.set` criterion is checked through the dispatcher and,
  black box, through `render --set`.
* **Measured, not a matter of long lines:** a 5 MB file of one line
  takes about 1.8 s and 1.4 GB to lay out, in `render` and in the
  viewer's first paint; a 5 MB file of 70 000 ordinary lines takes
  2.4 s and 0.7 GB (release build, orchestrator, 2026-10-12). The
  whole document is laid out at once whatever its lines are. That is
  markdown 5's large-files story, which has these numbers now. A
  200 kB line opens in 0.1 s.
* Walked through by the orchestrator in `tmux` and `render --color`.
  Mutants on the diff: 35, one survivor (a code block line exactly as
  long as the threshold), killed by a test.

