# The tests read the reader's own configuration

As a maintainer
I want the test suite to see only the configuration it sets up
so that a reader's `~/.config/codeless` can never make a test pass or
fail.

## Refinement

* **Found 2026-11-14** by reload-window-flaky's agent: after Andreas
  wrote `~/.config/codeless/config.toml` for ext 1's demo (it declares
  `[commands.word_count]`), `crates/codeless/tests/run.rs`'s
  `discover_lists_every_command_and_doc_parse_requires_path` failed:
  `rpc.discover` listed one command more than the test expects. With
  `XDG_CONFIG_HOME` set to an empty directory it passes. The code is
  right (it reads the reader's configuration, as it should); the tests
  are not isolated.
* **Scope.** 76 test files start the binary
  (`CARGO_BIN_EXE_codeless`); 39 of them set none of `HOME`,
  `XDG_CONFIG_HOME` or `CODELESS_CONFIG`. A started binary also reads
  the state and cache directories (`codeless-platform`: visited
  files, the symbol index's cache) and `$CODELESS`, `$VISUAL`,
  `$EDITOR`. In-process tests that build a configuration from the
  environment are in scope too.
* **Make the leak fail everywhere, not only on a machine that has a
  config.** `cargo xtask ci` (and `cargo xtask red`, `stress`) run the
  tests with `HOME` and the `XDG_*_HOME` directories pointing at a
  "hostile home": a fixture directory holding a configuration that
  declares a user command, a key profile and options that change what
  tests observe. A test that reads the reader's environment then fails
  on every machine and in CI. That change is the `red:` commit.
* **The fix**: one shared helper (a `tests/common` module or a small
  test-support crate, as fits the code) that gives a `Command` an
  isolated environment (a fresh temp `HOME`, the `XDG_*_HOME`
  directories inside it, `CODELESS`, `CODELESS_CONFIG`, `VISUAL` and
  `EDITOR` removed unless the test sets them), used by every test that
  starts the binary. Tests that already isolate keep what they do, or
  move to the helper.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] `cargo xtask ci` runs the tests against a hostile home, and
      failed before the fix (`red:` commit).
- [ ] Every test that starts the binary gets an isolated environment
      through one helper; none reads the real `HOME`'s configuration,
      state or cache.
- [ ] `cargo xtask ci` passes with a `~/.config/codeless/config.toml`
      that declares a user command, and with none.

## Execution notes

* **Crates:** codeless (`tests/`), xtask, possibly codeless-config's
  tests.
* **Commands:** none.
* **Depends on:** none. Touches many test files: run it alone, or
  merge `main` into it last.
* **Model:** sonnet.

## As built

* **Hostile home**: `xtask/src/hostile_home.rs`, used by `cargo test`
  in `ci`/`test`, by `stress` and by `red`. It copies
  `fixtures/hostile-home` (a config with a user command, the emacs key
  profile, a key binding, `view.wrap = false`) to a fresh temporary
  directory and sets `HOME` and `XDG_CONFIG_HOME` to it, the state and
  cache directories to empty ones, and removes `CODELESS_CONFIG` and
  `CODELESS`. `CARGO_HOME`, `RUSTUP_HOME` and `XDG_DATA_HOME` keep their
  real values (cargo, rustup and the container tests need them).
* **Red commit** failed 6 tests: the `keys_*` tests, `help_open_with_*`
  and `discover_lists_every_command_and_doc_parse_requires_path`.
* **Helper**: `crates/codeless/tests/common/mod.rs`: `codeless()` and
  `command(program)` give a `Command` with a fresh `HOME` and the
  `XDG_*_HOME`, `CODELESS*`, `VISUAL` and `EDITOR` variables removed;
  a test sets what it wants afterwards. The PTY harness
  (`codeless-ptytest`) already clears the environment and was left as is.
