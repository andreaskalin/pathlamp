# Visited files

As a reader
I want to see the distinct files I have visited in this project
so that I can find my way back to one without walking the whole
history stack.

## Refinement

* `nav.visited {}` returns `{ entries: [{path, last_visited_at?}] }`:
  the distinct set of document paths opened in this project,
  most-recently-visited first. Unlike `nav.history`, which can hold
  many entries for the same file at different positions, this list is
  deduplicated by path.
* Per session and persisted per project, per the milestone's design
  note: the in-memory list is authoritative while the session runs;
  at session start it loads the persisted list for the current
  project root (the same XDG-state-directory, per-project-root
  storage the `bookmarks` story uses) and merges newly visited paths
  into it as they occur.
* A visit is recorded wherever the milestone 1 shared history-push
  function records a jump's destination — `nav.goto`, `nav.follow`,
  `dir.enter` / `dir.up`, `bookmark.jump` — a single hook point,
  rather than scattering visit-recording across every command that
  can open something.
* Capped at the same default of 1000 entries `nav.history` uses,
  rather than inventing a separate, unresearched limit.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The "shared push function" is `codeless_nav::HistoryStack::push`,
    called from one place, `commands/open.rs::Open::jump`. But not
    every way a document becomes current is a push: `doc.open`
    (`Open::open`, `seed_history`), `nav.back` and `nav.forward`
    (`Open::step`), `nav.jump` (`Open::jump_to`). All of them set
    `Open::current` in two private functions, `move_to` and
    `make_current`.
  * `codeless_nav::CAPACITY` (1000) is the history's cap "until options
    exist"; `DocumentKind` tells `Directory`, `Results` and `Help`
    apart; standard input is the path `-` (`doc.rs::STDIN`).
  * `Session::sync_watch` runs after every `dispatch`, `feed_key` and
    `key_timeout`: the one after-command step, where the open set is
    synced to the watcher.
  * Bookmarks' `state.rs` (`StateDir`, the project key, `read`/`write`
    of `<state>/<kind>/<key>.json`), `Session::set_state_dir`,
    `fs.rs::default_root`.
  * search 2's scopes story takes `scope=visited` from `nav.visited`
    once it exists.
* **What the story got wrong or left open.**
  * The hook is "a file document becomes current", not the push
    (milestone question 3): `Open::move_to` and `make_current` note
    the new path against the previous; a change to a different path
    whose document is a file (`Markdown`, `Source`, `Table`, `Text`;
    not `Directory`, `Results`, `Help`, not `-`) is a visit. So
    `doc.open`, `nav.goto`, `nav.follow`, `dir.enter`, `mark.jump`,
    `bookmark.jump`, `dir.sibling`, `nav.back`, `nav.forward` and
    `nav.jump` all count, and no command records anything itself.
    Moving within a document is never a visit.
  * `Open` stays pure (no I/O, no clock): it queues the visited paths.
    `Session` drains the queue where `sync_watch` runs, stamps each
    with `SystemTime::now()` (Unix seconds), finds the file's project
    root (`project_root`), and pushes it onto that root's list, loaded
    from `<state>/visited/<key>.json` on the first touch of the root
    and written after each change. A session reading files of two
    projects keeps two lists. `nav.visited` answers for
    `default_root(open)`.
  * The pure list: `codeless_nav::Visited`
    (`crates/codeless-nav/src/visited.rs`): `push(path, at)` moves an
    existing path to the front and keeps at most `CAPACITY` entries,
    newest first; `entries()`. With a property test (DoD 1).
  * `nav.visited` → `{entries: [{path, last_visited_at}]}`, newest
    first, `last_visited_at` always present (Unix seconds), not
    optional. A file deleted since is still listed: it is a record,
    not a check.
  * With no state directory the lists live for the session and
    nothing fails (P60 (6)).
* **Files touched:** `crates/codeless-nav/src/visited.rs` (new),
  `crates/codeless-nav/src/lib.rs`, `crates/codeless-nav/tests/visited.rs`
  (new), `crates/codeless-core/src/commands/open.rs` (the queue),
  `src/session.rs` (the drain), `src/state.rs` (the visited kind),
  `commands/nav.rs` (`nav.visited`), `docs/configuration.md` (the
  state section gains the visited file), tests
  `crates/codeless-core/tests/visited.rs` and
  `crates/codeless/tests/visited.rs` (new).
* **Split roles:** none (`Open` is session state, not the main loop).
* **Points 3 → 4**: the property test, the per-root lists and the
  drain are new to the story.
* **Model:** sonnet.

## Acceptance criteria

Revised on 2026-10-18: what counts as a visit, and a property test.

- [ ] After opening three distinct files (`doc.open` for the first,
      `nav.goto` for the others), `nav.visited` lists all three,
      newest first, each with `last_visited_at`.
- [ ] Opening the same file twice does not duplicate it; it moves to
      the front. `nav.back` to an earlier file moves that file to the
      front too.
- [ ] `dir.open` and a `results` document add no entry; neither does
      moving within a file.
- [ ] `nav.visited` persists across a process restart for the same
      project root and `XDG_STATE_HOME`: a second process's list
      includes the first's files; a file visited under another project
      root is not in it; with no state directory nothing is written
      and nothing fails.
- [ ] Property test: for any sequence of visits, the list has no two
      entries with the same path, is at most `CAPACITY` long, and the
      most recent visit is first.
- [ ] `codeless ctl nav.visited | jq -r '.entries[].path'` lists the
      visited files through the command line, matching the milestone
      demo.

## Execution notes

* **Crates:** codeless-nav (the list), codeless-core (the hook, the
  drain, the command).
* **Commands:** nav.visited.
* **Depends on:** nav/milestone-1 (history), bookmarks (`state.rs`,
  `set_state_dir`).
* **Model:** sonnet.

## As built (2026-10-27)

* `codeless_nav::Visited` / `Visit` (`visited.rs`): `push`, `from_entries`
  (first of a repeated path wins, cut at `CAPACITY`), `entries`; unit and
  property tests in `crates/codeless-nav/tests/visited.rs`.
* `Open` queues visits in `note_visit`, called from `move_to` and
  `make_current`; `take_visits` drains. `doc::STDIN` became `pub(super)`
  for the `-` check.
* `commands/visited.rs` (new, with `mod.rs`): the `Lists` slot (per
  project key), `record(registry)` called first in `Session::sync_watch`,
  and `nav.visited`, which drains the queue itself before answering so a
  command run inside a batch sees its own visits. Persistence reuses
  `state::read`/`write` with kind `visited`. No drift from the Adjusted
  section; `nav.visited` registers in its own module, not `nav.rs`.
* Tests: `crates/codeless-core/tests/visited.rs`,
  `crates/codeless/tests/visited.rs`; command lists in `commands.rs`,
  `discover.rs`, `run.rs` gained `nav.visited`. `docs/configuration.md`
  gained a "Visited files" section; no option added.
