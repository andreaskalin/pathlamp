# The Windows viewer is documented, and its first use mended

As a reader on Windows
I want the documentation to say what works there
so that I know what to expect.

## Refinement

* The README of the repository and of the crate, the user guide and the platform table
  of the architecture say today that there is no viewer on Windows.
* Two points hold what the first real use finds. A larger finding gets its own story.

## Acceptance criteria

- [x] The documentation says what works, what does not (suspend) and which terminals
      were tried.
- [ ] ⚠️ Andreas has read a real document on Windows 11: keys with å ä ö, the mouse,
      copying, resizing, search, an editor and back. What he found is mended or filed.
- [x] `the_viewer_asks_the_terminal_what_it_can_do` fails when the query was never sent: it
      accepted `pending`, which is also said then (found 2026-12-25 by the review of the
      merge). It waits for the answer to `CSI c` in the report. The query itself is not in the
      output: the Windows console answers it and passes only the others on (tried 2026-12-25).

## Execution notes

* **Crates:** docs, and where the findings are.
* **Points:** 2. **Model:** sonnet. After windows-viewer.

## As built (2026-12-25)

The documentation names what Andreas tried at the checkpoint and what programs tested. The
query test passes on GitHub's Windows (run 51817420962) and fails there with a viewer that
asks nothing (`--no-query`, run 51817425409). Open: the second criterion, copying and an editor
by hand.
