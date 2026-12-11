# A commit's dates are readable

As a reviewer reading a commit
I want the author and committer dates in `git.show` as dates
so that I do not read seconds since 1970.

## Refinement

* **Andreas, 2026-12-10**, in the git 2 demo: `git.show id=HEAD` shows
  `author Demo <demo@example.com> 1796910962 +0100`, git's raw header
  (`--format=raw` keeps the parents, `crates/codeless-git/src/call.rs`
  `show_call`). He chose a readable date.
* **The change:** `show_document` (`crates/codeless-git/src/show.rs`)
  rewrites the `author` and `committer` lines of the header as
  `author Demo <demo@example.com> 2026-12-10 14:16 +0100`: the date in
  the commit's own zone, as `git log --date=iso` without seconds. The
  blame gutter's dates come from `crates/codeless-git/src/date.rs`
  (`parse_zone`, `format_date`); reuse it, adding the time if it has
  only the date. `parents` in the result is unchanged. A line that does
  not parse stays as git wrote it.
* The `git.show` row in `docs/command-signatures.md` says "the commit's
  header lines `diff.meta`"; add "author and committer dates as
  `YYYY-MM-DD HH:MM ±hhmm`" (the orchestrator writes it before dispatch).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] `git.show` of a commit shows its author and committer lines with
      the readable date in the commit's zone (red before the change);
      a commit made at `+0100` and one at `-0500` each in their own zone.
- [x] A malformed author line is shown unchanged; the result's
      `parents` is unchanged.

## Execution notes

* **Files:** `crates/codeless-git/src/show.rs`, `date.rs`; tests in
  `crates/codeless-git/tests/show.rs` and `crates/codeless-core/tests/`
  (a `git.show` test).
* **Depends on:** nothing.

## As built

* `date::format_date_time` (`YYYY-MM-DD HH:MM`) and
  `show::readable_header`, which `show_document` applies to the text
  first: only the `author` and `committer` lines of a commit header are
  rewritten, a line that does not parse stays as git wrote it.
* The example time in the refinement (14:16) was wrong: epoch
  1796910962 at `+0100` is 2026-12-10 14:56.
