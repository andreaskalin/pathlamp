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
* **Design 2026-12-28 (orchestrator).** Both halves exist already for something else:
  * A stream (`-`, a pipe) is a document that is opened before it is whole and exchanged by `replace` (`crates/pathlamp-core/src/commands/doc.rs`), one revision higher each time; place, selection, marks, history and search go over as at a reload, and `complete` in its info is false until it has ended. A large file is
    treated so: `doc.open` in a session with a loop reads the bytes, opens them as a document of plain text with `complete: false` and the id of a job, `doc.read`; when the job is collected, `replace` gives the parsed document, revision 2, with `doc.reloaded`.
  * `job.wait` waits on the connection's thread (`crates/pathlamp-rpc/src/wait.rs`; P19, P20). A script's `doc.open`, `doc.reload` and `nav.goto path=` are answered there: when the result has `complete: false` and a job, the thread waits for the job and then asks for the info again. So the loop goes on and the script sees no change.
  * A session without a loop (`run`) parses at once, as today. A session with a loop that is asked by a command within it (a key, a user command) gets the first result.
* **Split 2026-12-28:** this story is the opening in the core and the viewer. Beside it: formatting-word-on-the-status-line (first, by itself), large-file-answers-a-script and large-file-read-again.

* **Adjusted 2026-12-29 (orchestrator), all of it settled:**
  * **Which commands:** `doc.open` and `nav.goto` with a path, and what the viewer opens by them (the command line, the file finder, the directory pane). What follows a link, goes to a mark or a symbol, or steps back to a closed document parses at once as today, for it may need a heading (`load_noted`, and `load_typed` at the link commands in `crates/pathlamp-core/src/commands/nav.rs`). A story of its own when this one stands.
  * **Which sessions:** those that stream standard input (`is_streaming`: a change poster is set). All others parse at once.
  * **Which files:** over 256 KiB (`INLINE_BYTES` of `crates/pathlamp-core/src/format.rs` is the same size for the same reason), whose kind is not plain text by its name and first bytes; plain text needs no parser. Standard input and pipes are not part of this.
  * **The first document** has the text, the path and the tab width, kind `text`, revision 1. `doc.info`, `doc.open` and `doc.list` say `complete: false` and `job`, the id of the job `doc.read`; both are gone when it is parsed (`complete` stays as it is for standard input). `nav.goto` returns the location as today.
  * **The exchange** happens where the outcome of a job is taken in (`settle` in `crates/pathlamp-core/src/session.rs`), through `replace`: revision 2, `doc.reloaded` without `line`. The viewer says no "reloaded" for it, and following does not move.
  * **What waits for revision 2:** highlighting, formatting (`reading…` first, then `formatting…`), the outline, the search for links that are not written as such, and the drawings: a job for revision 1 would be thrown away. The marks of git need not wait. A command that asks meanwhile (`doc.outline`, `sym.outline`) is answered for the text there is, with `complete: false` where its answer has that field.
  * **Again while it runs:** `doc.open` of the same path answers with the same job. `doc.reload`, and a change on the disk, cancel the job and parse at once as today, until large-file-read-again.
  * **A failure:** the job ends without a document. `complete: false` is gone and the kind stays `text`; the message line has the job's error. Not tried again before the next reload or opening after a close.
  * **A cancel** (`job.cancel`) is as a failure, without a message.
  * **Tests** hold the job by a hook, `Session::hold_reading`, as `hold_formatting` does; no test depends on the machine's speed but the one budget test: with the job held, `doc.open` of 10 MB of CSV returns within 6 times what reading the file and making a `TextStore` of it takes.
* **Tests written 2026-12-29** (branch `rel5-large-file`, 881dfbf5 to 79245948: 88 red, 12 guards; a rough implementation, not kept, met them all). **Settled with them (orchestrator):**
  * A selection stays at its offsets over the exchange, for the text is the same; over any other new revision it ends as today.
  * An accepted search keeps stepping; `search.matches` is empty after the exchange as after a reload today.
  * `view.format` and `=` while the file is read: the choice is kept for the document that comes, as P122 keeps it, and the answer has `formatted` false, `reason` `pending` and `job`, the job that reads. Without a test yet: the implementer writes it first.
  * After a failure or a cancel, `doc.open` without a close keeps the text; `doc.reload` parses at once.
  * The turn that takes the parsed document in is on the loop: with 24 MiB of JSON it took 1.7 s in a debug build of the rough code. It is measured by its parts for 10 MB in a release build; what need not be done there (the comparison of a text with itself, the end of the old document) is not done or goes to the worker. Aim: some frames.
  * Tests of others that open a large file and mean the parsed one wait for the job `doc.read` first (30 unit tests in `window_tests` and 13 programs of pathlamp-tui); nothing they assert is weakened.
* **To measure at the adjustment:** the plan of a JSON Lines file is made on the main loop at any size (`crates/pathlamp-core/src/format.rs`; some 30 ms for each MiB in a debug build). If that is over a frame for 10 MB in a release build, it goes to the same job.

* **Reviewed 2026-12-29** (c73c2c3c, opus; 2,590 random walks beside a twin that parsed at once, 150 returns, orders of events on a socket and the disk, times): no crash, hang or lost place. **To mend before the merge:**
  * **R1.** Follow mode goes to line 1, and `user.changed` says `line: 1`, when the file changes while it is read or within a second after the exchange: `replace` notes the exchange as a reload (`changes.note_reload`). An exchange is no change and is not noted.
  * **R2.** A selection by the mouse or `sel.set` changes at the exchange when the cursor's line begins with something that the parsed document does not draw: `DocView::free` takes the cursor's new place for a motion (`parked`).
  * **R3.** The finder of headings (`g t`) opened while the file is read stays empty after the exchange; it asks again then, as on `sym.upgraded`, and for source files too the nearest is selected when they come.
  * **R4.** With the focus in the directory pane the exchange waits for the focus, but the word goes at once, and `=` says that there is one view only. The document area takes the parsed document whether it has the focus or not; if that proves large, the word stays for as long as the text is shown.
  * **R5.** The column of change marks goes and comes back at the exchange, and the text moves by two columns: the marks of revision 1 hold for revision 2, whose text is the same.
* **Accepted:** `job.cancel` on `doc.read` of a JSON file with `format.auto = always` starts the formatting of the text; `=` while the file is read flips what the reader sees, the text.
* **The turn of the exchange** is some frames at the top of a file of 10 MB, and for a table and JSON anywhere (up to 125 ms), but 0.6 to 2.2 s in markdown for a reader who has scrolled to the middle or further: the heights above are measured, as a jump there does today. In all no slower than before; its own story: exchange-in-scrolled-markdown.

## Acceptance criteria

- [x] While a file of 10 MB is opened, in a viewer, a key is answered within some frames, by a budget test with a number set at the adjustment; the first screen shows its text.
- [x] When it is parsed the view has the parsed document at the same place in the text, with the selection, the marks, the history and a search in progress as after a reload; random steps in between end as with a document parsed at once (a property test).
- [x] While it lasts the status line says `reading…`; the word goes away with the exchange, without a key, and never costs a message or the pending keys a column (80 columns, and a narrow window).
- [x] When the parsing fails the reader keeps the plain text, the word is gone and the message line says that it failed; it is not tried again before the next open or reload.
- [x] Closed or left while it is parsed: the job of a closed document is cancelled; one of a document that is not current any more is finished and taken over.
- [x] `run`, and a file under the size, are as today.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P129: the main loop). The contract is settled above and changed by the orchestrator.
* **Points:** 5. **Model:** opus, both (cross-cutting: core, viewer, jobs).

**Verified 2026-12-30:** R1 to R5 mended and walked over (240 random walks beside a twin, every run passed); full `ci` green at dac0df71 (14,509 passed); merged as 81f87822. The last open points of the reviews are in large-file-answers-a-script. Left for exchange-in-scrolled-markdown: the stop at the exchange for a reader far down in a large markdown file.
