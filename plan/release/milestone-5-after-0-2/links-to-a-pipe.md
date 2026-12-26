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

* **Settled 2026-12-26:** the error is the one for a device, 1003 `doc.unreadable`, with what it is: "is a named
  pipe", "is a socket", "is a device". `doc.links check=true` says `broken` of such a link, with or without a
  heading: it cannot be followed. The same goes for an implicit link in source text, an image (whose size is
  read from the file), a link through a symbolic link, and Enter on such an entry in a directory list,
  which nobody typed either. Whoever wants the pipe types its path or `doc.open`s it.

* **After the first tests:** a list that the reader made by typing the paths (`pathlamp a b`) is not refused.
  `dir.sibling` and `dir.preview` look into neighbours that nobody typed: they pass over a pipe, a socket
  and a device, or say what it is, without opening it. That `pathlamp <(command)` does not work in the
  viewer today is a story of its own: process-substitution-opens.

## Acceptance criteria

- [x] `doc.links check=true` and `nav.follow` answer at once for a link to a named pipe, a
      socket and a device, with an error that says what it is; nothing is opened.
- [x] A step to the next file in a directory and a preview do not open one either.
- [x] `pathlamp render <(command)` and a typed path to a pipe work as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

**As built:** One refusal, `refuse_special` in `commands/doc.rs`, asked before a target is opened; `pathlamp_platform::fs::special` says what a file is.

**Verified 2026-12-26:** The red commits proven with the new `red`. A file exchanged for a pipe between the look and the read is still opened, as with devices before. Full `ci` with nine other stories: passed at 5278ce08 at the first try, 461 s.
