# Enter in a directory document

As a reader
I want `enter` on an entry of a directory shown in the document area
to open it
so that a link to a directory is not a dead end.

## Refinement

* `docs/decisions.md`, P33. A directory reached by following a link
  (or `codeless DIR`) is shown in the document area, where `enter` is
  `view.follow`; with no focused link it is error 1002
  `view.no_link`, so `enter` does nothing visible.
* `view.follow` with no focused link, while the current document is a
  directory, calls `dir.enter` on the entry under the cursor and
  returns its result. A focused link still wins.
* The dir pane is unchanged (its `enter` is `dir.enter` already).

## Acceptance criteria

- [ ] After following a link to a directory, `keys.feed keys="j"` then
      `keys.feed keys="enter"` opens the entry on the cursor's line,
      and `nav.back` returns to the listing on that entry.
- [ ] `view.follow` with a focused link in a directory document follows
      the link, as before.
- [ ] `view.follow` with no focused link in a markdown document is
      still error 1002 `view.no_link`.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** view.follow (extended).
* **Depends on:** tui/milestone-3, nav/milestone-3 (up-and-enter).
* **Model:** sonnet.
