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

- [ ] Each pair above is one function; `cargo xtask ci` passes and
      `cargo xtask docs` changes nothing.
- [ ] `scripts::binary` names `codeless.exe` on Windows (a unit test
      of the path).

## Execution notes

* **Files:** as listed. **Red:** `--allow-none` except the `.exe`
  test.
