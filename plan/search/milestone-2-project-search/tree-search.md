# Searching a tree

As a script author
I want to search a directory tree as a cancellable job
so that I can find matches across a large project without blocking.

## Refinement

* `search.tree pattern=... mode= case= word=` (options from the
  `matcher` story) starts a job and returns `{job, state: "running"}`
  at once, per `docs/command-api.md`'s Jobs section.
* The walk runs on the worker pool (`docs/architecture.md` process
  model); the main loop is never blocked.
* Progress streams as `search.progressed` events (new matches as they
  are found); `search.finished` fires when the walk completes, is
  capped, or is cancelled.
* Uses `grep`, `grep-searcher`, `grep-regex` and `ignore` as libraries
  (Unlicense OR MIT), never a subprocess call to `rg`
  (`docs/research/code-intelligence.md` section 7,
  `docs/architecture.md` stack table).
* `job.cancel job=ID` stops the walk promptly; the job's final state
  is `"cancelled"`.
* As soon as the job starts, its `results` document (see
  `results-document`) becomes the session's current document, and the
  command handler pushes a history entry for the location the search
  was started from — the same way any navigation does. Going back with
  `nav.back` therefore returns to where the search was started, not
  into the middle of the results as they fill in. The document is
  current from the first `search.tree` call, before any match has
  arrived; it fills in as `search.progressed` events land.
* `codeless run`/`codeless ctl --wait` waits for `search.finished` and
  prints the final result, per `docs/command-api.md`.
* This story is the job lifecycle only: scope selection (`scopes`) and
  the results document shape (`results-document`) are separate
  stories.

## Acceptance criteria

- [ ] A script in `examples/scripts/` runs `search.tree` with
      `codeless ctl --wait` against a headless server and checks the
      final result, not a bare handle (moved here from core 2,
      script-examples: the first shipped job).

- [ ] `search.tree pattern='fn main' path=crates` returns a job handle
      (`{job, state: "running"}`) immediately, before the walk
      finishes.
- [ ] At least one `search.progressed` event with a new match arrives
      before `search.finished`.
- [ ] `job.cancel` on a running `search.tree` job stops it; a
      following `job.status` reports `"cancelled"`.
- [ ] `codeless ctl search.tree pattern='fn main' scope=subtree
      path=crates --wait` (black box, over the socket) returns the
      final result matching the milestone demo.
- [ ] A pattern with no matches in the fixture tree finishes with an
      empty result and `state: "finished"`, not an error.
- [ ] Immediately after `search.tree pattern='fn main' path=crates`
      returns its job handle, `session.info`/`doc.info` reports the
      results document as current, before `search.finished` arrives;
      `nav.back` afterwards returns to the document and position the
      search was started from.

## Execution notes

* **Crates:** codeless-search, codeless-fs (walking), codeless-command
  (jobs)
* **Commands:** `search.tree` (new); events `search.progressed`,
  `search.finished` (new)
* **Depends on:** search/milestone-1
* **Model:** sonnet
