# Small duplicates, second round

As a maintainer
I want code that must stay identical to exist once
so that a fix cannot miss a copy.

## Refinement

* **Found 2026-12-05** (Antigravity review, checked by the
  orchestrator). Cleanup, no behaviour change, except the last item:
  * `codeless-rpc/src/lib.rs`: `lock` and `lock_plain` are the same
    function; `write_line` and `client.rs`'s `send_line` frame a line
    the same way.
  * `NoParams` and `Empty` are defined in 13 command files; once in
    `codeless-command`. The generated command reference must not
    change (`cargo xtask docs` reports it up to date).
  * `codeless-term/src/query.rs`: `set` duplicates `set_value`.
  * `codeless-command`: `is_valid_name` (`registry.rs`) and
    `is_valid_method` (`string.rs`).
  * `xtask`: `scripts::binary` and `release_binary` build the same
    path, and `scripts::binary` forgets `.exe` on Windows (the one
    behaviour change).
* **Split roles:** none. **Points:** 2. **Model:** haiku.

## Acceptance criteria

- [x] Each pair above is one function; `cargo xtask ci` passes and
      `cargo xtask docs` changes nothing.
- [x] `scripts::binary` names `codeless.exe` on Windows (a unit test
      of the path).

## Execution notes

* **Files:** as listed. **Red:** `--allow-none` except the `.exe`
  test.

## As built

* **rpc:** `lock` removed; `lock_plain` is the one lock helper. The
  client's `send_line` calls the server's `write_line`, so one line
  framing function. Commit `8409e566`.
* **NoParams and Empty:** one pair in `codeless-command/src/lib.rs`,
  used by codeless-core, the `codeless` crate and codeless-tui (the
  last through `codeless_core::command`). Commits `d970ff03`, `3d7c6b6a`.
  Doc comments on the shared types are plain comments, so the schemas
  and `docs/commands.md` do not change. Test-only copies (`window_tests`
  oracles, `jobs` and `main.rs` test modules) remain.
* **query setter:** `set` removed; the bool call sites use `set_value`.
  Commit `c52ec0f7`.
* **name rule:** `is_valid_method` removed. `Registry::is_valid_name` and
  the command-string parser share `is_snake`. The two rules were the
  same. Commit `eea04a26`.
* **xtask binary path:** `release_binary` and `scripts::binary` are
  one `built_binary(options, profile)` in `xtask/src/main.rs`. It takes
  the profile because the two differed (release and debug). It names
  `codeless.exe` for a Windows target. Red commit `2a20ac60`, fix
  `fa53d648`.
