# Next and previous file

As a reader
I want to step to the next or previous file in the same directory
without opening the directory pane
so that I can flip through a series of files the way a file
manager's next/previous key does.

## Refinement

* `dir.sibling { direction: next | prev }` moves the currently open
  document to the next or previous entry in its containing
  directory's listing, without requiring a `directory` document to be
  open at all.
* Order follows the same sort `fs.list` uses (directories first,
  natural order, case-insensitive); the containing directory is
  listed via `fs.list` if it is not already open as a `directory`
  document.
* Does not wrap: `direction=next` on the last entry, or
  `direction=prev` on the first, returns error 1002 — stepping is
  sequential, unlike `dir.find`'s wrap-around, which is a search
  behaviour, not a stepping one.
* This is a jump: it opens a different document, so it pushes history
  through the shared push function from milestone 1.

## Acceptance criteria

- [ ] `dir.sibling direction=next` while viewing a file opens the
      next file in its directory's listing order, with no directory
      document having been opened first.
- [ ] `dir.sibling direction=prev` from the second entry in a
      directory returns to the first.
- [ ] `dir.sibling direction=next` on the last entry in a directory
      returns error 1002.
- [ ] `dir.sibling` pushes the file it moved from onto history;
      `nav.back` returns to it.
- [ ] `codeless ctl dir.sibling direction=next` exercises the command
      through the command line, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav, codeless-fs, codeless-core.
* **Commands:** dir.sibling.
* **Depends on:** listing (nav/milestone-3), nav/milestone-1
  (history).
* **Model:** haiku.
