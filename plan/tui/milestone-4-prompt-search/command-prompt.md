# Command prompt

As a keyboard user
I want to type any command at a `:` prompt and run it
so that anything a script can do, I can do without leaving the
keyboard.

## Refinement

* `prompt.open kind=command`, `prompt.accept`, `prompt.abort` (already
  catalogued) open the prompt, run what was typed, and cancel it.
  `prompt.open` records the location and view to restore on abort, the
  same guarantee `nav.back` gives (`docs/architecture.md`, "Positions",
  `view` restoring the screen, not just the cursor).
* `prompt.accept` parses the typed line with `codeless-core`'s
  command-string parser (`core/milestone-1`, `command-strings`:
  `method key=value …`, the same grammar `codeless ctl` accepts) and
  dispatches the result. A parse error is shown as a message
  (`tui/milestone-2`'s `messages` story) and the prompt stays open with
  the text intact, rather than closing on a bad command.
* `tab` inside the prompt calls `prompt.complete` (this milestone's
  `completion` story) with the current line and cursor, applies the
  returned prefix through `prompt.edit action=insert`, and shows the
  candidate list below the prompt.
* Text entry and editing are `prompt.edit` (this milestone's
  `line-editor` story); this story only adds opening, running and
  cancelling — not how the text is typed or corrected.
* Bound to `:` in the vi and less profiles and `M-x` in the emacs
  profile (`research/web-and-navigator-ux.md`, B4); binding is the
  keys track's job in its own profile stories, this story only needs
  the command to exist and work through `keys.feed`.
* Out of scope: the search prompt (its own story, different `kind` and
  different accept behaviour) and the help screen (its own story).

## Acceptance criteria

- [ ] `dispatch("prompt.open", {kind:"command"})`, then
      `prompt.edit action=insert text="nav.back"`, then
      `dispatch("prompt.accept")` results in `nav.back` having run,
      observed via a changed `doc.info` location.
- [ ] `keys.feed keys=":"` then typed characters then `keys.feed
      keys="enter"` produces the same outcome as the direct dispatch
      sequence above, proving the key path and the dispatcher path
      agree.
- [ ] Typing an unknown method and accepting shows a message (the
      dispatcher's error) and leaves the prompt open with the typed
      text unchanged.
- [ ] `prompt.abort` after `prompt.open` restores the exact location
      and view recorded when the prompt opened, verified via
      `view.info`, even if the document was scrolled while the prompt
      was open.
- [ ] `keys.feed keys="esc"` while the prompt is open closes it without
      running anything, observed as no change to `doc.info`.

## Execution notes

* **Crates:** codeless-core (`prompt.open`, `prompt.accept`,
  `prompt.abort` handlers), codeless-tui (the prompt widget).
* **Commands:** prompt.open, prompt.accept, prompt.abort.
* **Depends on:** line-editor, completion; core/milestone-1
  (command-strings).
* **Model:** sonnet.
