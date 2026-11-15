# What codeless keeps is private to the reader

As a reader on a machine shared with others
I want my search history, bookmarks, visited files and index cache
readable by me only
so that what I searched for and where I have been does not leak.

## Refinement

* **Found 2026-11-15** by a Codex security review (asked for by
  Andreas; checked by the orchestrator against the code). The state
  directory (`codeless_platform::dirs::state_dir`, `~/.local/state/codeless`)
  and the cache directory (the index cache) are made with
  `create_dir_all`, and their files with `fs::write`/`File::create`:
  with the usual umask 022 they are 0755 and 0644. Search history
  (`codeless-search/src/history.rs` `save`) keeps the query text of
  200 searches; bookmarks and visited files (`codeless-core/src/state.rs`
  `write`) keep paths; the index cache (`codeless-index/src/cache.rs`)
  keeps a project's symbol names. `less` keeps `~/.lesshst` at 0600,
  bash its history likewise.
* **The same three writers name their temporary file from the process
  id and a counter and open it with `fs::write`/`File::create`**, which
  follows a symlink already at that name and truncates its target. An
  attacker must be able to write into the directory, so the private
  directory closes most of it; exclusive creation closes the rest.
* **Fix (safe default, P-numbered by the orchestrator on merge).**
  The state and cache directories are made 0700 as the runtime
  directory already is (`dirs.rs`, `DirBuilder::new().mode(0o700)` and
  the check that tightens an existing one); their subdirectories too.
  Files are created 0600. A temporary file is created with
  `OpenOptions::create_new` (and 0600) under a name with a random part,
  and written through that handle before the rename. The mode bits are
  `cfg(unix)`: they live in `codeless-platform` only (hard rule), as
  one helper (say `write_private(path, bytes)` and
  `private_dir(path)`) that the three writers call. On Windows the
  files inherit the user profile's ACL, which is private already;
  nothing changes there.
* An existing directory or file with wider permissions is tightened,
  not refused (it is codeless's own).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] On Unix, the state and cache directories and their
      subdirectories are 0700 and every file codeless writes there is
      0600, also when the directory existed with 0755 and the file
      with 0644 (tests in a temporary directory, umask 022).
- [x] A symlink at a temporary name is not followed: the write fails
      or picks another name, and the symlink's target is unchanged.
- [x] The three writers use the one helper; no other place in the
      workspace writes into the state or cache directory without it
      (a grep in the story's "As built").
- [x] `cargo check --target x86_64-pc-windows-gnu` passes for the
      changed crates.

## Execution notes

* **Crates:** codeless-platform (the helper), codeless-search
  (`history.rs`), codeless-core (`state.rs`), codeless-index
  (`cache.rs`).
* **Contract:** `docs/configuration.md` says where state is kept; the
  orchestrator adds that it is private (0700/0600) on merge.
* **Depends on:** none.

## As built

* `codeless_platform::private`: `private_dir_all(dir)` (creates with
  0700; tightens `dir` and the directories it made, never an older
  ancestor such as the home directory), `write_private_atomic(path,
  bytes)` (temporary file beside `path`, named with pid, counter and
  nanoseconds, `create_new` with 0600, written through the handle,
  renamed; up to 8 retries on a name collision; removed on failure) and
  `is_private(path)` (no group/other bits; always true on Windows) so
  tests in other crates need no cfg. No new dependency.
* The three writers (`history.rs` `save`, `state.rs` `write`,
  `cache.rs` `save`) call `private_dir_all` for the state or cache
  directory and for the subdirectory, then `write_private_atomic`.
  `codeless-search` and `codeless-index` gained `codeless-platform`
  (crate table updated in 19a03a60).
* Grep for other writers (`fs::write`, `File::create`, `create_dir_all`
  in non-test code, and uses of `state_dir`/`cache_dir`): none besides
  these three; every other hit is test code. The runtime directory
  already used `dirs.rs` `create_private`.
* Writer tests check `is_private` on a fresh write; tightening of
  existing wide modes and the symlink case are tested in the platform
  crate, where mode bits may be set.
