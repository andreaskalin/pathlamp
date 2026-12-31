# Following a large file that is written often does not fill the memory

As a reader who follows an agent
I want the colours of a text that is gone to be given up at once
so that many quick writes do not end the viewer.

## Refinement

* **Found 2026-12-31** by the review of follow-moves-to-the-second-write, and measured (release builds, 200 ms between the writes). Rust source of 468 kB, followed: after 50 appends `main` has reached
  925 MB (0.2.2: 530 MB), and 200 appends end it under a limit of 4 GB. With 2 s between them it is 306 MB. Files up to some 280 kB level off at 100 to 400 MB, about as in 0.2.2. In 0.3 (P138): following an
  agent is ordinary use, and it is worse than in 0.2.2. It is no leak: the memory in use falls when the jobs end.
* **Cause:** each reload cancels the highlighting job and starts another. A cancelled job looks at its flag only between chunks (`highlight_chunks`, `crates/pathlamp-core/src/highlight.rs`), and for a view far down
  its first chunk goes over every line above it in one call (`highlight_lines`, `crates/pathlamp-highlight/src/lazy.rs`). So the jobs pile up, each with its document. Following an append has the view at the end.
* **Direction:** go over the lines above a piece at a time, an interval of the checkpoints each, and ask between them whether to go on. The same lines are highlighted in the same order. Tried: with one more
  change, 925 MB became 291.
* Not here, but under "Bugs to triage": the caches of each highlighting thread, and the copies of the outline in `sym.upgraded`.

## Acceptance criteria

- [x] A cancelled job ends within one interval of lines, wherever the view is, by a test that counts the lines gone over and not the time.
- [x] A source file of more than 256 kB, the view at its end, reloaded 20 times with a change without waiting for the jobs: the bytes in use at the most are a few copies of the document.
- [x] A screen far down has the same colours and symbols whether or not jobs before it were cancelled, by a property test with cancellations at random places.

## Execution notes

* **Crates:** pathlamp-highlight, pathlamp-core.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 2. **One implementer**, test-first (P129). **Model:** sonnet.

## As built (2026-12-31)

* `Checkpointed::approach` goes over one interval of the lines above a chunk; the job asks before each, and before each chunk, whether to go on. One loop (`go_over`) serves it and `highlight_lines`.
* `red` proven for 0d2fff639 and 494dc3429.
* **Measured:** 468 kB of Rust, followed: 291 MB at the most after 50 appends and after 200 (`main` ended at 200). With tree-sitter, whose parse cannot be stopped, 285 MB and level.
* **Verified:** a fresh review ("join it"): 20,600 random orders of calls gave the colours and states of the old code; of 168 jobs, 143 cancelled, each was told as ended once, and the last always coloured every line.
* **Known limits:** a piece is up to 500 lines, however long they are; with lines just under the 20,000 bytes of a guarded line, jobs still pile up, as before (see "Bugs to triage"). The property test on equal colours compares two passes that both use the checkpoints; that a state is right is held by the tests of `lazy.rs`.
