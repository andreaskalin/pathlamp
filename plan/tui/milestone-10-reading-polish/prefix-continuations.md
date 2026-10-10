# After a prefix, the status line lists what can follow

As a user who pressed `g` and forgot the rest
I want to see the keys that can follow
so that I can finish the sequence without opening help.

## Refinement

* What is left of the hint line (Andreas, 2026-10-05: "a toggleable
  which-key line"). After a prefix the key space is hierarchical, so
  a list fits; at rest it does not, and the key sheet covers that.
* While a key sequence is pending, the status line's message slot
  shows its continuations with their labels (`key-labels`):
  `g: g top · h history · ? help · y yank location`. Costs no rows.
  Cut at a whole entry when the line is short.
* Option `tui.prefix_hints` (boolean, on by default), with
  `config.toggle`.

## Acceptance criteria

- [ ] `keys.feed keys="g"` in the vi profile shows the continuations
      of `g` in the status line; the next key or `esc` removes them.
- [ ] At 40 columns the list is cut at a whole entry.
- [ ] With `tui.prefix_hints` off nothing is shown.

## Execution notes

* **Crates:** codeless-tui (status.rs), codeless-core (the option).
* **Commands:** none new.
* **Depends on:** tui/milestone-9 key-labels.
* **Model:** sonnet.
