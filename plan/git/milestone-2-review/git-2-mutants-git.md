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

## As built (2026-12-10)

Tests added:

* `crates/codeless-git/tests/diff.rs`: `a_hunk_of_added_lines_ends_after_its_new_length`,
  `a_hunk_of_removed_lines_ends_after_its_old_length`,
  `a_hunk_of_context_ends_after_its_length`, `a_mixed_hunk_ends_after_both_lengths`,
  `the_next_files_header_lines_do_not_join_a_finished_hunk`,
  `an_added_line_after_the_new_side_is_used_up_ends_the_hunk`,
  `a_removed_line_after_the_old_side_is_used_up_ends_the_hunk`,
  `a_context_line_after_one_side_is_used_up_ends_the_hunk`,
  `a_backslash_line_before_the_first_hunk_belongs_to_the_header`,
  `a_new_file_with_a_final_newline_has_no_no_newline_line`,
  `a_new_file_without_a_final_newline_has_git_s_no_newline_line`
  (`hunk_line`, `walk`, `diff_document_added`).
* `crates/codeless-git/tests/show.rs`: `a_commit_s_header_is_meta_and_its_message_context`,
  `an_object_that_is_no_commit_is_context_before_any_section` (`show_document`,
  and the prelude filter in `document`).
* `crates/codeless-tui/src/marks.rs`, a `#[cfg(test)]` module (the
  functions are `pub(crate)` or private, so an integration test cannot
  reach them): `Kind::parse` and `Kind::class`, `Marks::of` (revision,
  path, empty runs, option off), `Marks::take` (other command, state not
  done, older revision after a newer, same or newer replaces),
  `shown_last` (a line ending at column 1 of the next source line, an
  empty line, one inside a later line).
* `crates/codeless-tui/tests/hunk_motion.rs`:
  `the_no_hunk_message_says_after_for_next_and_before_for_prev` and
  `a_diff_of_files_with_no_hunk_has_no_hunk_to_step_to` (two new binary
  files: file headings are the deepest level, no `@@`; kills
  `Toc::hunk_lines`'s `&&` to `||`).

Equivalent mutants:

* `motion.rs` `hunk`, `count > 0` to `count >= 0`: `count == 0` returns
  just before, so `count` is never 0 there.
* `view.rs` `render_body`, `gutter > mark_width` to `>=`: with equal
  widths `gutter::draw` gets width 0, computes 0 digits and
  `set_stringn(.., 0)` writes nothing; no observable change.

Bugs found: none. No test showed a hunk joined past its counted lines,
so there is no `red:` commit (run `cargo xtask red` with `--allow-none`).

Scoped mutants (CARGO_PROFILE_DEV_DEBUG=0, under the lock):

* `codeless-git` (`diff.rs`, `show.rs`; functions `hunk_line|walk|diff_document_added|document|show_document`):
  51 mutants tested in 20m: 45 caught, 6 unviable, 0 missed.
* `codeless-tui` (`marks.rs`, `motion.rs`, `toc.rs`, `view.rs`; the filter
  `Kind::parse|Kind::class|Marks::of|Marks::take|shown_last|Toc::hunk_lines|render_body|in hunk$`,
  with `a_sequence_fed_in_one_call_does_what_its_keys_fed_one_by_one_do`
  skipped: it failed in the unmutated baseline under load, "the view did
  not settle", a flaky test not touched here): 87 mutants tested in 73m:
  80 caught, 3 unviable, 4 missed. The two equivalent ones above, and
  two that are not in this story's list, in `render_body`'s horizontal
  scroll code (`view.rs:1777` `size.width - left` and `view.rs:1812`
  `avail - frozen`, each `-` to `+`): they were pulled in by selecting
  all of `render_body`; they need a story of their own.
