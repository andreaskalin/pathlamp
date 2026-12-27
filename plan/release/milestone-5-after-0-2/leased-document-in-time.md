# A document that another program holds a lease on does not hold the viewer

As a reader of files that a file server shares
I want pathlamp to go on when the server does not give a file back
so that opening or reloading it cannot stop the viewer.

## Refinement

* **Found 2026-12-27** by the review of project-files-looked-at-first; older. A document is opened by an open that waits
  (`read_bytes` in `crates/pathlamp-core/src/commands/doc.rs`), since the reader may have typed the name of a pipe. When
  another process holds a lease on the file and keeps it, that waits on the main loop until the system takes the lease back,
  45 seconds as Linux is set. The settings files and what a walk finds are waited for at most two seconds.
* **To settle:** a regular file is opened without waiting and tried again for a while, as the helper does, and then
  is an error that says why; or the open is done by a job. A pipe that the reader typed is waited for as now.

## Acceptance criteria

- [ ] `doc.open` and a reload of a file whose lease is kept answer within some seconds with an error that names the reason,
      and the viewer goes on; the document that was there stays.
- [ ] A lease that is given back is waited for, and the document opens without a message.
- [ ] A pipe that the reader typed opens as before.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-platform. **Split roles** (P100). After tags-and-ignores-in-bounds, whose test helper
  for leases it uses.
* **Points:** 2. **Model:** opus.
