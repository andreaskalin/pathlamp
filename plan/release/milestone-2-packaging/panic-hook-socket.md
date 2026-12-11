# A panic in another thread leaves the viewer's socket in place

As an agent or a script talking to a running viewer
I want the viewer's socket file to stay while the viewer runs
so that `codeless ctl --session NAME` finds a viewer that is still
there.

## Refinement

* **Found 2026-12-09** by the review of session-names (not caused by
  it). `crates/codeless/src/viewer.rs` `guard_removal` installs a panic
  hook that removes the socket file on a panic in **any** thread,
  then calls the previous hook. A panic in a worker thread (a job, a
  watcher) that the viewer survives leaves it running without its
  socket file: `codeless ctl` no longer finds it, and a new viewer
  can take its name.
* **The fix:** remove the socket file only when the panic ends the
  viewer: on the main thread (a panic there unwinds out of the
  viewer), or when the process is about to abort. Check what the
  workers do on a panic today (a job's panic may already be caught
  and reported) before choosing.
* **Split roles:** none (it touches the exits that remove the socket;
  opus). **Points:** 2. **Model:** opus.

## Acceptance criteria

- [x] A panic in a worker thread of a running viewer leaves its
      socket file, and `codeless ctl --session NAME session.info`
      still answers (red before the fix).
- [x] A panic on the main thread still removes the socket file, as
      today.

## Execution notes

* **Crates:** codeless (`viewer.rs`), maybe codeless-core's job
  threads for a test seam.
* **Depends on:** session-names merged (its `Handle::remove` is what
  the hook calls).

## As built

* **What workers did:** a job's panic is caught (`catch_unwind` in
  `codeless-core`'s jobs, reported as `job.panicked`) and watchers or
  stream threads just end; either way the viewer runs on. But a panic
  hook runs before any `catch_unwind`, so every such panic removed the
  socket file.
* **The fix:** `guard_removal` (`crates/codeless/src/viewer.rs`)
  records the id of the thread that installs it, the main thread, and
  the hook calls `remove_on_panic`, which removes the socket file only
  when the panicking thread is that one. `std::thread::current().id()`
  is portable: no `cfg`. A panic that aborts the process (a panic while
  unwinding) leaves the file stale; the next viewer binding that name
  replaces it and `codeless ctl` does not list it, so nothing more is
  done for that case.
* **Tests:** unit tests in `viewer.rs`, not a binary test: no test-only
  command exists to make a worker of a running viewer panic, and adding
  one to the shipped command set was not wanted. Each test binds a real
  `Server` in a `TempDir`, installs the real hook through
  `guard_removal`, and panics for real: in a spawned thread (the file
  stays and a `Client` call `session.info` is answered; red before the
  fix) or on the test thread under `catch_unwind` (the file is gone).
* **Left open:** `codeless_term::lifecycle`'s own panic hook restores
  the terminal on a panic in any thread too, so a worker panic that the
  viewer survives also leaves it drawing on a cooked terminal. Not in
  this story.
