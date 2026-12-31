# A footnote's reference is shown however deep it is

As a reader of a strange document
I want every character of the text on the screen
so that nothing is dropped without a word.

## Refinement

* **Found 2026-12-30** by the review of comrak-1, older than it, and seen in a release build: `x[^n]` inside eighteen levels of `*` and `_` is drawn as `x`, and `doc.links` has no footnote; inside six levels both are right.
* Below 16 levels emphasis and links become one piece of text (`plain_text` in `crates/pathlamp-markdown/src/inlines.rs`), which skips a footnote's reference: comrak has taken its label out of the tree, so nothing is left. That no text is lost is what the module promises.
* **Settled:** the reference stands there as it is written, `[^n]`, plain text and no link. An image's alternative text, made by the same function, leaves it out as before.
* The checker `shows` in `tests/formula_losses.rs` lets a missing reference pass everywhere: it is to allow it in alternative texts only.
* **Also here**, comments that comrak 1.4 contradicts, no behaviour: front matter (`blocks.rs`, `lib.rs`), reference links (`links.rs`), the footnote that is walked twice (`labels.rs`, `lib.rs`), and "Replaced by the gfm-extras story" (`inlines.rs`).

## Acceptance criteria

- [x] The reference is shown at 15, 16, 17 and 40 levels, with the exact source range of its text.
- [x] The property test finds the fault when the mend is taken out.
- [x] The comments named say what 1.4 does.

## Execution notes

* **Crates:** pathlamp-markdown. One implementer, test-first.
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-31)

* `plain_text` writes a reference as it stands, unless an image is around the flattened node, is that node or is in it. `red` proven for 3230a725d.
* The property finds the fault when the mend is taken out; it got a piece of its own for it, since random pieces hardly ever nest so deep.
* **Verified:** a fresh review ("join it"; 185,000 deep documents without a panic; 4,394 files without a NUL parsed and laid out as on `main`), `ci --affected` with nul-is-no-white-space (11,311 passed).
* Not measured: the cost of a very deep or wide node. By reading, a flattened node is walked once.
