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

## Acceptance criteria

- [ ] `codeless ctl user.follow state=start`, followed by a fixture
      file change, moves the session's current location to that file
      (asserted via `nav.history` showing a new entry).
- [ ] After `user.follow state=pause`, a subsequent fixture file change
      is recorded by `user.changes` but does not move the current
      location.
- [ ] `user.follow state=resume` after a pause resumes navigating on
      the next change.
- [ ] `nav.back` after two followed jumps returns to the location
      before follow mode started (ordinary history entries, not a
      special mode).
- [ ] `user.follow state=stop` followed by a fixture change leaves the
      location unchanged, while `user.changes` still lists the change.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** adds user.follow.
* **Depends on:** change-feed.
* **Model:** sonnet.
