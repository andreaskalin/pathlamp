# A file that changes while its links are looked for gets its new links

As a reader of a file that an agent is writing
I want the paths and names in the new text to be links
so that I can follow them without opening the file again.

## Refinement

* **Found 2026-12-28** by the test writer of document-shared-with-the-view; older. When a markdown file is reloaded while the job that looks for links still works on the text before, the viewer shows no links that
  the new text has, until something asks `doc.links` again or the file changes once more.
* Cause, by reading: `start_detection` (`crates/pathlamp-core/src/commands/doc.rs`) does nothing while a job runs for the path, also when that job is of another revision; and the viewer asks once for each edition.
* **Settled:** when the job that ran was of an older revision, the ask that came meanwhile is carried out when it has ended (or at once, the old job being cancelled): the client need not ask again. A script that waits for
  `doc.links` with `complete: true` must not wait for ever. One job at a time for a path, as now; many reloads in a row start one more job and not one for each.
* `crates/pathlamp-tui/tests/document_shared_guards.rs` asks `doc.links` once more in that case, with a comment: that goes with this story.

## Acceptance criteria

- [ ] After a reload while the job is held at a gate, and the gate opened, the viewer shows the links of the new text with no further command; also after several reloads, and after a reload to a text without links.
- [ ] As many jobs run as said above (counted).

## Execution notes

* **Crates:** pathlamp-core, perhaps pathlamp-tui. **Split roles** (P100). After document-shared-with-the-view (merged).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
