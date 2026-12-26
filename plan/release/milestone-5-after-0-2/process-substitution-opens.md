# `pathlamp <(command)` shows what the command prints

As a reader at a shell
I want to look at the output of a command as a file, `pathlamp <(git show HEAD:a.md)`
so that two outputs can be opened side by side in one viewer, as in `less`.

## Refinement

* **Found 2026-12-26** by the test writer of links-to-a-pipe; older. The viewer, `doc.open` and `nav.goto` say
  `doc.not_found` of `/dev/fd/63`: by reading, `canonicalize` follows the link in `/proc` to `pipe:[…]`,
  which is no path. `render` and `doc.parse` work, since they only read.
* A named pipe can be typed and opened, but one without an extension that `classify` knows is read twice, to
  tell what it is and to load it: the second read waits for ever (seen with two files on the command
  line).
* **To settle before the tests:** a pipe can be read once. So it is read by one reader into a document that is
  no file, as standard input is (`-`): no reload, no watcher, closed for good (P103), its name as typed.
  Whether it streams like `-` or is read to its end by a job; the main loop does not wait for it.
* **Also here:** a file that is replaced by a pipe while it is open: `nav.back`, `nav.jump`, `doc.reload` and the
  watcher read the path again and wait. They say what it is, as links-to-a-pipe does.

## Acceptance criteria

- [ ] `pathlamp <(command)`, two of them, and a named pipe with and without an extension open in the
      viewer; keys are answered while the command has not ended.
- [ ] The pipe is opened once.
- [ ] A document whose file has become a pipe is not read again, and the message says why.

## Execution notes

* **Crates:** pathlamp-core, pathlamp, pathlamp-fs. **Split roles** (P100). After links-to-a-pipe.
* **Points:** 3. **Model:** opus.
