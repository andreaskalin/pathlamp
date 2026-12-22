# The compact map breaks a line where its oracle does

As a reader of text with combining marks
I want a paragraph to wrap the same way whichever map lays it out
so that what I see does not depend on the size of the document.

## Refinement

* **Found 2026-12-21** in GitHub run 50794239471 on `main`, jobs
  `linux-no-tree-sitter`, `linux-arm64` and `linux-musl`: the property
  `anything_maps_as_the_oracle` in
  `crates/pathlamp-layout/tests/map_compact.rs` (line 326) failed. Minimal
  input: `md = "𱍐*ி*"`, `w = 2`, `tab_width: 0`, `join_lines: false`
  (seed `cc 0f6e7bbc999ca25197ae0ca07cda445e7773a667b179ed2840db961ee4394180`).
  A wide character (U+3134D) and then a combining mark (U+0BBF) in
  emphasis. The compact map gives two lines, `𱍐` then `ி`; the oracle gives
  one line with both runs.
* It is not known which one is right. A mark that joins the character
  before it across a style run is what join-within-run (graphemes join only
  within a style run and a row) settled; table-cell-width-per-run changed
  how the paragraph wrapper measures on 2026-12-20. Find which side differs
  from the rule the wrapper follows now, and fix that side.
* Near code-wrap-joined-cluster (a wrapped line of code is not wider than
  its width), but this is the wrapper of paragraphs, not of code.

## Acceptance criteria

- [ ] The minimal input above is a regression case of the property (in its
      `.proptest-regressions` file or as its own test), and passes.
- [ ] Which side was wrong, and why, is recorded here.
- [ ] `anything_maps_as_the_oracle` passes 10 000 cases locally.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.
