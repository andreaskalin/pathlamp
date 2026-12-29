# A script that opens a large file is answered when it is parsed

As a script that opens a large file in a running viewer
I want the answer when the document is ready
so that what I ask next is about the parsed document, as today.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop**, whose design says how: the connection's thread waits, as for `job.wait` (`crates/pathlamp-rpc/src/wait.rs`; P19, P20).
* To settle at the adjustment: a batch of requests on one connection (they are answered in order, so the next waits too); what a script gets that opens a file and goes away; the time limit of `ctl`; a failed parse (the plain document, with `complete: false`, or an error).

## Acceptance criteria

- [ ] `ctl doc.open`, `doc.reload` and `nav.goto path=` of a file over the size answer with the parsed document's info, and `doc.blocks` after it has its blocks; meanwhile the viewer answers a key and another connection.
- [ ] Nothing changes for a file under the size, nor for `run` and `run --batch`.

## Execution notes

* **Crates:** pathlamp-rpc, pathlamp. **Split roles** (P129: the main loop). In one merge with large-file-parsed-beside-the-loop, so that no state of `main` answers scripts too early.
* **Points:** 3. **Model:** opus (the socket).
