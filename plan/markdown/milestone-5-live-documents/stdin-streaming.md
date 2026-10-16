# A pipe that is still being written

As a reader
I want `slow-command | codeless -` to show the first screen as soon
as it arrives and to grow as more arrives
so that I do not stare at nothing until the producer has finished.

Split from stdin-input on 2026-10-15, when markdown 5 was adjusted
against the code: its last criterion ("the first screen before the
entire stream has been read") is a document that changes by
revisions, which is reload's and re-anchor's machinery, not the `-`
plumbing.

## Refinement

* Today `doc.open path=-` reads standard input to EOF
  (`commands/doc.rs::load`, `read_to_end`) before anything is shown;
  the viewer opens the document before it enters the terminal, so a
  producer that never closes (`tail -f`) shows nothing and `q` has
  nothing to quit.
* *The reader thread.* `doc.open path=-` in a session that has a
  poster (reload's `Session::set_change_poster`; a served session or
  the viewer, never `codeless run`) reads what is available now, up to
  a first chunk of 64 KiB or until a read returns short, and opens
  that. A thread of its own reads the rest in chunks into a buffer the
  session shares with it (`Arc<Mutex<Vec<u8>>>`, as the highlighting
  job hands over its tokens), and, with the debounce window reload
  uses (100 ms), posts `doc.reload path=-` through the poster. No new
  command: the handler of `doc.reload` for `-`, in a session that owns
  a stdin reader, takes the bytes that have arrived, rebuilds the
  `TextStore` from the whole buffer (a chunk cut inside a multi-byte
  character keeps its incomplete tail for the next chunk, so no
  U+FFFD appears for it), parses again, gives the document the next
  revision, re-anchors as any reload does, and publishes
  `doc.reloaded`. So `doc.reload path=-` is `1003 doc.not_a_file`
  only when no stream is open; with one it means "take what has
  arrived", and the command's description says so. A session without
  a poster reads to EOF as today.
* *Under `codeless run`* nothing changes: `doc.parse path=-` and
  `doc.open path=-` read to EOF.
* *The place.* The reader stays where they are, as any reload keeps
  the place (re-anchor): a reader at the top stays at the top while
  the document grows. Following the end as `less +F` does is a
  separate behaviour and not in this story (decided, P58: no
  follow mode; the question was whether a reader whose cursor is on the last line should
  follow it; recommended default: no, not until asked for, with a
  backlog entry "Follow mode").
* *The end.* EOF ends the thread; the document is complete and
  `doc.info` reports its last revision. `q` works at any time: the
  reader thread is blocked in `read`, not the loop; the process exits
  with the thread still blocked, as the input thread already does.
* *Kind detection* happens on the first chunk and is not revisited: a
  stream that starts like prose and turns out to be markdown stays
  `text`. Stated limit.

## Acceptance criteria

- [x] In a served session, `doc.open path=-` with a producer that has
      written one line and not closed returns within the debounce
      window with a document of that line, and `view.render` shows it
      before the producer closes (the test's producer is a pipe the
      test writes to, never a sleeping command).
- [x] Writing more lines produces `doc.reloaded` events with
      increasing revisions, and `doc.blocks` grows; three writes
      within the window produce one event.
- [x] A chunk cut inside a multi-byte character gives no U+FFFD when
      the rest of the character arrives in the next chunk.
- [x] A reader scrolled to a line in the middle stays on that line's
      text while lines arrive after it (and before it: a producer that
      rewrites nothing cannot insert above, so the test only checks
      appends); `nav.history` is unchanged.
- [x] Closing the producer ends the stream and `doc.info` reports the
      last revision; `session.close` returns while a producer is still
      open (the reader thread does not hold the loop).
- [x] Under `codeless run`, `doc.parse path=-` still reads to EOF and
      returns the whole document.

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`: `load` for `-` with a
  poster, the stdin reader thread beside `watch.rs`; `commands/open.rs`:
  `Open::reload` reused), codeless-text (if the lossy decoder needs a
  "keep the incomplete tail" entry point), docs.
* **Commands:** none new; `doc.reload path=-` takes what has arrived
  when a stream is open (documented).
* **Depends on:** reload, re-anchor, stdin-input.
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** yes: a thread feeds the main loop through the
  poster, and the `-` handling of `doc.reload` changes.
* **Kept in the milestone** (P58). It was droppable: if the milestone had to stay lean, this story goes to
  the backlog ("A pipe still being written") without touching the
  others; `-` then reads to EOF as today, which every finite pipe is
  fine with.

## As built

* `codeless-text`: `complete_prefix_len(bytes)` (pure) says how much
  of a chunk can be decoded now; only an incomplete character at the
  very end is held back, bytes that can never complete are not.
* `codeless-core/src/stream.rs`: the `Stream` slot (registered with the
  `doc.*` state) holds the change poster (now an `Arc<dyn Fn + Send +
  Sync>`, shared with `Watch`) and the open stream. The reader thread
  does all the reading, the first chunk included, into an
  `Arc<Mutex<Vec<u8>>>`. `doc.open path=-` with a poster starts it and
  waits on a `Condvar` for at most `DEBOUNCE` (100 ms) for the first
  read to return (up to 64 KiB, a short read, or EOF), then opens what
  has arrived, possibly an empty document. That bounded wait is the
  one exception at open, once per stream, stated in the `doc.open`
  description; the loop never blocks on the producer. On an arrival
  with no post due the thread arms a timer thread that, after 100 ms,
  clears the flag and posts `-`; arrivals inside the window ride on
  that one post. EOF sets `ended` and arms a last post. Nothing joins
  either thread.
* `doc.reload path=-` takes the whole buffer up to its complete prefix
  (all of it after EOF), parses it as the kind found on the first
  chunk (not looked for again), and goes through the same replace and
  re-anchor path as a file reload, publishing `doc.reloaded`. With
  nothing new it returns the info and publishes nothing. With no
  stream open it is `1003 doc.not_a_file`. The kind is found on the
  first non-empty text, which is the first chunk, or, when that was
  empty, the first reload that brings text; then it is fixed. Opening `-` again while the
  stream is open shows what the stream shows now.
* Limits: a producer that writes nothing for the first 100 ms gives
  an empty document at first (a `text` document until text arrives,
  then the kind is found once); a stream that starts like prose and
  turns out to be markdown stays `text`.
* Verified by the orchestrator (2026-10-16), rebased on
  live-search-across-reload: red check 5 of 5 with it, `cargo xtask
  ci` passed. Mutants: 52 tested, 39 caught, 12 unviable, 1 missed and
  equivalent (`<` to `<=` in `complete_prefix_len`: an invalid tail as
  long as its lead byte asks for would be a valid character; checked
  by brute force over all inputs to 6 bytes of 16 chosen bytes). The
  test's `ctl` now reads the answer while it waits (an answer over the
  pipe's 64 KiB blocked it). Stress: 7 of 10, every failure a watcher
  test (`codeless/tests/reload.rs`, `codeless-core/tests/
  reload_watch.rs`) timing out while the machine's inotify watches
  were exhausted (524 229 of 524 288, two codegraph servers of another
  project); the same tests failed on a branch without this story at
  the same time and passed on this one.
