# ext 2's surviving mutants

As a maintainer
I want a test for each mutant that survived ext 2's milestone-end run
so that the editor table and the opener's path handling are pinned.

## Refinement

* The run of 2026-11-14 (`notes.md`, "Mutants") left 11 survivors, all
  missing tests in ext 2's code:
  * `crates/codeless-ext/src/editors.rs:100` `EditorTable::editors`
    replaced by an empty slice: no test reads the table through it.
  * `editors.rs:254`, `:264`, `:265`, `:266`, `:267`: the `named`
    guards in `row`, forced true or false: an args-only user row (no
    `names`, `named` false) that gives `names`, `wait` or `verified`,
    and a named row with `wait` or `verified` of the wrong type, are
    not tested.
  * `crates/codeless-core/src/config_files.rs:301` in `load_editors`:
    the guard `error.kind() == ErrorKind::NotFound` forced true: a user
    `editors.toml` that exists but cannot be read (a directory, no
    permission) must be an issue, not silently skipped.
  * `crates/codeless-core/src/commands/open_with.rs:241` in `target`:
    `resolved.is_absolute() || typed == "-"` with `||` → `&&` and
    `==` → `!=`: a relative path joined to the fallback root and a
    typed `-` are not both checked.
* Tests only; if a test shows a real bug, fix it in the same story and
  say so in "As built". Re-run `cargo mutants` on the touched lines to
  show them caught.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each survivor; `cargo mutants --in-diff` over the 11
      lines catches all of them.

## Execution notes

* **Crates:** codeless-ext (`editors.rs` tests), codeless-core
  (`config_files.rs`, `commands/open_with.rs` tests).
* **Depends on:** windows-opener (merged; `open_with.rs` changed).
* **Model:** sonnet.
