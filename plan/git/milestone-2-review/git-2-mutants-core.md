# git 2's surviving mutants: core

As a maintainer
I want a test for each mutant that survived git 2's milestone-end run
in `codeless-core`
so that the diff document's registration, its headings and paths, and
the marks worker are pinned.

## Refinement

* The run on `main` e2c92858 (`notes.md`, "Mutants, 2026-12-09 and
  2026-12-10"): `codeless-core` 133 found, 85 caught, 35 missed,
  listed at the end of this file.
* What they say, read before writing tests:
  * `highlight.rs:765-769` `diff_units`: the span arithmetic of a
    hunk line's highlighting.
  * `commands/doc.rs`: `register`'s diff guard (355),
    `diff_headings` (809-811), `diff_file_path`'s `a/x b/x` split
    (844-846), `resolve_gone` (1168).
  * `commands/git.rs:74-83` `AskedRoots::is_empty`, `contains`,
    `covers`: each can be replaced by a constant unseen. Read first
    whether the roots asked change any observable result; if not,
    say why in "As built" (and whether the type is needed at all).
  * `commands/git_diff.rs` `register` (89), `file_change` (135).
  * `commands/git_marks.rs` `sync` (85), `marked_kind` (139),
    `forget_closed` (147: closing a document is not shown to drop
    its marks), `work`'s `want.lines > 0` (204).
* Tests only; a real bug gets a `red:` commit and a fix here, said in
  "As built". An equivalent mutant gets its reason in "As built".
  Re-run `cargo mutants` on the touched functions (`--package
  codeless-core --test-package codeless-core --test-package codeless
  --timeout 600 -- --features tree-sitter`, skipping
  `without_a_path_or_document_the_root_is_that_of_the_working_directory`),
  under the mutants lock.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each missed mutant below, or a reason in "As built"
      that it is equivalent; `cargo mutants` scoped to the touched
      functions finds none missed.

## Execution notes

* **Files:** tests in `crates/codeless-core/tests/` (the git and diff
  tests there) and `highlight.rs`'s unit tests; source only for a
  real bug.
* **Depends on:** nothing. Runs beside git-2-mutants-git.

## The missed mutants

* `crates/codeless-core/src/highlight.rs:765:66: replace match guard block.spans.len() == 2 with true in diff_units`
* `crates/codeless-core/src/highlight.rs:767:53: replace - with + in diff_units`
* `crates/codeless-core/src/highlight.rs:767:53: replace - with / in diff_units`
* `crates/codeless-core/src/highlight.rs:769:63: replace > with == in diff_units`
* `crates/codeless-core/src/highlight.rs:769:63: replace > with >= in diff_units`
* `crates/codeless-core/src/highlight.rs:769:43: replace - with + in diff_units`
* `crates/codeless-core/src/highlight.rs:769:43: replace - with / in diff_units`
* `crates/codeless-core/src/commands/doc.rs:355:49: replace match guard document.kind == DocumentKind::Diff with true in register`
* `crates/codeless-core/src/commands/doc.rs:355:49: replace match guard document.kind == DocumentKind::Diff with false in register`
* `crates/codeless-core/src/commands/doc.rs:355:63: replace == with != in register`
* `crates/codeless-core/src/commands/doc.rs:809:37: replace + with - in diff_headings`
* `crates/codeless-core/src/commands/doc.rs:809:37: replace + with * in diff_headings`
* `crates/codeless-core/src/commands/doc.rs:811:49: replace && with || in diff_headings`
* `crates/codeless-core/src/commands/doc.rs:811:37: delete ! in diff_headings`
* `crates/codeless-core/src/commands/doc.rs:811:56: replace != with == in diff_headings`
* `crates/codeless-core/src/commands/doc.rs:844:49: replace / with % in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:844:49: replace / with * in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:846:23: replace match guard both.starts_with("a/") && !name.is_empty() with true in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:846:23: replace match guard both.starts_with("a/") && !name.is_empty() with false in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:845:25: replace + with - in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:845:25: replace + with * in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:846:46: replace && with || in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:846:49: delete ! in diff_file_path`
* `crates/codeless-core/src/commands/doc.rs:1168:26: replace match guard !dir.as_os_str().is_empty() with true in resolve_gone`
* `crates/codeless-core/src/commands/git.rs:74:9: replace AskedRoots::is_empty -> bool with false`
* `crates/codeless-core/src/commands/git.rs:78:9: replace AskedRoots::contains -> bool with true`
* `crates/codeless-core/src/commands/git.rs:83:9: replace AskedRoots::covers -> bool with true`
* `crates/codeless-core/src/commands/git_diff.rs:89:39: replace match guard document.kind == DocumentKind::Diff with true in register`
* `crates/codeless-core/src/commands/git_diff.rs:135:8: delete ! in file_change`
* `crates/codeless-core/src/commands/git_marks.rs:85:41: replace && with || in sync`
* `crates/codeless-core/src/commands/git_marks.rs:139:5: replace marked_kind -> bool with true`
* `crates/codeless-core/src/commands/git_marks.rs:147:5: replace forget_closed -> Vec<u64> with vec![]`
* `crates/codeless-core/src/commands/git_marks.rs:147:5: replace forget_closed -> Vec<u64> with vec![0]`
* `crates/codeless-core/src/commands/git_marks.rs:204:28: replace match guard want.lines > 0 with true in work`
* `crates/codeless-core/src/commands/git_marks.rs:204:39: replace > with >= in work`
