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

- [x] `"S a"` of the reader's own waits for its second key as long as in 0.2, in all three profiles, and `S` alone does nothing.
- [x] With `"S"` bound by the reader as well, both work as the key timeout says.
- [x] `S` without such a sequence sends as today.
- [x] A key of one's own on `search.filter_lines` has its label.
- [x] The changelog has the two sentences.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-core
* **Depends on:** nothing
* **Points:** 2. **Model:** sonnet

## Verification

* 2026-12-31. Red: `9eb5b4b79`, `f8ff92593`, `66991ce2a`, `a33939380`, `e65f6148a`.
* **Narrower than settled above:** only the keys that a profile lists (`give_way`) give way, those first bound after 0.2.2. By the rule as it was worded, `g` alone would have stopped working beside an own `g s`, where it works in 0.2.2. A test holds the lists against the keys of 0.2.2.
* Reviewed: with an own `S a`, nothing was sent by `S` in any profile, with a count, in the cursor mode, through `keys.feed`, `keys.bind` or a change of profile.
* Left, small, under "Bugs to triage" in `plan/backlog.md`: an own `S a` that was not loaded, since its command or the file has a fault.
