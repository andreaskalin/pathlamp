# A state file that cannot be read is put aside, not written over

As a reader with bookmarks
I want a damaged file of them to be kept and told of
so that I can mend it by hand and do not lose them without knowing.

## Refinement

* **Found 2026-12-31** by upgrade-from-0-2-2; 0.2.2 and older do the same. `state::read` (`crates/pathlamp-core/src/state.rs`) takes a file that is missing, cannot be read or is no valid JSON as empty, and the next write replaces it. For the visited files that is the next file opened, for bookmarks the next one set.
* pathlamp writes each file beside itself and renames it, so it does not damage one itself; a full disk, another program or a newer version's format may.
* **Settled:** only a missing file is empty. One that is there and cannot be parsed is renamed to `<name>.json.damaged` before the first write (an older one of that name stays, and the new one gets a number), and the status line says so once, with the path. One that cannot be read (no permission, an I/O error) is not written over at all: the command that would write says why not. `pathlamp run` says it on standard error.
* Reading alone renames nothing.

## Acceptance criteria

- [x] For each kind of state (bookmarks, visited files, search history): a file that is no JSON, or JSON of another shape, is there afterwards under the other name with the same bytes, and the reader is told once.
- [x] A file without permission to read is left as it is, and the write is refused with an error that names it.
- [x] Two sessions at once lose neither file.

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-platform. Test-first; a fresh reviewer.
* **Points:** 3 (2 before the review). **Model:** sonnet.

**Verified 2026-12-31.** `crates/pathlamp-fs/src/kept.rs` reads and writes the three kinds of files.

* **Otherwise than settled:** the damaged file is copied under the other name, not renamed, so that a good file another session has just written is never moved away. The second is `.json.damaged.2`. The same bytes are copied once.
* The `bookmark.*` commands fail when the file cannot be read; a visit or a search only tells, since opening a file must not fail for it.
* **After the review:** a search was listed twice after a damaged history; a write that fails (a full disk) is told of, once for each file and reason; the messages say what stands in the file's place.
* **Left:** two sessions that copy the same damage at the same moment may make two copies. What two sessions add is still written over by the last: sessions-keep-each-others-state. A full disk was tried with a limit on the file size only.
