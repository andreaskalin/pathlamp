# Milestone 3 — Side panes

Goal: table of contents and directory panes that open and close with
one key each, so the screen is used well instead of being split by
default. Both panes are built on the same framework, so they behave
identically and a later pane type costs little.

Where markless reuses one pane implementation for two different jobs
and gets their key handling inconsistent, this milestone builds one
small framework (`pane.toggle`, `pane.open`, `pane.close`,
`pane.focus`) and two panes on top of it that both draw models the
navigation track already computes.

Phase: 2
Depends on: tui/milestone-2, nav/milestone-3 (directory model, cursor
memory, filter and find), keys/milestone-2 (profiles as data), and
core/milestone-2 (the view follows the session, which dir.enter and
history jumps rely on).

Demo: toggle the table of contents; move in it; the document follows.
Toggle the directory pane; the current file is selected; go up; the
directory just left is selected; type to filter.

## Design notes (apply to all stories)

* `pane.toggle name=toc` and `pane.toggle name=dir` behave the same.
  One key opens and focuses; the same key closes. A second binding
  opens without focus.
* The table of contents follows the reading position.
* Collapse and expand work in the table of contents. In markless they
  act only in the directory view ("browse mode"), despite its
  documentation. Confirmed in its source: the keys are bound in both
  views, but the effect is guarded by `model.browse_mode`.
* `/` in a pane searches the pane, not the document.
* The panes draw the models from the navigation track.
* Panes are client state. An open pane takes columns from the document
  area, which is laid out again at the smaller width; `view.info`
  reports the document area as `document` (rows and columns) and the
  open panes in `panes`.
* Key contexts: the keymap knows `document`, `toc`, `dir`, `results`,
  `prompt`, `hints` and `select` (architecture). The history and help
  panes use the `results` context (a list one moves in and picks from)
  until a contract adds their own; this is an open gap.

## Stories

* [x] [Pane framework](milestone-3-side-panes/pane-framework.md) — 8 pts
* [x] [Table of contents pane](milestone-3-side-panes/toc-pane.md) — 5 pts
* [x] [Two document views](milestone-3-side-panes/two-document-views.md) — 3 pts (added by P29)
* [x] [Directory pane](milestone-3-side-panes/dir-pane.md) — 5 pts
* [x] [History view](milestone-3-side-panes/history-view.md) — 5 pts
* [x] [Filter and find in panes](milestone-3-side-panes/pane-filter.md) — 5 pts

Total: 33 pts
