# The turn that weaves found links in stays within a frame

As a reader of a large markdown file
I want the moment its links are found to cost no visible pause
so that scrolling stays smooth while the links appear.

## Refinement

* **Split 2026-12-17** from weave-links-within-a-frame (its as-built
  notes have the timings). After that story the collect turn on the
  50 000-line document takes 14.5-15 ms median in release (13-40 ms
  under load), against one frame, 16 ms (CLAUDE.md: no command blocks
  the main loop longer than a frame). `cargo xtask bench`'s step
  `view.weave: ` (`PATHLAMP_BENCH_WEAVE_MS=16`) fails about half the
  runs.
* **What is left in the turn (release):** `Session::current_document`
  copies the whole 3.5 MiB document and weaves the links in, about
  7.5 ms (the copy 3.5, the weave 3.8); `keep` lays out the changed
  500-line block once, about 3.9 ms (needed); `selection::Source::new`
  copies the text and finds its line starts again, about 1.6 ms,
  though a reweave shows the same text.
* **Fix:** (1) the view keeps its `Source` across a reweave of the same
  text (pathlamp-tui only); (2) the links are woven without copying the
  document: the session holds the woven document, or the blocks are
  shared (`Arc`) so a weave copies only the blocks it changes. (2)
  touches pathlamp-core and the document model, a contract: allowed
  before 1.0, decided by the orchestrator 2026-12-17, reported to
  Andreas; `docs/architecture.md` (the document model) is updated with
  it.

## Acceptance criteria

- [ ] `cargo xtask bench` (release) holds the collect turn under one
      frame, 16 ms, 10 runs in a row on a quiet machine (no mutants or
      stress running); red: today's bench step.
- [ ] No behaviour change: the existing implicit-links and document
      tests pass unchanged; the document model's docs say what changed.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core (maybe pathlamp-model).
  **Split roles** (P100) where a unit test drives a new seam; the
  bench step is the acceptance test. Adjust before dispatch: read the
  model and choose between holding the woven document and sharing
  blocks.
* **Points:** 5. **Model:** opus (implementer).
