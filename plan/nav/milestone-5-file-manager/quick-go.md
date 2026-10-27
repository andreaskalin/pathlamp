# Go to a path with completion

As a keyboard user
I want to type a partial path and have it complete, and have `~` and
relative paths just work
so that jumping straight to a file is as fast as typing it, the way
bash completion is.

## Refinement

* A pure `complete_path(prefix, from)` function in codeless-nav:
  given a partial path, returns the entries whose name starts with
  the last path segment of `prefix`, resolved by the same rules as
  `fs.resolve` — the document's directory first, then the project
  root — plus `~` expansion to the user's home directory.
* This is a library primitive, not a new dispatcher command in this
  story: it is wired to `prompt.complete` by the terminal UI track
  when it builds the path prompt, per the milestone's design note.
  This story's own command-level surface is the `nav.goto` extension
  below.
* `nav.goto`'s `path` parameter (milestone 1) is extended to accept
  `~` (expanded to the home directory) and relative paths (resolved
  in the same order as `fs.resolve`: the current document's
  directory, then the project root), in addition to what it already
  accepted.
* Completion is plain longest-match prefix completion, matching
  readline's `complete` behaviour rather than a cycling or fuzzy
  style (`docs/research/web-and-navigator-ux.md`, B5) — fuzzy ranking
  belongs to `codeless-search`, not duplicated here.
* Out of scope: the prompt widget and its key handling — the tui and
  keys tracks.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The pure function is written: `crates/codeless-core/src/commands/prompt.rs::complete_path(typed,
    &Sources)` (tui 4, completion). It splits `typed` at the last `/`,
    lists the directory through the closure `Sources::list_dir` (so it
    is pure; `read_dir` reads at most `MAX_ENTRIES`, 5 000), keeps the
    entries that start with the last segment, leaves dotfiles out
    unless the segment starts with `.`, leaves out names with
    whitespace or quotes, marks directories with `/`, and returns
    `{dir}{entry}` words; `finish` gives the longest common prefix. It
    completes the values of `path`, `file` and `from` for every
    command, and the prompt's `tab`
    (`crates/codeless-tui/src/prompt.rs::complete` dispatches
    `prompt.complete`) already completes paths with it. What it lacks
    is exactly the story: `~`, and a listing relative to the document
    and the project rather than to the server's working directory
    (`"."`).
  * Resolution order: `codeless_fs::resolve(target, from,
    fallback_root)` (beside `from`, then the root);
    `commands/fs.rs::project_root`, `fallback_root` (`CODELESS_ROOT`,
    else the working directory), `resolve_target`.
  * `nav.goto` resolves `path` through `doc.rs::load` → `resolve` =
    `std::fs::canonicalize(path)`: relative to the working directory
    only.
  * The home directory: `std::env::home_dir()` is no longer deprecated
    (Rust 1.87; the workspace's `rust-version` is 1.88) and reads
    `HOME`, on Windows the profile, so no `cfg` and nothing in
    codeless-platform.
  * codeless-nav depends on codeless-fs and is pure (closures for the
    I/O); its `lib.rs` re-exports per module.
* **What the story got wrong or left open.**
  * The function moves to `crates/codeless-nav/src/complete.rs` as
    `complete_path(typed, from: Option<&Path>, root: &Path, home:
    Option<&Path>, list_dir: &dyn Fn(&Path) -> Vec<(String, bool)>) ->
    Vec<String>`: `~` and `~/…` are the home (none: no candidates); an
    absolute `typed` lists as written; a relative one lists its
    directory part under `from`'s directory, else (nothing listed
    there) under `root`. The caller passes the working directory as
    `root` when there is no document. The words returned keep the
    typed text, as today. `prompt.rs` keeps the splitting of the line
    and calls it with the current document read through
    `other_state::<Open>()`, as it reads `ConfigLoad` and `Discovery`
    (milestone question 8), `project_root` and `home_dir()`; its unit
    tests move with the function, and
    `prompt_complete.rs::paths_complete_with_directories_marked_and_sorted`
    (absolute paths) stays green.
  * `nav.goto`: a `commands/fs.rs::resolve_path(open, typed) ->
    PathBuf` (`~`, absolute, beside the current document, under its
    project root, under the working directory: the first that exists,
    else the one beside the document, so that a 1001 names a sensible
    path), then `load` as today. `line`, `col` and `offset` are
    unchanged. With no document open the order is root, then working
    directory, which is today's behaviour where the two coincide
    (question 7). Bookmarks (wave 2) resolves its `path` with the same
    function.
  * The home criterion: `home_dir()` reads the process environment,
    which an in-process test cannot change safely, so `nav.goto
    path=~/…` is a black-box test with `HOME` set on a `codeless run`
    child (as `tests/sym_index.rs` sets `XDG_CACHE_HOME`);
    `complete_path`'s `~` test passes `home` directly.
  * "Longest-match prefix completion" is `finish`/`common_prefix`
    already; nothing fuzzy is added.
  * Contracts: `nav.goto | path, line?, col?, offset? | the location`
    and `prompt.complete | line, cursor | prefix, candidates[]` are
    unchanged.
* **Files touched:** `crates/codeless-nav/src/complete.rs` (new),
  `crates/codeless-nav/src/lib.rs`, `crates/codeless-nav/tests/complete.rs`
  (new, with the property test below),
  `crates/codeless-core/src/commands/fs.rs` (`resolve_path`,
  `home_dir`), `commands/nav.rs` (`nav.goto`), `commands/prompt.rs`,
  tests `crates/codeless-core/tests/prompt_complete.rs`,
  `crates/codeless-core/tests/goto_paths.rs` (new),
  `crates/codeless/tests/goto_home.rs` (new).
* **Split roles:** none.
* **Points 3 → 4**: moving the provider without losing its tests, the
  session-aware `prompt.complete`, and the black-box home test are new
  to the story.
* **Model:** sonnet.

## Acceptance criteria

Revised on 2026-10-18: the function's arguments, the prompt, and a
property test.

- [x] `complete_path("doc", Some(from), root, None, list)` with a
      document two directories below a root that has `docs/` returns
      `docs/` among its candidates; `complete_path("ar", …)` from a
      document beside `architecture.md` returns `architecture.md` and
      nothing from the root.
- [x] `complete_path("~/pro", …, Some(home), …)` lists `home` and
      returns `~/projects/`; with no home it returns nothing.
- [x] `nav.goto path=~/some/file.md` (black box, `HOME` set on the
      child) opens that file.
- [x] `nav.goto path=../README.md` from a document two directories
      below the project root opens the `README.md` beside the
      document's parent, not the root's; `nav.goto path=docs/x.md`
      from a document in `crates/` opens the root's `docs/x.md`.
- [x] `complete_path` on a prefix matching nothing returns an empty
      list, not an error; `prompt.complete` of `fs.stat path=do` with
      a document open completes against the document's directory
      first.
- [x] Property test: for any typed text, listing and home, every
      candidate starts with the typed text (the `~` kept as typed) and
      exactly the directories end in `/`.

## Execution notes

* **Crates:** codeless-nav (the function), codeless-core (`nav.goto`,
  `prompt.complete`'s provider).
* **Commands:** nav.goto (extended), prompt.complete (its path
  provider).
* **Depends on:** nav/milestone-1 (history), nav/milestone-2
  (resolve), tui 4 (completion).
* **Model:** sonnet.

## As built (2026-10-27)

* `codeless-nav::complete_path(typed, from, root, home, list_dir)`
  (`complete.rs`): the provider moved out of `commands/prompt.rs` with
  its filters (dotfiles, names with whitespace or quotes, `/` on
  directories). A relative directory part is listed beside `from`'s
  directory and, when nothing there matches, under `root`. `~` alone
  completes to `~/`; `~/…` is listed under `home` and keeps the `~`; no
  home means no candidates. Property test in `tests/complete.rs`.
* `commands/fs.rs`: `resolve_path(open, typed)` (crate-public,
  documented; bookmarks reuses it), `document_anchor(open)` (a path
  whose parent is the directory typed paths are taken beside; for a
  directory document, a name inside it, so completion and `nav.goto`
  work from a listing) and `home_dir()` (`std::env::home_dir`).
* `nav.goto` resolves `path` with `resolve_path` before `load`; `-`
  stays standard input. `prompt.complete` reads the current document
  through `other_state::<Open>()` and passes `document_anchor`, its
  project root (the working directory when none) and `home_dir()`.
* Drift: none in contracts. `prompt.rs` had no path unit tests to move.
  Tests: `codeless-nav/tests/complete.rs`, `codeless-core/tests/
  goto_paths.rs`, `prompt_complete.rs` (two new), `codeless/tests/
  goto_home.rs`. No key binding was needed.
