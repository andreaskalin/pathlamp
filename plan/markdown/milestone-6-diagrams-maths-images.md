# Milestone 6 — Diagrams, mathematics and images

Goal: mermaid diagrams, TeX formulas and images are seen in the
document, not only their source.

Phase: 6
Depends on: markdown/milestone-5.

Demo: open a design document over mosh and read its mermaid diagram,
drawn as text; open it in kitty, and in zellij on the remote host, and
see a formula and an image as pictures; scroll, open a
pane, press Ctrl-Z and quit, and nothing is left on the screen.

## Design notes (apply to all stories)

* Order of wishes (Andreas, 2026-10-27; before the language servers,
  2026-12-26, P118): mermaid, mathematics, images.
* The ways are chosen in `docs/research/diagrams-maths-images.md`:
  mermaid as text first, since that is the shorter path; formulas and
  images as pictures. Mermaid as pictures is not in 0.4 (P127): `plan/backlog.md`.
* Each stage is useful alone. The milestone can stop after mermaid-source,
  after the formulas or after images.
* Pictures need the kitty graphics protocol: kitty, or zellij 0.45.0 or
  later on the remote host. They never work over mosh, and not in tmux.
* All drawing goes through one new pure crate, `pathlamp-draw`. The
  renderers are young crates: no other crate of ours names one.
* What cannot be drawn shows its source, and no error.
* **`=` goes between as shown and as written**, for the whole document.
* Fonts and young libraries are allowed on the terms of P120.
* ⚠️ Andreas: the first publish of `pathlamp-draw` is by hand, before the
  first release that has it (diagram-text-crate).
* ⚠️ In mathematics Andreas looks at the first picture in his real chain: the
  studies saw only a kitty without a real screen.
* formula-svg may except a library whose author has stopped (`ttf-parser`,
  inside mathra) in `cargo deny`: Andreas has said yes (P124).

## Stories

* [x] [How diagrams, mathematics and images are drawn](milestone-6-diagrams-maths-images/drawing-study.md) — 3 pts
* [x] [A mermaid diagram becomes rows of text](milestone-6-diagrams-maths-images/diagram-text-crate.md) — 3 pts
* [x] [Mermaid diagrams are drawn as text](milestone-6-diagrams-maths-images/mermaid-diagrams.md) — 5 pts
* [x] [The arrows of a diagram look like arrows](milestone-6-diagrams-maths-images/diagram-arrows.md) — 2 pts (Andreas, 2026-12-26)
* [x] [Markdown can be seen as it is written](milestone-6-diagrams-maths-images/markdown-as-written.md) — 7 pts (Andreas, 2026-12-26)
* [x] [A data file stays as it was shown when I come back](milestone-6-diagrams-maths-images/format-choice-kept.md) — 2 pts (Andreas, 2026-12-26)
* [x] [Copying a drawing copies its source](milestone-6-diagrams-maths-images/mermaid-copy.md) — 3 pts
* [x] [Drawing a block hides nothing from search](milestone-6-diagrams-maths-images/mermaid-source.md) — 5 pts
* [x] [Markdown as written has its colours](milestone-6-diagrams-maths-images/markdown-source-colours.md) — 3 pts
* [x] [pathlamp knows whether the terminal shows pictures](milestone-6-diagrams-maths-images/picture-capability.md) — 3 pts
* [x] [The terminal crate sends, places and removes pictures](milestone-6-diagrams-maths-images/picture-output.md) — 5 pts
* [x] [Formulas are known as formulas](milestone-6-diagrams-maths-images/formulas-in-the-model.md) — 5 pts
* [x] [TeX has its colours](milestone-6-diagrams-maths-images/tex-colours.md) — 3 pts
* [x] [TeX has its colours in `render` too](milestone-6-diagrams-maths-images/tex-colours-in-render.md) — 1 pts
* [x] [The viewer can put a picture on the screen](milestone-6-diagrams-maths-images/pictures-in-the-viewer.md) — 5 pts
* [x] [A picture has its room in the document](milestone-6-diagrams-maths-images/room-for-pictures.md) — 5 pts
* [x] [A formula becomes an SVG](milestone-6-diagrams-maths-images/formula-svg.md) — 6 pts
* [x] [Formulas become bitmaps, off the main loop](milestone-6-diagrams-maths-images/formula-bitmaps.md) — 4 pts
* [x] [Block formulas are drawn](milestone-6-diagrams-maths-images/mathematics.md) — 4 pts
* [x] [A formula on lines of its own in a paragraph is drawn](milestone-6-diagrams-maths-images/formula-in-a-paragraph.md) — 3 pts
* [x] [A picture has its room within a line](milestone-6-diagrams-maths-images/room-in-a-line.md) — 5 pts
* [x] [Formulas within a line are drawn](milestone-6-diagrams-maths-images/inline-formulas.md) — 4 pts
* [x] [Thousands of formulas do not stop the viewer](milestone-6-diagrams-maths-images/many-formulas-stop-nothing.md) — 5 pts
* [x] [A long paragraph is laid out a few times, not a hundred](milestone-6-diagrams-maths-images/long-paragraph-few-layouts.md) — 5 pts
* [x] [A screen full of formulas is as quick as another](milestone-6-diagrams-maths-images/screen-full-of-pictures.md) — 3 pts
* [x] [The text beside a drawn formula has its row](milestone-6-diagrams-maths-images/text-beside-a-formula-has-its-row.md) — 2 pts
* [x] [A formula under a task's box in a quote is a formula](milestone-6-diagrams-maths-images/formula-under-a-box-in-a-quote.md) — 2 pts
* [x] [What is in a task is read with the task's own indent](milestone-6-diagrams-maths-images/task-has-its-own-indent.md) — 2 pts
* [x] [A search accepted while selecting marks the same below a link definition](milestone-6-diagrams-maths-images/search-in-a-selection-below-a-definition.md) — 1 pts
* [x] [Drawings turned on again after a reload give the same rows](milestone-6-diagrams-maths-images/drawings-on-again-after-a-reload.md) — 1 pts
* [x] [A cursor taken up after a scroll is on the screen](milestone-6-diagrams-maths-images/cursor-taken-up-is-on-the-screen.md) — 1 pts
* [x] [An image without a picture says that it is one](milestone-6-diagrams-maths-images/image-without-a-picture.md) — 2 pts
* [x] [An image file is opened only from the project](milestone-6-diagrams-maths-images/which-image-may-open.md) — 4 pts
* [x] [An image file becomes a bitmap within limits](milestone-6-diagrams-maths-images/image-bitmap.md) — 5 pts
* [x] [The core has the images of a document](milestone-6-diagrams-maths-images/images-in-the-core.md) — 5 pts
* [x] [Images are shown where the terminal can](milestone-6-diagrams-maths-images/images-in-the-terminal.md) — 5 pts
* [ ] [An image that changes is drawn again](milestone-6-diagrams-maths-images/changed-image-drawn-again.md) — 5 pts
* [ ] [A document whose directory is made again is still followed](milestone-6-diagrams-maths-images/document-in-a-directory-made-again.md) — 2 pts (from release 5, Andreas 2026-12-31; low priority)
* [ ] [A large image comes also while the reader scrolls](milestone-6-diagrams-maths-images/photograph-comes-while-scrolling.md) — 5 pts
* [ ] [A picture that the terminal has is not sent again](milestone-6-diagrams-maths-images/picture-is-not-sent-again.md) — 3 pts
* [x] [Enter on an image says what it is](milestone-6-diagrams-maths-images/enter-on-an-image-says-what-it-is.md) — 1 pts
* [ ] [Scrolling a picture in zellij shows the right part of it](milestone-6-diagrams-maths-images/pictures-in-zellij-by-rows.md) — 3 pts (found 2026-12-31; a trial first)

Total: 148 pts
