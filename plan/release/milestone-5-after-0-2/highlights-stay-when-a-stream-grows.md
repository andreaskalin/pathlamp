# The hits stay highlighted while more input arrives

As a reader of `tail -f log | pathlamp` who has searched for `err`
I want the hits to stay highlighted when more lines come
so that I need not press `n` after each of them.

## Refinement

* **Found 2026-12-30** by a review by reading. After an accepted search the highlights are gone at the next piece of the input, until `n`. New hits in it are not highlighted either.
* `highlighted()` compares the revision that was searched with the document's, and each piece makes a new revision (`reload_stream`, then `Open::reload_compared` in `crates/pathlamp-core/src/commands/open.rs`). `refill`, for a results list that grows, takes it along already.
* **Settled, as less and vim do:** while standard input or a pipe grows, the search stays highlighted, in the new text too. The same when a large file's parsed document takes the place of its text (P128): it is the same text.
* **Not changed:** after the reload of a file that changed, highlights go, as reload-in-the-viewer settled (its item 4).

## Acceptance criteria

- [x] Standard input and a pipe that grow after a search: hits on the screen stay highlighted, those that arrive are too, and `n` goes on from the reader's place; `esc` or whatever ends the highlights today still does.
- [x] A large file searched while it is still read: highlighted before and after the exchange.
- [x] A file that changes on disk: as today.
- [x] The cost of a frame does not grow with the input.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 2. **Model:** sonnet.

## Verification

* 2026-12-31. Red `fb7716d3b`, and after the review `528ac3374`.
* The review compared the highlights with a fresh search after every piece of an input cut at 1, 3 and 5 bytes: equal. A real change of a file still ends them.
* Known cost: for a pattern that can match across lines, each piece of a followed input searches the text anew on a worker (200,000 lines in 199 pieces: 30 s of processor time against 15 s without highlights). The viewer waits at most 8 ms in a turn. For a pattern within a line there is no measurable cost.
