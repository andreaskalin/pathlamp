# `E` opens the document in the editor

As a reader who sees something to change
I want one key that opens the file in my editor at the line I am at
so that I need no configuration for the most common way out of a read-only viewer.

## Refinement

* `user.open_editor` has no key: a reader types `:user.open_editor`, or binds one.
* **Decided by Andreas, 2026-12-25 (P117): `E`, in every key profile.** It is free in all of
  them, and an unmodified key. It goes into the layer that every profile shares
  (`crates/pathlamp-keymap/profiles/base.toml`), in the context `document`.
* A key bound by the reader's configuration wins, as for every key. `E` in a context that takes
  text or a single answer (prompt, ask, hints, `f <char>`) is what it is there.
* In a document that is no file (the help, a results list), it says what the command says today:
  `doc.not_a_file`.
* On the key sheet it stands in the group `session`, as `open in editor`.

## Acceptance criteria

- [x] `E` runs `user.open_editor` in every shipped profile, and the viewer is there again after
      it at the same place (the real binary, with an editor of the test's own).
- [x] It is on the key sheet and in `docs/keys.md` in every profile; `keys.lint` passes.
- [x] A prompt takes `E` as text, and a configuration that binds `E` to something else wins.
- [x] `docs/configuration.md` no longer says that no key is bound; the user guide says how to
      get to the editor.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp (tests). **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes (2026-12-25)

* The binding goes in `base.toml`; the label is `"user.open_editor" = ["session", "open in
  editor"]` in `labels.toml`. With it, the new tests passed.
* The sheet of the vi document keys gets a 57th entry, so these existing tests fail with the
  binding and their counts (and the comments on them) have to change, by someone allowed to:
  * `crates/pathlamp-core/tests/help.rs`, `three_columns_of_the_vi_document_keys_are_twenty_four_lines`
    (24 lines becomes 25; the name and comment say 24 and 56 too);
  * `crates/pathlamp/tests/run.rs`, `help_open_with_three_columns_and_with_one_holds_the_same_entries_in_the_same_group_order`
    (`56 + 7`);
  * `crates/pathlamp-tui/tests/help.rs`, `at_80x24_..._all_but_seventeen_entries...` (`56 + 7`,
    then possibly the list of keys below the screen) and `at_80x26_..._all_but_fourteen_entries...`
    (the sheet's layout changes; the list of keys below the screen).

  Only the first failing assertion of each was seen.
* No existing test uses `E` as an unbound key. `windows_viewer.rs`, `windows_programs.rs` and
  `windows_interrupts.rs` bind `E` to `user.open_editor` in a configuration file, which the
  binding makes redundant but does not break.
* A key's error is in the `dispatched` entry of `keys.feed`; the virtual client's status line
  does not show it, so the help test compares that entry.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 1 of 1. Full `xtask ci`: 975 of
975 groups of tests and every step. The tests of the writer are unchanged. Four older tests that
count the entries of the key sheet were corrected for the one new entry. A random test failed once
on the way, on something else: window-keeps-cursor-row.
