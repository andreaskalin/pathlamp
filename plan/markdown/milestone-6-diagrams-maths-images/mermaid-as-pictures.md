# Mermaid diagrams are drawn as pictures where the terminal can

As a reader of design documents
I want a diagram drawn as mermaid draws it where my terminal shows pictures
so that large diagrams are easier to read and look as their author meant.

## Refinement

* **Checked against the code 2026-12-28**, by reading: it is some 13 points and not 8, in three stories: a child with limits and the hidden mode (4), the SVG to a bitmap with a font (4), the store with the order of falling
  back and the option (5). pathlamp-platform can start, feed, time and kill a child, but has no limit on memory, and on Windows a child does not end with pathlamp. **Not split nor begun before Andreas has said whether it is in 0.4.**
* Andreas, 2026-10-27: graphic rendering is wanted in the end. Last here,
  since the text drawing already serves; the first to move to a later
  release if 0.4 grows too long.
* `mermaid-svg` 0.8 makes the SVG, `resvg` with its text feature the
  bitmap. Labels need a font: one sans-serif font (OFL-1.1) is bundled,
  about 0.4 MB. A character it lacks makes the block fall back to text.
* **The renderer has no limits**: 71 bytes of gantt chart became 463 MB of
  SVG. It runs in a child process: pathlamp starts itself in a hidden
  mode, gives it the source, and kills it after 2 seconds. On a Unix the
  child has 512 MB of memory at most; on Windows the time limit only.
  Source over 50 kB and SVG over 8 MB are refused.
* `resvg` is there after formula-bitmaps, with both of its ways to open other files
  switched off; new are its text feature and the font. `doc.draw as=svg` is there after
  formula-svg, and says `unsupported` for a diagram until this story.
* The picture has the room of room-for-pictures: no frame, the cursor moves over it row by
  row, and the selection and the cursor are shown at its two edge columns.
* Order of falling back: picture, text drawing, source.
* The option `draw.mermaid` (`auto`, `text`, `source`; default `auto`).
  `=` shows the source, as for the text drawing.
* The diagram has mermaid-svg's dark or light theme, by the background.
* `merman` is the alternative if mermaid-svg stops being kept up: it has
  limits, but adds 14 to 26 MB.
* **Contract (the orchestrator, before dispatch):** the hidden mode, in
  the process model; the option.
* **The font for its labels** is one more to bundle: its licence is read
  and met as in mathematics (P120).

## Acceptance criteria

- [ ] The six main types and pie, git graph and mind map are drawn as
      pictures where the terminal can; `doc.draw as=svg` returns the SVG.
- [ ] The hostile samples of the study (a gantt task of 999 999 999 days,
      2 000 nodes, 5 000 nested groups) show their text drawing or source
      within 3 seconds; no child process is left, and the viewer's own
      memory does not grow by more than 50 MB.
- [ ] An SVG that names a file or an address opens nothing.
- [ ] Quitting while a diagram is drawn ends the child too.
- [ ] A label the font cannot show falls back to the text drawing.
- [ ] With `draw.mermaid` at `text`, no child is started.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-platform (start, limit and kill the
  child), pathlamp-core, pathlamp-tui, pathlamp (the hidden mode).
* **Depends on:** mathematics, mermaid-diagrams.
* **Commands:** `doc.draw` (`as=svg` for a diagram).
* **Split roles** (P100).
* **Model:** opus.
