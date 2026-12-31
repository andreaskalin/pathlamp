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

- [ ] For each kind of state (bookmarks, visited files, search history): a file that is no JSON, or JSON of another shape, is there afterwards under the other name with the same bytes, and the reader is told once.
- [ ] A file without permission to read is left as it is, and the write is refused with an error that names it.
- [ ] Two sessions at once lose neither file.

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-platform. Test-first; a fresh reviewer.
* **Points:** 2. **Model:** sonnet.
