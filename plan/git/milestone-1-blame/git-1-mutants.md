# git 1's surviving mutants

As a maintainer
I want a test for each mutant that survived git 1's milestone-end run
so that blame's parsing, dates and the git runner's limits are pinned.

## Refinement

* The run of 2026-12-07 (`notes.md`, "Mutants, 2026-12-07") left 16
  survivors:
  * `crates/codeless-git/src/blame.rs:94:35: replace && with || in is_hex_id`
  * `crates/codeless-git/src/blame.rs:153:13: delete match arm "committer-time" in parse_incremental`
  * `crates/codeless-git/src/date.rs:14:38: replace * with / in parse_zone`
  * `crates/codeless-git/src/date.rs:14:69: replace + with - in parse_zone`
  * `crates/codeless-git/src/date.rs:15:16: replace > with >= in parse_zone`
  * `crates/codeless-git/src/date.rs:33:49: replace - with + in civil_date`
  * `crates/codeless-git/src/date.rs:33:49: replace - with / in civil_date`
  * `crates/codeless-git/src/date.rs:33:34: replace + with - in civil_date`
  * `crates/codeless-core/src/highlight.rs:733:47: replace > with == in blame_unit`
  * `crates/codeless-core/src/highlight.rs:733:47: replace > with >= in blame_unit`
  * `crates/codeless-core/src/commands/git.rs:40:39: replace * with +`
  * `crates/codeless-core/src/commands/git.rs:40:32: replace * with +`
  * `crates/codeless-core/src/commands/git.rs:43:30: replace * with +`
  * `crates/codeless-core/src/commands/git.rs:43:30: replace * with /`
  * `crates/codeless-core/src/commands/git.rs:86:9: delete match arm Some((path, DocumentKind::Directory)) in directory`
  * `crates/codeless-core/src/commands/git.rs:87:31: replace match guard has_file(&path, kind) with true in directory`
* What they say, read before writing tests:
  * `date.rs` `civil_date` and `parse_zone`: the day-to-date
    conversion is not checked across century and 400-year boundaries
    (1900, 2000, 2100, a 29 February) or before 1970, and a zone's
    hours are not checked to weigh 60 minutes each against its minutes
    (`+0130` and `-0130` versus `+0059`), nor `minutes == 59` versus 60.
  * `blame.rs`: `is_hex_id` with `&&` → `||` (an id of the right
    length with a non-hex character, or hex of the wrong length); the
    `committer-time` header dropped and nothing notices.
  * `commands/git.rs:40` and `:43`, the constants `STREAM_LIMIT`
    (64 MiB) and `STDERR_KEPT` (4 KiB): `STDERR_KEPT` is testable with
    a stub git writing more than 4 KiB to stderr. A test of a 64 MiB
    stream may be too slow for the suite; then the mutant is recorded
    as accepted in "As built", with the reason.
  * `commands/git.rs:86` and `:87` (`directory`, the root from a
    directory document or a file's parent): run first with
    `--test-package codeless`, since the binary's tests may cover it;
    if they do not, a core test opens a directory and a file and runs a
    git command from each.
  * `highlight.rs:733` `blame_unit`, `r.len() > threshold`: a line of
    exactly the threshold's length is not tested on either side.
* Tests only; if a test shows a real bug, fix it in the same story with
  a `red:` commit, and say so in "As built". Re-run `cargo mutants` on
  the touched functions to show them caught.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each survivor, or a reason in "As built" that it is
      equivalent or not worth its run time; `cargo mutants` scoped to
      the survivors' functions misses none of the others.

## Execution notes

* **Crates:** codeless-git (`blame.rs`, `date.rs` tests),
  codeless-core (`commands/git.rs`, `highlight.rs` tests).
* **Depends on:** nothing open.
* **Model:** sonnet.

## As built

Tests only; no real bug found, so no `red:` commit (`cargo xtask red
--allow-none`). Each survivor and what kills it:

* `blame.rs:94` `is_hex_id` `&&` to `||`:
  `only_a_full_hex_id_starts_a_header` in
  `crates/codeless-git/tests/parse.rs` (a 40-character word that is not
  hex, `deadbeef` and a 41-character hex word inside a block are not
  headers; a 64-character id is).
* `blame.rs:153` `committer-time` arm: `the_committer_time_is_kept_apart_from_the_author_time`
  and `a_bad_committer_time_is_an_error` (same file).
* `date.rs:14` and `:15` `parse_zone`:
  `a_zone_s_hours_weigh_60_minutes_each_and_its_minutes_one` in
  `crates/codeless-git/tests/date.rs` (`+0130`, `-0130`, `+0059`,
  `+0060`).
* `date.rs:33` `civil_date`:
  `century_and_four_century_years_are_leap_only_every_400_years` and
  `dates_before_1970_count_back_from_the_epoch` (same file).
* `highlight.rs:733` `blame_unit`: `a_line_of_exactly_the_threshold_is_highlighted_and_a_longer_one_is_not`
  in `crates/codeless-core/tests/git_blame_guard.rs`.
* `commands/git.rs:43` `STDERR_KEPT`: `a_git_failed_error_keeps_the_first_4_kib_of_stderr`
  in `crates/codeless-core/tests/git_stderr.rs`, with a stub `git` on
  `PATH` (a binary of its own with one test, since it sets `PATH`).
* `commands/git.rs:40` `STREAM_LIMIT`: no test of the 64 MiB limit
  itself (reading that much costs the suite seconds). The mutants
  `*` to `+` and `*` to `/` make the limit about 1 MiB, 128 KiB or 0, so
  `two_mebibytes_of_stdout_are_kept_whole` in `git_stream.rs` (a stub
  git writing 2 MiB, which must not be `truncated`) kills them. A limit
  just below 64 MiB is not tested; accepted.
* `commands/git.rs:86` and `:87` `directory`: the binary's tests did not
  kill them (`cargo mutants --test-package codeless`: 2 missed of 5).
  `from_a_directory_document_git_runs_in_that_directory` and
  `from_a_results_document_git_runs_in_the_working_directory` in
  `crates/codeless-core/tests/git_directory.rs` do (a `results:` document
  such as `results:filter_lines:<path>` has a parent that is no
  directory, so a guard that is always true makes git fail with `cannot
  change to`; the other kinds without a file, `-`, `help:keys` and the
  other `results:` ids, have the parent `""`, which `git -C ""` treats
  as the working directory).

Proof, scoped `cargo mutants -j 2` after merging main: codeless-git
`blame.rs` and `date.rs` (`is_hex_id|parse_incremental|parse_zone|civil_date`)
127 mutants tested in 32s: 126 caught, 1 unviable, 0 missed. codeless-core
`commands/git.rs` and `highlight.rs` (`directory|blame_unit` and the
`STREAM_LIMIT` and `STDERR_KEPT` constants, `--features tree-sitter`, with
`without_a_path_or_document_the_root_is_that_of_the_working_directory`
skipped, since it needs `.git`) 18 mutants tested in 9m: 17 caught, 1
unviable, 0 missed.
