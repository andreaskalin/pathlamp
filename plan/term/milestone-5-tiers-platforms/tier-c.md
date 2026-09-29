# Old terminals

As a reader
I want codeless to still work, in a reduced but honest way, on an old
terminal or the Linux console
so that I can read a file on a machine where nothing better than
`TERM=linux` or `TERM=vt100` is available.

## Refinement

* Tier C covers the Linux console (`TERM=linux`) and the vt100/vt220
  class: 16 colours or mono, ASCII or basic glyphs (from `glyph-sets`),
  keyboard only, no clipboard, no hyperlinks, alternate screen
  optional. All of this already falls out of `Caps` correctly filled
  by `env-caps`/`colour-detection`/`glyph-sets` and consumed by
  `degrade`; this story is mainly about proving the combination is
  correct end to end, and closing any gap those stories left.
* The Linux console maps 256 and 24-bit colour to 16 basic colours (8
  for background) and simulates italic, underline and dim with colour
  rather than true attributes (`[V]` `console_codes(4)`); `degrade`'s
  mono/16-colour cascade already produces compatible output, so this
  story asserts that behaviour against `TERM=linux` specifically
  rather than re-implementing it.
* vt100/vt220 hardware behaviour is not verified in the research
  (`[U]`): no colour, mouse or alternate screen; unknown private modes
  should be ignored rather than causing visible corruption; UTF-8 box
  drawing is unusable, so ASCII glyphs are required, not just
  preferred. Because real hardware cannot be tested, correctness here
  is defined as "the harness, under `TERM=vt100`, sends no colour
  sequences, no mouse mode requests and no OSC sequences" — a
  byte-level contract, not a claim about how real vt100 hardware would
  render it.
* Mouse is not requested at all under tier C: `mouse-modes` must
  observe `caps.mouse` being false for `TERM=linux`/`vt100` and skip
  sending the SGR mode sequences, rather than sending them and hoping
  they are ignored.
* Out of scope: any new terminal capability specific to tier C; this
  story is verification and gap-closing across capabilities already
  built, not new functionality.

## Acceptance criteria

- [ ] Harness test: `TERM=vt100 codeless README.md` sends no colour
      SGR sequences, no OSC sequences of any kind, and no mouse mode
      requests, asserted on the raw bytes.
- [ ] Harness test: `TERM=linux codeless README.md` maps a themed
      heading colour to one of the 16 basic ANSI colours, not 256 or
      RGB.
- [ ] Harness test: `TERM=vt100` renders box-drawing/rule elements
      using only ASCII characters (no UTF-8 box-drawing bytes in the
      output).
- [ ] Harness test: under `TERM=vt100`, `clip.copy` and hyperlink
      rendering both produce no output-side escape sequences (no OSC
      52, no OSC 8), consistent with tier C offering neither.
- [ ] A keyboard-only interaction (moving down a document) works
      identically under `TERM=vt100` and `TERM=xterm-256color` in the
      harness, proving keyboard navigation does not depend on tier.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** none.
* **Depends on:** term/milestone-2, tier-d.
* **Model:** sonnet.
