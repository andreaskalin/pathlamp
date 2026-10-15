# Reload on change

As a reader
I want an open document to reload automatically, debounced, when the
underlying file changes
so that I can watch a file an agent is rewriting without doing
anything myself.

## Refinement

* File watching uses `notify` (already in the approved stack), with
  a debounce window so rapid consecutive writes — an editor's
  atomic-rename save, or an agent rewriting a file line by line —
  coalesce into one reload instead of one per write. Document the
  chosen debounce value (for example 100 ms) when implementing:
  short enough that a reader watching a live rewrite does not feel
  lag, long enough that a multi-write save completes first.
* `doc.reload` (layer 2, a session command, since the document is
  already open) re-parses the file and produces a new revision —
  `Document.revision` increments, per the document model — replacing
  the in-session document. History and marks pointing at the old
  revision are left for the `re-anchor` story to fix up; this story
  only bumps the revision and fires the event.
* Event `doc.reloaded` fires with the new revision after a
  successful reload, following the command API's event-naming
  convention (past tense, same namespace as the command).
* A reload triggered by the watcher and one triggered explicitly via
  `doc.reload` from a script go through the same code path and fire
  the same event, so a script polling `doc.reload` behaves
  identically to an automatic reload.
* Reloading a file that has been deleted and not recreated reports a
  not-found error (code 1001) rather than crashing the session.

## Adjusted (2026-10-15, against the code)

The story is of 2026-09-27; core 2 to core 5, nav 4 and code 2 have
been built since. Checked against `main` at `96a4297`.

* **What exists and is reused.** Nothing watches a file yet, and
  `notify` is in no `Cargo.toml`: it is named in the stack table of
  `docs/architecture.md` (CC0-1.0, in `deny.toml`'s allow list) and
  nowhere else. The main loop is `crates/codeless-core/src/runtime.rs`:
  one channel of `Event`s (`Key`, `Command`, `Line`, `Resize`,
  `Resumed`, `JobFinished`, `Mouse`); `Runtime::sender()` hands a
  sender to any thread, and `Runtime::new` gives the session a closure
  to post with (`Session::set_job_waker`): that is the pattern for the
  watcher. The open documents are `commands/open.rs::Open`
  (`Vec<Document>` keyed by resolved absolute path, the current path,
  the `Location`, the generation, history, marks, per-path search
  matches with the revision they belong to). `Open::replace_derived`
  already replaces the current document in place keeping the line and
  raising the generation (the help and the search documents use it);
  `replace_directory` bumps `revision`. `commands/doc.rs::parse(path,
  threshold)` reads and parses a file by its kind, with the
  `.editorconfig` tab width; `read` gives `1001 doc.not_found` for a
  missing file. Every store keyed by `(path, revision)` re-triggers by
  itself on a new revision: the highlighting job (`highlight.rs`,
  `first_ask`), the implicit links (`links.rs`), and in the viewer
  `tokens.rs`, `implicit.rs`, `toc.rs` and `view::follow`'s identity;
  the search matches of the old revision are dropped
  (`Open::highlights`). The event bus publishes on the main thread
  (`bus.publish("doc.opened", …)` in `doc.open`), and `doc.reloaded`
  is in `docs/command-api.md`'s event list; `doc.reload` (`path?`,
  result the new `revision`) is in `docs/command-signatures.md`, owner
  markdown 5. Error 1001 is "not found", so a deleted file is `1001
  doc.not_found` as `read` gives it today.
* **What the story got wrong.** The crates: `codeless-markdown` and
  `codeless-model` are not touched (parsing is `doc.rs::parse`, the
  model has `revision`). The watcher's wrapper goes in `codeless-fs`
  (the crate table gives it "watching"); the wiring and the command
  in `codeless-core`. "Returns a document" is wrong: `doc.reload`
  returns the document's info as `doc.open` does (`DocInfo`: `path`,
  `kind`, `revision`, `blocks`); the signature's "new `revision`" is in
  it. The event is observed through `events.subscribe` on a socket
  (`serve --headless` and `ctl --stream`); `codeless run` has no loop
  and watches nothing. "History and marks … left for re-anchor" holds;
  until then the current location keeps its line as `replace_derived`
  does (the last line when the file got shorter), so the viewer stays
  on the same line number, not the same text.
* **Where the work goes.**
  1. *`codeless-fs/src/watch.rs`* (new): `Watcher::new(on_change:
     impl Fn(Vec<PathBuf>) + Send)`, `watch(path)`, `unwatch(path)`.
     It watches the file's **parent directory** and filters by name,
     because an editor's atomic save replaces the inode and a watch on
     the file itself is lost; a create after a remove is a change. A
     thread of its own debounces: after the first event it collects
     for `DEBOUNCE` (100 ms, a documented constant; no option) and
     calls `on_change` once with the distinct paths. The coalescing is
     a pure function over timestamped events, unit-tested without
     sleeping; one integration test uses the real watcher on a
     temporary directory with generous timeouts. The dependency:
     `notify` with `default-features = false` (and `macos_kqueue` for
     macOS, so no framework is linked), which on Linux is the
     `inotify` crate (ISC) over libc syscalls and `mio`, no C library;
     `mio`, `walkdir` and `bitflags` are in the tree already
     (`multiple-versions = "deny"`). The implementer runs `cargo deny
     check` and adds `notify`, `notify-types`, `inotify`,
     `inotify-sys` and whatever else resolves (`all-features = true`
     in `deny.toml`: `kqueue`, `fsevent-sys`, `windows-sys` may) to
     `THIRD-PARTY.md`.
  2. *`codeless-core/src/watch.rs`* (new, beside `highlight.rs`): a
     state slot `Watch` holding the `Watcher` once a poster is set.
     `Session::set_change_poster(impl Fn(String) + Send)` is the analog
     of `set_job_waker`; `Runtime::new` sets it to send
     `Event::Command { method: "doc.reload", params: {"path": …},
     reply: None }` through its own sender, so a change from the
     watcher and a `doc.reload` from a script take the one path and
     fire the one event, and the front end catches up as after any
     dispatch. `doc.open` of a file (not `-`, not a directory) watches
     it when a poster is set; `doc.close` unwatches. A session with no
     poster (`codeless run`, the unit tests) watches nothing.
  3. *`commands/doc.rs`*: `doc.reload` (layer 2): `path?` an open
     document, default the current one; a path that is not open is
     `1001 doc.not_open` as `doc.info` says it; `-` and a document
     with no file (`directory`, `results`, `help`) are `1003
     doc.not_a_file`. It parses the file again (`parse`, so the kind
     is detected again and `tab_width` read again), gives the document
     `revision + 1`, and replaces it in `Open` in place
     (`Open::reload(document)`, next to `replace_derived`: when it is
     the current document the location keeps its line, or the last
     line, and the generation is raised; when it is not, nothing moves),
     then publishes `doc.reloaded` with `path` and `revision` and
     returns `DocInfo`. A file that cannot be read leaves the document
     as it was and returns `read`'s error (`1001 doc.not_found`, `1003
     doc.unreadable`); through the watcher that result goes nowhere
     (`reply: None`), so a deleted file is simply still shown, and
     its re-creation reloads it.
* **Tests.** `codeless-fs/tests/watch.rs` (the pure coalescing, and
  one real watch); `codeless-core/tests/reload.rs` through
  `Session::dispatch` on a temporary file: the revision, the event on
  an in-process subscription (`bus().subscribe_in_process`), the
  errors, the search matches dropped, and a session given a poster
  (as `set_job_waker` is given in `tests/source_outline.rs`) whose
  `doc.open` is followed by a rewrite and a posted `doc.reload`; the
  black-box line in `crates/codeless/tests/serve.rs` or a new
  `reload.rs`: `serve --headless`, `ctl --stream events.subscribe
  patterns='["doc.reloaded"]'`, rewrite the file three times within
  the window, one event. The timing-sensitive tests are what `cargo
  xtask stress` runs.
* **Docs.** `docs/configuration.md` says that an open file is
  reloaded when it changes, debounced, and that `codeless run` does
  not watch; the command reference is generated. **Contract:** none.
  No new event name, no parameter beyond the signature, no new crate
  dependency in the table (`codeless-core` depends on `codeless-fs`).
* **Split roles: yes.** `runtime.rs` gains the poster and a watch
  thread feeds the loop. One agent writes the red commits, a second
  implements.
* **Points:** 5 (was 3): the watcher, the debounce, the loop wiring
  and the command.
* **Not this story:** moving history, marks and the view to the same
  text (re-anchor); the viewer's message and the demo test
  (reload-in-the-viewer); a stdin document growing (stdin-streaming).

## Acceptance criteria

- [ ] In a served session (`serve --headless`), with a file open and
      `events.subscribe patterns='["doc.reloaded"]'` on a second
      connection, rewriting the file produces a `doc.reloaded` event
      with the file's `path` and a `revision` one higher than
      `doc.info` gave before.
- [ ] `doc.reload path=FILE` (through `ctl` and through
      `Session::dispatch`) on an open file that was changed on disk
      returns its info with `revision` incremented and `doc.blocks`
      shows the new content; `doc.reload` without `path` reloads the
      current document; a path that is not open is `1001 doc.not_open`.
- [ ] Three writes to a watched file within the debounce window
      produce exactly one `doc.reloaded` event, not three; a write
      after the window produces another.
- [ ] Reloading a file that was deleted and not recreated does not
      panic, reports `1001 doc.not_found`, and leaves the document open
      at its old revision; creating the file again reloads it.
- [ ] The revision strictly increases across repeated reloads of the
      same document, and the search matches of the old revision are no
      longer reported by `search.matches` after a reload.
- [ ] `doc.reload` on `-` (standard input) and on a `directory`,
      `results` or `help` document is `1003 doc.not_a_file`; under
      `codeless run` nothing is watched (no watcher thread is started
      without a poster).

## Execution notes

* **Crates:** codeless-fs (`watch.rs`, the `notify` dependency),
  codeless-core (`watch.rs`, `runtime.rs`: the poster; `session.rs`:
  `set_change_poster`; `commands/doc.rs`: `doc.reload`;
  `commands/open.rs`: `Open::reload`), `THIRD-PARTY.md`, docs.
* **Commands:** doc.reload (new); event doc.reloaded (new).
* **Depends on:** markdown/milestone-2; core 2 (the main loop in the
  core) is built.
* **Model:** sonnet.
* **Points:** 5.

## As built

* `codeless-fs/src/watch.rs`: `DEBOUNCE` (100 ms), the pure `coalesce`,
  and `Watcher` over `notify` 8 (`default-features = false`,
  `macos_kqueue`; on Linux `inotify`, no C). It watches each file's
  parent directory (one watch per directory, counted), a thread of its
  own filters events by name, ignores access events, collects for the
  window from the first event and calls `on_change` once with the
  distinct paths. A removal is reported like any change. Dropping the
  watcher stops the thread.
* `codeless-core/src/watch.rs`: the `Watch` slot. The watcher is started
  by the first file watched after `Session::set_change_poster`; without
  a poster nothing starts. `set_change_poster` also watches the files
  already open. `Runtime::new` posts `Event::Command { method:
  "doc.reload", params: {"path"}, reply: None }`.
* `doc.reload` (`commands/doc.rs`, `Open::reload`): errors `1003
  doc.not_a_file` (`-` before anything else, directory, results, help),
  `1001 doc.no_current`, `1001 doc.not_open`, and `read`'s `1001
  doc.not_found` and `1003 doc.unreadable`. Event `doc.reloaded` with
  `path` and `revision`. An unchanged file still gets a new revision.
  The location keeps its line (the last line when shorter) if the
  document is current; history and marks are untouched.
* `doc.blocks` with a `path` that is open now answers from the open
  document (it parsed the file afresh before): a given test reads the
  blocks of a deleted file after a failed reload. This is a behaviour
  change of a layer 1 command, to be ruled on.
* Which files are watched is reconciled, not done per call site:
  `Session::dispatch`, `feed_key` and `key_timeout` call `Watch::sync`
  after every command (a no-op without a poster), which sets the
  watched files to the file documents in the open set (never `-`,
  directories, results or help), comparing the two sets first. A
  document is thus watched however it entered (`doc.open`,
  `nav.follow`, history, marks, directory entry) and unwatched however
  it left. `set_change_poster` syncs too, for documents open already.
* New dependencies: `notify` 8.2.0 (CC0-1.0), `notify-types` 2.1.0,
  `inotify` 0.11.5 and `inotify-sys` 0.1.8 (ISC), `kqueue` and
  `kqueue-sys` (MIT, BSD), `windows-sys` 0.60.2 beside 0.61.2 (a `skip`
  in `deny.toml`), `windows-targets` and the `windows_*` crates.
* The tests that list every command now name `doc.reload` (given
  tests corrected by ruling).
* Limits: a file that cannot be watched is shown without live reload,
  silently; a deletion also posts a reload, which fails quietly.

Verified by the orchestrator (2026-10-15): mutants 73, nine missed;
two were in `client.rs`, an artefact of `main` moving during the run;
`Watch::is_active` returning true only costs a comparison and is
accepted as equivalent; the other six are caught by tests added in
`reload_other.rs`, `watch_directories.rs`, `watch_drop.rs` and
`watch_bare_name.rs` (the last found that a bare name such as
`notes.md` was never reported; fixed). A file that cannot be watched
is tried again after every command: one failing system call, accepted.
