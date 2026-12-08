# `--raw` keeps the empty lines of a list

As a reader who scripts codeless
I want `codeless ctl --raw` to print one line for every line of a
result
so that a screen or a list I read back has its blank lines where they
are, and its line count is the result's.

## Refinement

* **Found 2026-12-08** while preparing the demo of git 2: `codeless ctl
  --raw view.render` of a diff left out the empty context lines, which
  plain `view.render` and `doc.text` keep. Not particular to a diff:
  every empty row is dropped (an empty line of a text file, the blank
  rows under a short document).
* **The cause:** `raw_text` in `crates/codeless/src/main.rs` prints an
  array result by calling `raw_line` on each string, and `raw_line`
  adds a newline only to a string that is not empty and does not
  already end in one. An empty item therefore prints nothing. The same
  `raw_text` serves `codeless run --raw` and `--batch` (`ctl.rs`
  imports it).
* **The fix:** each item of an array prints as its sanitised text and
  exactly one newline, an empty item as an empty line. A string result
  keeps today's rule (a newline added unless it is empty or ends in
  one). An array item that itself contains a newline is printed as it
  is plus one newline, so each item ends a line.
* **Docs:** the `--raw` help in `crates/codeless/src/main.rs` and its
  generated copies say that an array prints one line per item, an
  empty item as an empty line (`cargo xtask docs`).
* **Split roles:** none (the text is sanitised as before; only the
  line ends change). **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] `raw_text` of the array `["a", "", "b"]` is `"a\n\nb\n"`; of the
      string `"a"` it is `"a\n"`, of `"a\n"` it is `"a\n"`, of `""` it
      is `""`.
- [x] `codeless ctl --raw view.render` on a document with an empty
      line prints as many lines as the `lines` array of plain
      `view.render`, the empty line among them
      (`crates/codeless/tests/ctl.rs`).
- [x] Property test: for any array of strings without a newline, the
      raw text has exactly as many lines as the array has items, and
      its lines are the items, sanitised.

## Execution notes

* **Files:** `crates/codeless/src/main.rs` (`raw_text`, `raw_line`, the
  `--raw` help), `crates/codeless/tests/ctl.rs` (or the test file that
  already covers `--raw`), the regenerated help copies.
* **Depends on:** nothing.

## As built (2026-12-08)

* `raw_text` prints each array item through `raw_item`: the sanitised
  item and exactly one newline. A string result keeps `raw_line`.
* `crates/codeless` gained `proptest` as a dev-dependency (the
  workspace's; no new crate). `examples/scripts/render.expected` gained
  the blank rows `--raw` used to drop.
* Verified by the orchestrator: ci, clippy (both feature sets), red 1
  of 1.
