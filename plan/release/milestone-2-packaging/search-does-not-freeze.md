# A search does not hold the viewer: the design

Split on 2026-12-24 into five stories; this file has what they share.

## What the code did (measured in release builds, 2026-12-24)

| Cost | Where | Measured |
|---|---|---|
| Quadratic matching | `find_iter` over one long line; each match of a second branch reads to the end of the line for the first. `rg` 15.1 is the same, and the crate's documentation says there is no way round | `name.*zzz\|v`, one line: 250 kB 1.1 s, 500 kB 4.2 s, 1 MB 16.8 s (33 s in the viewer); in lines of 1 kB 0.02 s |
| Quadratic positions | `offset_to_pos` counts from the start of the line, twice for each match (`crates/pathlamp-text/src/store.rs`) | `e`, one line of 1 MB, 83,000 matches: 2.4 s |
| Every match kept | 48 bytes each, and their making | `.` on 10 MB: 1.7 s, 584 MB |
| A slow engine | the lazy DFA's cache fills up; no `dfa_size_limit` is set | `(.{0,300}foo){9}zq`, 1 MB, no match: 4 s; with 10 MB of cache in `rg` 0.015 s |

`search.start`, `search.update`, `search.next`, `search.prev`, Enter on an empty
line, a reload, `text.search` and `search.filter_lines` each run a whole find on
the main loop. `search.accept` does not.

## The design

1. **Look only for what is shown:** the nearest match from the cursor, and the
   matches in the rows on the screen. The full list is made when a script asks.
2. **On a worker**, which the loop waits for at most about 8 ms in a turn: an
   ordinary search is answered in the same frame, and nothing flickers. Otherwise
   the loop goes on, and the old match and marks stay until the answer comes.
3. **A command that needs an answer not there yet is put back** and run when it is;
   later keys wait behind it in their order, so `/foo` Enter `n` ends where it does
   today.

Whole lines in pieces of some 16 kB can be stopped between pieces, where a pattern
stays within its line; one very long line stays one call of the engine, so a worker
cannot always be stopped, and their number has a limit.

| While a search runs | |
|---|---|
| a character is typed | shown at once; the old search is told to stop |
| Enter, `n` | "searching…", done when the match is known; later keys wait |
| Escape, Ctrl-C | ends it at once and drops the keys that wait; for `/`, back to where it began |
| a reload | it starts again in the new text; an Enter that waits stays |
| the document is closed | it ends; the command that waits gets `search.document_closed` |
| another command moves the cursor | the move wins; the command that waits is 1005 |

Not taken: a job with a handle (a script would get a handle or an answer by the load
of the machine, and each key a `job.finished`); slices on the main loop (one call
cannot be cut); only the prompt beside the loop (right as a stage: the third story).

## Settled (the orchestrator, 2026-12-24; Andreas is told)

* A script gets the finished answer, never a handle.
* Other clients may run between the commands of a batch that waits.
* `search.matches` has a limit of 10,000 by default, and says when it is not all.
* Old marks stay until the new answer.
* Before 0.2.0 is published: the first three stories. The other two after it: a
  search with `mode=regex` by command is not new, `/` as a pattern is.
