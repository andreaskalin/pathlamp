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
* **Decided 2026-12-28** (P128 in `docs/decisions.md`; Andreas, through the orchestrating session): the viewer shows the text first and exchanges it when it is parsed, as a large JSON file is; for a script `doc.open` answers when the document is
  ready, as now, while the loop goes on; a reload keeps the old document on the screen until the new one is parsed; and the status line says so.
* **Settled with it (orchestrator):**
  * The word is `reading…` (with the ellipsis of the glyph set), at the place of `indexing…` in `crates/pathlamp-tui/src/status.rs`: it goes first when there is no room and never costs a message. A document of data whose plan is being made says `formatting…` there; it says nothing today.
  * It goes away when the document is exchanged, closed or left for another. When the parsing fails (the job ends without a document), the text stays as plain text, or the old document at a reload; the word goes, and the message line tells it as for any failed job.
    The same text is not tried again before the next reload or open.
  * The file is read on the loop as today; only the parsing goes to a job, for a file over a size at which it takes some frames (a constant, some 256 kB; measure).
* **To design first (the orchestrator, before the test writer):** how the answer to `ctl doc.open` waits without the loop (as `job.wait` does?); what commands about the document say in between (`complete: false`, as `doc.links`); what moves over at the exchange: place, selection, marks,
  search, history; `run`, which has no loop, parses as today. It may be more than 5 points: split it then.

## Acceptance criteria

- [ ] While a file of 10 MB is opened or read again, a key is answered within a frame or some frames, by a
      budget test with a number set at the adjustment.
- [ ] A script that opens a file and asks for its blocks gets what it gets now.
- [ ] While a large file is parsed, opened or read again, the status line says `reading…`; the word goes away when the document is exchanged, without a key; a message and the pending keys are never cut for it (tested at 80 columns and in a narrow window).
- [ ] When the parsing fails the reader keeps the plain text (at a reload the old document), the word is gone and the message line says that it failed.
- [ ] A large JSON or XML file says `formatting…` until its rows are there.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). A contract change: the orchestrator
  settles it first. After large-tables-open.
* **Points:** 5. **Model:** opus.
