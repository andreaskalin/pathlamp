# A large file is parsed beside the main loop

As a reader who opens a large file by mistake
I want the viewer to answer while the file is read
so that I can go back at once.

## Refinement

* **Found 2026-12-26** by the design study of large-tables-open; older. `doc.open` reads and parses on the
  main loop: 0.67 s for a CSV file of 5 MB, 1.25 s for a markdown table of that size, release build. After
  that story it is the longest stop left, for every kind of document: a hard rule ("No command blocks the
  main loop for longer than a frame").
* `less` and vim show the first screen at once, and `less` reads on when it is asked for more. Formatting a
  large JSON file is a job already: the text is shown first and exchanged when it is ready.
* **To settle when it is adjusted:** whether the text is shown first here too, as source, and exchanged; what
  `doc.open` returns to a script (the contract gives the document; perhaps a job above some size, or the
  answer waits while the loop goes on); a reload, which parses again.
* **Proposed 2026-12-28, waits for Andreas** (a contract): in the viewer the text is shown first and exchanged when it is parsed, as a large JSON file is; for a script `doc.open` answers when the document is ready, as now, while the loop goes on;
  a reload keeps the old document on the screen until the new one is parsed.

## Acceptance criteria

- [ ] While a file of 10 MB is opened or read again, a key is answered within a frame or some frames, by a
      budget test with a number set at the adjustment.
- [ ] A script that opens a file and asks for its blocks gets what it gets now.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). A contract change: the orchestrator
  settles it first. After large-tables-open.
* **Points:** 5. **Model:** opus.
