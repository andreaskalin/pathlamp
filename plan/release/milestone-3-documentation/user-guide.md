# User guide

As a reader
I want a guide that gets me from installing codeless to navigating a
project confidently
so that I do not have to read source code or guess at key bindings to
get started.

## Refinement

* Covers: installing (pointing at the packaging milestone's install
  methods), opening a file or directory, the read-only model (why
  there is no save, and how `$EDITOR` handoff works instead), the
  default vi-style key bindings for movement, following links, and
  the history/mark/search model from `docs/architecture.md`.
* States plainly, early, that codeless is not an editor: no buffer is
  ever written to disk, matching the project's core promise, so a
  reader coming from `less` or `vim` is not surprised later.
* Explains the two default keymaps (vi to start with, emacs as a
  profile) at the level a reader needs to pick one and start typing,
  without duplicating the full generated key cheat sheet — the guide
  links to that generated reference rather than reproducing it by
  hand, keeping the two from drifting apart.
* Walks through the side-pane model (TOC, directory) with the actual
  key to open and close each, since the owner's own review of
  markless flagged pane open/close inconsistency as a specific
  frustration to avoid repeating in the documentation's own examples.
* Written for a reader who has never used codeless, not for a
  contributor — architecture and contract details stay in `docs/`,
  not duplicated here.
* **A "Words used" section** (Andreas, 2026-10-31): short plain
  definitions of the terms a reader meets, so a non-native speaker
  never has to guess: command, key context, document (and a results
  document: one line per entry, each a link), pane, mark, history,
  hook, job (work that runs in the background and reports when done,
  so the viewer never freezes), the watcher (live reload), the status
  line. Contributor terms (dispatcher, contract) stay in `docs/`.
* Out of scope: scripting and the command API (the `scripting-guide`
  story) and terminal/multiplexer set-up (the `terminal-setup-guide`
  story) — this guide links to both rather than covering their
  ground.

## Acceptance criteria

- [ ] The guide's install section names every install method the
      packaging milestone ships, with no method described that does
      not actually exist yet.
- [ ] The guide's key-bindings section is checked in CI against the
      generated key cheat sheet: every key it names as a default
      matches what `keys.effective` reports for the vi profile.
- [ ] The guide's example commands (the ones shown as typed input) are
      run in a script test against a fixture project and produce the
      output the guide claims.
- [ ] A read-through checklist confirms the guide states, before any
      other content, that codeless never writes to a viewed file.
- [ ] The guide links to the generated command reference and the
      terminal set-up guide rather than duplicating their content
      (checked by a test that greps for duplicated section headings).

## Execution notes

* **Crates:** none (documentation).
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
