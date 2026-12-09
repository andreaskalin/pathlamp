# Release milestone 2 — notes

Working notes: review findings and adjustment reports, beside the
story files.

## Refactoring review (Antigravity, 2026-12-05)

An external review of the workspace, 21 suggestions, read and checked
against the code by the orchestrator. Andreas asked for stories for
those to do in the near term.

**Taken, as release 2 stories:** the after-steps a key skips
(key-turn-settle: `feed_key` and `key_timeout` do not run `follow_up`
and `grow`, confirmed); table borders measured without the builder's
width options (table-ambiguous-width, confirmed); the quadratic scan
for a paste's end (paste-scan-linear, confirmed); seven hand-written
unsafe-character lists (sanitise-line, confirmed; the toc and history
lists are tui 12's pane-rows); the two `PATH` lookups (platform-which,
both safe today, in separate code); small duplicates in rpc, command,
term and xtask (small-duplicates-2; `scripts::binary` lacks `.exe` on
Windows).

**Not taken:**

* Remove the frozen oracle of the window tests (suggestion 1). The
  oracle is frozen on purpose: it is an independent whole-document
  implementation the windowed view must agree with. Testing the live
  view in whole-document mode would test it against itself. It stays
  until windowing has been stable for a long time.
* The large decompositions (`view.rs`, `commands/doc.rs`, `Open`,
  `prompt.rs`, `selection.rs`, `sym.rs`) and the key-context
  reconciliation: real, but large and without a bug behind them; done
  piecewise when a story next works in those files (backlog,
  Internals).
* One language and extension table for source, highlight and fs:
  confirmed drift (`mts`, `hxx`, `ksh`, `mk` known to source only;
  `vue`, `nix`, `proto`, `tf` to fs only), with little effect on
  reading; backlog, before the next language is added.
* Performance items without a measurement (`nav.follow` parsing
  twice, `link_code`'s linear search, layout's `assemble`, the keymap
  lint, re-parsing the built-in themes): backlog, measured first.
* The error-mapping helper is already a backlog entry ("One
  file-access error helper").

## Temp directories in tests (2026-12-09)

The convention for the five stories split from
[test-temp-dirs](test-temp-dirs.md): [temp-dirs-core](temp-dirs-core.md),
[temp-dirs-tui](temp-dirs-tui.md),
[temp-dirs-binary](temp-dirs-binary.md),
[temp-dirs-rest](temp-dirs-rest.md) and
[temp-dirs-guard](temp-dirs-guard.md).

**The survey (2026-12-09).** About 298 source files in 15 crates build
a temp path by hand, as
`std::env::temp_dir().join(format!("codeless-...-{pid}-{n}"))`, and
nothing removes it: `codeless-core` about 85 files (tests and `src`),
`codeless-tui` about 84, the `codeless` binary crate about 75 (tests
with `tests/common`, and `src/opening.rs`), the smaller crates
(`codeless-fs`, `-platform`, `-index`, `-rpc`, `-term`, `-ptytest`,
`-ext`, `-search`) about 45, xtask about 15. The tests run with plain
`cargo test --workspace`: one process per test binary, the tests of a
binary as threads in it.

**The convention.**

* **One helper: `tempfile`.** It is already in `Cargo.lock` and
  recorded in `THIRD-PARTY.md` (MIT OR Apache-2.0). It becomes a
  workspace dependency, taken as a dev-dependency by each crate whose
  tests need it; `cargo deny check` is run after the change. No helper
  of our own beside it.
* **A test holds a `tempfile::TempDir`,** made by
  `tempfile::Builder::new().prefix("codeless-<test-name>-").tempdir()`.
  The directory is removed when the handle is dropped: after a pass,
  after a panic (the unwind drops it), and after each case of a
  property test, when the handle is made inside the case.
* **A helper that returned a `PathBuf` returns the `TempDir`.** Callers
  use `.path()` and keep the handle alive as long as they use the
  directory. A handle dropped too early (`tempdir().path().to_owned()`)
  removes the directory at once: bind it to a name.
* **A process-wide static fixture** (a `static`, `OnceLock` or
  `LazyLock`, shared by the tests of one binary; about five test
  files) is never dropped, so a `TempDir` in it would leak. It goes
  under `env!("CARGO_TARGET_TMPDIR")` with a fixed name per test
  binary: built in a sibling temp directory there, then renamed into
  place, so that two processes building it at once are safe (the
  loser of the rename removes its own copy and uses the winner's).
  It is overwritten in place run after run and removed by
  `cargo clean`. Cargo sets `CARGO_TARGET_TMPDIR` for integration
  tests only; a unit test in `src` uses a `TempDir` per test.
* **Production uses of the temp directory stay:** the socket-directory
  fallback `/tmp/codeless-<uid>` when `XDG_RUNTIME_DIR` is not set,
  and xtask's runtime directories that already clean up after
  themselves.
* **A name is never `codeless-<digits>`:** that is the socket
  directory of running viewers, which the clean-up of 2026-12-08
  spared by that pattern. The prefix always has a test name in it.

**Red commits.** The four conversion stories (core, tui, binary, rest)
change no behaviour: `cargo xtask red --allow-none`. The guard story
has real red commits.

**Learned in the conversions (2026-12-09).** A background job,
watcher or child that writes into the directory must have finished
before the `TempDir` drops, or it recreates the directory. A directory
made unreadable gets its mode back in a drop guard. A `TempDir` that
holds a Unix socket gets a short prefix `cl-<2-4 letters>-` (macOS's
path limit). `fresh_home()` in the binary crate's tests stays a path,
under `CARGO_TARGET_TMPDIR`, because the processes it is given to can
outlive any handle. A static fixture that is changed after it is
built has a per-process name and sweeps its day-old siblings.

**Order.** The workspace entry for `tempfile` was added to the root
`Cargo.toml` with this split, so core, tui, binary and rest are
independent and run in any order; temp-dirs-guard last, when the four
are merged.
