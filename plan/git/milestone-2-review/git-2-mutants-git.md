# git 2's surviving mutants: the git crate and the tui

As a maintainer
I want a test for each mutant that survived git 2's milestone-end run
in `codeless-git` and `codeless-tui`
so that a hunk's end, the diff's line classes and the gutter marks are
pinned.

## Refinement

* The run on `main` e2c92858 (`notes.md`, "Mutants, 2026-12-09 and
  2026-12-10"): `codeless-git` 157 found, 125 caught, 19 missed;
  `codeless-tui` 99 found, 74 caught, 19 missed. The missed are
  listed at the end of this file.
* What they say, read before writing tests:
  * `diff.rs` `hunk_line` and `walk`: nothing checks that a hunk
    ends after the lines its header counts. A line starting with `+`,
    `-` or a space right after a hunk's last line (the next file's
    `--- a/...`, say) must not join the hunk. **Possibly a real bug**:
    if a test shows one, a `red:` commit and the fix.
  * `diff.rs:275` an added file without a final newline; `diff.rs:297`
    the prelude lines' classes; `show.rs:43` the header lines'
    `diff.meta` class.
  * The tui's `marks.rs`: removed marks and the marker classes; `of`
    with a revision that has no runs; `take` ignoring another command
    or state, and an older revision arriving after a newer one;
    `shown_last` for a layout line ending at column 1 of the next
    source line.
  * `motion.rs:442` the "no hunk after/before" message by direction;
    `toc.rs:204` a diff heading that is not a hunk; `view.rs:1750` a
    gutter exactly as wide as the marks.
* Tests only; a real bug gets a `red:` commit and a fix here, said in
  "As built". An equivalent mutant gets its reason in "As built".
  Re-run `cargo mutants` on the touched functions (`--package <crate>
  --test-package <crate> --test-package codeless --timeout 600`),
  under the mutants lock.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each missed mutant below, or a reason in "As built"
      that it is equivalent; `cargo mutants` scoped to the touched
      functions finds none missed.

## Execution notes

* **Files:** tests in `crates/codeless-git` (its unit tests or
  `tests/`) and `crates/codeless-tui/tests/` (`git_marks.rs`,
  `hunk` tests); source only for a real bug.
* **Depends on:** nothing. Runs beside git-2-mutants-core.

## The missed mutants

* `crates/codeless-git/src/diff.rs:137:23: replace match guard new > 0 with true in hunk_line`
* `crates/codeless-git/src/diff.rs:138:23: replace match guard old > 0 with true in hunk_line`
* `crates/codeless-git/src/diff.rs:139:30: replace match guard old > 0 && new > 0 with true in hunk_line`
* `crates/codeless-git/src/diff.rs:137:27: replace > with >= in hunk_line`
* `crates/codeless-git/src/diff.rs:138:27: replace > with >= in hunk_line`
* `crates/codeless-git/src/diff.rs:139:38: replace && with || in hunk_line`
* `crates/codeless-git/src/diff.rs:139:34: replace > with >= in hunk_line`
* `crates/codeless-git/src/diff.rs:139:45: replace > with >= in hunk_line`
* `crates/codeless-git/src/diff.rs:158:16: replace > with >= in walk`
* `crates/codeless-git/src/diff.rs:158:27: replace > with >= in walk`
* `crates/codeless-git/src/diff.rs:161:25: replace -= with += in walk`
* `crates/codeless-git/src/diff.rs:161:25: replace -= with /= in walk`
* `crates/codeless-git/src/diff.rs:164:25: replace -= with += in walk`
* `crates/codeless-git/src/diff.rs:164:25: replace -= with /= in walk`
* `crates/codeless-git/src/diff.rs:275:16: delete ! in diff_document_added`
* `crates/codeless-git/src/diff.rs:297:35: replace == with != in document`
* `crates/codeless-git/src/show.rs:43:22: replace < with == in show_document`
* `crates/codeless-git/src/show.rs:43:22: replace < with > in show_document`
* `crates/codeless-git/src/show.rs:43:22: replace < with <= in show_document`
* `crates/codeless-tui/src/marks.rs:54:13: delete match arm "removed" in Kind::parse`
* `crates/codeless-tui/src/marks.rs:70:9: replace Kind::class -> &'static str with ""`
* `crates/codeless-tui/src/marks.rs:70:9: replace Kind::class -> &'static str with "xyzzy"`
* `crates/codeless-tui/src/marks.rs:127:60: replace && with || in Marks::of`
* `crates/codeless-tui/src/marks.rs:133:39: replace || with && in Marks::take`
* `crates/codeless-tui/src/marks.rs:144:47: replace > with == in Marks::take`
* `crates/codeless-tui/src/marks.rs:144:47: replace > with >= in Marks::take`
* `crates/codeless-tui/src/marks.rs:257:30: replace && with || in shown_last`
* `crates/codeless-tui/src/marks.rs:257:17: replace > with == in shown_last`
* `crates/codeless-tui/src/marks.rs:257:17: replace > with < in shown_last`
* `crates/codeless-tui/src/marks.rs:257:17: replace > with >= in shown_last`
* `crates/codeless-tui/src/marks.rs:257:41: replace == with != in shown_last`
* `crates/codeless-tui/src/marks.rs:258:18: replace - with + in shown_last`
* `crates/codeless-tui/src/marks.rs:258:18: replace - with / in shown_last`
* `crates/codeless-tui/src/motion.rs:442:37: replace > with == in hunk`
* `crates/codeless-tui/src/motion.rs:442:37: replace > with < in hunk`
* `crates/codeless-tui/src/motion.rs:442:37: replace > with >= in hunk`
* `crates/codeless-tui/src/toc.rs:204:50: replace && with || in Toc::hunk_lines`
* `crates/codeless-tui/src/view.rs:1750:19: replace > with >= in render_body`
