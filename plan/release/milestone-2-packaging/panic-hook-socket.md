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

- [ ] A panic in a worker thread of a running viewer leaves its
      socket file, and `codeless ctl --session NAME session.info`
      still answers (red before the fix).
- [ ] A panic on the main thread still removes the socket file, as
      today.

## Execution notes

* **Crates:** codeless (`viewer.rs`), maybe codeless-core's job
  threads for a test seam.
* **Depends on:** session-names merged (its `Handle::remove` is what
  the hook calls).
