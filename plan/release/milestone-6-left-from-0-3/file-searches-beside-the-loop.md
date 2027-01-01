# A script that searches a whole file lets others go on

As a reader whose agent searches whole files through the socket
I want to go on reading meanwhile
so that a large file it looks through does not freeze my viewer.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md), section 2.5; B2 there.
* `text.search` and `search.filter_lines` over the socket. The text is kept with the request, since a file that is not open would be read
  again on each run. A worker of their own, four at once.
* **Contract:** the sentences marked [B2] in section 3.
* A very long list of matches is still made into JSON on the loop: search-matches-limit, for `search.matches`; `text.search` has no such story.

## Acceptance criteria

- [ ] While either of them searches, others are served; a move does not end it.
- [ ] Four run at once; a fifth is answered after one of them.
- [ ] A file changed on the disk meanwhile gives the answer of the text that was read.
- [ ] Stress before the merge, as in section 4.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (the main loop)
* **Depends on:** request-waits-beside-the-loop
* **Points:** 5. **Model:** sonnet (writer), opus (implementer: the main loop and the socket)
