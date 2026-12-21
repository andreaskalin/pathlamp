# Milestone 1 — History and marks

Goal: go back. This is the single most missed feature in markless,
which has no navigation history or back command at all
(`docs/research/markless.md`, section 4). By the end of this
milestone, any jump anywhere in a document can be undone and redone,
the screen it left is restored, and named marks work the way they do
in vi and `less`.

Phase: 2
Depends on: core/milestone-2 (session-state: `doc.open` and the current
document are prerequisites; the "view follows the session" story
there decides how a client shows what these commands change).

Demo:
```
pathlamp ctl doc.open path=README.md
pathlamp ctl nav.goto path=docs/architecture.md line=40
pathlamp ctl nav.back                # README.md, at the position left
pathlamp ctl nav.forward             # architecture.md, line 40
pathlamp ctl nav.history | jq -r '.entries[] | "\(.index) \(.location.path):\(.location.pos.line)"'
```

## Design notes (apply to all stories)

* What counts as a jump and pushes history: following a link,
  `nav.goto`, accepting a search, jumping to a mark, going to top or
  bottom, opening a document. Scrolling and moving the cursor by
  lines do not. Only `nav.goto` exists in this milestone; the other
  jump sources are wired to the same push function by the stories
  that add them in later milestones. `doc.open` was not a
  jump in this milestone; since P102 it is, for another document than the
  current one.
* Paths in locations and marks are normalised as `doc.open` keys
  documents (resolved absolute path, P4).
* The session holds the current location: document, cursor `pos` and
  `view`, in source terms (`docs/decisions.md`, P1). The client moves
  the cursor and reports it with `nav.update`, which pushes no
  history. Every command that moves sets the location and raises its
  generation; the client shows the document at the location when the
  generation changed.
* History entries include the current one, at `index`. A jump first
  rewrites the entry at `index` with the location being left (cursor
  and view as last reported), so that going back restores what was on
  screen, not just the cursor.
* Consecutive identical locations are stored once. The stack is
  capped (default 1000, a constant until core 3 brings options),
  evicting the oldest entry.
* Marks follow `less` and vi: lower-case marks belong to a document,
  upper-case marks are global. `'` is the position before the last
  jump.
* `Location` lives in `pathlamp-model` (P16); `pathlamp-nav` holds the
  logic.

## Stories

* [x] [Locations](milestone-1-history-marks/locations.md) — 3 pts
* [x] [History stack](milestone-1-history-marks/history.md) — 6 pts
* [x] [History list](milestone-1-history-marks/history-list.md) — 2 pts
* [x] [Marks](milestone-1-history-marks/marks.md) — 3 pts

Total: 14 pts
