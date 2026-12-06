# One way to find a program on PATH

As a maintainer
I want codeless-platform to look a program up on `PATH` in one place
so that the rule "never from the working directory" cannot drift.

## Refinement

* **Found 2026-12-05** (Antigravity review, checked): `clipboard.rs`
  has `find_on_path` and `is_executable_file`, `spawn.rs` has
  `resolve` and `is_executable`; both skip relative `PATH` entries
  today, in separate code. `Os` and `current_os` live in
  `clipboard.rs` though `spawn.rs` and `editor.rs` use them; the
  non-Unix kill-and-wait block is written twice in `Running`.
* A module `which.rs` with the one lookup, used by both; `Os` in a
  module of its own; one non-Unix kill helper. No behaviour change.
* **Split roles:** none (the security tests of both lookups guard it,
  unchanged). **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] The existing tests of `resolve`, `find_on_path` and the
      clipboard pass unchanged; a new test runs both callers against a
      `PATH` with a relative entry holding the program, and neither
      finds it.
- [ ] `cargo clippy` for Windows (`xtask`'s Windows check) passes.

## Execution notes

* **Files:** `crates/codeless-platform/src/{spawn,clipboard,editor}.rs`,
  new `which.rs` and an `os.rs`, tests.

## As built

* `which.rs` (crate-private): `find_in_dirs` (absolute `PATH` entries
  only, in order) and `is_executable`. The two old lookups had the same
  directory loop and the same executable check; they differed only in
  the name check before it, which stays with each caller:
  `clipboard::find_on_path` refuses an empty name or one with `/` or
  `\`, `spawn::resolve` takes a bare single path component (plus `~/`
  and absolute forms).
* `os.rs`: `Os` and `current_os`, re-exported from `clipboard` so the
  public paths are unchanged; `spawn.rs` and `editor.rs` use `os`.
* `Running::kill_and_wait`: the one non-Unix kill helper.
* New test `tests/which_relative.rs` (own commit, passed before the
  refactor); existing tests unchanged.
