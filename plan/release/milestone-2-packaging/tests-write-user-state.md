# The tests never write the reader's state

As a maintainer
I want a plain `cargo test` to leave the reader's state directory alone
so that running one test by hand never adds searches or visited files
to the reader's own history.

## Refinement

* **Found 2026-12-13** while moving Andreas's directories after the
  rename: `~/.local/state/pathlamp` had been created that morning by
  tests in the rename worktree (visited files
  `fixtures/markdown/links.md` and `blocks.md`; searches for `fn main`
  in `crates`, scope `subtree`). His old `~/.local/state/codeless`
  held 353 search-history files that were all `fn main` searches, and
  216 of 345 visited files pointing at worktree or fixture paths: the
  leak is old.
* **Why it slipped through.** tests-read-user-config made
  `cargo xtask ci`, `red` and `stress` point `HOME` and the
  `XDG_*_HOME` directories at a hostile home, and gave binary tests one
  isolating helper. A plain `cargo test` (an agent rerunning one test,
  or a reader) gets neither. In-process tests in `pathlamp-core`
  (`tests/search_tree.rs`, `tests/key_turn_settle.rs`,
  `tests/search_history.rs` and those that open fixtures) build a
  `Session` that finds its state directory from the real environment.
* **Direction:** a session in a test gets an explicit state directory
  (a temporary one), through the core's test helpers, so no test
  depends on the environment `xtask` sets. The `red:` commit proves
  the leak, for example with a test that runs a search and a file open
  through the shared helper under a `HOME` with no state directory and
  checks nothing appears there, or with an `xtask` check that runs the
  suite under plain `cargo test` with a fresh `HOME`.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] A plain `cargo test` (no `xtask`) writes nothing under `$HOME`
      or `$XDG_STATE_HOME`; a test proves it and failed before the fix
      (`red:` commit).
- [ ] Every in-process session in the tests gets its state directory
      from one helper.
- [ ] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp-core (`tests/`), maybe pathlamp-platform,
  xtask.
* **Commands:** none.
* **Depends on:** none. Touches many test files: run it alone, or
  merge `main` into it last.
* **Model:** sonnet.
