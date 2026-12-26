# Images are shown where the terminal can

As a reader
I want the images of a document shown in place
so that I see what the text talks about.

## Refinement

* **Provisional**, written before drawing-study: the study decides the
  way, the order and the points, and splits what is larger than 8.
* Third in the order of wishes, but it comes first if mermaid or
  mathematics is drawn as images.
* Local files only, inside the rules for links: no image is fetched
  from the network.

## Acceptance criteria

- [ ] An image file a document refers to is shown where the terminal is
      known to support it, and as `[image: alt]` with a link elsewhere.
- [ ] Scrolling, resizing, panes and Ctrl-Z leave no remains of an image
      on the screen.
- [ ] A broken or hostile image file neither hangs nor crashes the viewer,
      and no image is fetched from the network.

## Execution notes

* **Crates:** decided by drawing-study.
* **Depends on:** drawing-study.
* **Split roles** (P100).
* **Model:** opus.
