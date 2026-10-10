# A line of key hints

As a user who does not know the key map by heart
I want to see at a glance what I can press right now
so that I do not have to open the help to find a key.

## Refinement

* Asked for by Andreas (keys 2 check, 2026-10-05: "a toggleable
  which-key line"; tui 4 demo, 2026-10-10: "what I need mostly is
  quick glance", with zellij's status bar as inspiration). No popup.
  The help document is the reference; this is the glance.
* **One line, above the status line, context-aware.** It shows keys
  of the key context in effect (`document`, `toc`, `dir`, `results`,
  `prompt`, `hints`, `select`) and changes the moment the context
  changes.
* **After a prefix it shows the continuations**: press `g` in vi and
  the line lists `g`, `h`, `?`, `y` with what each does, until the
  sequence resolves or is cancelled.
* **At rest it cannot show every key** (the document context has
  about fifty). It shows the bindings a profile marks as hints, in
  the profile's order, as many as fit, cut at a whole entry. The
  mark is a third, optional element of a binding row: a short label,
  `["/", "prompt.open kind=search direction=forward", "search"]`.
  Rows without one stay valid. Continuations after a prefix are all
  shown, with the label if there is one, else the command name.
* The profile row format is the keys track's; the orchestrator
  checks `docs/` for where it is specified and updates that with
  this story. `keys.effective` gains the optional `label`.
* Option `tui.key_hints` (boolean, on by default), toggled with
  `config.toggle`; bound to a key in each profile. Off gives the row
  back to the document.
* Content comes from `keys.effective` and the client's current
  context and pending sequence; nothing is hard-coded in the widget.
* The line is drawn in the `status.message` style and never wraps.

## Acceptance criteria

- [ ] With `tui.key_hints` on, the row above the status line shows
      the labelled bindings of the `document` context, in profile
      order, cut at a whole entry at 80 and at 40 columns
      (`view.render`).
- [ ] `keys.feed keys="g"` in the vi profile changes the line to the
      continuations of `g`; completing or cancelling the sequence
      restores it.
- [ ] Focusing the toc, the dir pane and the prompt each changes the
      line to that context's hints.
- [ ] `config.toggle name=tui.key_hints` removes the line and the
      document gains the row; again brings it back.
- [ ] A binding added with `keys.bind` and a label appears; a user
      keymap row with two elements still loads.
- [ ] `keys.effective` reports `label` where a binding has one.
- [ ] The vi, emacs and less profiles each label their essentials
      (at least help, quit, search, command prompt, the panes, the
      toggle itself); `keys.lint` is clean.

## Execution notes

* **Crates:** codeless-keymap (row format, profile data),
  codeless-core (option, `keys.effective`), codeless-tui (the line).
* **Commands:** keys.effective (result gains `label`), config.toggle.
* **Depends on:** keys/milestone-3, core/milestone-3.
* **Model:** sonnet.
