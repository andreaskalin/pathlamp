# A key profile that builds on another, or on nothing

As a reader who likes most of the vi keys
I want my profile to say which profile it builds on
so that I write only what differs, or start from an empty map.

## Refinement

* Step A of P135. Proposed: a line `extends = "vi"` in the profile file; `extends = "none"` leaves out `base.toml` too. Without
  the line a profile builds on the base layer alone, as the shipped ones do.
* Chains (mine on yours on vi) are allowed; a circle is reported with the names in it.
* With nothing below, a map may lack a key to quit: `keys.lint` says so, and the viewer still ends by its signals.

## Acceptance criteria

- [ ] A profile that extends `vi` has the vi keys but for those it changes or unbinds; the origin of each is told.
- [ ] A profile that extends `none` has only its own bindings.
- [ ] A circle, and a name that does not exist, is reported and does not hang.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-core.
* **Depends on:** own-key-profile.
* **Model:** sonnet.
* **Points:** 2, an estimate of 2026-12-30, before the adjustment against the code.
