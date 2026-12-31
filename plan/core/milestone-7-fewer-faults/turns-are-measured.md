# A turn of the main loop that does too much names its command

As a maintainer
I want each turn's work measured, with the commands that ran in it
so that a command that holds the loop is known by name and not found by a reader.

## Refinement

* **Why** (2026-12-31): some 50 of the 443 stories of faults and platforms are about time or memory. The hard
  rule says that no command blocks the main loop for longer than a frame, and nothing but the author's care holds it.
* **Processor time of the loop's own thread, not time on the clock**: at a high load tests by the clock fail for
  nothing. Reading it is the system's matter and so belongs to pathlamp-platform; what a system without it gives is
  settled when the story is adjusted.
* Where: `Runtime::turn` in `crates/pathlamp-core/src/runtime.rs`, from the end of the wait to the end of the frame. A
  request that is dispatched without the runtime, as many tests do, is measured by the same means.
* For tests and for a look at a running viewer by a maintainer. Nothing in the user's view changes; a new command or
  field would be a contract and is asked for first.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core
* **Depends on:** nothing
* **Points:** 3. **Model:** opus (the main loop)

## Adjusted (2026-12-31)

**What exists**

* `Runtime::turn` (`crates/pathlamp-core/src/runtime.rs:465`): `wait`, `session.new_turn`, the first event, then all that
  wait in the channel, then `present`, then `send`. It returns early when the viewer closes, and by `?` on an error.
* `Clock` (`runtime.rs:201`, `set_clock` 404) is the loop's time for waiting. It is not for measuring and stays as it is.
* `test-support/thread_time.rs` measures a thread for some 40 budget tests: `/proc/thread-self/schedstat` on Linux, time on
  the clock elsewhere. It stays, since its users do not all depend on pathlamp-platform.
* Every command goes through `Registry::dispatch` (`crates/pathlamp-command/src/registry.rs:420`), also a nested one
  (`Context::dispatch`, 231). Keys do **not** go through `Session::dispatch`, so that is the wrong place to note names.

**Wrong or missing in the story**

* **pathlamp-command is a third crate of the story**: the names are known there only.
* **Commands and jobs' ends do not explain every slow turn.** Chunks of colours and the progress of the index wake the loop
  with `Event::JobFinished` though no job has ended (`tokens::listen` in `crates/pathlamp-tui/src/tokens.rs`, and
  `crates/pathlamp-tui/src/indexing.rs`). So the kinds of the events taken are noted too.
* **The viewer sends commands itself in every turn** (`config.get`, `session.info`, `nav.update`, `doc.links`). The names
  therefore have their order, depth and own time, or the list does not say which one was slow.
* Opening a file (`EventLoop::open`) and the first frame (`draw`) are no turns, but are slow often. The same measuring must
  be usable around any call.

**Settled: a thread's processor time**

| System | How | Without |
|---|---|---|
| Linux, macOS, other Unix | `libc::clock_gettime(CLOCK_THREAD_CPUTIME_ID)`; `libc` is a dependency already | `None` on an error |
| Windows | `GetThreadTimes(GetCurrentThread())`, kernel and user time; `windows-sys` with `Win32_System_Threading` and `Win32_Foundation` is on already (`crates/pathlamp-platform/Cargo.toml:24-35`) | `None` on an error |
| any other | nothing | `None` |

* A new module `thread_time.rs` in pathlamp-platform, `pub fn thread_time() -> Option<Duration>`, the only place with `cfg`.
  No new dependency and no C.
* Windows counts in steps of about 16 ms (general knowledge, not tried here), so there it finds long turns only.
  `QueryThreadCycleTime` is finer but counts cycles, not time, and is not used.
* `None` is told to the caller and is never replaced by the clock in secret. A test that compares then uses the time on
  the clock, as `thread_time.rs` of the tests does, or is left out.

**A way to do it**

* `Registry` gets an optional observer: called at the begin and end of each dispatch with name and depth. It knows no
  clock; pathlamp-core gives it one. `between_commands` (`crates/pathlamp-core/src/session.rs:84`) moves the registry whole,
  so the observer goes along.
* `Jobs::finish` (`crates/pathlamp-core/src/jobs/mod.rs:379`) and `cancel` (346) note the command of the job that ended.
* `#[doc(hidden)]` on `Runtime`: `measure_turns(bool)` and `last_turn() -> Option<&Measured>`, with
  `busy: Option<Duration>`, `wall`, `events`, `ran` (name, depth, own time) and `ended`. And one function that measures any
  `FnOnce(&mut Session)`, for tests without the runtime.
* The measure ends after `present`. `send` (pictures between frames) is outside, as the story says.
* No command and no field of an answer is new, so no contract changes. If the crate table is read as covering the
  observer, the orchestrator is asked first.

**Acceptance criteria, corrected**

- [ ] After a turn a test can read its processor time, its time on the clock, the kinds of events taken, the commands that
      ran (in order, with depth and own time) and the jobs that ended in it.
- [ ] The same can be read for a call made without the runtime, and for the opening of a file.
- [ ] A turn that sleeps in a command for 50 ms has much time on the clock and little processor time; one that computes for
      50 ms has both. On a system without processor time the field is `None`.
- [ ] A turn that ends in an error or closes the viewer leaves no measure half open: the next one is right.
- [ ] A nested command is counted once: its time is not in the own time of the command that called it.
- [ ] With measuring off, a dispatch does one check more and allocates nothing.
- [ ] A test of pathlamp-platform runs on Windows too: it needs a line of its own in `.github/workflows/ci.yml`, where the
      Windows job names its tests.

**Files:** `crates/pathlamp-platform/src/{lib,thread_time}.rs`, `crates/pathlamp-command/src/registry.rs`,
`crates/pathlamp-core/src/{runtime,session}.rs`, `crates/pathlamp-core/src/jobs/mod.rs`, `.github/workflows/ci.yml`.

**Roles:** split, since `Runtime::turn` is the main loop (P129). No threads or timeouts change, so no stress run.
**Points:** 3, right. **Beside:** one-walk-through-the-viewer.
