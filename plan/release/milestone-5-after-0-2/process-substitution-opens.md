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
* **Settled 2026-12-26.** In a session that streams (the viewer, `serve`) a path that somebody typed and that
  leads to a pipe (a named one, `/dev/fd/N`) is streamed as `-` is, by the same code:
  * One reader thread opens it, once, and reads it: a pipe that nobody writes to yet shows an empty document,
    and keys are answered. `doc.info` has `complete`; `doc.reload`, `doc.close` and opening it again do what
    they do for `-` (what has arrived is shown; it is not read a second time).
  * The document's path is the one typed, made absolute, its last step not followed. Its kind is told by that
    name, and where the name says nothing by the first text, as for `-`.
  * It is no file: no watcher, no bookmark (1003 `doc.not_a_file`), and closed for good in the history (P103).
  * Several pipes are open beside each other and beside `-`. `/dev/stdin`, `/dev/fd/0` and `/proc/self/fd/0` are `-`.
  * In a session that does not stream (`pathlamp run`, `render`) it is read to its end, once, as now.
  * What nobody typed stays refused (links-to-a-pipe). A socket or a device stays refused, typed or not.
* **Also here:** a file that is replaced by a pipe while it is open: `nav.back`, `nav.jump`, `doc.reload` and the
  watcher read the path again and wait. They say what it is, as links-to-a-pipe does.

* **Settled after the tests, 2026-12-27:**
  * A command that only reads a path gives 1001 `doc.not_open` for a pipe that is not open, in a session that
    streams, as for `-`. `-F` treats a pipe as standard input. In `pathlamp run --batch` `/dev/stdin` is `-`, and
    a named pipe is opened again when it is asked for again.
  * `mark.jump` and `bookmark.jump` to a file that has become a pipe are refused as `nav.back` is.
  * On the command line `/dev/stdin` beside other files is the usage error that `-` is there.
  * The path is made absolute and nothing in it is followed: `/dev/fd/63`, though `/dev/fd` is a link on Linux.
  * Relative links in a named pipe go from its directory, as in a file; in one under `/dev/fd` or `/proc` from the
    working directory, as in `-`.
  * The kind of a name that says something is that of a file so named, `p.unknownext` being text; a name without an
    extension says nothing, so there the first text decides.
  * `git.diff`, `git.blame`, the editor, `user.open_with` and `dir.sibling` do with a pipe what they do with `-`.

* **Settled after the review, 2026-12-27:** a pipe is known by device, inode and time of creation as well: by another
  path (a link, `..`) it is the same document under its first name, and any path to standard input's own pipe
  is `-`. Another pipe under the name of one that has ended is read anew. When the path becomes a file or a
  directory the stream is let go of, its thread ends at its next read and the pipe is closed. The moves
  that nobody typed (the next match, the file finder, leaving the directory pane, `user.follow`) ask
  `check_untyped` first; the directory pane then stays, with the message.

## Acceptance criteria

- [x] `pathlamp <(command)`, two of them, and a named pipe with and without an extension open in the
      viewer; keys are answered while the command has not ended.
- [x] The pipe is opened once.
- [x] A document whose file has become a pipe is not read again, and the message says why.

## Execution notes

* **Crates:** pathlamp-core, pathlamp, pathlamp-fs. **Split roles** (P100). After links-to-a-pipe.
* **Points:** 5. **Model:** opus.

**Verified 2026-12-27** by the orchestrating session: The red commits were proven and the review done by the 0.3 session; d9965afb, made after it, was proven on the joined branch. Joined with project-files-looked-at-first: a pipe that is typed is shown, one that is found is not opened. Full `ci` of the joined branch at 74b758ec: 12,144 tests passed, none failed.
