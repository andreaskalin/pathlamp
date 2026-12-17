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

- [x] `cargo xtask bench` (release) holds the collect turn under one
      frame, 16 ms, 10 runs in a row on a quiet machine (no mutants or
      stress running); red: today's bench step.
- [x] No behaviour change: the existing implicit-links and document
      tests pass unchanged; the document model's docs say what changed.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-core (maybe pathlamp-model).
  **Split roles** (P100) where a unit test drives a new seam; the
  bench step is the acceptance test. Adjust before dispatch: read the
  model and choose between holding the woven document and sharing
  blocks.
* **Points:** 5. **Model:** opus (implementer).

## Adjusted (2026-12-17)

* **Measured before:** 17.9 ms for the turn (one release run, load
  average 13-27); the split's notes give 14.5-15 ms median.
* **Chosen: (i), the session holds the woven document**, built in the
  detection job. The job already owns a copy of the document (cloned
  when it was started, on the `doc.links` turn); once it has verified
  the links it weaves them into that copy on its own thread, and the
  store keeps it, as an `Arc<Document>`, beside what was found for the
  revision. A new `Session::current_woven()` hands out that `Arc`: the
  view's `reweave` shows it without a copy, and a second ask copies
  nothing. `current_document()` keeps its type (`Cow`, which tests
  use) and its result; when the session holds no woven document (no
  loop, or `doc.links` stored the links in the calling thread) it
  weaves as before. So the copy (3.5 ms) and the weave (3.8 ms) leave
  the turn.
* **Not (ii), blocks shared through `Arc`:** it changes `Document`'s
  public shape (`blocks: Vec<Arc<Block>>`), every parser and every
  reader of blocks, and the serde form needs care; and the weave would
  still walk every block. (i) leaves the document model as it is.
* **docs/architecture.md:** the document model does not change. "Links
  come from providers" gets a paragraph saying where the implicit links
  are woven in: by the detection job, into its copy of the revision,
  which the session keeps and shares with the client.
* **The view's `Source`** (step 2): `show_document!` keeps the view's
  `selection::Source` when the new document has the same text (a new
  helper, `Source::renewed`), so a reweave does not copy the text and
  find its line starts again.

## As built (2026-12-17)

**(1) The view keeps its `Source`.** `selection::Source::renewed`
(`crates/pathlamp-tui/src/selection.rs`) gives back the previous source
when it has the same text, and a new one otherwise; `show_document!`
makes the view's text with it. Two unit tests: the same text keeps
the source (the same `Arc`), another text makes a new one. Comparing the text costs a memcmp, not the 1.6 ms
copy and line scan.

**(2) The detection job weaves, the session shares.** The job's worker
(`Links::plan`, `crates/pathlamp-core/src/links.rs`) weaves the links
it verified into its own copy of the revision, when it found any, and
the completion hook stores that `Arc<Document>` in the revision's entry
beside the links; `Links::store` (links found in the calling thread)
stores none. `Session::current_woven()` (`session.rs`) gives that
`Arc` for the current document and revision, when the option
`nav.implicit_links` is on and the document is markdown, else `None`;
`current_document()` is as before (same type and result; it still
weaves a copy when asked). `reweave` (`crates/pathlamp-tui/src/view.rs`)
shows the woven `Arc` itself (`show_document!(shared ...)`, a new arm
of the macro), and falls back to `current_document` as before. Six
tests in `crates/pathlamp-core/tests/woven_document.rs` cover it: the
shared document equals `current_document()` and a second ask is the
same `Arc`; none before the job is collected, without a loop, with no
links found, with the option turned off, after a reload. The document
model is unchanged; `docs/architecture.md` ("Links come from
providers") has a paragraph on where the implicit links are woven in.

**Timings** of the bench test (`view.weave`, 50 000 lines), release,
`nice -n 15 taskset`, cargo mutants running on the machine:

| | runs | load average | min | median | max |
|---|---|---|---|---|---|
| Before (main) | 1 | 13-27 | | 17.9 ms | |
| After (1) | 5 | 21-23 | 12 ms | 13 ms | 23 ms |
| After (1) and (2) | 10 | 17-23 | 5 ms | 5 ms | 9 ms |

What is left in the turn is mostly `keep` laying out the changed
500-line block (about 3.9 ms, needed). The quiet-machine run of the
acceptance criterion is the orchestrator's.
* Orchestrator, 2026-12-17: `xtask red`: 1c911eb4 and 5894a38b red;
  `ci --affected` passed. Merged; ticked after the quiet-machine bench
  (10 runs of `view.weave` under 16 ms). Noted, not a story: the job's
  own copy of the document is still cloned on the turn that starts it
  (`start_detection`, about 3.5 ms in release, within a frame).

## Verified (2026-12-17)

After the mutants runs ended: 10 release runs of the `view.weave` step (`PATHLAMP_BENCH_WEAVE_MS=16`), each 5 ms. Ticked.
