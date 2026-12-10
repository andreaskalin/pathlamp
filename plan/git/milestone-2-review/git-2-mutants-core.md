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

## As built (2026-12-10)

Tests added, none needing a source change; no bug found, so no `red:`
commit (the red check runs with `--allow-none`).

* `crates/codeless-core/src/highlight.rs` (unit tests): `a_hunk_s_lines_are_its_added_and_context_code_at_their_document_lines`
  (span arithmetic: `doc_lines`, code ranges), `a_line_is_guarded_when_its_code_is_longer_than_the_threshold_and_only_then`
  (1, 5 and 6 bytes against threshold 5), `a_line_with_one_span_is_in_no_unit_though_classed_added`
  (the `spans.len() == 2` guard). These cover `diff_units`.
* `crates/codeless-core/src/commands/doc.rs` (unit tests):
  `a_file_with_no_header_lines_is_named_by_its_diff_git_line` and
  `a_diff_git_line_without_the_a_prefix_is_its_own_name`
  (`diff_file_path`'s split and guard), and
  `a_gone_file_named_without_a_directory_is_in_the_working_directory`
  (`resolve_gone`'s empty-parent guard).
* `crates/codeless-core/tests/git_diff_outline.rs`:
  `a_renamed_file_s_heading_is_its_new_path_and_each_file_has_its_own`
  (`git.show` of a commit that edits, renames and adds an empty file:
  `diff_headings`' look-ahead and `take_while`, and the fallback to the
  `diff --git` line).
* `crates/codeless-core/tests/git_diff.rs`:
  `a_file_that_does_not_exist_and_that_git_has_no_change_for_is_the_error_a_read_gives`
  (`file_change`'s `!exists()` check).
* `crates/codeless-core/tests/git_marks.rs`:
  `a_file_of_a_nested_repository_nothing_asked_about_gets_no_job`
  (`AskedRoots::contains`), `a_table_file_gets_no_job` (`marked_kind`
  and the `&&` in `sync`), `closing_a_document_cancels_its_running_job`
  (`forget_closed`), `an_empty_untracked_file_has_no_marks`
  (`work`'s `want.lines > 0`).

Equivalent mutants:

* `doc.rs` `register`, the `Asked::Other(Some(document)) if document.kind
  == DocumentKind::Diff` arm (355, guard `true`/`false`, `==` to `!=`;
  also 352's `==` to `!=` on the markdown arm above it): `Asked::Other(Some(_))`
  is a document that `asked` parsed from a file on disk (`doc::parse`),
  whose kind is markdown, text or table (a source file is `Asked::Source`),
  never `diff`. The arm is dead: a diff document is only reached through
  `Asked::Other(None)` (the current document), which has its own check.
  With the guard `true` or `!=`, a text or table document goes to
  `diff_headings`, whose result for it is the empty, complete outline
  `no_headings()` gives. The arm could be removed (not done here: not a
  test).
* `git_diff.rs` `register`, the `document.kind == DocumentKind::Diff`
  guard (89): only diff documents have a path that starts with
  `git:diff:`, so the kind test adds nothing.
* `AskedRoots::is_empty -> false`: `sync` then goes on with no roots
  asked, `covers` is false for every file, nothing starts, and the stale
  jobs are cancelled once either way.
* `AskedRoots::covers -> true`: it only skips the root lookup for a file
  under no asked root. Roots are only ever added, so a file under no root
  never has a job to cancel, and the `contains(&root)` check that follows
  rejects it. The only difference is a cached root in `Asked::roots` for
  that file, which is private and not shown by any command. (`covers` is
  an optimisation, not a rule; `is_empty` is too.)

Scoped mutants run (`cargo mutants` over `highlight.rs`, `doc.rs`,
`git.rs`, `git_diff.rs`, `git_marks.rs`, with the functions above, 79
mutants): 79 tested in 58m: 70 caught, 8 missed,
1 unviable (`file_change` with `Ok(Default::default())`). The 8 missed are
the equivalents above: the four `register` mutants in `doc.rs` (355 guard
`true`/`false`, 355 and 352 `==` to `!=`), `git_diff.rs` 89 guard `true`,
`AskedRoots::is_empty -> false`, `AskedRoots::covers -> true`, and
`doc.rs` 811 `&&` to `||` in `diff_headings`, which the first run missed
because the fixture's empty file came last; the test then put the empty file
before the others, and a second run over `diff_headings` (12 mutants, 12
caught) shows it caught. `AskedRoots::contains -> true` and every other
listed mutant are caught.
