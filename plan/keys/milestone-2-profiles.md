# Milestone 2 — Profiles

Goal: three shipped profiles — vi, emacs, less — that work in a bare
terminal and inside zellij and tmux with their default configurations,
plus a lint that keeps them that way as later tracks add commands and
bindings.

Phase: 2
Depends on: keys/milestone-1. The profiles are data embedded in
`codeless-keymap` (decision P9); this milestone does not wait for
`codeless-config` (core 3).

Demo:
```
codeless --profile emacs README.md
```
run inside zellij, with zellij in its default mode: every navigation
command must be reachable without unlocking it.

⚠️ Andreas tries the vi and emacs profiles on the real chain and
reports keys that do not arrive.

## Acceptance on the real chain

On kitty → et → zellij → bash:

- [ ] vi profile: scroll, search, follow a link, go back, open and
      close each pane, quit, all without unlocking zellij.
- [ ] emacs profile: the same.
- [ ] `codeless run keys.lint` reports no errors for either.

## Design notes (apply to all stories)

* The starting point for the vi and emacs bindings is the two-keymap
  table in `docs/research/web-and-navigator-ux.md` section B4. Its
  emacs column uses chords zellij claims by default (`ctrl-n`,
  `ctrl-p`, `ctrl-s`, `ctrl-o`); each of those needs an unmodified
  alternative, per
  the zellij conflict table in `docs/research/terminal-compatibility.md`
  section 0.
* Known conflicts to decide, from the research: `f` (less page
  forward, or link hints), `v` (less editor, or select), `y` (less
  line up, or yank), `g` (less immediate, or vi prefix), `t` (less
  next tag, or table of contents). The vi and emacs profiles choose
  navigation; the `less` profile chooses compatibility.
* `enter` is bound to `view.follow` in the vi and emacs profiles. In
  the `less` profile it is bound to `view.scroll unit=line`.
* `?` is backward search in vi and less, so help lives on `f1` and
  `g ?` instead.
* Forward in history is bound to `L`, which is already unmodified and
  needs no second binding.
* Next/previous link (`view.goto target=link direction=next|prev`) is
  bound to `tab`/`shift-tab` in the vi and emacs profiles. `tab` is
  reliable, but `shift-tab` does not survive every terminal, so each
  profile also gives "previous link" an unmodified alternative.
* A manual redraw is bound to `ctrl-l` and `r` in every profile.
* Suspend is `ctrl-z` in every profile and has no bare key (decision
  P11; the user's habit stays, and a bare `z` would take a common
  key). The lint counts the command prompt (`:`) as its unmodified
  path, as it does for `ctrl-l`.
* The breadcrumbs toggle needs `config.toggle`, which arrives with
  core 3 (decision P12): no profile binds it in this milestone.
* The emacs profile has no `ctrl-c` or `ctrl-h` prefix sequences
  (decision P11): `ctrl-c` is reserved for interrupt, and `ctrl-h`
  must mean the same as `backspace`.
* A binding that takes the typed key (marks) uses `<char>` and
  `{char}` (decision P10).
* The profiles start small and grow: later stories in other tracks add
  bindings for the commands they introduce, in the same change that
  adds the command.
* The command `keys.lint` is added by this milestone; it is already
  listed in `docs/command-api.md`'s catalogue.

## Stories

* [x] [Profile data and loader](milestone-2-profiles/profile-loader.md) — 5 pts
* [x] [Base layer](milestone-2-profiles/base-layer.md) — 3 pts
* [x] [vi profile](milestone-2-profiles/vi-profile.md) — 5 pts
* [x] [emacs profile](milestone-2-profiles/emacs-profile.md) — 5 pts
* [ ] [less profile](milestone-2-profiles/less-profile.md) — 3 pts
* [ ] [Keymap lint](milestone-2-profiles/keymap-lint.md) — 5 pts

Total: 26 pts
