# Enter on an image says what it is

As a reader
I want an answer when I press `enter` on an image that no link is round
so that I know that the key was taken and what the file is.

## Refinement

* Found 2026-12-30 while images-in-the-terminal was mended; older than that story. `nav.follow` answers `kind: "image"` with the path and the size in pixels, and the viewer shows nothing: `enter`, a hint and a click all seem dead.
* The status line says it, as `green.png: image, 100 x 80`; without the size where the header does not give one. The file's name alone, so that a long path does not push the size off the line (the review, 2026-12-30).
* No program is started for the file: that is a choice for Andreas, as for an external link (P44), and not part of this story.

## Acceptance criteria

- [x] `enter`, a hint and a click on an image that no link is round show the file and its size in the status line, with a picture on the screen and with the text.
- [x] A link of ordinary text that leads to an image file does the same.
- [x] An image with a link round it follows that link as before.
- [x] The sentences on it in `docs/user-guide.md` and `docs/configuration.md` ("Images") say so.

## Execution notes

* **Crates:** pathlamp-tui.
* **Depends on:** images-in-the-terminal.
* **Commands:** none new.
* **Points:** 1.
* **Model:** sonnet.

**Verified** 2026-12-30 by the orchestrator: the diffs read; both red commits proven; a review by reading, its findings mended test-first; `ci --affected` together with images-in-the-terminal. That a command typed at the prompt loses its message is older: typed-command-keeps-its-message, release 5.
