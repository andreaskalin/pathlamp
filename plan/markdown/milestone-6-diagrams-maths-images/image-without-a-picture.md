# An image without a picture says that it is one

As a reader
I want an image that is not drawn to say so
so that I do not take its alt text for a word of the sentence.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* Today the layout draws the bare alt text in the class `image` (`inline.rs`), and an image with an empty alt text shows nothing.
* It is shown as `[image: alt]`, and as `[image]` when the alt text is empty. What is added is no source: it maps as the marks of a list do.
* In `[![a](i.png)](url)` the link is the outer one, since that is what the author offers to follow; today the inner one wins.
* Html `<img>` stays the text it is.

## Acceptance criteria

- [ ] `![a](i.png)`, one with an empty alt text, a reference image and one with emphasis in its alt text are shown so, in a sentence, a heading, a list, a quote and a table cell, at every width.
- [ ] Copying, searching and clicking find the alt text at its own bytes, and nothing in what is added: the properties of the source map pass.
- [ ] `Tab` and a click on an image within a link follow the outer link.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P129): layout's source mapping.
* **Model:** sonnet: well specified.
