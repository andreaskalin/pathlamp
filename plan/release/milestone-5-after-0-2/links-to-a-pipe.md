# A link to a named pipe or a device does not hold pathlamp

As a reader or a script
I want an answer about a link that leads to a pipe
so that a document cannot make pathlamp wait for ever.

## Refinement

* **Found 2026-12-25,** seen on Linux: `pathlamp run doc.links check=true` on `[a](p.md#x)`, where
  `p.md` is a named pipe, never ends: `has_heading` reads the whole file. By reading,
  `nav.follow` to a pipe blocks too, and `classify` opens a file with an unknown extension
  before `refuse_device` has run (a device).
* `refuse_device` lets a pipe through on purpose, for `pathlamp <(command)`: a path the reader
  typed. A target from a document is another matter: only a regular file or a directory.

* **Settled 2026-12-26:** the error is the one for a device, 1004 `doc.unreadable`, with what it is: "is a named
  pipe", "is a socket", "is a device". `doc.links check=true` says `broken` of such a link, with or without a
  heading: it cannot be followed. The same goes for an implicit link in source text, an image (whose size is
  read from the file), a link through a symbolic link, and Enter on such an entry in a directory list,
  which nobody typed either. Whoever wants the pipe types its path or `doc.open`s it.

## Acceptance criteria

- [ ] `doc.links check=true` and `nav.follow` answer at once for a link to a named pipe, a
      socket and a device, with an error that says what it is; nothing is opened.
- [ ] `pathlamp <(command)` and a typed path to a pipe work as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
