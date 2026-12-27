# Drawing a block hides nothing from search

As a reader who sees a diagram
I want to find the text it was drawn from
so that drawing it hides nothing from me.

## Refinement

* `=` shows the whole file as written (markdown-as-written). This story is
  what happens without pressing it. Copying is mermaid-copy.
* Search looks in the source, as today. A move to a match inside a drawn
  block shows that block's source, so the match can be seen; it is drawn
  again when the search is cleared.
* The rule holds for every block that is drawn: formulas and pictures of
  this milestone use it unchanged. A formula within a line has no block to
  open; inline-formulas needs a rule of its own.

## Adjusted (2026-12-26, against `f93d5b19`)

* Split: the copying is mermaid-copy (3 pts); this is 5 pts, was 3.
* Leaving a block out of `LayoutOptions::drawings` shows its source.
* **Contract** (the orchestrator, before the tests): `search.clear`, "a
  client draws again the blocks the search had it show as source".
* **Decided by the orchestrator, by what vim does with a closed fold:** the
  block is opened while the pattern is typed too, and cancelling restores
  the screen; it stays open when `n` goes on, until the search is cleared.
  Jumps that are no search (a result of a project search, a mark) do not
  open it: nothing would close it again.

Traps:

* The search counts rows over the whole document and relies on a search
  never changing the layout (`Kept`, `Origin::row` in `search_mode.rs`).
  This story makes that false: open the block before the place is found,
  and make the counts again. `Shape` must tell an opened block.
* `follow` keeps the layout for a move in the same document.
* In `catch_up` the marks are found after `follow`; the redraw at a clear
  must come before the session is told the place.
* A drawing that comes for an opened block is kept, not shown.

## Acceptance criteria

- [x] `search.start`, `update`, `next`, `prev` and `accept` to a match in a
      drawn block show the block as its source in its frame, with the match
      marked and the cursor on its line.
- [x] It stays so while the search goes on elsewhere; `search.clear` draws
      it again at once, with no new drawing job. `search.abort` gives the
      screen from before the search.
- [x] The row the block begins on does not move when it was on the screen
      and the match fits below it. At `search.clear` the cursor keeps its
      text and its row.
- [x] The next and previous match are right forwards and backwards over a
      drawn block, with the cursor mode on and off.
- [x] A resize, a drawing that comes and a reload leave the opened block as
      source; a reload that changes the ids never opens another.
- [x] A drawn block that is not opened has no cell marked.
- [x] Property: random search, scroll, resize, clear and `=` never panic,
      and after `search.clear` no block is left as source.

## Execution notes

* **Crates:** pathlamp-tui.
* **Tests that change**, by the test writer: the half on search of
  `drawn_search_copy.rs`, which keeps the drawing at a match.
* **Depends on:** mermaid-diagrams, markdown-as-written, mermaid-copy.
* **Split roles** (P100). An opus review before the merge.
* **Model:** opus.

## As built

* The core tells the client what the searches have done (`Session::search_trail`): the
  search in progress, the patterns, aborts and clears counted, and the last match
  led to with its place. `opened.rs` in pathlamp-tui makes the set of open blocks from
  that alone. A block is open by being left out of the layout's drawings; the drawing
  is kept, so a clear needs no job.
* Which blocks can be opened is `is_diagram` of the core: the stories that draw formulas
  and pictures widen that one function.
* Known and small: a diagram with an error, mended in the file while a search is on a
  match in it, is drawn over the match; `n` opens it.

**Verified** 2026-12-27 by the orchestrator: the diff read; `xtask red` 17 of 17; an opus
review of 144,000 random steps against `main` found five defects (a clear scrolled the
text sideways in any file; a reload opened the diagram the cursor stood on), all
mended; the second, 72,000 steps, says merge; the full `ci` at `8b0634ab`.
