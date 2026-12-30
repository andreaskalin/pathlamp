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

- [x] `ctl doc.open`, `doc.reload` and `nav.goto path=` of a file over the size answer with the parsed document's info, and `doc.blocks` after it has its blocks; meanwhile the viewer answers a key and another connection.
- [x] Nothing changes for a file under the size, nor for `run` and `run --batch`.

## Execution notes

* **Crates:** pathlamp-rpc, pathlamp. **Split roles** (P129: the main loop). In one merge with large-file-parsed-beside-the-loop, so that no state of `main` answers scripts too early.
* **Points:** 3. **Model:** opus (the socket).

## Reviewed 2026-12-29 and 2026-12-30

An opus review of 598525dc (this story, and the mends R1 to R5 of
large-file-parsed-beside-the-loop) found no fault, and left four points:

- [x] **Ten large files opened at once** ended a debug `serve` under 4 GB of address space. No runaway: ten
  markdown files of 4.2 MB take 4.5 GB at the peak in a release build, and 3.3 GB on the old `main`, whose address space
  (4.7 GB) was over that limit too. But a parse goes on when its job is cancelled, so files opened and closed one after
  another were all in memory together. Now four are parsed at a time (`AT_ONCE` in `crates/pathlamp-core/src/reading.rs`):
  24 files opened and closed take 1.5 GB at the peak and not 2.0. For files that stay open it changes nothing.
- [x] **The walk over the mends:** 240 walks (Rust, CSV, markdown, JSON; 60 each) beside a twin; every run passed.
- [x] **The end while scripts wait:** a viewer with 30 waiting connections ended 0.3 s after `q`, a `serve` 1.7 to 2.8 s after
  SIGTERM; the connections are closed, those whose file was ready are answered. The 30 waiting threads took no measurable CPU.
- [x] **A drag over the exchange:** after Esc in the middle of a drag the range still begins at the character pressed
  (mended). A button pressed before the exchange whose first motion comes after it begins at what the cell shows then:
  accepted, for the viewer is told of a press by the first motion only, and more needs a new event of the runtime.

A second opus review, of these two mends, found nothing that blocks. **Accepted from it:** a file waits
for its turn behind parses of closed files (four very large ones closed just before; the viewer answers meanwhile);
after Esc and a jump by key with the button still held, the range begins at the character pressed, as it does with a selection.

Decided: a selection kept over the exchange stays the same text after a resize or another
wrapping (less has no such case; the text is what the reader chose). Not measured: one more
`doc.info` for each `nav.goto` on a socket.

**Verified 2026-12-30:** all red commits proven; full `ci` green at dac0df71 (14,509 passed); merged as 81f87822, together with large-file-parsed-beside-the-loop.
