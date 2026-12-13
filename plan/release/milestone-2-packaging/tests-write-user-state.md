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

- [x] A plain `cargo test` (no `xtask`) writes nothing under `$HOME`
      or `$XDG_STATE_HOME`; a test proves it and failed before the fix
      (`red:` commit).
- [x] Every in-process session in the tests gets its state directory
      from one helper.
- [x] `cargo xtask ci` passes.

## Execution notes

* **Crates:** pathlamp-core (`tests/`), maybe pathlamp-platform,
  xtask.
* **Commands:** none.
* **Depends on:** none. Touches many test files: run it alone, or
  merge `main` into it last.
* **Model:** sonnet.

## As built

* **What was found.** Run the whole workspace's tests (`cargo test
  --workspace`) with `HOME` and the four `XDG_*_HOME` directories
  pointing at empty directories, and look. The state directory stayed
  empty: a new `Session` has no state directory (`set_state_dir` is
  called only by the binary's `term_commands::session()`), the tests
  that want one set their own, and every test that starts the binary
  gets an isolated `HOME` (the `tests/common` helper, or the PTY
  harness, which clears the environment). The state leak of
  2026-12-13 is therefore not reproducible on this code; the new test
  guards against it coming back. What did leak was the **cache**: a
  new `Session` took the user's cache directory from the environment
  at its first `sym.index`, so every in-process session that indexed
  symbols (without calling `set_cache_dir`) wrote
  `<cache>/pathlamp/index/<hash>.json` into the reader's own cache
  directory.
* **Red commit** (`tests/user_dirs_untouched.rs` in pathlamp-core): a
  child process of the test binary, with `HOME` and the `XDG_*_HOME`
  directories in a temporary directory, builds a `Session` as the tests
  do, opens `fixtures/markdown/links.md`, runs `search.tree` for `fn
  main` and `sym.index`; the parent asserts that nothing appeared
  under that home. It failed with the cache file.
* **Fix.** The cache directory works as the state directory does: a new
  session has none, and the owner sets it. `Indexing` no longer asks
  `pathlamp_platform::dirs::cache_dir()`; `term_commands::session()`
  sets it beside the state directory. No new seam: `set_cache_dir` and
  `set_state_dir` (both `#[doc(hidden)]`, not part of the command API)
  already existed. No test needed changing, so there is no per-test
  helper to adopt: a session in a test cannot reach the user's
  directories because it is given none.
* **Orchestrator, 2026-12-13:** the second criterion is met by its
  intent rather than its letter: no helper hands out a state directory,
  because a new session has none (and now no cache directory either)
  unless the binary gives it the user's; so no in-process test session
  depends on the environment. The state files seen in the morning were
  not reproduced on this code (they look like a hand run of the binary
  in the rename worktree); the new test guards both directories.
