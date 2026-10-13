# Milestone 3 — User keymaps

Goal: the user's own bindings, stacked on whichever profile is active,
changeable without restarting the session, and documented by a cheat
sheet that can never drift from what is actually bound because it is
generated from the same effective map `keys.effective` already
exposes.

Phase: 3
Depends on: keys/milestone-2, core/milestone-3.

Demo: add `"ctrl-j" = "view.scroll unit=line count=5"` to the user
config file under `[keys.document]`, run `codeless ctl config.reload`,
press the key.

## Design notes (apply to all stories)

* User bindings live in the configuration file under
  `[keys.<context>]`, one key-notation-to-command-string entry per
  binding.
* A binding to an unknown command, or a key that does not parse, is
  reported with file and line and skipped; the rest of the file still
  applies.
* The help screen and the cheat sheet are generated from the effective
  map, so they are always right.

## Stories

* [x] [User key bindings](milestone-3-user-keymaps/user-keymap.md) — 3 pts
* [x] [Reloading key bindings](milestone-3-user-keymaps/keymap-reload.md) — 2 pts
* [x] [Generated cheat sheet](milestone-3-user-keymaps/keymap-docs.md) — 3 pts
* [ ] [The key profile is an option](milestone-3-user-keymaps/key-profile-option.md) — 3 pts (from the demo, 2026-10-13)

Total: 11 pts
