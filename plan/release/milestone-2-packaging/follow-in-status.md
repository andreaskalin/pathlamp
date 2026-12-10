# The status line says when the viewer follows

As a reader whose viewer follows an agent
I want the status line to say that following is on, and when it is
paused
so that I know whether the view may move under me, and whether a key
I pressed stopped it.

## Refinement

* **Andreas, 2026-12-10**, in the ext 4 demo: "There is no indication
  in the status line that follow is active."
* **The change:** while `user.follow` is on, the status line's
  indicator area (where `indexing…` and `mouse` are shown) shows
  `follow`; while paused, `follow paused`. Nothing when it is off. The
  ascii and no-colour tiers show the same words. Follow the way the
  existing indicators are produced and drawn (`indexing…`,
  `mouse`/`no mouse`); the follow state is in `user.follow`'s state
  (`plan/ext/milestone-4-agent-follow/follow-mode.md`).
* If the indicator needs a new field in a contract (the status
  line's items, `view.render`), stop and report; the orchestrator
  writes the row.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] After `user.follow state=start`, `view.render`'s status line
      contains `follow`; after a key that pauses it, `follow paused`;
      after `resume`, `follow`; after `stop`, neither (red before the
      change).
- [ ] With a narrow window the indicator yields as the other
      indicators do (no overlap with the path).

## Execution notes

* **Files:** the tui's status line (`crates/codeless-tui/src/`, where
  `indexing…` is drawn), tests in `crates/codeless-tui/tests/`.
* **Depends on:** nothing.
