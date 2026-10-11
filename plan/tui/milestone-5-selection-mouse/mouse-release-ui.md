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
* **Decided by Andreas (2026-10-11), P47:** `term.mouse toggle=true`
  (in `docs/command-signatures.md`), bound to `M` in the vi, emacs
  and less profiles, label `["view", "mouse on/off"]`. In the `view`
  group of `labels.toml` "record view" (`x`) goes last (Andreas: the
  least important key last). The sheet's `BUDGET`
  (`crates/codeless-core/src/help/sheet.rs`) is 45 and the vi
  document sheet has 45 rows today: raise it by what this story and
  tui 11 add (to 48), so no group leaves the sheet; the third column
  has four cells free, so the vi sheet should still fit 80x24, and if
  it does not, the overflow is accepted (Andreas) and the pinned
  render changes.
* With the key: the criteria below about the binding, and that the
  key does nothing with no mouse available (the client swallows
  1004 and 1006 from the key; `ctl term.mouse toggle=true` still
  reports them).

* **As built (2026-10-11):** `term.mouse toggle=true` is
  `!enabled()` then `set`, so the errors are `enabled=true`'s (1006 with
  no terminal, 1004 `term.mouse_never`); `toggle` with `enabled` is
  -32602 `term.mouse_toggle_and_enabled`. `M` is bound in vi, emacs
  and less (`term.mouse toggle=true`, label `mouse on/off`, "record
  view" last in View), `BUDGET` is 48. The client's `keys_ran` drops a
  `term.mouse` failure of kind `term.mouse_never` or `term.no_terminal`
  (`front_end.rs`), so the key neither sets a message nor clears one;
  `term.io` is still shown. The virtual client has no `term.mouse` of
  its own (the command is the binary's, over the entered terminal), so
  the key's effect on the status line is tested in a PTY
  (`crates/codeless/tests/mouse.rs`) and the swallowing on the virtual
  client with stand-in commands (`crates/codeless-tui/tests/mouse_key.rs`).
  The vi sheet at 80x24 still fits: the third column took the new row.

## Acceptance criteria

- [x] `term.mouse toggle=true` flips the state and returns it;
      together with `enabled` it is error -32602; without a mouse it
      fails as `enabled=true` does (1004, 1006).
- [x] `keys.feed keys="M"` in the vi, emacs and less profile turns
      mouse reporting off, and the status line's indicator changes
      from `mouse` to `mouse off` in the next `view.render`.
- [x] Pressing `M` again turns it on, and the indicator returns.
- [x] `keys.lint` is clean; the key sheet shows "mouse on/off" in the
      View group with "record view" last, and no group has left the
      vi document sheet.
- [x] On a virtual client whose capabilities report no mouse support
      at all, the status line shows `no mouse`, not `mouse off`, and
      the toggle key does nothing observable (no message, no error).
- [x] `dispatch("term.mouse", {enabled:false})` directly produces the
      same status-line state as the key binding, proving both paths
      agree.

## Execution notes

* **Crates:** codeless-tui (status-line indicator and key binding).
* **Commands:** none new (term.mouse).
* **Depends on:** tui/milestone-1 (status-line); term/milestone-4
  (mouse-release).
* **Model:** sonnet.
