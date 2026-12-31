# A device's name typed as a file is a file, or is not there

As a reader on Windows
I want `pathlamp con` to say that there is no such file
so that it does not wait for the console.

## Refinement

* **Found 2026-12-25** while mending windows-plain-paths; by reading, not tried.
* `doc.open path=con`, and probably `pathlamp con`, do not go through `resolve_path`, which
  uses `paths::typed` for this. The same for `nul`, `aux` and `com1`.
* An absolute plain path (`C:\proj\con`) stays as Windows reads it.

## Acceptance criteria

- [ ] On the Windows runner: `pathlamp run doc.open path=con` and `pathlamp con` end at once
      with "not found" where there is no such file, and show the file where there is one.

## Execution notes

* **Crates:** pathlamp-core, pathlamp. **Split roles** (P100).
* **Points:** 1. **Model:** sonnet.
