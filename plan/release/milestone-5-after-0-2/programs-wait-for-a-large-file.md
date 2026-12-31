# A hook and a user command find a large file parsed

As a reader with hooks and commands of my own
I want them to work with a large file as they did in 0.2
so that an upgrade does not break what I have written.

## Refinement

* **Found 2026-12-31** by comparing a build of 0.2.0 with one of today's, seen in runs. Broken by large-file-parsed-beside-the-loop, so in 0.3 (P138). With markdown of 370 kB:
  * a hook on `doc.opened` with `stdout = "commands"` that prints `view.goto target=heading direction=next count=3` stays on line 1 (line 11 before);
  * a user command that prints `nav.goto path=big.md` and then the same: line 1 (11 before);
  * a hook that asks back with `pathlamp ctl doc.info` or `doc.outline` gets `text`, `complete: false` and no headings;
  * a hook on `doc.reloaded` runs each time a large file is opened, though nothing has changed.
* Requests over the socket wait already (large-file-answers-a-script), and keys do not and shall not.
* **Proposed:** the lines that a program prints wait for the parsed document as a request over the socket does. The hooks of
  `doc.opened` start when the document is parsed; those of `doc.reloaded` do not run for the exchange. Whether the events on the
  socket change too is a contract and is the orchestrator's; the least change is preferred.

## Acceptance criteria

- [x] The four cases above give with a file over 256 KiB what they give with a small one.
- [x] The viewer answers keys while a program's lines wait; a job that fails or a document that is closed ends the wait.
- [x] "Hooks" and "User commands" in `docs/configuration.md` say what holds for a large file.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** nothing
* **Points:** 3. **Model:** opus (scheduling); split roles if the main loop is touched

## Verification

* 2026-12-31. Red `2916d1bac`, `ebcaff29f`, `a63f803fa`, and after the review `fd10056fb`, `fdff63a44`.
* The review tried openings and closings in one turn, 25 large files at once, sizes that change during the parse, chains of hooks, a cancelled job and an end with lines waiting: all held.
* It found that a hook on `doc.reloaded` whose line reloads a large file ran without end, which no version before the parsing beside the loop did. Each reading job now keeps the hooks it was caused by. When the watcher or a reader asked for the same reload, the hook runs once for that.
* Also corrected here: the texts on the diagram keys and on a reload of standard input.
