# Paragraphs use the full width

As a reader
I want the lines of a paragraph joined and rewrapped to the width
so that markdown wrapped at 72 columns does not stay a narrow column on
a wide terminal.

## Refinement

* Found 2026-10-05: a paragraph keeps every source line ending, so a
  file wrapped at 72 columns renders as a 72-column column at width
  200, and as ragged double wrapping at width 30. markless joins them;
  so do GitHub, glow and browsers. CommonMark renders a soft break (a
  plain line ending) as a space; only a hard break (two trailing
  spaces, or a backslash, before the line ending) ends the line.
* Today `codeless-markdown` makes both a `break` span with text `"\n"`,
  told apart only by `source`, and `codeless-layout`'s paragraph layout
  starts a new line at every `break`.
* **The model says which break it is**: the `break` span gains `hard:
  bool` (document model; the signature of `doc.blocks` shows it). The
  parser sets it; nobody re-reads the source to decide.
* **Layout joins by default**: a soft break is laid out as one
  breakable space, mapped to the line ending in the source, so the
  position map, cursor, selection, search highlighting and link hit
  testing keep working. A hard break still ends the line. One screen
  line may then cover several source lines; the status line already
  reports the source line under the cursor.
* **Optional**: the option `view.join_lines` (bool, default true,
  registered in `codeless-config`) keeps source line endings when
  false, for poems and logs pasted without a fence. It reaches layout
  as a `LayoutOptions` field, so it is part of the reuse key. The
  viewer reads it at start and on `config.set` / `config.toggle` /
  `config.reload` and lays out again.
* Applies everywhere a paragraph is laid out: paragraphs, list items,
  block quotes, table cells (a soft break inside a cell is already a
  space there; keep it so), footnotes.
* Out of scope: a maximum reading width (backlog, "Reading width").

## Acceptance criteria

- [x] A paragraph of four 20-column source lines renders as one line at
      width 100 and wraps by width alone at width 30
      (`codeless render --width`).
- [x] A hard break (two trailing spaces, and a backslash) still ends
      the line at any width.
- [x] `doc.blocks` shows `hard: false` for a soft break and `hard: true`
      for both kinds of hard break.
- [x] With `view.join_lines = false` (config file, `--set`, or
      `config.set` in a running viewer), the paragraph renders with its
      source line endings, as today.
- [x] In the viewer, a cursor on a joined line reports the source line
      of the text under it; following a link that starts after a joined
      soft break opens the right target.
- [x] Property test: for any paragraph and width, the laid-out text with
      each soft break read as a space equals the paragraph's text with
      soft breaks as spaces, and every cell maps to source.
- [x] Snapshots that change are reviewed; every change is a join.

## Execution notes

* **Crates:** codeless-model (`hard` on `break`), codeless-markdown,
  codeless-layout (paragraph layout, `LayoutOptions.join_lines`),
  codeless-config (option), codeless-tui and codeless (pass the option
  to layout; relayout on change).
* **Commands:** doc.blocks (field), config.* (option).
* **Depends on:** markdown/milestone-2 (wrapping), core/milestone-3.
* **Model:** sonnet.
