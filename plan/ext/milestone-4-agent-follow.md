# Milestone 4 — Agent follow

Goal: watch what an agent changes, as it changes it. A reviewer of
agent-written code should be able to sit back and watch a long agent
run unfold in pathlamp, without manually reopening each file the agent
touches.

Phase: 5
Depends on: ext/milestone-1, markdown/milestone-5

Demo:

```
$ pathlamp ctl user.follow state=start
```

Start an agent in one pane and pathlamp, run as above, in follow mode
in another pane; each file the agent writes appears in pathlamp at the
changed place; pressing any key pauses following.

## Design notes (apply to all stories)

* The change feed watches the project root, respecting ignore rules,
  by reusing pathlamp-fs's existing watcher — this milestone does not
  add a second one.
* Follow mode jumps are history entries, so the reader can go back with
  `nav.back` like any other move.
* Any input from the reader pauses following. It resumes on command.
* Bursts of changes are debounced, and the latest wins.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-4-agent-follow/notes.md).

## Stories

* [x] [Tree watcher](milestone-4-agent-follow/tree-watcher.md) — 5 pts (3 before 2026-11-15)
* [x] [Changes lost in an event overflow are found again](milestone-4-agent-follow/tree-watch-overflow.md) — 2 pts (found 2026-12-05, tree-watcher)
* [x] [Change feed](milestone-4-agent-follow/change-feed.md) — 6 pts (4 before 2026-11-15)
* [x] [Follow mode](milestone-4-agent-follow/follow-mode.md) — 5 pts (4 before 2026-12-07, question 8 yes)
* [x] [Recipe: an agent hook that drives pathlamp](milestone-4-agent-follow/agent-hook-recipe.md) — 2 pts
* [x] [ext 4's surviving mutants](milestone-4-agent-follow/ext-4-mutants.md) — 3 pts (milestone-end mutants, 2026-12-07)

Total: 23 pts (22 before the recount of 2026-12-13; 19 before ext-4-mutants; 17 before tree-watch-overflow; 13 before 2026-11-15)
