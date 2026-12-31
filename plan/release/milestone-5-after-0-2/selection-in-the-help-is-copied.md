# A selection in the help is copied as in a document

As a reader who marks a command in the help with the mouse
I want `y` to copy it and `esc` to end the selection
so that the help is a document like the others.

## Refinement

* **Found 2026-12-30** by the review of less-profile-copies-a-mouse-selection, and seen in a release build: `--keys less`, `h`, drag over a word, `y`: the text goes a line up and nothing is copied; `esc` leaves the selection.
* The key context `select` is left out while the help has the focus (`wanted` in `crates/pathlamp-tui/src/selection.rs`), in every profile: in vi `y` does nothing there. To look at first why: `esc` or `q` leaves the help, and which of the two `esc` does with a selection.
* **Settled:** with a selection `esc` ends it and the help stays; without one it does what it does today. `y` copies in every profile that has it in `select`.

## Acceptance criteria

- [x] In the help, under each shipped profile: drag, then the profile's copy key: copied, the help stands still. `esc` ends the selection first, then does as today.
- [x] The help's own keys are as before without a selection.

## Execution notes

* **Crates:** pathlamp-tui. After less-profile-copies-a-mouse-selection. One implementer, test-first.
* **Points:** 1. **Model:** sonnet.

## Verification

* 2026-12-31. Red: `6c63a7fbb`, `1ce32babf`.
* `select` was left out in the help because it fell through to `document`, where `q` closes the viewer. It falls through to `help` first now, as it does above `record`.
* The other copy keys, a reader's own `[keys.select]` and `S` work in the help as in a document; `S` was tried without a paired pane only.
