# Code block frames

As a reader
I want fenced code blocks framed with a language label, wrapping
instead of clipping when a line is too wide
so that I can read every character of a code sample regardless of
terminal width.

## Refinement

* Port markless's code-frame shape (`emit_code_block`,
  `research/markless.md` section 5): top border `┌ lang ───┐`, body
  lines `│ code   │`, bottom border `└───┘`, with the MIT attribution
  comment and a `THIRD-PARTY.md` entry.
* Deliberate deviation from the ported behaviour: markless sizes the
  frame to the longest line plus three columns and uses the raw
  terminal width, not its own `--wrap-width`. This story frames to
  the layout `width` parameter consistently, at every width — call
  this out explicitly in the code comment as a correction, not a
  faithful port.
* No syntax highlighting yet: code lines render as plain text runs
  with class `code.block`. Highlighting arrives in milestone 4 and
  replaces these runs with `token.*`-classed ones, without changing
  the frame layout.
* A code line longer than the available width (minus the frame's
  borders) wraps onto a continuation line inside the frame, in
  explicit contrast to markless, which clips wide code and treats
  the missing right border as the cue. The `Layout` result marks the
  block as wrapped, so a client could offer horizontal scroll
  instead later.
* Under the `ascii` glyph set the frame uses `+`, `-` and `|` only,
  with an ASCII shape for every border character used.

## Acceptance criteria

- [x] A fenced code block with a language info string renders a
      frame whose top border includes the language label.
- [x] A code line longer than the available width wraps onto a
      continuation line inside the frame instead of being clipped:
      every character of the original line appears somewhere in the
      output.
- [x] The frame's width equals the layout `width` parameter, verified
      by rendering the same fixture at two different widths.
- [x] Under the `ascii` glyph set the frame uses only `+`, `-` and
      `|`.
- [x] The ported frame-drawing function's doc comment carries
      markless's MIT copyright notice and appears in
      `THIRD-PARTY.md`.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** layout-core, wrapping.
* **Model:** sonnet.
