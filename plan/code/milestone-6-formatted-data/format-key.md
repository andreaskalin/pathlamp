# A key for `view.format`

## Refinement

As a reader
I want a key that toggles formatting
so that I need not type a command.

## Adjusted (2026-12-14, against the code)

* **⚠️ The key is Andreas's** (question 2 in [notes.md](notes.md)).
  The neighbours are in the `document` context of
  `crates/pathlamp-keymap/profiles/base.toml`: `W` is `view.wrap`,
  `x` is `view.record`. A key bound there is in every profile unless
  a profile binds the same key to something else, so the key must be
  unbound in `vi.toml`, `emacs.toml` and `less.toml` too. Unmodified
  keys that are free as a first key in the `document` context of all
  four files today: `=`, `J`, `P`, `z`, `a`, `i`, `s`, `A`, `B`, `C`,
  `E`, `I`, `K`, `O`, `Q`, `S`, `U`, `X`, and most punctuation.
  Recommended `=` (vim's key for reindenting); second `J`.
* **What the story touches.** One line in `base.toml`
  (`["<key>", "view.format"]`), one in `profiles/labels.toml`
  (`"view.format" = ["view", "toggle format"]`, beside `"view.wrap" =
  ["view", "toggle wrap"]`), so that the key sheet and the generated
  help list it (`keys.effective`'s `label` and `group`).
  `docs/keys.md` is generated: `cargo xtask docs`.
* **The lint** is the profile tests of
  `crates/pathlamp-keymap/tests/profiles.rs` (safe keys, every bound
  command reachable with unmodified keys); it needs no change.
* **In other contexts** (`toc`, `results`, `help`) the key falls
  through to `document`. In the `cursor` context (the column cursor
  is on) the innermost context wins: check that the chosen key is not
  bound there in any profile, and if it is, say so instead of
  shadowing it.
* **Files touched:** `crates/pathlamp-keymap/profiles/base.toml`,
  `labels.toml`; one test (where the profile tests assert a binding);
  `docs/keys.md`, generated; `docs/user-guide.md` (the key in the
  section view-format-command wrote).
* **Split roles:** no.

* **Decided 2026-12-14 (P97): the key is `=`.**

## Acceptance criteria

- [ ] The key runs `view.format` in the `document` context of the
      base, vi, emacs and less profiles (`keys.effective` for each;
      one test that it maps to the command, the behaviour being
      tested on the command).
- [ ] The key lint passes, and the key sheet (`keys.effective
      format=markdown`) lists it under `view` as "toggle format".
- [ ] `docs/keys.md` is regenerated (`cargo xtask docs --check`).

## Execution notes

* **Depends on:** view-format-command; Andreas's choice of key.
* **Points:** 1.
* **Split roles:** no.
* **Model:** haiku.
