# A commit's diff keeps each file's syntax colours

As a reviewer reading a commit
I want the added and context lines of each file in `git.show` in that
file's syntax colours
so that a commit reads as clearly as `git.diff` of one file.

Part of git 2: Andreas decided on 2026-12-10 that git 2's tick waits
for it (filed first in release 2).

## Refinement

* **Found 2026-12-10 by Andreas** in the git 1 demo: `git.show
  id=d709db5e` (a commit of `cut.rs` and `lib.rs`) and `git.show
  id=25277d4d` show no syntax colours. Removed lines are red and the
  `+` marker green, as diff-look specifies, but added and context code
  is plain, where git 2's design note says "each hunk's added and
  context lines are highlighted with the file's own language".
* **Cause, read from the code:** `git.diff` sets the diff document's
  `language` from its one file (`commands/git_diff.rs`, the function
  around line 191); `git.show` sets none, and `highlight.rs`'s
  `diff_units` takes one language per document, so a commit of
  several files (in one language or several) gets none.
* **The fix:** `diff_units` takes each file section's language from
  its path (`codeless_source::detect_language` on the section's file
  path, as the diff outline names it), one unit run per section; a
  section of an unknown language stays plain. `git.diff` keeps working
  as today. The model may need the per-section path; if that changes
  the document model (a contract), stop and report.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] `git.show` of a commit touching a Rust file and a markdown or
      Python file: each file's added and context lines carry that
      language's token classes (`view.render` or the highlight result),
      removed lines none (red before the fix).
- [x] A file of an unknown language in the commit stays plain; the
      others are still highlighted.
- [x] `git.diff` of one file is highlighted as before.

## Execution notes

* **Files:** `crates/codeless-core/src/highlight.rs` (`diff_units`),
  maybe `crates/codeless-git/src/show.rs` or `diff.rs` for the
  section paths; tests in `crates/codeless-core/tests/` (the git diff
  and highlight tests).
* **Depends on:** nothing.

## As built

* `diff_units` (`crates/codeless-core/src/highlight.rs`) starts a
  section at each `diff --git` line and takes its language from the
  path that line names (`diff_file_path`, shared with the diff
  outline, now `pub(crate)` through `commands/mod.rs`), by
  `detect_language` on the path alone. A document with no such line
  keeps its own `language`. No document-model change.
* Tests: `each_file_of_a_commit_is_a_unit_in_its_own_language` (unit)
  and `a_commit_s_files_are_highlighted_each_in_its_language_and_an_unknown_one_stays_plain`
  (`tests/git_show.rs`); `git.diff` of one file is covered by the
  existing `tests/git_diff.rs` token test.
