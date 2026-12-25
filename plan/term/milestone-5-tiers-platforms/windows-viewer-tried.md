# The Windows viewer is documented, and its first use mended

As a reader on Windows
I want the documentation to say what works there
so that I know what to expect.

## Refinement

* The README of the repository and of the crate, the user guide and the platform table
  of the architecture say today that there is no viewer on Windows.
* Two points hold what the first real use finds. A larger finding gets its own story.

## Acceptance criteria

- [ ] The documentation says what works, what does not (suspend) and which terminals
      were tried.
- [ ] ⚠️ Andreas has read a real document on Windows 11: keys with å ä ö, the mouse,
      copying, resizing, search, an editor and back. What he found is mended or filed.
- [ ] `the_viewer_asks_the_terminal_what_it_can_do` waits for the query itself (`CSI c`)
      in the output: it accepts `pending`, which is also said of a batch never sent
      (found 2026-12-25 by the review of the merge).

## Execution notes

* **Crates:** docs, and where the findings are.
* **Points:** 2. **Model:** sonnet. After windows-viewer.
