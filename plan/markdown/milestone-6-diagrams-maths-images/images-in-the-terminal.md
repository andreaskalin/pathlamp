# Images are shown where the terminal can

As a reader
I want the images of a document shown in place
so that I see what the text talks about.

## Refinement

* **To be adjusted after mathematics**, against what it and the stories split from it have
  built (2026-12-27). The points are from before the split.
* Third in the order of wishes. The room in the layout (room-for-pictures) and the
  placing (pictures-in-the-viewer) exist after mathematics; new here is the file.
* An image behaves as a drawn formula does: the cursor moves over it row by row, and the
  selection and the cursor are shown at its two edge columns.
* The core's store keeps 8 answers for a block, which is nothing for formulas and too much
  for photographs: here it gets a limit in bytes.
* A reader's switch for pictures belongs to this story (picture-capability).
* PNG, JPEG, GIF (the first frame) and WebP, by the `image` crate without
  its default features. SVG files are not in this story.
* **Local files only**, by the rules for links. An image with an address
  on the network is never fetched: it shows `[image: alt]` with a link.
* An image alone in its paragraph is drawn. One within a sentence keeps
  its alt text.
* Size: its own pixels, scaled down to the width of the text and to three
  quarters of the height of the document area. Never scaled up.
* The size is read from the header first, so the room is right before the
  picture is decoded. Reading and decoding run on a worker.
* Limits: a file of 64 MB, 16 384 pixels a side, 256 MB of memory.
* The file is watched with the document and drawn again when it changes.

## Acceptance criteria

- [ ] An image file a document refers to is shown where the terminal can
      show pictures, and as `[image: alt]` with a link elsewhere.
- [ ] An image on the network, a missing file, a directory, a named pipe
      and a target the link rules refuse show the alt text; nothing is
      fetched and nothing hangs.
- [ ] A broken file, one that claims 2 000 000 000 pixels a side and a
      small file that unpacks to 1 GB neither hang nor crash the viewer
      nor pass the memory limit (property test on damaged files).
- [ ] Scrolling, resizing, panes and Ctrl-Z leave no remains (PTY test on
      the placements).
- [ ] While a 12-megapixel photograph is decoded and sent, a key is
      answered in the next frame.

## Execution notes

* **Crates:** pathlamp-draw, pathlamp-fs, pathlamp-core, pathlamp-layout,
  pathlamp-tui.
* **Depends on:** mathematics.
* **Commands:** none new.
* **Split roles** (P100).
* **Model:** opus.
