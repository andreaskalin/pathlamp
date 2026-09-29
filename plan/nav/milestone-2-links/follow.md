# Following links

As a reader
I want to follow a link by its id and come straight back
so that I can chase a reference without losing where I was.

## Refinement

* `nav.follow { link: LinkId }` looks up `link` (`l17`-shaped, per
  `docs/architecture.md`'s document model) in the currently open
  document's link table, resolves its target with `fs.resolve` from
  the `resolve` story, and opens the result.
* `link` must belong to the currently open document; an id from a
  different document, or an id that does not exist, returns error
  1001.
* Opening the result reuses `nav.goto`'s open-if-needed and
  push-history behaviour from milestone 1, so a jump to a different
  file behaves exactly like `nav.goto` to that file's resolved
  position.
* A link whose target is an anchor in the *same* document (no path
  component, or the same path as the one already open) is a jump
  within it: the cursor moves, history is pushed, but the document is
  not reopened or reparsed.
* A link whose target does not resolve (`fs.resolve` reports `exists
  = false`) is an error here, unlike the passive reporting in
  `link-check`: the reader actively asked to go there, so `nav.follow`
  returns error 1001 rather than doing nothing.
* Out of scope: what happens when the target is a directory, a binary
  file or an image — `target-kinds`. What happens when the target is
  an external URL — `external-urls`.

## Acceptance criteria

- [ ] `nav.follow link=l1` on an explicit link to another file opens
      that file at the link's target position.
- [ ] Following a link to an anchor (`#slug`) within the currently
      open document moves the cursor without changing the document's
      revision (no reload).
- [ ] `nav.follow` pushes the location it was called from onto
      history; `nav.back` afterwards returns to it.
- [ ] `nav.follow link=l99` on an id absent from the current
      document's link table returns error 1001.
- [ ] `nav.follow` on a link whose target does not resolve returns
      error 1001.
- [ ] `codeless ctl nav.follow link=l1` followed by `codeless ctl
      nav.back` round-trips through the command line, matching the
      milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-core.
* **Commands:** nav.follow.
* **Depends on:** resolve, nav/milestone-1.
* **Model:** sonnet.
