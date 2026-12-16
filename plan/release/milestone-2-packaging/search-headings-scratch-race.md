# search_headings' tests do not share a scratch file

As a developer
I want `crates/pathlamp-core/tests/search_headings.rs` to pass every
time
so that a red CI job means a real failure.

## Refinement

* **Found twice:** `positions_spell_the_pattern_in_order` (line 67,
  empty `headings`; job `linux-musl`, GitHub run 49739070710,
  2026-12-16) and `smart_case_applies` (line 103; job `linux-arm64`,
  run 49135560690, 2026-12-13; release 2 notes).
* **Why:** four tests write the same file,
  `CARGO_TARGET_TMPDIR/search_headings/notes.md`, from parallel
  threads (`scratch` truncates and writes). One test can open the file
  while another has just truncated it and see no headings.
* **Fix:** each test its own file (a `tempfile` directory, as the
  temp-dirs stories made the rule), leaving nothing behind.

## Acceptance criteria

- [x] Each test of `search_headings.rs` writes its own scratch file;
      nothing is left in the temp directory; the tests pass 50 runs in
      a row (`cargo test -p pathlamp-core --test search_headings` in a
      loop, the orchestrator).

## Execution notes

* **Crates:** pathlamp-core (tests only). No behaviour: one agent,
  `--allow-none`.
* **Points:** 1. **Model:** haiku.

## As built (2026-12-16)

Each test writes its scratch file in its own `tempfile` directory. 50
runs in a row passed (orchestrator); `ci --affected` passed.
