# One rule for pane keys

As a keyboard user
I want every pane to open, leave and close the same way
so that I never have to remember which pane does what with `esc`.

## Refinement

* `docs/decisions.md`, P32. A pane's own key (`t`, `-`, `g h` in vi;
  `t`, `-`, `H` in emacs) opens the pane with focus when it is closed,
  and closes it when it is open, focused or not. Today `pane.toggle`
  on an open, unfocused pane focuses it.
* `esc` in a focused pane leaves it: focus goes to the document and
  the pane stays open. The dir pane does this already; the `toc`
  context gains it, and in the `results` context `esc` changes from
  `pane.close` to `pane.focus name=document`.
* `T` opens the table of contents without focus (`pane.open name=toc
  focus=false`), as the milestone 3 design note says ("a second
  binding opens without focus"); on an open toc it does nothing.
  `w` keeps moving focus between the open panes.
* Leaving or closing the focused dir pane keeps its P29 behaviour
  (back to the file at its line and top).
* Profiles are data: the vi and emacs profiles change; less binds no
  panes but `esc` in its `dir` context follows the rule too.

## Acceptance criteria

- [x] `pane.toggle name=history` on an open, unfocused history pane
      closes it; on a closed one opens it with focus.
- [x] In the vi profile, `g h`, `j`, `enter`, `g h` jumps to the
      picked entry and leaves no pane open.
- [x] `esc` in the focused toc and history panes leaves focus on the
      document with the pane still open (`pane.list`).
- [x] `T` opens the toc without focus; `T` again leaves it open.
- [x] `keys.lint` is clean; existing dir pane tests stay green.

## Execution notes

* **Crates:** codeless-tui, codeless-keymap (profile data).
* **Commands:** pane.toggle (changed); no new commands.
* **Depends on:** tui/milestone-3.
* **Model:** sonnet.
