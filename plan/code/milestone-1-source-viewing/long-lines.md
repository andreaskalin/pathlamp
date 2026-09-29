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

## Acceptance criteria

- [ ] A fixture line at 200,000 bytes (well over the default
      threshold) parses with `guarded: true` and a single unclassified
      span, in well under the per-frame time budget (measured against
      a wall-clock ceiling in the test).
- [ ] A fixture line just under the threshold is highlighted normally
      (`guarded: false`, multiple classified spans).
- [ ] `codeless run config.set name=source.long_line_threshold
      value=1000` then reparsing a 1,500-byte line marks it guarded,
      showing the option is honoured.
- [ ] A file mixing ordinary and guarded lines parses successfully as
      one document; only the guarded lines lose classification.
- [ ] Property test: for lines from 0 to well past the threshold, the
      guarded span's `source` range always covers the full line, so no
      byte of a guarded line is ever silently dropped.

## Execution notes

* **Crates:** codeless-source.
* **Commands:** doc.parse (existing, extended), config.get / config.set
  (existing, for `source.long_line_threshold`).
* **Depends on:** source-highlighting.
* **Model:** sonnet.
