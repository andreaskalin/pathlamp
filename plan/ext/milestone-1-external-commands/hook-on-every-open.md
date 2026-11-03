# A `doc.opened` hook runs however the file was opened

As a reader with a `doc.opened` hook
I want it to run for every file I open, from the directory pane, a
link, the file finder or a results list, not only through `doc.open`
so that a hook sees what I read.

## Refinement

* **Found** in ext 1's demo with Andreas (2026-10-31): the hook logged
  the file named on the command line and nothing for the Rust files
  opened afterwards in the viewer. Reproduced by the orchestrator on a
  headless session: `doc.open` runs the hook each time (three files,
  three `hook:doc.opened` jobs), `nav.goto path=Cargo.toml` opens the
  file and runs none.
* **Cause:** `doc.opened` is published only by the `doc.open` command
  (`crates/codeless-core/src/commands/doc.rs`, its handler). `nav.goto`,
  `dir.enter`, `nav.follow`, the finders' accept and the results lists
  open a document by another path and publish nothing. So the bug is
  in the event, not the hooks: every subscriber of `doc.opened` misses
  those opens.
* **The fix:** publish `doc.opened` (`{path}`) where a document enters
  the open set, whichever command put it there, once per entry. Going
  back to a document that is still open is no open and publishes
  nothing; one that was closed and opened again publishes again. If
  the code has no single place where a document enters the open set,
  find the smallest one that covers the commands above, and list in
  "As built" which commands publish it.
* Check the other `doc.*` events the hooks list (`doc.closed` in
  particular) for the same gap; fix a gap of the same kind here, and
  report anything larger.
* **Also, from missing-program-warning (2026-10-31):** the viewer
  subscribes to `user.finished` (`user_output::subscribe`, called from
  `crates/codeless-tui/src/front_end.rs`) only after the first file is
  open, so what the first file's `doc.opened` hook comes to (its
  status, or `hook:doc.opened: program missing`) never reaches the
  status line. Subscribe before the first open, with a test.
* `docs/configuration.md` (Hooks) names the events; say there that
  `doc.opened` comes for every open. The contract change, if any, is
  the orchestrator's.
* Test first: a `red:` commit that shows the bug, then the fix.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] `nav.goto` to a file not open, `dir.enter` on a file entry and
      `nav.follow` of a link to a local file each publish one
      `doc.opened` with the file's path; command level, through
      `dispatch`.
- [x] Moving to a document that is already open publishes none.
- [x] Black box: a viewer with a `doc.opened` hook runs it for a file
      opened from the directory pane (`-`, then `enter`), as the
      existing `viewer_hooks.rs` tests start it.

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`, `commands/nav.rs`,
  wherever documents enter the open set), codeless (tests).
* **Commands:** none new.
* **Depends on:** none; after doc-text-results-id (both edit
  `commands/doc.rs`).
* **Model:** sonnet.

## As built

* `doc.opened` comes from one place: `Open::insert` records each file
  or directory that enters the open set (`Open::take_entered`), and the
  session publishes them after every command, key and job follow-up,
  before the hooks run (`commands::publish_entered` in `session.rs`; a
  hook's own follow-up publishes inside `hooks::attributed`, so the
  event is caused by that hook). `doc.open` and `dir.open` publish
  their own, as before, and take theirs. So every command that opens a
  document publishes it: `nav.goto`, `nav.follow`, `dir.enter`, the
  finders, results lists, bookmarks, and going back to a document that
  was closed. Standard input, results and help are not entries.
* A directory listed afresh while it is open (`dir.up` to an open
  parent, `dir.open` again) is no new open: added by the orchestrator
  in review, with its own red commit.
* `doc.closed`: only `doc.close` takes a document out of the open set,
  and it publishes; no gap of the same kind.
* The viewer subscribes to `user.finished` before the first open
  (`Viewing::open`), so the first file's hook outcome reaches the
  status line.
* Verified by the orchestrator: `cargo xtask ci` green (one run hit a
  SIGSEGV in `codeless-index`'s tree-sitter tests, code this story
  does not touch; reproduced on main's code, 1 in 64 runs: story
  release 2 tree-sitter-segfault), red 3 of 3, `cargo xtask stress`
  10 of 10.
