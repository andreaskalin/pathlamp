# Display width, graphemes and tabs

As an implementer of a later story
I want grapheme iteration, display width and tab expansion as pure
functions over `TextStore` content
so that layout, later in the project, never has to guess how wide a
character is or where a tab stop falls.

## Refinement

* Grapheme iteration uses `unicode-segmentation`, so multi-codepoint
  clusters (flags, combining characters) are treated as one unit for
  cursor movement and width, not one unit per codepoint.
* Display width uses `unicode-width`, with an `ambiguous-width` option
  (1 or 2) exposed as a parameter rather than hard-coded, since East
  Asian ambiguous-width characters render differently across
  terminals (`docs/research/terminal-compatibility.md`, section 8).
* Known pitfalls from that research to guard against explicitly:
  emoji ZWJ sequences (a joined emoji must not be measured as the sum
  of its parts), VS16 (variation selector forcing emoji presentation,
  which changes width), and regional-indicator flag pairs (two
  codepoints, one visual glyph).
* Tab expansion computes the next stop by display column, not byte
  offset, given a configurable tab width; this matches
  `docs/architecture.md`'s statement that ratatui does not expand tabs
  itself, so codeless must.
* `width_of(&str, options) -> usize` is defined as the sum of the
  widths of the string's graphemes, which is also the property test:
  no separate "fast path" width function that could disagree with the
  grapheme-by-grapheme one.
* This crate does not decide *when* to wrap; that is `codeless-layout`
  in a later track. It only answers "how wide is this text" and
  "where is the next tab stop".
* Out of scope: bidi reordering for display (bidi characters are
  handled defensively by `sanitise`, not shaped here).

## Acceptance criteria

- [ ] Grapheme iteration over a ZWJ family emoji fixture yields one
      grapheme, not one per codepoint.
- [ ] `width_of` on a flag emoji (regional-indicator pair) returns 2,
      not 4.
- [ ] `width_of` with `ambiguous-width=1` and `ambiguous-width=2`
      returns different results for an East Asian ambiguous-width
      fixture character, and each matches its configured value.
- [ ] Tab expansion of `"a\tb"` with tab width 4 places `b` at display
      column 4, not byte offset 2.
- [ ] Property test: for arbitrary strings from the fixture corpus,
      `width_of(s)` equals the sum of `width_of(g)` over `s`'s
      graphemes.

## Execution notes

* **Crates:** codeless-text.
* **Commands:** none.
* **Depends on:** text-store.
* **Model:** sonnet.
