# A script that opens a large file is answered when it is parsed

As a script that opens a large file in a running viewer
I want the answer when the document is ready
so that what I ask next is about the parsed document, as today.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop**, whose design says how: the connection's thread waits, as for `job.wait` (`crates/pathlamp-rpc/src/wait.rs`; P19, P20).
* **Adjusted 2026-12-29 (orchestrator), against `rel5-large-file`:**
  * **Where:** `serve` in `crates/pathlamp-rpc/src/lib.rs`, on the connection's thread; the loop and the core's commands stay as they are. A single request `doc.open`, or `nav.goto`, is delivered as today. When its answer says that a job reads the file (`doc.open`: `complete` false and `job`; `nav.goto`: asked with `doc.info` of the location's path), the thread waits for that job as `job.wait` does, without a time limit, and answers then. This holds for a file opened before that is still read, too.
  * **The answer** of `doc.open` is made anew from `doc.info` once the job has ended (without `unwatched`, which `doc.open` does not have); that of `nav.goto` is the location as it was, for its place is the same.
  * **Order:** the next request on the same connection waits, as after `job.wait`; so do the lines of `ctl --batch`. A notification (no `id`) waits too, unanswered, so that what follows it finds the document parsed. Other connections and the keys go on.
  * **An array of requests** is carried out in one turn of the loop, as today: a large file is answered there at once, with `complete` false and `job`, as `job.wait` is not waited for in one either. Documented.
  * **The script goes away:** the viewer keeps the file and the job goes on.
  * **The job fails:** the document's info as it is, kind `text`, with `parse_failed` true (new: `doc.info` says it of such a file too). **Cancelled by `job.cancel`:** the info as it is, without `parse_failed`. **Reloaded meanwhile** (parsed at once): the info of the new document. **Closed meanwhile:** 1005 `job.cancelled`, the job's error.
  * **`doc.reload`** parses at once until large-file-read-again, so nothing is waited for.
  * **The viewer stops:** not answered, as `job.wait`. `ctl` has no time limit, and gets none.
  * A script that asks about a file which the reader has opened, and which is still read, gets the text's answer with `complete` false, as any client does; the scripting guide says how to wait (`doc.info`, then `job.wait`).

## Acceptance criteria

- [ ] `ctl doc.open`, `doc.reload` and `nav.goto path=` of a file over the size answer with the parsed document's info, and `doc.blocks` after it has its blocks; meanwhile the viewer answers a key and another connection.
- [ ] Nothing changes for a file under the size, nor for `run` and `run --batch`.

## Execution notes

* **Crates:** pathlamp-rpc, pathlamp. **Split roles** (P129: the main loop). In one merge with large-file-parsed-beside-the-loop, so that no state of `main` answers scripts too early.
* **Points:** 3. **Model:** opus (the socket).

## Reviewed 2026-12-29, not finished

A fresh opus review of 598525dc (this story, and the mends R1 to R5 of
large-file-parsed-beside-the-loop), ended early because the machine was shut
down. No fault in either; full `ci` green at 01c1ceaf (14,505 passed); all
reds proven. **Before the merge:**

- [ ] **Ten large files opened at once** from ten connections ended a debug `serve` under a
  4 GB limit of address space ("memory allocation failed"): `Jobs::start` has a thread per job
  without a bound, so ten parses are in memory together. Run the same on `main`, measure the
  peak without the limit; if it is real, let few `doc.read` run at once and the others wait.
- [ ] The walk over the mends (`zz_walk_mender.rs`, `KIND=rs,csv,md,jsonp HEAVY=1 FROM=90000
  SEEDS=60 STEPS=12 SECS=80`): no result yet from the reviewer.
- [ ] The viewer's or server's end while scripts wait, and the CPU time of the waiting threads
  (last two parts of `sock.py`; never run).
- [ ] A button pressed before the exchange whose first motion comes after it (or Esc in the middle
  of a drag): the range begins at what the cell shows now. Small; mend if it is simple.

Decided: a selection kept over the exchange stays the same text after a resize or another
wrapping (less has no such case; the text is what the reader chose). Not measured: one more
`doc.info` for each `nav.goto` on a socket.
