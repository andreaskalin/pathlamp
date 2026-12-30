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

- [ ] Standard input and a pipe that grow after a search: hits on the screen stay highlighted, those that arrive are too, and `n` goes on from the reader's place; `esc` or whatever ends the highlights today still does.
- [ ] A large file searched while it is still read: highlighted before and after the exchange.
- [ ] A file that changes on disk: as today.
- [ ] The cost of a frame does not grow with the input.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. One implementer, test-first, and a fresh reviewer.
* **Points:** 2. **Model:** sonnet.
