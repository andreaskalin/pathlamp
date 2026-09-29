# Milestone 1 — History and marks

Goal: go back. This is the single most missed feature in markless,
which has no navigation history or back command at all
(`docs/research/markless.md`, section 4). By the end of this
milestone, any jump anywhere in a document can be undone and redone,
the screen it left is restored, and named marks work the way they do
in vi and `less`.

Phase: 2
Depends on: core/milestone-2.

Demo:
```
codeless ctl doc.open path=README.md
codeless ctl nav.goto path=docs/architecture.md line=40
codeless ctl nav.back                # README.md, at the position left
codeless ctl nav.forward             # architecture.md, line 40
codeless ctl nav.history | jq -r '.entries[] | "\(.index) \(.location.path):\(.location.pos.line)"'
```

## Design notes (apply to all stories)

* What counts as a jump and pushes history: following a link,
  `nav.goto`, accepting a search, jumping to a mark, going to top or
  bottom, opening a document. Scrolling and moving the cursor by
  lines do not. Only `nav.goto` exists in this milestone; the other
  jump sources are wired to the same push function by the stories
  that add them in later milestones.
* Before a jump, the current location is recorded with its view, so
  that going back restores what was on screen, not just the cursor.
* Consecutive identical locations are stored once. The stack is
  capped (default 1000), evicting the oldest entry.
* Marks follow `less` and vi: lower-case marks belong to a document,
  upper-case marks are global. `''` is the position before the last
  jump.

## Stories

* [ ] [Locations](milestone-1-history-marks/locations.md) — 3 pts
* [ ] [History stack](milestone-1-history-marks/history.md) — 5 pts
* [ ] [History list](milestone-1-history-marks/history-list.md) — 2 pts
* [ ] [Marks](milestone-1-history-marks/marks.md) — 3 pts

Total: 13 pts
