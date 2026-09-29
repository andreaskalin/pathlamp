# Marks

As a reader
I want to drop a named mark and jump back to it later
so that I can return to a spot without walking the history stack.

## Refinement

* `Mark { name: String, location: Location }`. Names follow vi:
  single lower-case letters (`a`-`z`) are local to the document they
  were set in; single upper-case letters (`A`-`Z`) are global; `''`
  is reserved for the previous-position mark.
* `mark.set { name, path?, line?, col? }`: sets `name` to the current
  location, or to the given path/position if provided. A lower-case
  name is scoped to the document it names; an upper-case name is
  visible from any document.
* `mark.get { name }` returns the mark's `Location`, or error 1001
  when the name is not set.
* `mark.list {}` returns every global mark plus the local marks of
  the currently open document. Local marks of other documents are
  not included.
* `mark.delete { name }` removes a mark; a later `mark.get` on it
  returns error 1001.
* `mark.jump { name }` is a jump: it opens the mark's document (the
  same open-if-needed behaviour `nav.goto` has) and moves the session
  to its position, pushing history through the `history` story's
  shared push function.
* The `''` mark updates automatically, after every jump made through
  the shared push function, to the location the jump was made from —
  it is not set explicitly by callers, only read.
* Out of scope: persisting marks across process restarts. Marks are
  session state, unlike the bookmarks in milestone 5, which are
  explicitly persisted.

## Acceptance criteria

- [ ] `mark.set name=a`, then moving elsewhere and calling `mark.jump
      name=a`, returns to the exact path and line the mark was set
      at.
- [ ] `mark.set name=A path=… line=…` sets a mark reachable by
      `mark.jump name=A` regardless of which document is open when
      the jump is made.
- [ ] `mark.list` includes both global marks and the local marks of
      the currently open document, and excludes local marks of a
      document that is not currently open.
- [ ] `mark.delete name=a` removes the mark; a subsequent `mark.get
      name=a` returns error 1001.
- [ ] After a jump made by `nav.goto` or `mark.jump`, `mark.get
      name="''"` returns the location the jump was made from.
- [ ] `mark.jump name=a` pushes the location it jumps from onto the
      history stack, observed via `nav.history` afterwards.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** mark.set, mark.get, mark.list, mark.delete,
  mark.jump.
* **Depends on:** history, locations.
* **Model:** sonnet.
