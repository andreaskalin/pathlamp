# Several commands on one key

As a reader who builds my own keys
I want one key to run several commands in order
so that I can put together a behaviour that no single command has.

## Refinement

* Step C of P135. Proposed: a list in the place of the command string, `["x"] = ["sel.clear", "view.scroll unit=line"]`.
* To settle at the adjustment: a failure stops the rest, or not; where a typed count goes; what a job among them does (the main loop does not
  wait for it); one step in the history or several; how the help and `keys.effective` show it.
* No conditions and no loops: that is behaviour-as-data's question, and there is no scripting language (`docs/decisions.md`).

## Acceptance criteria

- [ ] A list of commands runs in order from one key, in `keys.feed` too, and one frame is drawn after them.
- [ ] What a failure, a count and a job do is documented and tested.
- [ ] `keys.lint` checks every command in a list, and the help shows the key.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-core, pathlamp-tui. A contract change: `docs/command-api.md`.
* **Model:** opus (it touches the main loop).
* **Points:** 5, an estimate of 2026-12-30, before the adjustment against the code.
