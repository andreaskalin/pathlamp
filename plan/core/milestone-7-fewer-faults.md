# Milestone 7 — Fewer faults

Goal: faults are found by our own tests before a reader or a review meets
them, and the three parts of the design that let most of them in are
mended.

Phase: 6 (Andreas, 2026-12-31, P139)
Depends on: core/milestone-5; the design stories after release/milestone-5.

Demo: a command that is made slow on purpose fails the tests by name; the
file being read is written over and over while the terminal changes its
size, and the reader's line stays.

## Design notes (apply to all stories)

* From a look at the 443 stories of faults and platforms (2026-12-31),
  sorted by their names, so about: tests and CI 95, the reader's place 70,
  other programs and systems 60, time and memory 50, markdown and widths
  45, the order of jobs and events 35.
* **The first four find faults** and may be built beside 0.3 when no 0.3
  story waits for the builder or the turn. They change no behaviour, and 0.3
  does not wait for them. What they find follows P138.
* **The others change the design.** They begin when the branch
  `release-0.3` exists (P140), and come before the viewer stories of 0.4: tui 10, tui 13 and split-the-view
  of core 6 wait for them, unless one-place-decided says otherwise. The
  pictures of markdown 6 that are under way go on.
* The stories but those of the place were adjusted against the code on
  2026-12-31. A draft of the design of one place is in [notes](milestone-7-fewer-faults/notes.md);
  its size (some 40 points, not 16) waits for Andreas.
* **Side by side:** turns-are-measured and the walk; later
  jobs-are-asked-in-one-way and what-each-action-ends. The stories of the
  place go alone in the viewer.

## Stories

* [ ] [A turn of the main loop that does too much names its command](milestone-7-fewer-faults/turns-are-measured.md) — 3 pts
* [ ] [Every command is tried on a small and on a large document](milestone-7-fewer-faults/every-command-at-two-sizes.md) — 5 pts
* [ ] [One random walk goes through the whole viewer](milestone-7-fewer-faults/one-walk-through-the-viewer.md) — 5 pts
* [ ] [The walk ends as a viewer opened now](milestone-7-fewer-faults/the-walk-ends-as-a-viewer-opened-now.md) — 5 pts
* [ ] [It is decided who owns the reader's place](milestone-7-fewer-faults/one-place-decided.md) — 3 pts
* [ ] [The view works out its rows from the place](milestone-7-fewer-faults/view-works-out-its-rows.md) — 8 pts
* [ ] [Prompts, panes and the history keep the same kind of place](milestone-7-fewer-faults/every-place-is-that-place.md) — 8 pts
* [ ] [One table says what each action ends](milestone-7-fewer-faults/what-each-action-ends.md) — 5 pts
* [ ] [A message on the status line knows whose it is](milestone-7-fewer-faults/a-message-knows-whose-it-is.md) — 5 pts
* [ ] [A job for an old text is always dropped and asked again](milestone-7-fewer-faults/jobs-are-asked-in-one-way.md) — 5 pts
* [ ] [Colours use the same way to ask for a job](milestone-7-fewer-faults/colours-ask-the-same-way.md) — 5 pts
* [ ] [Formatting and change marks use the same way to ask for a job](milestone-7-fewer-faults/formatting-and-marks-ask-the-same-way.md) — 3 pts

Total: 60 pts
