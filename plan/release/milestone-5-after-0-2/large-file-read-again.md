# A large file that changes is parsed beside the main loop

As a reader of a large file that an agent goes on writing
I want the viewer to answer while the new text is parsed
so that following it does not make every key wait.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop** (P128): at a reload the old document stays on the screen until the new one is parsed, with `reading…` on the status line.
* **Settled:** a change that comes while a job parses is remembered and gives one job more, for the last text, as links-after-a-reload-while-looked-for has it. When the parsing fails the old document stays and the message line says so.
* **Adjusted 2026-12-30 (orchestrator), against 81f87822:**
  * **Which reloads:** `doc.reload`, whoever asks (the watcher, a key, the change feed, a script, the editor's end), in a session that streams, when the
    text read is over 256 KiB and needs a parser: the rule of `doc.open`. The bytes are read on the loop. All others are as today, and one of them that comes while a job reads the file cancels that job.
  * **The answer** is the info of the document that is open, unchanged, with `complete` false and `job`. Until the exchange the old document is the
    document in every way: its blocks, outline, highlighting, formatting, links and drawings go on. What asks whether the text of a file is still a stand-in
    (`reading` in `crates/pathlamp-core/src/reading.rs`) must not say so of it; the status line's word and `doc.info` say that a job runs.
  * **The exchange** is `reload`, not `exchange`: one revision higher, places found again from where the reader is then, `doc.reloaded` with `stage` and
    `line`, and noted for the change feed. The viewer says "reloaded" then, by the rule it has: nothing for the watcher's reload when no line differs.
  * **A reload while a job reads the file** (the first opening too) starts none: it is remembered, once, and answers with the job that runs. When that job ends, in any way but a
    close, what it made is taken in, and in the same turn the file is read again and the last text goes to a new job. So a file that is written all the time is
    still shown newer and newer. `job.cancel` drops the remembered one as well.
  * **The change feed** (`changes.rs`): while a job reads the file a change to it waits, also longer than `HOLD`, and `user.changed` comes after the exchange with its
    line. So following jumps when the new text is there, not before. After a failure or a cancel the change is published without a wait, as after a failed reload today.
  * **A failure:** the old document stays, `complete` and `job` are gone, the message line has the job's error. Not tried again before the next change or reload. **A cancel:** the same without the message.
  * **On a socket** `doc.reload` is waited for as `doc.open` is (`opening.rs`), until no job reads the file, and answers what it answers today, `stage` and `line` too: the result of the job
    `doc.read` of a reload is that answer. In an array of requests it answers at once, with `job`. The orchestrator changes `docs/command-signatures.md` and the scripting guide with the story.
  * **Tests** hold the job with `Session::hold_reading`. `large_file_guards.rs` and others that say a reload parses at once are changed by the test writer, each named in the report.
  * **Points 5, was 3:** the change feed and the socket's answer were not counted.
* **Tests written 2026-12-30** (3a037a10 to f0636a8a: 77 new and 7 changed fail without the story; a throwaway implementation met them). **Settled with them (orchestrator):**
  * **`doc.reload` on a socket whose job ends without a document** is an error: the job's own after a failure, 1005 `job.cancelled` after a cancel or a close. The old document's info would look like a reload that worked.
  * **`doc.open` and `nav.goto` on a socket wait only for a first opening**, whose document is a stand-in of kind `text`. While a file is read *again* they answer at once: the old document is whole.
  * **"Once for a change":** two changes give two `user.changed`, the last with the last line; the first may have either.
  * **A reader's or a script's reload that joins the watcher's job** is told as one that was asked for: "reloaded", also when no line differs.
  * **A file that is removed** is told at once, as today, unless an earlier change to it still waits: then after that.
  * **The turn of the exchange** is measured by its parts for 10 MB in a release build. Comparing the two texts, making the headings and what else needs only the two texts belongs on the worker, checked against the document that is open at the exchange. What is left and larger than some frames is reported, not hidden.

## Acceptance criteria

- [x] While a file of 10 MB is read again a key is answered within some frames (the budget of the first story), and the old document is shown until the new one is there.
- [x] Ten changes in a row while a job runs give one job more, and the last text is shown.
- [x] The place, the selection, the marks and following end as after a reload today; random steps in between end as with a reload at once (a property test).
- [x] `user.changed` comes once for a change, after `doc.reloaded` and with its line, also when the parsing takes longer than a second.
- [x] A failure and a cancel leave the old document, and the next change is read.
- [x] `ctl doc.reload` answers with the new revision, `stage` and `line`, and `doc.blocks` after it has the new blocks.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P129: the main loop). After large-file-parsed-beside-the-loop.
* **Points:** 5. **Model:** opus (cross-cutting: core, viewer, jobs).

**Verified 2026-12-30:** all twelve red commits proven; full `ci` green at 172547a1 (14,629 passed); merged as 9a98e753. A review before the merge found four faults and the orchestrator a fifth, mended with a red commit each: a change told before the
text that has it; a script's `doc.reload` that seemed to work when the second job failed, or when the file was gone; a cancelled opening started again by the feed; a script that waited without end for a file written all the time (it waits for one further job at most).
Random walks after the mends: change feed on a large file 556, on small files 886 (last marks and history as before the story), viewer beside a twin that reloads at once 115 and, with the feed and following, 118: none bad. Release build, 11.6 MB of markdown: a key takes 2 to 56 ms while the
file is read again, a socket request at most 0.43 s (the turn of the exchange), ten changes in half a second give two revisions. Known: the exchange takes 1.4 to 1.7 s for a reader in the middle of 10 MB (exchange-in-scrolled-markdown).
