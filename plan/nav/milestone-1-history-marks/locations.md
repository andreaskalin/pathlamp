# Locations

As an implementer of a later story
I want a single `Location` type shared by history, marks and links
so that every place codeless can point at is described the same way.

## Refinement

* `Location { path, pos: Pos, anchor: Option<Anchor>, view:
  Option<View> }`, matching `docs/architecture.md`'s Positions
  section: `Pos { offset, line, col }`, with `line` and `col` 1-based
  and `col` counted in Unicode scalar values.
* `Anchor { heading_slug: Option<String>, snippet: String }`: a hint
  for finding the place again after the file changed. It is data
  only in this story; re-anchoring on reload is a later story's
  concern.
* `View { top_line: u32, hscroll: u32 }`: what the client had on
  screen. Optional, because a `Location` can be constructed before
  any client has rendered anything (for example from a link target).
* Path is stored as given to `doc.open` or resolved by `fs.resolve`;
  this story does not normalise it further.
* Equality for de-duplication compares `path` and `pos.line` only.
  `col`, `offset`, `anchor` and `view` are ignored, because the
  history stack's "consecutive identical locations are stored once"
  rule (milestone goal) is about not jumping, not about pixel-perfect
  match.
* `Location`, `Pos`, `Anchor` and `View` all derive `Serialize` /
  `Deserialize` (serde, already in the stack) so they cross the
  socket unchanged.
* Out of scope: the history stack itself, marks, and anchor
  re-resolution against a changed file — later stories in this
  milestone and in milestone 2.

## Acceptance criteria

- [ ] A `Location` with all fields set serialises to JSON and
      deserialises back with every field, including `anchor` and
      `view`, equal to the original.
- [ ] A `Location` with `anchor` and `view` both `None` round-trips
      through JSON without those fields becoming `Some`.
- [ ] Two `Location`s with the same `path` and `pos.line` are equal,
      even when `pos.col`, `view` or `anchor` differ.
- [ ] Two `Location`s with the same `path` but different `pos.line`
      are not equal.
- [ ] Property test: for any generated `Location`, serialising then
      deserialising yields a `Location` equal to the original by
      field-for-field comparison (not just by the de-duplication
      equality above).

## Execution notes

* **Crates:** codeless-nav.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
