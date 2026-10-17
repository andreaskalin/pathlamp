# Coloured input

As a reader
I want SGR colour sequences already present in piped input, like
`git diff --color`, turned into styles, with everything else
stripped
so that coloured tool output looks right and can never sneak an
escape sequence to my terminal.

## Refinement

* Input already containing ANSI escape sequences (`git diff --color
  | codeless -`, `man foo | codeless -`) is parsed, not sanitised
  away wholesale: SGR (`ESC [ … m`) sequences become styled spans —
  bold, colour, underline and so on — mapped onto the same abstract
  style machinery the `themes` story already defines. Every other
  escape sequence is sanitised, per the hard rule that a viewed file
  must never be able to send an escape sequence to the terminal.
* This is a distinct input path from markdown parsing: content
  recognised as containing SGR sequences (via the `stdin-input`
  story's content-based kind detection) is routed through an
  ANSI-to-spans parser rather than comrak, producing `line` blocks
  with styled spans — the same shape already used for source files
  in the document model.
* SGR colour codes map to the same abstract style representation the
  `themes` story defines (foreground colour, bold, underline), not
  to raw ANSI codes carried through verbatim, so degradation still
  happens exactly once, later, in `codeless-term`.
* Non-SGR sequences (cursor movement, OSC, DCS, anything else) are
  stripped entirely, never passed through and never rendered as
  visible text.
* A malformed or truncated escape sequence (a stray `ESC` with no
  valid terminator) does not panic; the rest of the line still
  renders.

## Adjusted (2026-10-15, against the code)

Checked against `main` at `96a4297`. The document model had no place for a colour; **decided: option B**
(P58, Andreas, 2026-10-15). The contract sentences are in
`docs/architecture.md` already; the implementer does not edit them.

* **What exists and is reused.** Sanitising is
  `codeless-text/src/sanitise.rs`: every C0 control (ESC as `^[`),
  DEL, C1 and the bidi controls become fixed visible replacements, with
  `pieces` mapping each back to its source range; layout and `render`
  draw through it, so today `git diff --color | codeless -` shows
  `^[[31m` in the text and nothing reaches the terminal. The abstract
  style is `codeless_theme::Style { fg: Option<Color>, bold, italic,
  underline, strikethrough, reverse }` with `Color` the 16 named
  colours, `Indexed(u8)` and `Rgb`; `codeless-term` degrades it once
  (`degrade.rs`), and `sgr.rs` writes it for `render --color`. The
  kind detection for `-` is `commands/doc.rs::parse_text` (table,
  markdown by sniff, `codeless_source::is_source`, else `text`). A
  `source` or `text` document is `line` blocks; a `source` line has one
  `token` span with no class, and its classes come later from the
  highlighting job (`doc.progressed`), overlaid by the viewer
  (`codeless-tui/src/tokens.rs`) and by `render`. Layout lays a `line`
  block whose spans are all `token` out **as its source text** with
  class `text` (`codeless-layout/src/fallback.rs::is_token_line`,
  `source_lines`): classes on token spans in the document are not
  drawn. `highlight.rs` resolves a language only for `source`
  (line 415), so a `text` document gets no tokens overlaid.
  `render --color=never` writes no escape sequence at all; `none`
  keeps bold, underline and the other attributes (P41).
* **What the story got wrong.** The parser belongs in
  `codeless-source` (source and plain text to model, pure), not
  `codeless-markdown`; the detection in `parse_text`. The kind is
  `text` with `line` blocks, no new kind. "Mapped onto the same
  abstract style machinery the themes story defines": a span has
  `class?` and nothing else (`docs/architecture.md`, document model),
  and a class is one string that a theme maps to a style; there is no
  way to say "red" or "bold red" on a span, and no class for a colour.
  Criterion 5 named `--color=never` for "attributes without colour";
  that is `--color=none` (P41). The crate list named
  `codeless-theme`; it is touched only if option A below is chosen.
* **The decision (contract; Andreas).** How an SGR colour reaches a
  span:
  * *A. Classes.* A closed vocabulary added to the theme classes:
    `ansi.fg.<name>` for the 16 colours (`ansi.fg.red`,
    `ansi.fg.bright-blue`), `ansi.bg.<name>` likewise, `ansi.bold`,
    `ansi.dim`, `ansi.italic`, `ansi.underline`, `ansi.strike`,
    `ansi.reverse`; 256-colour and true colour mapped to the nearest
    of the 16. A run with a colour and attributes nests: `strong`,
    `emphasis` and `strike` containers exist for bold, italic and
    strike; underline, dim and reverse have none, so a run with
    underline and a colour has to choose. Lossy for `delta`, `bat`
    and anything true-colour; themeable; no model change (the class
    list is `codeless-theme`'s, not a contract). Layout must still
    learn to draw a `line` block from its spans.
  * *B. A style on the span.* `Span` gains `style?: SpanStyle { fg?,
    bg?, bold, dim, italic, underline, strike, reverse }`, serialised
    only when set, with `fg`/`bg` as the theme's `Color` text form
    (`red`, `indexed:208`, `#rrggbb`); `Run` gains `style?`, merged
    over the class's theme style by the client (bold on, colour
    replaced); `codeless-term` degrades the merged style as any other.
    Lossless, one representation for every SGR source (later `git
    diff` and `blame` documents too); touches three contracts: the
    document model (`Span`), the layout contract (`Run`) and
    `docs/architecture.md`'s "Colours exist only in themes" sentence
    (which becomes "… and in input that carried them").
  **Recommended default: B.** Coloured input is colour the tool
  chose, not a class the theme should restyle, and a lossy 16-colour
  mapping is what the reader would notice first in `delta` output.
  **Decided: B** (P58). The refinement below is written for B; the
  remarks on where A differs no longer apply.
* **Where the work goes** (B).
  1. *Pure, `crates/codeless-source/src/ansi.rs`*: `has_sgr(text) ->
     bool` over the first 4 096 bytes (an `ESC [`, parameters, `m`),
     and `parse_ansi(path, text: TextStore) -> Document`: kind `text`,
     one `line` block per line; the escape bytes **stay in the text**
     (offsets are file bytes; `doc.text` and a yank give them
     sanitised, `^[[31m`, which is "never discard text"), and the
     line's spans cover only the visible stretches, each a `text` span
     with the `style` in force, so the sequences lie between spans as
     markdown's delimiters do. A state machine over bytes: SGR
     (`ESC [` parameters `m`; `0` resets, `1 2 3 4 7 9`, `22 23 24 27
     29`, `30–37 90–97`, `39`, `40–47 100–107`, `49`, `38;5;N`,
     `48;5;N`, `38;2;R;G;B`, `48;2;R;G;B`; unknown parameters ignored)
     changes the style; every other CSI, an OSC (ended by BEL or
     `ESC \`), a DCS, APC, PM, SOS and a lone ESC with any other byte
     are skipped: not a span, no text. A sequence cut by the end of
     the text or of the line is skipped to where the state machine
     gave up; the rest of the line is a span. Nothing panics on any
     byte sequence (property test). `is_source` is not consulted for a
     text that `has_sgr`.
  2. *Detection, `commands/doc.rs::parse_text`*: after the table and
     markdown checks, `has_sgr` routes to `parse_ansi`, for `-` and
     for a file alike (`.log` files from CI carry colour).
  3. *Model*, `codeless-model`: `Span.style`; `Document::links` and
     the serialisation tests gain the field (skip when `None`).
  4. *Layout*, `codeless-layout`: a `line` block whose spans are not
     all `token` is already laid out from its spans
     (`fallback.rs`), through `paragraph::lay_out`; it must not wrap
     or join them as a paragraph: a new `line` path lays the spans of
     a `line` block out in order on one layout line (wrapping as a
     `text` line wraps today), the gaps between spans (the sequences)
     rendering nothing and mapping to the next span, as markup
     delimiters do. `Run` carries the span's `style`. (A: the class
     instead, and containers nest.)
  5. *Client*, `codeless-tui/src/style.rs` and `render.rs`: the run's
     style merged over its class's theme style; `--color=none` drops
     the colour and keeps the attributes, as P41 says it does for a
     theme's.
* **Tests.** `crates/codeless-source/tests/ansi.rs`: the parser, with
  a fixture `fixtures/ansi/git-diff.txt` (made with `git diff
  --color` on a small repository and committed) and `man`-style
  bold/underline (`ESC[1m`, `ESC[4m`); the two properties below are
  mandatory. `crates/codeless-layout/tests/line_spans.rs`: the line
  path and its mapping. Command tests in
  `crates/codeless-core/tests/ansi.rs` (`doc.parse` on the fixture,
  `doc.text` sanitised); black box in `crates/codeless/tests/render_color.rs`:
  `render --color=always`, `--color=none`, `--color=never` on the
  fixture.
* **Split roles: yes.** Sanitising (what reaches the terminal from a
  file that holds escape sequences) and layout's source mapping. The
  test author writes the properties; the orchestrator checks them red;
  the implementer may not change them. Security-sensitive: an
  architect review of the state machine's skipping rules before
  merge (`docs/execution-guide.md`, escalation 3).
* **Points:** 8 (was 5): the parser (3), layout's line path (2), the
  model and client plumbing (2), the fixtures and properties (1).
  **Model:** opus (sanitising).

## Acceptance criteria

- [x] Piping `git diff --color`-style output (a fixture with SGR
      colour and bold sequences) produces spans whose style (colour,
      bold) matches the source SGR codes, in `doc.parse`'s document;
      `doc.text` returns the text with the sequences sanitised
      (`^[[31m`), never raw.
- [x] A non-SGR escape sequence (a cursor-movement CSI, an OSC ended
      by BEL or `ESC \`) in the input produces no escape bytes and no
      visible artefact in `view.render` or `codeless render`.
- [x] Property test: for any byte sequence mixed from text, SGR
      sequences, other escape sequences and truncated ones, no ESC
      byte reaches the rendered output of `render --color=never`, and
      every byte of the text is either inside a span's `source` or
      inside a sequence the parser skipped (nothing is silently lost).
- [x] A malformed SGR sequence (an unterminated `ESC [`, an `ESC` at
      the end of the text) does not panic; the rest of the line still
      renders.
- [x] Rendering ANSI-coloured input through `codeless render
      --color=none` keeps bold and underline mapped from SGR while
      suppressing colour; `--color=never` writes no escape sequence;
      `--color=always` writes the colours (P41).

## Execution notes

* **Crates:** codeless-source (`ansi.rs`), codeless-model
  (`Span.style`, under option B), codeless-layout (the `line` path
  from spans, `Run.style`), codeless-core (`parse_text`),
  codeless-tui and codeless (`render.rs`): the merge; `fixtures/ansi/`.
* **Commands:** none; `doc.parse`, `doc.open`, `view.render` and
  `render` serve it.
* **Depends on:** P58 (decided: B); markdown/milestone-4 (built);
  large-files (compact layout) first, since both change
  `codeless-layout`'s builder. Not on stdin-input: `doc.open -` works
  already.
* **Model:** opus.
* **Points:** 8.

## Ruled (orchestrator, 2026-10-16; for Andreas to review)

Readings the test author took where the story is open; the red tests
state them and the implementer keeps them.

* A line of escape sequences alone is a `text` line with one empty
  span, so layout tells it from a plain line and shows it empty, never
  its source.
* The style in force carries across a line ending, as on a terminal,
  until a reset.
* `ESC[m` (empty parameters, git's reset) is a reset; a CSI with a
  private marker (`CSI > 4;2 m`) is not SGR.
* An ESC inside a cut CSI or an unterminated OSC starts a new sequence.
* A file holding escape sequences but no SGR is not routed to the
  parser by `has_sgr`; it is shown as today, sanitised (`^[`). Safe,
  and the criterion-2 inputs begin with an SGR.
* Not pinned exactly: C1 CSI (U+009B), `ESC ( B`, SS2 and SS3, colon
  sub-parameters, and how `38;5;N` with N below 16 maps.

## As built (2026-10-16)

* **Model** (`codeless-model`). `Span.style: Option<SpanStyle>`,
  `SpanStyle { fg?, bg?, bold, dim, italic, underline, strike,
  reverse }`; `fg`/`bg` are strings in the theme's text form (the model
  does not depend on the theme); `style`, the colours and each flag are
  serialised only when set. `Span::new` leaves it `None`.
* **Parser** (`codeless-source/src/ansi.rs`). One state machine over the
  bytes of each line serves `has_sgr` (first 4 096 bytes, split at line
  endings) and `parse_ansi`. CSI: parameter bytes, intermediates, a
  final byte; SGR only with final `m`, no intermediate and parameters of
  digits, `;` and `:` (so a private marker is not SGR). OSC ends at BEL
  or `ESC \`; DCS, SOS, PM, APC at `ESC \`; CAN and SUB abort any of
  these control strings (ECMA-48; architect review) and are text again,
  the `ESC \` that would have ended it then a sequence of its own; `ESC` plus intermediates
  plus a final byte, and `ESC` plus one byte in `0x30`–`0x7E`, are
  whole; `ESC` before any other byte is the ESC alone. A sequence never
  passes its line's end; one cut by a byte that cannot continue it ends
  before that byte (an ESC starts the next sequence, anything else is
  text again). Every sequence splits the spans; text spans are `text`
  leaves with the style in force, which carries across lines; a line of
  sequences alone has one empty span at its end. SGR: `0`/empty reset,
  `1 2 3 4 7 9`, `22 23 24 27 29`, `30–37 90–97 39`, `40–47 100–107 49`,
  `38/48;5;N` (`indexed:N`, any N), `38/48;2;R;G;B` (`#rrggbb`); a
  parameter with `:` and any other code is ignored. Not pinned and so
  chosen: C1 CSI (U+009B) is text (sanitised at render), `ESC ( B` is
  skipped whole, colon sub-parameters are ignored, `38;5;N` with N < 16
  is `indexed:N`.
  Positions are counted by a cursor as the parser walks a line, from
  the block's start, not asked of the store per span (which counted
  characters from the line's start: quadratic in a long line, found by
  the architect review). 10 000, 80 000 and 200 000 spans on one line
  parse in about 8, 43 and 104 ms unoptimised.
* **Routing** (`codeless-core/src/commands/doc.rs::parse_text`): table,
  markdown, then `has_sgr` → `parse_ansi`, then source, then text.
* **Layout** (`codeless-layout`). `Run.style: Option<Box<SpanStyle>>`
  (boxed to keep `Run` small for the compact layout), with a `Debug`
  that shows it only when set, so the oracle comparisons of
  `map_compact` hold. `SpanStyle` is re-exported, so the clients name it
  without depending on the model. A `line` block whose spans are all
  `text` spans goes through `fallback::line_spans`: one line, class
  `text`, no wrap, each grapheme through `Builder::push_styled`; runs
  split where class, link or style change. Generated documents (`line`
  blocks of `link` spans) keep the paragraph path. The height pass is
  unchanged: a line with spans is not its plain-ASCII shortcut, so it
  is measured by the builder that lays it out.
* **Clients**. `codeless_tui::with_span_style(class_style, span)` is
  `overlaid` with the span's style: attributes added, colour replaced.
  The viewer's paint (`view.rs`, three lines) and `codeless render`
  (`render.rs`) apply it before the focus and cursor overlays;
  `codeless-term` degrades the result as before, so `--color=none`
  keeps the attributes and `never` stays the plain path.
* **Not drawn**: the theme `Style` has no background and no dim, so a
  span's `bg` and `dim` are in the model and in `Run.style` but not on
  screen. Drawing them needs `bg` and `dim` in `codeless_theme::Style`
  and in `codeless-term`'s degrade and SGR writer.
* **An existing test changed**: `codeless-layout/tests/paragraph.rs`
  builds `Run` literals and gained `style: None` (no behaviour change).

## Waiting for Andreas (2026-10-16)

Built; 3 tests fail, none in the code. Two given red tests are wrong
and one existing test expects the old display. The implementer may not
edit the given tests, and the orchestrator left the corrections to
Andreas since they touch the sanitising tests. Proposed:

1. `crates/codeless-source/tests/ansi.rs`,
   `the_escape_bytes_stay_in_the_text_and_lie_between_the_spans`: the
   block's range is `(0, 18)`, not `(0, 21)` (the input is 19 bytes
   with its line ending; the test's own span ranges end at 18).
2. Same file, `every_byte_is_in_a_span_or_in_a_skipped_sequence`: the
   expected lines count a last line with no pieces and no ending,
   which `Document::from_text` does not make (shrunk case: lines
   `[[], []]`, endings `["\n", ""]`). The expected value must drop it.
   A first try at the fix still failed one case in 5000; to be looked
   at with the fix.
3. `crates/codeless/tests/viewer.rs`,
   `a_file_s_escape_sequences_never_reach_the_terminal`:
   `fixtures/hostile/escape-sequences.txt` holds an SGR line, so it is
   coloured input now and its other sequences are skipped: the screen
   shows `Clear screen:  after`, not `Clear screen: ^[[2J^[[H after`.
   Nothing is executed. The question for Andreas: is that the wanted
   display for a hostile file (one SGR line hides its other sequences
   instead of showing them as `^[`), as criterion 2 says, or should a
   file with non-SGR sequences stay on the `^[` path? Either way the
   test changes or the fixture splits.

Also open: span `bg` and `dim` are kept but not drawn
(`codeless_theme::Style` has neither); a follow-up story.

## Verified by the orchestrator (2026-10-16)

Red check 6 of 6, and 1 of 1 for the review's tests; the given tests
unchanged by the implementer. Architect review (Fable): no file byte
reaches the terminal as a control or escape; the two defects it found
(quadratic positions in a long line, CAN/SUB in a control string) are
fixed under red tests. Suite: only the three tests in "Waiting for
Andreas" fail, apart from watcher tests while inotify watches were
exhausted. Mutants: a partial run (stopped by Claude Code for low
memory at about 70 of 203): 66 caught, 2 timeouts, 2 missed: one now
caught (`span_style_flags.rs`), one equivalent (`has_sgr` reading the
prefix as one line). The rest of the mutants are not run.

## Decided and merged (2026-10-17)

Andreas accepted the recommendation and the rulings: a file with an SGR
sequence is coloured input and its other sequences are skipped. The
orchestrator corrected the two given tests (the block's range is
`(0, 18)`; the property's expected lines drop a last empty line with
no ending after another line, while an empty text stays one empty
line) and changed the viewer test: `escape-sequences.txt` shows
`Clear screen:  after`, and a new fixture,
`fixtures/hostile/escape-sequences-no-sgr.txt` (in the manifest), keeps
`Clear screen: ^[[2J^[[H after`. Checked both ways: the corrected tests
fail on the red commit's stubs and pass on the code (the property at
20 000 cases, twice); the new viewer expectation fails on `main`
before this story. Rebased on `main`: red check 7 of 7, fmt, clippy and
`cargo xtask ci` pass. One full run crashed with SIGSEGV in
`source_outline_props` (unchanged by this branch; 20 runs alone here
and 20 on `main` passed; recorded in the backlog). Span `bg` and `dim`
not drawn: a follow-up story, as Andreas agreed. Its remaining
mutants are run at the milestone's end.
