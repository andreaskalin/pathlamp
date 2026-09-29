# Wrapping

As a reader
I want paragraphs and other prefixed text greedily word-wrapped to
the available width, with long words broken rather than dropped
so that I can read a document at any terminal width without losing
text markless would have clipped.

## Refinement

* Greedy word wrap over a block's styled runs, producing multiple
  `Line`s at `width`; ported from markless's `wrap_spans` with its
  MIT copyright notice in a comment and an entry in
  `THIRD-PARTY.md`.
* `prefix_first` / `prefix_next` parameters give hanging indents: a
  wrapped list item's first line gets one prefix (`1. `), its
  continuation lines another (spaces) — the same shape as markless's
  ported function, reused by the `lists` and `quotes-and-alerts`
  stories.
* Display width is measured with unicode-width, iterating by
  grapheme rather than byte or `char`, per the drift pitfall in
  `research/terminal-compatibility.md` section 8 (emoji ZWJ
  sequences, VS16, East Asian ambiguous width).
* Deliberate departure from the ported function: markless's
  `wrap_spans` does not break long words, so a single unbreakable
  word longer than `width` would overflow. This port does break such
  a word at a grapheme boundary, to satisfy the "never discard text"
  design stance — record this modification in the attribution
  comment, since the function is adapted, not verbatim.
* Leading whitespace at a wrap point is dropped on the continuation
  line, kept from markless's behaviour; hanging-indent prefixes still
  render as visible content.

## Acceptance criteria

- [x] Wrapping a paragraph at a width narrower than its longest word
      breaks that word across lines without losing any characters.
- [x] Property test: joining the wrapped lines' text, with prefixes
      stripped, reproduces the paragraph's plain text exactly, for a
      corpus including CJK and emoji fixtures.
- [x] A wrapped item's first line uses `prefix_first` and its
      continuation lines use `prefix_next`, verified on the rendered
      `Line`s.
- [x] No wrapped line exceeds `width` display columns, measured with
      unicode-width, for a fixture containing wide East Asian
      characters.
- [x] The ported wrap function's doc comment carries markless's MIT
      copyright notice, and the function is listed in
      `THIRD-PARTY.md`.

## Execution notes

* **Crates:** codeless-layout, codeless-text.
* **Commands:** none.
* **Depends on:** layout-core.
* **Model:** sonnet.
