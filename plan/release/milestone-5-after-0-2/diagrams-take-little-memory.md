# A small file of diagrams does not take gigabytes

As a reader of files that others wrote
I want a mermaid diagram to cost what is seen of it
so that a small file cannot end the viewer.

## Refinement

* **Found 2026-12-31** by the review of hostile files before 0.3, and seen twice (release build, 36f76ac): one sequence diagram of 11 kB (50 participants, 900 messages) takes 760 to 925 MB
  in the viewer; four (43 kB) 2.5 GB; eight (86 kB) end it under a limit of 4 GB. Opening the file is enough, in every terminal. The keys wait 1.3 to 1.9 s with one, 2.8 to 3.9 s with four. No released
  version has diagrams. In 0.3 (P138: a crash and a freeze).
* **Cause** (read): `spawn` in `crates/pathlamp-core/src/draw.rs` ends each job with `told(&block, answer)`, all rows as JSON, also the viewer's own jobs, where nobody reads it. The job table keeps the last results
  (`KEPT_NEWER`, `jobs/table.rs`), and the loop copies each for the events (`publish_finished`, `jobs/mod.rs`). And diagrams have no limit in bytes, as formulas and images have (`MOST_PICTURES`, `MOST_IMAGE_BYTES`).
* **Direction:** the viewer's own job tells nothing, as those of formulas do; a command that is handed that job (`jobs.hand_out`) still gets its rows. And a limit on the bytes of the diagrams kept: without it a file of 1 MB may still keep
  some 1.6 GB (an estimate). A diagram past the limit is shown as its source, with the reason, as others that are not drawn.

* **Measured 2027-01-01** (release build, load 16, five runs each; the longest turn of the main loop from opening, `G` and `home`, twice):
  10 ordinary diagrams of ten nodes 2 to 4 ms; 40 of them 3 to 9 ms; the eight of the finding, of 2,710 rows each, 0.29 to 0.39 s.
  The last is **a known exception to the hard rule** that nothing blocks the loop for longer than a frame.
* `pathlamp render` of eight such diagrams: 0.7 s and 262 MB, on `main` 2.4 to 3.0 s and 2.3 GB; of 95 (1 MB): 6 s and
  289 MB, on `main` 34 to 45 s and 11 GB. Four of the eight and 91 of the 95 are left as source, for the limit.

## Acceptance criteria

- [ ] The file with eight such diagrams opens within 300 MB, and one of 1 MB of them within a bound that is noted here.
- [ ] No key waits longer than some frames while ordinary diagrams are drawn. With diagrams near the largest size that is
      accepted, a turn in which drawings arrive may take a few tenths of a second. Drawings beside the screen are not laid out,
      by a test that counts. (Reworded 2027-01-01 by the orchestrator; it said "no key waits longer than some frames".)
- [ ] `doc.draw` answers a script as before, also when the viewer's job for the same diagram runs already.
- [ ] `pathlamp render` of the same files stays within a bound too, or says what it left as source.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-draw
* **Depends on:** nothing
* **Points:** 3. **Model:** opus (security, the main loop); split roles
