# History list

As a script author
I want to list the whole history stack and jump to any entry in it
so that a client can show a history view, and a test can assert on
the exact stack contents.

## Refinement

* `nav.history {}` returns `{ entries: [{ index: usize, location:
  Location }], index: usize }`: every entry currently on the stack,
  oldest first (the current entry included, at `index`), and the
  index of the entry the session is currently at. The demo's
  `.entries[] | .index, .location.path` relies on this shape.
* `nav.jump { index: usize }` moves the current index directly to
  `index`, without pushing a new entry and without truncating
  anything ahead of it. Like `nav.back`, it first rewrites the entry
  being left with the location last reported, sets the current
  location and returns it — the same "just move the pointer" behaviour
  as `nav.back` / `nav.forward`, but by absolute position instead of
  a relative count.
* An `index` outside `0..entries.len()` returns error 1001,
  `data.kind = "nav.no_such_index"`.
* Each entry's `location` serialises exactly as `locations` defines
  `Location`, so a client already decoding `nav.back`'s result can
  decode `nav.history`'s entries the same way.

## Acceptance criteria

- [x] `nav.history` after `doc.open` and two `nav.goto` calls returns
      three `entries`, and an `index` of 2, the current position.
- [x] `nav.jump index=0` moves the session to the oldest entry in the
      stack, observed via the location it returns.
- [x] `nav.jump index=99` on a stack with 3 entries returns error
      1001 with `data.kind = "nav.no_such_index"`.
- [x] `nav.jump` does not remove any entries from the stack:
      `nav.history` before and after a `nav.jump` call reports the
      same `entries` length.
- [x] `codeless ctl nav.history | jq -r '.entries[] | "\(.index)
      \(.location.path):\(.location.pos.line)"'` lists every pushed
      location, in stack order, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.history, nav.jump.
* **Depends on:** history.
* **Model:** sonnet.
