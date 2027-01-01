# Milestone 7 — Fewer faults

Goal: faults are found by our own tests before a reader or a review meets
them, and the reader's place is brought over a change in one way.

Phase: 6 (Andreas, 2026-12-31, P139, P144)
Depends on: core/milestone-5; the design stories after release/milestone-5.

Demo: a command that is made slow on purpose fails the tests by name; the
file being read is written over and over while the terminal changes its
size, and the reader's line stays.

## Design notes (apply to all stories)

* From a look at the 443 stories of faults and platforms (2026-12-31),
  sorted by their names, so about: tests and CI 95, the reader's place 70,
  other programs and systems 60, time and memory 50, markdown and widths
  45, the order of jobs and events 35.
* **The first four find faults.** They change no behaviour, and 0.3 does not wait for them. What they find follows P138.
* **The four stories of the reader's place** are the first three steps of the design in [notes](milestone-7-fewer-faults/notes.md)
  (P143). They begin when the branch `release-0.3` exists (P140), and go alone in the viewer.
* **The rest of the design is [milestone 8](milestone-8-one-owner.md)**, in 0.7 (P144). The table of what each action ends is in keys 4,
  whose own profiles build on it.

## Stories

* [ ] [A turn of the main loop that does too much names its command](milestone-7-fewer-faults/turns-are-measured.md) — 3 pts
* [ ] [Every command is tried on a small and on a large document](milestone-7-fewer-faults/every-command-at-two-sizes.md) — 5 pts
* [ ] [One random walk goes through the whole viewer](milestone-7-fewer-faults/one-walk-through-the-viewer.md) — 5 pts
* [ ] [The walk ends as a viewer opened now](milestone-7-fewer-faults/the-walk-ends-as-a-viewer-opened-now.md) — 5 pts
* [ ] [It is decided who owns the reader's place](milestone-7-fewer-faults/one-place-decided.md) — 1 pts
* [ ] [Following the session is apart from the view](milestone-7-fewer-faults/following-the-session-apart.md) — 3 pts
* [ ] [A place follows each reload, one step at a time](milestone-7-fewer-faults/places-follow-a-reload-in-steps.md) — 5 pts
* [ ] [The view brings its places along in the same way](milestone-7-fewer-faults/view-brings-its-places-the-same-way.md) — 5 pts

Total: 32 pts
