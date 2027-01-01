# A request that searches lets others go on

As a reader whose agent searches through the socket
I want to go on reading meanwhile
so that a script cannot freeze my viewer.

## Refinement

* Shared design: [requests-never-hold-the-viewer](requests-never-hold-the-viewer.md), sections 2.1 to 2.3; B there.
* The loop keeps the request and its reply, and runs it again when the worker has answered. Arrays, `keys.feed` and the
  lines of a user command wait on the loop as before.
* **Contract:** B's part of section 3, put in by the orchestrator before the first dispatch, after the questions at the end are settled.

## Acceptance criteria

- [ ] While `search.start`, `update`, `accept`, `next`, `prev`, `matches`, `view.column` or `prompt.accept` of a request waits, a key moves the cursor and is drawn, and another
      client is answered.
- [ ] Each row of the table in section 2.3 holds, one test for each.
- [ ] `serve --headless` with a request stuck in a search ends with status 0 on SIGTERM; the request is answered.
- [ ] A property test with two clients and a reader: every request gets exactly one answer, as a model in the order of the answers has it.
- [ ] Stress with 30 connections before the merge, within the bounds of section 4.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-rpc, pathlamp-tui. **Split roles** (the main loop)
* **Depends on:** filter-beside-the-loop
* **Points:** 5. **Model:** opus (the main loop and the socket)
