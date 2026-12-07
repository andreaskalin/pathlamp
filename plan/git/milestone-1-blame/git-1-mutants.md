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
