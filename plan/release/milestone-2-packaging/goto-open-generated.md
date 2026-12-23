# nav.goto finds an open document that has no file

As a script author
I want `nav.goto` to take the path `doc.info` gives for a results list or
the help
so that I can go to a line in it, as `doc.open` can show it.

## Refinement

* **Found 2026-12-23** by the test writer of
  replaced-results-and-abort-place; older.
* With a results list open, `doc.open` and `doc.info` with its path (such as
  `results:filter_lines:...`) give the list. `nav.goto` with the same path
  takes it as a relative file path: error 1001, with the working directory's
  or the current document's name before it.

## Acceptance criteria

- [ ] `nav.goto` with the path of an open results list, help document or
      git document goes to the line given in it; a path that is not open is
      a file path as before, and a closed one is an error.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.

## Test writer's notes

* Tests: `crates/pathlamp-core/tests/goto_open_generated.rs`.
* With a document such as `help:keys` open and a file of that name beside
  the current document, `doc.open` gives the open document (it looks among
  the open ones before the disk), so `nav.goto` must too. `./help:keys`
  stays the file.
* A closed results list is 1001 `doc.not_found` today from both commands;
  only code and kind are compared, not the path in the message.
* An open directory already works by its absolute path. A closed directory
  is left out: `doc.open` lists it again and does not refuse it.
