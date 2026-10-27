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

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The listing: `commands/dir.rs::list_sorted(path, &DirView)`
    (`codeless_fs::list` with the view's `hidden`, then
    `codeless_nav::sort_entries` with its sort and reverse);
    `Open::directory_view(parent)` when the parent is open, else
    `DirView::default()` (dotfiles off, by name, directories first);
    `codeless_nav::parent_directory(path)`.
  * Opening the neighbour: `commands/nav.rs::readable_file(open,
    threshold, file, path)` (an image is reported, a binary file
    refused with 1003 `fs.binary_file`, anything else loaded), then
    `Open::jump(document, START)`, which pushes the history and sets
    `'`: exactly `dir.enter`'s file branch.
  * `codeless_fs::classify` and `codeless_fs::is_image` for what to
    step over; `dir.find`'s `Way` for `direction`;
    `Error::nothing_to_do` for 1002; `dir.rs::GoResult { location }`.
* **What the story got wrong or left open.**
  * Files only (milestone question 4). The listing has directories
    first; a directory as a neighbour would open as a directory
    document and end the flipping, and an image or binary entry would
    be an error 1003 that strands the reader. `dir.sibling` steps over
    directories and over entries `classify` calls binary or `is_image`
    calls an image (the extension decides for nearly all; a sniff
    reads 8 KiB), to the next entry that opens as a document. No wrap:
    past the last such entry, or before the first, 1002
    `dir.no_sibling`.
  * The order is the parent's open directory document's when it is
    open (its `dir.sort` and hidden state), else `fs.list`'s default:
    stepping agrees with what the reader sees in the pane.
  * The current document must be a file on disk: a directory,
    `results`, help or stdin document is 1003 `dir.not_a_file`; no
    document is 1001 `nav.no_document`. A current dotfile is listed
    with hidden on, so that it is found; a current file no longer in
    the listing (deleted meanwhile) is 1001 `dir.no_entry`.
  * It returns the `location`, as `dir.enter` does; the table's `—` is
    the orchestrator's to correct (question 10). Cursor memory is left
    alone: `dir.up` from a file lands on the file itself.
  * Pure part: a private `sibling_of(entries, name, direction,
    opens)` in `dir.rs` with unit tests beside `filter` and `resize`;
    no new codeless-nav export, so this story and quick-go do not meet
    in `codeless-nav/src/lib.rs`.
* **Files touched:** `crates/codeless-core/src/commands/dir.rs`; tests
  `crates/codeless-core/tests/dir_sibling.rs` and
  `crates/codeless/tests/dir_sibling.rs` (new).
* **Split roles:** none.
* **Points:** 2, unchanged.
* **Model:** sonnet, not haiku: the stepping-over rule, the hidden rule
  and the three error kinds are the kind of branches a haiku brief
  drops.

## Acceptance criteria

Revised on 2026-10-18: files only, the error kinds, the location
returned.

- [x] `dir.sibling direction=next` while viewing `a.md` in a directory
      of `a.md`, `b.md` and `sub/` opens `b.md`, with no directory
      document having been opened first, and returns the location.
- [x] `dir.sibling direction=prev` from `b.md` returns to `a.md`.
- [x] `dir.sibling direction=next` on the last file is 1002
      `dir.no_sibling`, and `prev` on the first the same; a directory
      entry, a `.png` and a binary file between two text files are
      stepped over.
- [x] `dir.sibling` pushes the file it moved from onto history;
      `nav.back` returns to it.
- [x] From a directory or `results` document: 1003 `dir.not_a_file`;
      with no document: 1001.
- [x] `codeless ctl dir.sibling direction=next` (black box, over the
      socket) matches the milestone demo.

## Execution notes

* **Crates:** codeless-core (it calls codeless-fs and codeless-nav,
  which do not change).
* **Commands:** dir.sibling.
* **Depends on:** listing, classify, up-and-enter (nav/milestone-3),
  nav/milestone-1 (history).
* **Model:** sonnet.

## As built (2026-10-27)

* `dir.sibling` in `crates/codeless-core/src/commands/dir.rs`: pure
  `sibling_of(entries, name, way, opens)` (unit tests in a `tests`
  module there) and `sibling(open, threshold, way)`. Result is
  `{ location }`. As adjusted: order from the parent's open directory
  view, else default; a current dotfile lists with hidden on, other
  files with the view's hidden state (so from `a.md`, a hidden file
  is not a neighbour when hidden is off).
* Errors: 1001 `nav.no_document`, 1001 `dir.no_entry`, 1002
  `dir.no_sibling`, 1003 `dir.not_a_file` (directory, results, help,
  or a document with no parent directory such as stdin).
* Tests: `crates/codeless-core/tests/dir_sibling.rs` (dispatcher) and
  `crates/codeless/tests/dir_sibling.rs` (black box over ctl).
* Drift: the sorted command lists in `crates/codeless-core/tests/commands.rs`,
  `crates/codeless-core/tests/discover.rs` and
  `crates/codeless/tests/run.rs` each gained `dir.sibling` (one line;
  expect a merge touch with other stories adding commands). No keys
  added (the story asks for none).
