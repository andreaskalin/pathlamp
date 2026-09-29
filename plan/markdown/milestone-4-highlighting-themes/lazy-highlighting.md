# Lazy highlighting

As a reader
I want highlighting to start near where I am reading and run off the
main thread
so that opening a large highlighted file feels instant instead of
stalling on the whole document.

## Refinement

* syntect parses line by line with carried state, so resuming
  correctly at an arbitrary line needs the state from the nearest
  earlier checkpoint, not from line 1. Cache the parse state every
  500 lines (document the chosen number where it is implemented).
* Highlighting work runs off the main thread: a highlighting request
  for a document returns at once — a job handle, using the command
  API's existing job semantics (`job.status`, `job.wait`) — while
  results arrive as they complete. The main loop is never blocked
  for longer than a frame by highlighting, per the hard rule.
* Viewport-first ordering: given a visible line range, the
  checkpoints nearest that range are highlighted first, so a reader
  who jumps into the middle of a long file sees colour appear near
  their cursor before the rest of the file finishes.
* Recomputing from the nearest earlier checkpoint is strictly
  cheaper than recomputing from line 1 for any position past the
  first checkpoint — this is the property the checkpoint cache
  exists to guarantee.
* A highlighting job for a document that is closed, or reopened at a
  different revision, is cancelled rather than left to write stale
  results, using the existing `job.cancel` mechanism.

## Acceptance criteria

- [ ] Highlighting a large fixture file returns a job handle
      immediately, measured as returning before highlighting of the
      whole file completes.
- [ ] Requesting highlighting with a viewport hint near the end of a
      large file produces results for lines near that viewport before
      results for lines near the start.
- [ ] A checkpoint exists at least every 500 lines, verified by an
      instrumented state-replay counter showing that resuming near
      line 1000 does not replay highlight state from line 1.
- [ ] Closing a document while its highlighting job is running
      cancels the job: `job.status` reports `cancelled`, and no
      further highlighting events for it arrive.
- [ ] Property test: highlighting the same file via the lazy,
      checkpointed path and via a single-pass full highlight from
      line 1 produce identical token classes for every line.

## Execution notes

* **Crates:** codeless-highlight, codeless-core.
* **Commands:** none (uses the existing `job` namespace).
* **Depends on:** syntect-highlighter.
* **Model:** opus.
