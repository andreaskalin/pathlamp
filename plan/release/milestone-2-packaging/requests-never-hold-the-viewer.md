# A request that searches does not hold the viewer

As a reader whose agent searches through the socket
I want to go on reading meanwhile
so that a script cannot freeze my viewer.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).
* Contract: `search.start`, `update`, `accept`, `next`, `prev` and `matches` answer
  when the answer is found, and the session serves others meanwhile; 1005
  `search.superseded` when another search, an abort or a close ends it. A command
  that needs a running search waits with the rest of its request; other clients may
  run in between (P19, "no deferred replies", changes). The rows are the
  orchestrator's, before the first dispatch.

## Acceptance criteria

- [ ] A request, a batch, `keys.feed` and the lines of a user command wait without
      holding the loop; `text.search` and `search.filter_lines` too.
- [ ] Several clients at once: stress before the merge.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-rpc, pathlamp-tui. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). After 0.2.0; after keys-never-wait-for-a-search.
