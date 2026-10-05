# Milestone 4 — Prompt and search

Goal: a command prompt with completion the way bash does it, and
incremental search that moves the view as you type and puts it back
exactly where it was if you abort.

This is where the track's line-editing and completion infrastructure
is built once and then reused twice in this milestone (the command
prompt, the search prompt) and again in milestone 7 (the fuzzy
finders), so the investment here is deliberately a little ahead of
what milestone 4 alone needs.

Phase: 3
Depends on: tui/milestone-3, search/milestone-1, core/milestone-3.

Demo: press `:`, type `nav.` and `tab`: the common prefix is completed
and the candidates are listed. Press `/`, type; the view moves to the
first match as you type; `esc` returns to where you were.

## Design notes (apply to all stories)

* **Completion is a core function, not a UI trick.** `prompt.complete`
  takes a line and a cursor position and returns the longest common
  prefix plus the candidate list; it does not touch rendering, so a
  later web client completes identically
  (`research/web-and-navigator-ux.md`, B5, "implement completion in
  the core"). Providers: command names (from the registry), parameter
  names (from the chosen command's schema), paths, option names
  (`config.list`) and profile names.
* **`tab` completes like bash, not like a menu.** It inserts the longest
  common prefix and lists candidates; it does not cycle. Andreas named
  the cycling style — rustyline's `Circular`, readline's
  `menu-complete` — as the one he dislikes (`prompt.md`: "I like bash
  and emacs like autocomplete better (expand part of word, not tab
  through alternatives)"). Readline's `complete` is the model to match
  (`research/web-and-navigator-ux.md`, B5).
* **Prompt editing is emacs-style in both profiles**, the same way
  bash's and less's command lines are, not vi-modal — as readline's
  do. A single `prompt.edit` command carries every
  editing action, so the vi, emacs and less profiles can bind the same
  small set of chords to it without a new command per action.
* **rustyline and reedline cannot be embedded in a ratatui frame** —
  both own the terminal directly
  (`research/web-and-navigator-ux.md`, B5). This track builds the
  prompt's editing state on `tui-input` 0.15.5 instead: the prompt is
  always a single line, so `tui_input`'s `InputRequest` variants (move
  by char or word, delete, kill) map directly onto `prompt.edit`'s
  actions, with nothing left over to strip out the way there would be
  with a multi-line-capable widget such as `ratatui-textarea`. This
  choice and the reasoning are recorded in the `line-editor` story so
  a later change has the "why", not just the "what".
* **The help screen is generated, not written.** It reads
  `keys.effective` (`keys/milestone-1`) for the bindings and
  `rpc.discover` (`core/milestone-1`) for what each command does, so
  it can never drift from what is actually bound and callable.

## Stories

* [x] [Line editor](milestone-4-prompt-search/line-editor.md) — 5 pts
* [x] [Completion](milestone-4-prompt-search/completion.md) — 5 pts
* [ ] [Command prompt](milestone-4-prompt-search/command-prompt.md) — 3 pts
* [ ] [Search prompt](milestone-4-prompt-search/search-ui.md) — 5 pts
* [ ] [Help screen](milestone-4-prompt-search/help.md) — 3 pts
* [ ] [Option toggles](milestone-4-prompt-search/option-toggles.md) — 2 pts

Total: 23 pts
