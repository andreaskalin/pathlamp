# Releasing the mouse

As a user on a remote machine
I want to give the mouse back to the terminal or to zellij at any time
so that I can use zellij's own pane-aware selection or copy something
outside codeless, without restarting.

## Refinement

* Binds a key to `term.mouse enabled=false` and back to
  `term.mouse enabled=true` (`term/milestone-4`'s `mouse-release`
  story, already catalogued); this story is the key binding and the
  visible state, not the mode toggling itself.
* The status line (`tui/milestone-1`'s `status-line` story) shows the
  current mouse state, reusing its existing reserved slot pattern
  rather than adding a second indicator area.
* Releasing the mouse is the answer to Shift-drag's limits through
  zellij: Shift-drag bypasses capture but selects across the whole
  zellij screen, including frames and neighbouring panes, not just the
  codeless pane (`research/terminal-compatibility.md`, section 0).
  Toggling the mouse off gives zellij's own `copy_on_select` pane
  selection instead, which is properly pane-scoped.
* The toggle is a per-session runtime state, read by `term.mouse`'s own
  handler; this story does not persist it across restarts (a
  configuration default is `term/milestone-4`'s concern, if wanted,
  and is out of scope here).
* Also bound as a fallback: if mouse capture cannot be established at
  all (a Tier C terminal, `docs/architecture.md` support tiers), the
  status line shows the mouse as unavailable rather than as released,
  so the two states are visibly different.

* **Half built (2026-10-10): the indicator is merged, the key is
  not.** The status line shows `mouse`, `mouse off` or `no mouse`
  left of the position, and gives way first on a narrow terminal
  (it appears from 32 columns with a short path). It follows the
  real state, so `ctl term.mouse enabled=false` changes it.
* **The key needs a decision from Andreas.** Nothing can toggle
  mouse reporting today: `term.mouse` with `enabled` omitted reports
  the state (the contract), and `config.toggle` rejects the option
  `term.mouse`, which is `auto`/`never`, not a boolean. Options:
  (1) `term.mouse toggle=true`, or a command `term.mouse_toggle`: a
  contract addition, then one key, proposed `M` (unmodified, unbound
  in vi, emacs and less), label "mouse on/off" in group `view`;
  (2) two keys, one for on and one for off: no contract change, two
  rows on the key sheet. The orchestrator and the implementing agent
  recommend (1). The vi key sheet has no row to spare at 80x24, so
  either option moves a group to the reference unless a row goes.
* With the key: the criteria below about the binding, and that the
  key does nothing with no mouse available.

## Acceptance criteria

- [ ] `keys.feed` for the release binding calls `term.mouse
      {enabled:false}`, and the status line's rendered mouse indicator
      changes from "on" to "off" in the next `view.render`.
- [ ] Pressing the same binding again re-enables the mouse, calling
      `term.mouse {enabled:true}`, and the indicator returns to "on".
- [ ] On a virtual client whose capabilities report no mouse support
      at all, the status line shows "unavailable", not "off", and the
      toggle key does nothing observable (no `term.mouse` call).
- [ ] `dispatch("term.mouse", {enabled:false})` directly produces the
      same status-line state as the key binding, proving both paths
      agree.

## Execution notes

* **Crates:** codeless-tui (status-line indicator and key binding).
* **Commands:** none new (term.mouse).
* **Depends on:** tui/milestone-1 (status-line); term/milestone-4
  (mouse-release).
* **Model:** sonnet.
