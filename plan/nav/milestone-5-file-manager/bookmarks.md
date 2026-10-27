# Bookmarks

As a reader
I want to bookmark a directory by name and jump back to it later, in
a future session
so that I don't have to retype or re-navigate to the places I use
often in a project.

## Refinement

* Commands in the `bookmark` namespace: `bookmark.set { path?,
  name }`, `bookmark.list {}`, `bookmark.delete { name }`,
  `bookmark.jump { name }` — the same verb shape as milestone 1's
  `mark.*` commands (set / list / delete / jump), for a familiar
  vocabulary, but a separate namespace and storage from marks:
  bookmarks are named, unbounded, and persist across sessions, where
  marks are single-letter and session-scoped.
* `path` defaults to the currently open directory when omitted, so
  bookmarking "here" needs only a name.
* Bookmarks persist in the XDG state directory, keyed per project
  root, per the milestone's design note, using the same project-root
  definition `fs.resolve` established in milestone 2.
* `bookmark.jump` is a jump: it opens the bookmarked directory via
  `dir.open` and pushes history through the shared push function from
  milestone 1.
* A bookmark to a path that no longer exists is not silently removed.
  `bookmark.list` marks it as stale; `bookmark.jump` on it
  returns error 1001.
* The on-disk storage format is a private detail of codeless-nav, not
  a public contract beyond the shape of these commands' results.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * `commands/mark.rs` is the shape: `register_with_context`,
    `doc.rs::load`, `Open::jump`, and the errors 1001 `mark.not_set`,
    1001 `mark.target_missing`, -32602 `mark.invalid_name`.
  * Opening the target as a jump: a directory through
    `commands/dir.rs::go(open, path, None)` (listing, cursor memory,
    history), as `nav.follow` does for a directory target; a file
    through `nav.rs::readable_file` and `Open::jump(document, START)`,
    as `dir.enter` does.
  * The project root: `commands/fs.rs::project_root(path)` and
    `commands/sym.rs::default_root(open)` (the current document's
    root, else the working directory's, canonical; private to `sym.rs`
    today).
  * Relative `path` and `~`: quick-go's `commands/fs.rs::resolve_path(open,
    typed)` (wave 1): `~`, absolute, the current document's directory,
    the project root, the working directory.
  * There is no state directory. `codeless_platform::dirs` has
    `runtime_dir` and `cache_dir`, each with an `_in(var)` twin for
    tests. `Indexing::cache_dir` (`index.rs`) reads the environment
    lazily, which is not the model here (milestone question 1).
    Atomic writing: `codeless_index::cache::save` writes beside the
    file and renames; the shape is copied.
  * Serialisation: codeless-core has `serde` and `serde_json`;
    codeless-nav has neither, and a named map of paths has no logic
    worth a pure module: bookmarks live in core.
  * Two processes in a test: `crates/codeless/tests/sym_index.rs` sets
    `XDG_CACHE_HOME` on child processes; `XDG_STATE_HOME` the same way.
* **What the story got wrong or left open.**
  * The on-disk format is private to **codeless-core**, not
    codeless-nav: `crates/codeless-core/src/state.rs` (new) holds the
    `StateDir` slot (`Option<PathBuf>`, set by `Session::set_state_dir`,
    `None` in `Session::new()`), the project key (milestone question 2)
    and `read`/`write` of one JSON file `<state>/<kind>/<key>.json`,
    written whole to a temporary name beside it and renamed, the
    directory created on the first write; an unreadable or malformed
    file is empty, never an error. The binary passes
    `codeless_platform::dirs::state_dir()` in
    `crates/codeless/src/term_commands.rs::session()`, the one place
    its sessions are built. With no directory, bookmarks live for the
    session and nothing fails (P60 (6)).
  * Which project: `default_root(open)` moves to `commands/fs.rs` as
    `pub(super)`. A `bookmark.jump` into another project switches to
    that root's bookmarks afterwards, as the reader would expect.
  * `path` omitted: the current directory document's path, or the
    directory of the current file (so "here" works while reading a
    file); no document is 1001 `nav.no_document`. `path` given:
    `resolve_path`, then canonicalised; a path that does not exist at
    `set` is 1001 `bookmark.target_missing` (the stale case is a path
    that went away later). Stored absolute: a bookmark may point
    outside the root, and the key is the root's path anyway. A
    bookmark may name a file as well as a directory; `bookmark.jump`
    opens whichever it is (question 9).
  * `name`: non-empty, no control characters, else -32602
    `bookmark.invalid_name`; `bookmark.set` of an existing name
    replaces it. `bookmark.list` → `{bookmarks: [{name, path, stale}]}`
    sorted by name, `stale` when the path does not exist now.
    `bookmark.delete` and `bookmark.jump` of an unknown name: 1001
    `bookmark.not_set`; `bookmark.jump` of a stale one: 1001
    `bookmark.target_missing`. `bookmark.jump` returns the `location`,
    as `mark.jump` does; the signature table's `—` for it is the
    orchestrator's to correct (question 10). Written on every `set`
    and `delete`; read on the first use for a root.
  * `bookmark.set name=here path=.` in the demo: `.` is the current
    document's directory through `resolve_path`, which is what the
    demo means, and not the server's working directory.
* **Files touched:** `crates/codeless-platform/src/dirs.rs` (`state_dir`,
  `state_dir_in` and tests, unless search-history landed them),
  `crates/codeless-core/src/state.rs` (new), `src/lib.rs` (if the slot
  is exported), `src/session.rs` (`set_state_dir`),
  `commands/bookmark.rs` (new), `commands/mod.rs`, `commands/fs.rs`
  and `commands/sym.rs` (`default_root` moved),
  `crates/codeless/src/term_commands.rs`, `docs/configuration.md`
  (where codeless keeps state), tests
  `crates/codeless-core/tests/bookmarks.rs` and
  `crates/codeless/tests/bookmarks.rs` (new).
* **Split roles:** none.
* **Points 3 → 4**: the state directory on three platforms, the state
  module with its atomic write, and the owner wiring are new to the
  story.
* **Model:** sonnet.

## Acceptance criteria

Revised on 2026-10-18: `path` resolution, the error kinds, files as
targets, and the no-state-directory case.

- [ ] `bookmark.set name=proj path=.` while reading a file, then
      `bookmark.list`, includes `proj` with the file's directory as
      `path` and `stale: false`; `bookmark.set name=proj` again with
      another `path` replaces it; an empty `name` is -32602.
- [ ] `bookmark.jump name=proj` opens that directory as a directory
      document, returns the location, and pushes the previous location
      onto history (`nav.back` returns to it); a bookmark to a file
      opens the file.
- [ ] `bookmark.delete name=proj` removes it; a following
      `bookmark.jump name=proj` returns 1001 `bookmark.not_set`.
- [ ] Bookmarks set in one process are listed by `bookmark.list` in a
      fresh process started against the same project root with the
      same `XDG_STATE_HOME`; a process on another root lists none;
      with no state directory nothing is written and nothing fails.
- [ ] A bookmark whose path was deleted from disk since it was set is
      still listed, `stale: true`, and `bookmark.jump` on it is 1001
      `bookmark.target_missing`; `bookmark.set` to a path that does
      not exist is 1001 `bookmark.target_missing` and stores nothing.

## Execution notes

* **Crates:** codeless-platform (the state directory, unless
  search-history landed it), codeless-core (the state module, the
  commands), codeless (passing the directory).
* **Commands:** bookmark.set, bookmark.list, bookmark.delete,
  bookmark.jump.
* **Depends on:** nav/milestone-1 (history), nav/milestone-2
  (resolve, for the project root), nav/milestone-3
  (directory-document), quick-go (`resolve_path`).
* **Model:** sonnet.

## As built (2026-10-27)

* `crates/codeless-core/src/commands/bookmark.rs` (new): the four
  commands. The `StateDir` slot and `codeless_platform::dirs::state_dir`
  already existed (search-history); the project key is
  `codeless_fs::project_key`. `state.rs` gained the generic
  `read::<T>(dir, kind, key)` and `write(dir, kind, key, value)` for
  `<state>/<kind>/<key>.json` (atomic rename; missing or malformed is
  the default). Bookmarks are a name-to-path map per project, in memory
  per project key, read on the first use of a root. `visited` reuses
  `state::read`/`write`.
* `default_root` moved from `sym.rs` to `fs.rs` (`pub(super)`);
  `search_tree.rs` imports it from there.
* `path` omitted: the current directory document's path, or the
  directory of the current file. `path` given: `resolve_path`, then
  canonicalised. Jump: a directory through `dir::go`, a file through
  `readable_file` and `Open::jump`; an image is refused with `fs.image`
  as `dir.enter` does (a small local copy: `dir.rs` is another story's).
* Registered after `doc` in `NAMESPACES` (it needs the `Open` state).
* No change to `term_commands.rs` (it already passes `state_dir()`),
  `session.rs` or `mod.rs` beyond the registration, and none to the
  signature table. `docs/configuration.md` has a Bookmarks section.
* Tests: `crates/codeless-core/tests/bookmarks.rs` (16),
  `crates/codeless/tests/bookmarks.rs` (2, across processes with
  `XDG_STATE_HOME`); sorted command lists updated.
