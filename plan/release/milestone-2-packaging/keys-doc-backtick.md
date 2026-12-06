# A key with a backtick reads right in the key reference

As a reader of `docs/keys.md`
I want a key that is a backtick shown as that key
so that the reference is not broken markdown.

## Refinement

* **Found 2026-12-05** by mark-keys: the vi profile binds
  `` ` <char> `` to `mark.jump` (P87), and the generated
  `docs/keys.md` writes it as `` `' <char>`, `` <char>` ``, a code span
  that a backtick inside ends early. The generator (`cargo xtask
  docs`) puts each key in single backticks and does not escape.
* Fix in the generator: a code span whose text holds backticks is
  fenced with more backticks than its longest run, and padded with a
  space when it starts or ends with one (CommonMark's rule). The same
  for any other generated code span (command strings).
* The user guide's key-table test (`crates/codeless/tests/user_guide.rs`,
  `code()`) cannot read a cell with a backtick either, so mark-keys
  put the backtick jump in prose; when this lands, it may read such a
  cell with the same rule.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] The generated reference shows a backtick key as a code span
      that CommonMark renders as `` ` <char> `` (a test parses the
      generated line back), and every other span is unchanged.
- [x] `user_guide.rs`'s `code()` reads a cell fenced with double
      backticks.

## Execution notes

* **Files:** the docs generator in `xtask/`, its tests,
  `docs/keys.md` and `docs/commands.md` (generated),
  `crates/codeless/tests/user_guide.rs`.
* **Depends on:** mark-keys (the binding that shows it).

## As built

* The key cell is written by `keys.effective format=markdown`
  (`markdown_section` in `crates/codeless-core/src/commands/keys.rs`),
  not by `xtask docs`, which copies it. So the key and command cells
  in core use help's `code` (`crates/codeless-core/src/help.rs`, now
  `pub(crate)`), and every span of `docs/commands.md` goes through a
  `code_span` in `xtask/src/docs.rs` (xtask cannot depend on core) with
  the same rule: fence one backtick longer than the longest run, pad
  with a space when the text starts or ends with a backtick or a space.
* `code()` in `user_guide.rs` reads any fence length and strips one
  padding space on each side.
* Regenerated: only the `mark.jump` row of `docs/keys.md` changed (now
  `` `' <char>`, `` ` <char> `` ``); `docs/commands.md` is identical.
* The tests read the generated span back with a small CommonMark reader
  in the test (no markdown dependency in the workspace).
