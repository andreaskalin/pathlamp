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

## Adjusted (2026-11-15, against the code)

Supersedes the 2026-10-28 section where the two differ.

* **Stale.**
  * "A `Follow` slot subscribed to `user.changed`
    (`Bus::subscribe_in_process`)": that queue has no bound and is
    for a consumer that always drains. Follow mode takes the changes
    the feed's drain has just published instead: change-feed's one
    drain function in `commands` returns them, and follow mode acts
    on them there. So `session.rs` is not edited by this story.
  * "`Session::feed_key` pauses, and `keys.feed` goes the same way":
    `keys.feed` does not go through `Session::feed_key`; its handler
    resolves and runs keys itself in `commands/keys.rs`. The pause
    goes into both places of that file, `commands::feed_key` (which
    `Session::feed_key` calls for every key the viewer reads) and
    the `keys.feed` handler, before the key is resolved, through one
    function of `follow.rs`. A key that elapses by timeout types
    nothing and does not pause.
  * "On each `user.changed` event, `nav.goto`": the milestone's
    design note says that the latest wins. A drain that published
    several changes (a branch switch is hundreds) gives one jump, to
    the last that is not `removed`; a file that was removed is never
    jumped to. A jump that fails (an unreadable file) is skipped,
    and following goes on.
  * "The first jump of a followed file lands on line 1, the next on
    the changed line": still so, but not by the order of events.
    The feed publishes a change to an open document after its
    reload, with the reload's `line` (change-feed's section of this
    date), so the jump is made in the new text and no re-anchoring
    moves it afterwards.
  * `user.follow` joins `SHIPPED` in `commands/user.rs`, as
    `user.changes` does.
* **New since then.**
  * `state` may be left out: the command then only reports
    `following` and `paused`. It is how a reader, a test or a status
    line asks.
  * The mouse. A click or a wheel tick reaches the session as
    commands the front end dispatches
    (`crates/codeless-tui/src/mouse.rs`), not as a key, so it does
    not pause as the 2026-10-31 decision is written. Question 8 in
    the notes; if the answer is yes this story also touches that
    file and one test beside it, and is 5 points.
* **Files touched:** `crates/codeless-core/src/commands/follow.rs`
  (new), `commands/mod.rs` (the drain function, the registration),
  `commands/user.rs` (`SHIPPED`), `commands/keys.rs` (the pause),
  tests under `crates/codeless-core/tests/` (through change-feed's
  seam, no real watcher) and one black box under
  `crates/codeless/tests/`, `docs/configuration.md` (the follow
  paragraph of "Following an agent").
* **Split roles:** none. `runtime.rs` and `session.rs` are not
  edited; the orchestrator reads the diff of `commands/keys.rs`,
  which every key passes.
* **Points:** 4, unchanged.
* **Model:** sonnet.

## Acceptance criteria

Corrected 2026-11-15.

- [x] `codeless ctl user.follow state=start` (with no feed running
      before) followed by a fixture file change moves the session's
      current location to that file at line 1 (`nav.history` shows a
      new entry); a second change to the same file, now open, a line
      inserted above its third line, moves it to line 3 of the new
      text.
- [x] Three files changed in one batch give one new history entry,
      at the last of them; a batch whose last change is `removed`
      goes to the last that is not, and a batch of only removed
      files moves nothing.
- [x] After `user.follow state=pause`, a subsequent fixture file change
      is recorded by `user.changes` but does not move the current
      location; `user.follow state=resume` resumes on the next change.
- [x] A key fed with `keys.feed` while following pauses it
      (`user.follow` with no `state` reports `paused: true`), and so
      does a key given to `Session::feed_key`; a change after it
      does not move the location; `codeless ctl nav.history` does
      not pause.
- [x] `nav.back` after two followed jumps returns to the location
      before follow mode started, then `nav.forward` to the first
      jump (ordinary history entries, not a special mode).
- [x] `user.follow state=stop` followed by a fixture change leaves the
      location unchanged, while `user.changes` still lists the change;
      `pause` without `start` is 1002 `follow.not_following`.
- [x] A change to a file that cannot be opened leaves the location
      where it was, and the next change is followed.
- [x] A mouse gesture that did something (a click that moved or
      selected, a wheel tick that scrolled) while following pauses it:
      the viewer dispatches `user.follow state=pause` for it
      (`crates/codeless-tui/src/mouse.rs`; milestone question 8,
      answered yes). Added 2026-12-07; points 4 → 5.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** adds user.follow.
* **Depends on:** change-feed (merged first).
* **Model:** sonnet.

## As built (2026-12-07)

* `commands/changes.rs`: the feed's drain returns what it published
  (`Vec<Published>`), which this story's adjustment assumed;
  `commands::drain_changes` runs it, then `follow::act`, and still
  returns a bool, so `session.rs` and `runtime.rs` are unchanged.
* The mouse (milestone question 8, yes): after a gesture that ran a
  command, `mouse.rs` dispatches `user.follow state=pause` when
  following and not paused; a right click or a click on the status row
  does not pause.
* A file that cannot be opened is tested as one gone by the time of the
  jump.
* `user.follow`'s row in `docs/command-signatures.md` was added by the
  orchestrator on `main` (cb267cae).
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 1 of 1, stress 10 of 10; after merging send-adapters' `main`, ci
  again (all tests pass; `cargo deny` then failed on serde_json's
  RUSTSEC-2026-0649 and -0650, published 2026-12-07 and on `main` too,
  fixed apart).
