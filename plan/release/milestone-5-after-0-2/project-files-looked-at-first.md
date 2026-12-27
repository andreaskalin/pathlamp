# A project's own settings files cannot stop pathlamp

As a reader of a repository I have just cloned
I want pathlamp to look at `.editorconfig`, `.gitignore` and the like before it reads them
so that nobody can take my computer's memory with a link.

## Refinement

* **Found 2026-12-27** by the review of process-substitution-opens, and followed up; older, by reading 0.1.0 and 0.2.0
  have it. **First in the queue: security.** git stores symbolic links, so a clone can hold these:
  * `.editorconfig` that is a link to `/dev/zero`: opening any file of the directory reads without end, until the
    memory is gone (seen with a limit of 4 GB: 1.8 s to the abort).
  * `.gitignore` the same: `search.tree`, and so the file finder.
  * A pipe of either name (an unpacked archive can hold one; git cannot) holds the main loop for ever.
* Others that pathlamp reads by a name that it knows and nobody typed, to be looked at one by one: `.ignore`,
  `.git/info/exclude`, git's global excludes, `.git/config`, `.git/HEAD` and what else pathlamp-git reads, a tags file,
  the files that the index walks over (`fs::read` in `crates/pathlamp-core/src/index.rs`), images whose size is asked,
  the recipes and configuration of a project, if any are read. pathlamp's own configuration belongs to the reader:
  there a link is theirs, but a directory or a device should give an error and not a hang.
* **Settled:** one helper reads such a file: a regular file, links followed, looked at before it is opened and again
  on the open handle, so that an exchange between the two does not matter; opened so that a pipe does not wait;
  at most 1 MB for `.editorconfig` and the ignore files. What is refused counts as not there, with one message on
  the status line or standard error that names the file. A library that opens such files itself (the `ignore`
  crate) is given the text by us, or is kept from the file.
* `fs.classify` of a path that leads to a pipe, a socket or a device says so and does not open it.

* **Settled after the tests, 2026-12-27** (the test writer's list of every file that is opened and that nobody typed
  is in the exceptions of the xtask check `opened-files`, each with its reason):
  * A directory, a dangling link or a loop of such a name counts as no file, without a message. An ordinary
    `tags` file has no limit here and no message: large ones are usual.
  * A message goes to standard error, once for each file and session; in the viewer to the status line. In a served
    session it is standard error too.
  * git reads its own files itself: links to devices end at once there. A pipe `.git/info/exclude` holds a
    `git.*` job, which can be cancelled, and no clone can bring one: left as it is.
  * The symbol index leaves out a file above the size at which `search.tree` leaves one out by default. The check
    `opened-files` covers pathlamp-search too.
  * What reads `.editorconfig`, the ignore files and `fs.classify` is in pathlamp-fs and stands on its own, so that a
    patch release from the tag v0.2.0 can take it.

* **Settled after the review, 2026-12-27.** The walk gives what it gave (15,000 requests on 837 random trees against
  `main`), and links to devices are closed. Mended here besides; git and `.editorconfig` have stories of their own
  (git-runs-nothing-of-a-project, editorconfig-in-bounded-time):
  * **Ignore files** are read to 128 KiB, not 1 MiB: a file of 1 MB with star patterns took 2.5 s and 720 MB to
    compile. A line longer than 4,096 bytes, or with more than 32 open braces, is passed over: `{a,` 16,000 times
    overflowed the stack and aborted the viewer. What is above the limit is left out with the message.
  * **A file with no size that has no end:** `/proc/self/pagemap` is a "regular" file. One whose size is said to be 0
    and that gives more than 16 MiB is refused, by `doc.open` as well as by the helper: "has no end that
    pathlamp can see". The readers without a limit (`providers`, the watcher) get this one.
  * **A file that another process holds a lease on** (Samba, NFS) is waited for, as before: the open without waiting is
    tried again for up to two seconds, and then the file counts as not to be opened, with an error where one is given.
  * **The message:** at most ten files by name in a session, then one line that says how many more.

* **Settled after the second tests, 2026-12-27:** the ignore files that one walk reads are at most 1 MiB together; what
  comes after that is left out with the message (20 directories with a file at the limit took 9 to 13 s in a debug
  build). A walk waits at most two seconds for all leases together. The 16 MiB of a file that says it has no size
  hold for regular files only: a pipe has the size 0 too. `/proc` files may refuse a read whose length is not
  a multiple of eight: what is read to see whether there is more is asked for in whole blocks.

## Acceptance criteria

- [x] Opening a file, the file finder, a search in the project, a directory list, the outline and the symbols of a
      project answer in a second when `.editorconfig`, `.gitignore`, `.ignore`, `.git/info/exclude` and `tags` are
      links to `/dev/zero`, to `/dev/tty` or to a pipe, are pipes, or are ordinary files of 100 MB, also in a parent
      directory; the rest of the settings holds, and one message says which file was left out.
- [x] A test fails when a new place in pathlamp-fs, pathlamp-git, pathlamp-index or pathlamp-core opens a file without
      the helper and is not on a list with a reason.
- [x] Settings through an ordinary link to a regular file hold as before.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-core, pathlamp-platform, perhaps pathlamp-git and pathlamp-index. **Split roles**
  (P100). After process-substitution-opens and links-to-a-pipe, whose helpers it shares.
* **Points:** 5. **Model:** opus.

**Verified 2026-12-27** by the orchestrating session: 19 red commits proven. Two opus reviews; the second found nothing in the helper itself, and what it found in `tags` and ignore files is the story tags-and-ignores-in-bounds. Full `ci` of the joined branch at 74b758ec: 12,144 tests passed, none failed. Not tried: Windows, macOS.
