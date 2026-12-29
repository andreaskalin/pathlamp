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

- [x] `![a](i.png)`, one with an empty alt text, a reference image and one with emphasis in its alt text are shown so, in a sentence, a heading, a list, a quote and a table cell, at every width.
- [x] Copying, searching and clicking find the alt text at its own bytes, and nothing in what is added: the properties of the source map pass.
- [x] `Tab` and a click on an image within a link follow the outer link.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-tui.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 2.
* **Split roles** (P129): layout's source mapping.
* **Model:** sonnet: well specified.

## As built

* pathlamp-layout inline.rs: one place gives `[image: `, `]` and `[image]`, for the rows and for the measure of table cells. They are of the class `image`, carry the link and have no source. A link round an image wins over the one to its file.
* An alt text is empty when nothing at all is shown of it; one of spaces is shown as such.
* heading.rs tells its prefixes by their class.
* **Known:** a selection by characters over a line that is only `[image]` takes the first byte of its markup; by lines it takes all.
* `pathlamp render` shows the same text, so its output changes for documents with images: for the notes of the release.

**Verified** 2026-12-29 by the orchestrator: the diff read; `red` proven for the three red commits of the tests. `ci --affected` of both stories together ran everything at 469febd98: 14,208 passed, and one test of xtask failed, which said that the build has no decoder of images; it was brought up to date, and all steps after the tests passed (4bfeb476).
A review said "merge": 500 random documents without images are laid out as before to the last entry of the source map, and 1,000 with images differ by the added text alone.
