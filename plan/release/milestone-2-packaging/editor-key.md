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

- [ ] `E` runs `user.open_editor` in every shipped profile, and the viewer is there again after
      it at the same place (the real binary, with an editor of the test's own).
- [ ] It is on the key sheet and in `docs/keys.md` in every profile; `keys.lint` passes.
- [ ] A prompt takes `E` as text, and a configuration that binds `E` to something else wins.
- [ ] `docs/configuration.md` no longer says that no key is bound; the user guide says how to
      get to the editor.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp (tests). **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
