# It is decided who owns the reader's place

As a maintainer
I want a design in which the reader's place is kept once, as a position in the text
so that the core and the view cannot disagree on where the reader is.

## Refinement

* **Why:** some 70 stories were about the place lost over a reload, a resize, a prompt, a pane or the history. The largest
  group about the program itself.
* **As it is:** the session has the location (`nav.update`), with rows that hold only in the layout they were counted in;
  the view has its own top and cursor row, `reported` and `session_line` (what it last told), the screens of places left
  (`place.rs`), and `held`, `away`, `reload` and the prompt's origin each bring a place along in a way of their own.
* **Direction:** one kind of place, in terms of the text; rows are worked out from it and the layout, and never kept as
  the truth; one function that brings a place over a change of the text, used by all. The hard rule stays: the core
  assumes no rows and columns.
* **No code of the product in this story.** A trial on a branch is thrown away.

* **Size and time are decided** (Andreas, 2026-12-31, P143): three steps now, in this milestone; the rest is core 8. The draft in [notes](notes.md) has
  the list of the copies and the trial on paper, so what is left here is the proposal in `docs/architecture.md`: 1 point, not 3.

## Acceptance criteria

- [ ] Every copy of a place in the core and the view is listed, with who changes it and when.
- [ ] The design is in `docs/architecture.md` as a proposal: who owns the place, what brings it over a reload, a resize, a
      change of the options and a late drawing, and what an old session or a script sees. Changes to the contracts are named.
- [ ] It is tried by hand on five of the faults mended before, among them one of a prompt and one of the history.
- [ ] The two stories after it are adjusted, and split if one is over 8 points. It says too whether split-the-view
      (core 6) comes before or after them.
- [ ] Andreas has said yes to what changes for a reader or a script, if anything does.

## Execution notes

* **Crates:** none (docs)
* **Depends on:** one-walk-through-the-viewer
* **Points:** 1. **Model:** opus (ambiguous design); the architect if two designs are equal
