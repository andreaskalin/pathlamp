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

- [x] After `user.follow state=start`, `view.render`'s status line
      contains `follow`; after a key that pauses it, `follow paused`;
      after `resume`, `follow`; after `stop`, neither (red before the
      change).
- [x] With a narrow window the indicator yields as the other
      indicators do (no overlap with the path).

## Execution notes

* **Files:** the tui's status line (`crates/codeless-tui/src/`, where
  `indexing…` is drawn), tests in `crates/codeless-tui/tests/`.
* **Depends on:** nothing.

## As built

* `crates/codeless-tui/src/following.rs` (new): after each command the
  client's catch-up reads the session's follow state through
  `Session::follow_state()` (a small pub accessor over the `Follow`
  slot in core; it runs no command) and keeps `Off`, `On` or `Paused`
  in `ViewState::following`. No contract changed. A declared
  `[commands.follow]` replaces `user.follow`, so nothing starts
  following and the line says nothing; the declared program is never
  run for the status line (test
  `the_status_line_does_not_run_a_declared_follow_command`).
* `status.rs`: the indicator words are now mode, `indexing…`,
  `follow` or `follow paused`, mouse state. The mouse state still goes
  first when the line is narrow, then `follow`, then `indexing…`, then
  the mode's word, all under the same `MIN_LEFT` rule.
* Tests: `crates/codeless-tui/tests/status_follow.rs` (red commit
  before the change). The words carry no glyph, so the ascii and
  no-colour tiers show them unchanged.
* `docs/configuration.md` has no paragraph on `user.follow` (its
  "Following an agent" section is the hook recipe), so it is unchanged.
