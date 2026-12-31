# A key sequence of my own works though its first key has got a meaning

As a reader with keys of my own
I want `S a` to work as before the upgrade
so that a new shipped key takes nothing from me.

## Refinement

* **Found 2026-12-31** by the same comparison, seen in a run. `"S a"` under `[keys.document]` worked in 0.2; now `S` is `view.send` in all three profiles and runs after the key timeout
  of 50 ms, before the second key is typed. **With a selection and a paired pane it sends the selection** (follows from the code, not run). A sequence that begins with `v` in the less profile is the same.
* **Settled:** where the reader's own file begins a sequence with a key and does not bind the key itself, the shipped binding of that key alone gives way. `keys.lint` says so.
* In the same place: a key of one's own on `search.filter_lines` has lost its label in the help (`labels.toml`).
* `CHANGELOG.md` says "A key of your own on `S` stays yours": it is so for sequences too when this is done.
* **Not a fault, but to be told** in the changelog: in the less profile a key of one's own on `enter`, `y` or `esc` under `[keys.document]` gives way to the new contexts `link` and `select` while a link is chosen or a text selected; how to
  bind it there too.

## Acceptance criteria

- [ ] `"S a"` of the reader's own waits for its second key as long as in 0.2, in all three profiles, and `S` alone does nothing.
- [ ] With `"S"` bound by the reader as well, both work as the key timeout says.
- [ ] `S` without such a sequence sends as today.
- [ ] A key of one's own on `search.filter_lines` has its label.
- [ ] The changelog has the two sentences.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-core
* **Depends on:** nothing
* **Points:** 2. **Model:** sonnet
