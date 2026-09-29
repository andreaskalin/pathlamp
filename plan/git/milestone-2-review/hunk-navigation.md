# Moving between hunks

As a reviewer of agent-written code
I want to jump straight from one changed hunk to the next
so that I do not have to scroll past unchanged context to find what
matters in a long diff.

## Refinement

* Uses `view.goto target=hunk direction=next|prev`, the same command
  that moves between headings, links and search results
  (`docs/command-api.md`, "Moving between things"). It operates on the
  current document when it is of kind `diff`. No new command name is
  introduced.
* A hunk, for this purpose, is one block of the `diff` document from
  the diff-document story. "Next" moves to the start of the next
  block in source order; "prev" to the start of the previous one.
* At the last hunk, `direction=next` leaves the position unchanged
  and returns error code 1002 (nothing to do), the same convention
  `nav.back` uses when history is empty — not a wraparound and not a
  crash.
* Calling `view.goto target=hunk` on a document that is not a `diff`
  document returns error code 1003 (not permitted), since there are
  no hunks to jump between.
* Out of scope: any key binding — this story proves the command
  works through the dispatcher; binding it to a key is a tui-track
  concern.

## Acceptance criteria

- [ ] On a fixture `diff` document with three hunks, starting at the
      first hunk, `view.goto target=hunk direction=next` twice lands on
      the third hunk's block id.
- [ ] From the last hunk, `view.goto target=hunk direction=next` returns
      error code 1002 and leaves the position at the last hunk.
- [ ] From the first hunk, `view.goto target=hunk direction=prev`
      returns error code 1002.
- [ ] `view.goto target=hunk` against a currently open `text` document
      (not a diff) returns error code 1003.
- [ ] `codeless ctl view.goto target=hunk direction=next` against a
      running session with a diff open moves the reported cursor
      position to the next hunk's first line, exercised through the
      command line.

## Execution notes

* **Crates:** codeless-git, codeless-core.
* **Commands:** `view.goto` (the `hunk` target).
* **Depends on:** diff-document.
* **Model:** sonnet.
