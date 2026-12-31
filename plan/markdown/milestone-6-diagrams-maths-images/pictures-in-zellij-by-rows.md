# Scrolling a picture in zellij shows the right part of it

As a reader who works in zellij
I want the part of a picture that is on the screen to be the right one
so that a photograph I scroll past is not shown wrong.

## Refinement

* Found 2026-12-31 by the review of picture-is-not-sent-again; images-in-the-terminal has it too. After a jump to the end of a photograph that is partly off the screen, zellij 0.45.1 showed another part of it.
* The cause, by zellij's source: it remembers what it sent its own terminal by the image and the size in cells, not by which part of the image it is. Six rows at the top and six rows at the bottom of a photograph are the same to it.
* zellij also keeps a scaled copy of the picture for every height it was shown at, in one store for the whole session, until the picture is deleted.
* **An idea to try first:** in zellij a picture is sent as strips of one row, each a picture of its own, so that scrolling never shows a part of one. By the source that would mend both. What a popup covers would still cut strips at the side. Without a trial on a hidden screen that shows it to work, the story ends with that finding.
* A report to zellij would be written under Andreas's name: he decides about it.

## Acceptance criteria

- [ ] The trial, with its numbers, is written down here: the parts shown, the bytes sent, zellij's memory after a long scroll.
- [ ] In zellij a photograph scrolled by rows, by pages and by jumps, and resized, looks as in a viewer started at that place (compared by screenshots).
- [ ] In other terminals nothing about what is sent changes.

## Execution notes

* **Crates:** pathlamp-term.
* **Depends on:** picture-is-not-sent-again.
* **Points:** 3. **Model:** opus: the state of the terminal.
