# A request that searches does not hold the viewer

As a reader whose agent searches through the socket
I want to go on reading meanwhile
so that a script cannot freeze my viewer.

## Refinement

* Shared design: [search-does-not-freeze](../milestone-2-packaging/search-does-not-freeze.md).
* Contract: `search.start`, `update`, `accept`, `next`, `prev` and `matches` answer
  when the answer is found, and the session serves others meanwhile; 1005
  `search.superseded` when another search, an abort or a close ends it. A command
  that needs a running search waits with the rest of its request; other clients may
  run in between (P19, "no deferred replies", changes). The rows are the
  orchestrator's, before the first dispatch.

* Two tests are written already, taken out of `search_held_changes.rs` in the branch of
  keys-never-wait-for-a-search (commit 23dee474): a request that waits gets
  `search.document_closed` when the document is closed, and 1005 when another command
  moves the cursor; both at once, with the search still held.

* Found by the review of keys-never-wait-for-a-search: `serve --headless` with a request
  stuck in a search does not end on SIGTERM; and `pathlamp +/pattern` searches on the
  loop before the first frame.

## Acceptance criteria

- [ ] A request, a batch, `keys.feed` and the lines of a user command wait without
      holding the loop; `text.search` and `search.filter_lines` too.
- [ ] Several clients at once: stress before the merge.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-rpc, pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After 0.2.0; after keys-never-wait-for-a-search.
