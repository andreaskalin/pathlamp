# Locations

As an implementer of a later story
I want a single `Location` type shared by history, marks and links
so that every place codeless can point at is described the same way.

## Refinement

* `Location { path, pos: Pos, anchor: Option<Anchor>, view:
  Option<View> }`, matching `docs/architecture.md`'s Positions
  section, in `codeless-model` (`docs/decisions.md`, P16). `Pos` is
  `codeless_text::Pos { offset, line, col }` (`usize` fields), with
  `line` and `col` 1-based and `col` counted in Unicode scalar values.
* `Anchor { heading_slug: Option<String>, snippet: String }`: a hint
  for finding the place again after the file changed. It is data
  only in this story; re-anchoring on reload is a later story's
  concern.
* `View { top_line: usize, hscroll: usize }` (P2): what the client
  had on screen, with `top_line` the top as a 1-based source line, so
  that it survives a resize. Optional, because a `Location` can be
  constructed before any client has rendered anything (for example
  from a link target).
* Path is stored in the form `doc.open` keys documents by: the
  resolved absolute path (P4). The constructor takes it already
  resolved; this story does no filesystem access.
* Equality for de-duplication compares `path` and `pos.line` only.
  `col`, `offset`, `anchor` and `view` are ignored, because the
  history stack's "consecutive identical locations are stored once"
  rule (milestone goal) is about not jumping, not about pixel-perfect
  match. This is a named method (`same_place`), not `PartialEq`, so
  that `==` stays field-for-field.
* `Location`, `Anchor` and `View` derive `Serialize`, `Deserialize`
  and `JsonSchema` (every command result is described in
  `rpc.discover`), so they cross the socket unchanged.
* Out of scope: the history stack itself, marks, and anchor
  re-resolution against a changed file — later stories in this
  milestone and in milestone 2.

## Acceptance criteria

- [x] A `Location` with all fields set serialises to JSON and
      deserialises back with every field, including `anchor` and
      `view`, equal to the original.
- [x] A `Location` with `anchor` and `view` both `None` round-trips
      through JSON without those fields becoming `Some`.
- [x] Two `Location`s with the same `path` and `pos.line` are
      `same_place`, even when `pos.col`, `view` or `anchor` differ.
- [x] Two `Location`s with the same `path` but different `pos.line`
      are not `same_place`.
- [x] Property test: for any generated `Location`, serialising then
      deserialising yields a `Location` equal to the original by
      field-for-field comparison (`==`, not just `same_place`).

## Execution notes

* **Crates:** codeless-model.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
