# A large file that changes is parsed beside the main loop

As a reader of a large file that an agent goes on writing
I want the viewer to answer while the new text is parsed
so that following it does not make every key wait.

## Refinement

* **Split 2026-12-28 from large-file-parsed-beside-the-loop** (P128): at a reload the old document stays on the screen until the new one is parsed, with `reading…` on the status line.
* **Settled:** a change that comes while a job parses is remembered and gives one job more, for the last text, as links-after-a-reload-while-looked-for has it. When the parsing fails the old document stays and the message line says so.
* To settle at the adjustment: what following (the view jumps to the change) does between the change and the exchange; the marks of git and the highlighting jobs, which are started by the new revision.

## Acceptance criteria

- [ ] While a file of 10 MB is read again a key is answered within some frames (the budget of the first story), and the old document is shown until the new one is there.
- [ ] Ten changes in a row while a job runs give one job more, and the last text is shown.
- [ ] The place, the selection, the marks and following end as after a reload today.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P129: the main loop). After large-file-parsed-beside-the-loop.
* **Points:** 3. **Model:** opus (cross-cutting: core, viewer, jobs).
