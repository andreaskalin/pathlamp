# Milestone 8 — One owner for each thing

Goal: what the program knows is kept in one place: the reader's place, whose a message is, and how a job is asked for.

Phase: 9 (0.7: Andreas, 2026-12-31, P144)
Depends on: core/milestone-7; keys/milestone-4 for a-message-knows-whose-it-is.

⚠️ Andreas says yes to what a reader sees change (lower-screen-and-record-keep-the-place).

Demo: the file being read is written over and over while the terminal changes its size, and the reader's line stays.

## Design notes (apply to all stories)

* **Why, also when no more faults come** (Andreas, 2026-12-31, P143): knowledge should live in one place, at least within a
  bounded context. So this is judged as an improvement of the design, not by the number of faults.
* The design is in the [notes](milestone-7-fewer-faults/notes.md) of milestone 7: design A in seven steps, of which this milestone has 4 to 7.
* The stories of the place go alone in the viewer. Jobs-are-asked-in-one-way may go beside them.

## Stories

* [ ] [The view works out its rows from the place](milestone-8-one-owner/view-works-out-its-rows.md) — 8 pts
* [ ] [Following the session says first what happened](milestone-8-one-owner/follow-says-what-happened.md) — 8 pts
* [ ] [Prompts, panes and the history keep the same kind of place](milestone-8-one-owner/every-place-is-that-place.md) — 8 pts
* [ ] [A lower screen and a record under a prompt keep the place](milestone-8-one-owner/lower-screen-and-record-keep-the-place.md) — 3 pts
* [ ] [A message on the status line knows whose it is](milestone-8-one-owner/a-message-knows-whose-it-is.md) — 5 pts
* [ ] [A job for an old text is always dropped and asked again](milestone-8-one-owner/jobs-are-asked-in-one-way.md) — 5 pts
* [ ] [Colours use the same way to ask for a job](milestone-8-one-owner/colours-ask-the-same-way.md) — 5 pts
* [ ] [Formatting and change marks use the same way to ask for a job](milestone-8-one-owner/formatting-and-marks-ask-the-same-way.md) — 3 pts

Total: 45 pts
