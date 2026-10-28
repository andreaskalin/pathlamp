# Follow mode

As a reviewer of agent-written code
I want codeless to jump to each place an agent changes, as it changes
it
so that I can watch a long agent run unfold without touching the
keyboard.

## Refinement

* Adds `user.follow`, taking `state: "start" | "stop" | "pause" |
  "resume"`. `start` subscribes the session to `user.changed`
  (change-feed story) and begins driving navigation from it; `stop`
  cancels the subscription entirely; `pause`/`resume` keep the
  subscription but stop or restart acting on its events.
* On each `user.changed` event while following is active, the session
  calls `nav.goto` at the event's location. Per the milestone's design
  note this becomes a normal history entry, so `nav.back` returns the
  reader to wherever they were before follow mode started, and then to
  each earlier followed jump.
* "Any input from the reader pauses following" is a policy this
  command exposes (`user.follow state=pause`) but does not itself wire
  to keys: the key/prompt input path calling it on any keystroke while
  following is active is the keys/tui track's responsibility, consuming
  this command.
* Pausing does not cancel the underlying change subscription; changes
  that arrive while paused are still recorded by `user.changes`
  (previous story), just not navigated to.
* Starting follow mode when the project root cannot be watched (for
  example, an unwatchable filesystem) returns error 1004.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The consumer: ext 1's hooks runner is an in-process subscriber
    (`Bus::subscribe_in_process`, `crates/codeless-command/src/bus.rs`)
    drained on the main thread after every dispatch, key and job
    collection (`Session::dispatch`, `feed_key`, `key_timeout`,
    `collect_jobs`, `wait_job` in `crates/codeless-core/src/session.rs`).
    Follow mode is a second consumer in the same drain: a `Follow`
    slot subscribed to `user.changed`, which on each event, while
    following and not paused, dispatches `nav.goto path= line=`
    (`commands/nav.rs`: opens the file if needed, a history entry, no
    entry for a jump to the place the history is at). The feed's wake
    (change-feed) makes the drain run as soon as a change arrives.
  * `nav.back` and `nav.history` (`commands/nav.rs`) are as the story
    assumes: ordinary entries.
  * The start: `user.follow state=start` starts the feed if it is not
    running (change-feed's `user.changes state=start`), so the one
    command of the demo suffices; 1004 `changes.unwatchable` passes
    through. `stop` leaves the feed running (the reader may still
    want `user.changes`); the feed is stopped by `user.changes
    state=stop`.
  * The key pause (question 4 of the milestone): `Session::feed_key`
    sets the `Follow` slot to paused before `commands::feed_key` runs,
    when following is active; `keys.feed` goes the same way, so a
    test can type. Nothing in the tui changes, and `codeless ctl`
    does not pause.
  * The first jump of a followed file lands on `line` 1 (the feed's
    rule for a file not open), the next on the changed line (question
    2); the criterion says so.
* **What the story got wrong or left open.**
  * "`start` subscribes the session to `user.changed`": the slot
    subscribes in-process; `events.subscribe` is for socket
    connections (1004 elsewhere, `commands/events.rs`).
  * "Any input pauses" was left to the keys/tui track; it is core's
    `feed_key` now (question 4).
  * "Starting follow mode when the root cannot be watched returns
    1004": the feed's 1004, passed through.
  * `codeless-ext` was listed; nothing pure is needed.
  * `state` is `start | stop | pause | resume`; `pause` and `resume`
    without `start` are 1002 `follow.not_following`; the result
    reports `following` and `paused`.
* **Files touched:** `crates/codeless-core/src/commands/follow.rs`
  (new: the `Follow` slot, `user.follow`, the consumer), `commands/mod.rs`,
  `session.rs` (the pause in `feed_key`, the drain's second
  consumer), tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (the follow
  paragraph of "Following an agent").
* **Split roles:** none (`feed_key` is not the main loop).
* **Points 5 → 4**: the consumer pattern and the wake are ext 1's and
  change-feed's; the key pause is three lines.
* **Model:** sonnet.

## Acceptance criteria

- [ ] `codeless ctl user.follow state=start` (with no feed running
      before) followed by a fixture file change moves the session's
      current location to that file at line 1 (`nav.history` shows a
      new entry); a second change to the same file, now open, moves
      it to the changed line.
- [ ] After `user.follow state=pause`, a subsequent fixture file change
      is recorded by `user.changes` but does not move the current
      location; `user.follow state=resume` resumes on the next change.
- [ ] A key fed with `keys.feed` while following pauses it (the
      result of `user.follow` reports `paused: true`), and a change
      after it does not move the location; `codeless ctl nav.history`
      does not pause.
- [ ] `nav.back` after two followed jumps returns to the location
      before follow mode started, then `nav.forward` to the first
      jump (ordinary history entries, not a special mode).
- [ ] `user.follow state=stop` followed by a fixture change leaves the
      location unchanged, while `user.changes` still lists the change;
      `pause` without `start` is 1002 `follow.not_following`.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** adds user.follow.
* **Depends on:** change-feed; ext/milestone-1's hooks (the drain).
* **Model:** sonnet.
