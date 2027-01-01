# A script that searches a whole file lets others go on

As a reader whose agent searches whole files through the socket
I want to go on reading meanwhile
so that a large file it looks through does not freeze my viewer.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md), section 2.5; B2 there.
* `text.search` and `search.filter_lines` over the socket. The text is kept with the request, since a file that is not open would be read
  again on each run. A worker of their own, four at once.
* Left by filter-beside-the-loop, and to be mended here: a key that filters a file that is not open still holds the viewer, with
  `path`, and with `&` beside the directory pane when another client has closed the file.
* **Contract:** the sentences marked [B2] in section 3.
* A very long list of matches is still made into JSON on the loop: search-matches-limit, for `search.matches`; `text.search` has no such story.

## Acceptance criteria

- [ ] While either of them searches, others are served; a move does not end it.
- [ ] Four run at once; a fifth is answered after one of them.
- [ ] A file changed on the disk meanwhile gives the answer of the text that was read.
- [ ] A key that filters a file that is not open does not hold the viewer either.
- [ ] Stress before the merge, as in section 4.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (the main loop)
* **Depends on:** request-waits-beside-the-loop
* **Points:** 5. **Model:** sonnet (writer), opus (implementer: the main loop and the socket)
