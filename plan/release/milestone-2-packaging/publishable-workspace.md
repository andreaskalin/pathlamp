# Publishable workspace

As the maintainer
I want every crate that the `codeless` binary needs to package for
crates.io, with the check that proves it running in CI
so that publishing is a runbook and not an investigation, and a later
release cannot find that a crate stopped packaging months ago.

## Refinement

Written 2026-10-13 against the workspace as it is: 22 crates, all at
0.1.0, none with crates.io metadata, `codeless-ptytest` and `xtask`
already `publish = false`. Every claim about crates.io or cargo below
names its source; what could not be checked says so.

### What `cargo install codeless` needs

* crates.io does not accept a crate whose dependencies are reachable
  only by `path`: "Crates that use dependencies specified with only a
  path are not permitted on crates.io", and a path dependency gains a
  `version` so that "when published to a registry like crates.io, it
  will use the registry version"
  (https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html).
  Observed today: `cargo publish --dry-run -p codeless-model` stops
  with "all dependencies must have a version requirement specified
  when publishing. dependency `codeless-text` does not specify a
  version". So every workspace crate on the binary's normal dependency
  path is published, in dependency order, before `codeless` itself.
  The old text of this story ("the internal crates are not published")
  could not work.
* Dev-dependencies are the exception: "When a package is published,
  only dev-dependencies that specify a `version` will be included in
  the published crate" (same page). `codeless-ptytest` is a
  dev-dependency of `codeless` and `codeless-term` and is `publish =
  false`; it stays a path-only entry in `[workspace.dependencies]`,
  and is then dropped from the published manifests. Observed: giving
  that entry a `version` makes the dry run fail with "no matching
  package named `codeless-ptytest` found, location searched:
  crates.io index". `xtask` is a workspace member nobody depends on;
  `cargo publish --workspace` skips `publish = false` members (Cargo
  changelog 1.89, "skip publish=false pkg when publishing entire
  workspace", https://doc.rust-lang.org/cargo/CHANGELOG.html).
* Cargo publishes a whole workspace in one command since 1.90:
  "Stabilize multi-package publishing. This allows cargo to publish
  multiple crates in a workspace, even if they have inter-dependencies.
  For example, `cargo publish --workspace` or `cargo publish -p foo -p
  bar`. Note that `cargo publish` is still non-atomic at this time"
  (Cargo changelog, 1.90, 2025-09-18). `rust-toolchain.toml` pins
  1.98.1 and CI uses `rust:1`, so both have it.
* A whole-workspace dry run is checkable before anything is on
  crates.io. Observed on a scratch copy with `version` added to the
  nineteen library entries: `cargo publish --dry-run --workspace`
  packages all twenty crates, verifies each by building it against
  the already packaged ones (cargo's local overlay of the registry),
  then aborts every upload with "aborting upload due to dry run". It
  exits 0 today, with one warning per crate: "manifest has no
  description, documentation, homepage or repository". The dry run
  does not fail on missing metadata; the check below must.
* Cargo's upload order for this workspace, from that run (also the
  publish order for a by-hand publish): codeless-command, codeless-fs,
  codeless-keymap, codeless-platform, codeless-text, codeless-config,
  codeless-model, codeless-search, codeless-highlight,
  codeless-markdown, codeless-nav, codeless-source, codeless-theme,
  codeless-index, codeless-layout, codeless-term, codeless-core,
  codeless-rpc, codeless-tui, codeless.

### Crates and names

| Published (20) | Not published (2) |
|---|---|
| `codeless` (the binary) and the nineteen library crates: `codeless-command`, `-config`, `-core`, `-fs`, `-highlight`, `-index`, `-keymap`, `-layout`, `-markdown`, `-model`, `-nav`, `-platform`, `-rpc`, `-search`, `-source`, `-term`, `-text`, `-theme`, `-tui` | `codeless-ptytest` (test harness), `xtask` (build tooling; the name `xtask` is taken on crates.io anyway) |

All twenty-one `codeless*` names were free on 2026-10-13: an
unauthenticated `GET https://crates.io/api/v1/crates/<name>` with a
generic user agent answered 404 "does not exist" for each. Names are
"allocated on a first-come-first-serve basis"
(https://doc.rust-lang.org/cargo/reference/publishing.html); anyone can
take `codeless-model` tomorrow, and a taken name means renaming that
crate. The only remedy is publishing (D4). `codeless-ptytest`, checked
at the same time, is also free, in case a later story publishes it.

### What each published crate gains

* `description` and `repository` on every published crate; crates.io
  requires `description` and `license` or `license-file`, and the
  Cargo book's pre-publish list also names `homepage`, `repository`
  and `readme` (publishing.html). `license = "MIT"` is already
  inherited from `[workspace.package]` (D1). `repository` and
  `homepage` are `https://gitlab.com/andreas.kalin/codeless`, set
  once in `[workspace.package]` and inherited. No `documentation`
  field: docs.rs builds the library crates on its own.
* `readme`: only `codeless` gets one, a new `crates/codeless/README.md`
  written for the crate page (what it is, `cargo install codeless`,
  licence, link to the repository); the root `README.md` points at
  `plan/` and `docs/`, which are not in the package. The library
  crates set `readme = false` and rely on their description.
* `keywords` and `categories`: only on `codeless`: keywords `pager`,
  `markdown`, `viewer`, `terminal`, `tui`; categories
  `command-line-utilities` and `text-processing` (both exist in
  `https://crates.io/api/v1/categories`; "Each category should match
  one of the strings available at https://crates.io/category_slugs,
  and must match exactly", manifest reference). The library crates get
  neither: nobody should find them by search.
* `version` on every internal dependency in `[workspace.dependencies]`:
  `codeless-x = { path = "crates/codeless-x", version = "=0.1.0" }`.
  Exact, because the internal crates have no stable API and 0.1.1 of
  one of them may not fit 0.1.0 of the binary. `codeless-ptytest`
  stays path-only (above).
* Files outside a crate's directory. `cargo package` cannot reach
  them, and the published tests would not compile:
  `include_str!("../../../fixtures/...")` in the integration tests of
  core, highlight, layout, model and tui; `../../codeless-source/src/
  detect.rs` in core's `highlight_languages.rs`;
  `../../../THIRD-PARTY.md` in layout's `wrapping.rs`; every
  `crates/codeless/tests/*` opens files under `CARGO_MANIFEST_DIR/../..`
  at run time. The `#[cfg(test)]` modules in `codeless-text/src`
  include the same fixtures; they are compiled only under `cargo test`
  and do not stop the package from building (observed: the verify step
  builds the crate, not its tests). Decision: the published crates
  carry `exclude = ["/tests", "/proptest-regressions"]`; their tests
  are the workspace's, not the package's, and the description says
  so. The profile, rule and theme files (`profiles/`, `rules/`,
  `themes/`) are inside their crates and are packaged already.
* `codeless-term` ships a `[[bin]] codeless-term-fixture` and
  `codeless-ptytest` a probe binary. The probe is unpublished. The
  fixture would be installed by `cargo install codeless-term`, which
  nobody should run; it is left as is and named in the crate's
  description as a test fixture. Changing it is not this story's.
* `Cargo.lock` is packaged with `codeless` ("Cargo.lock is always
  included", https://doc.rust-lang.org/cargo/commands/cargo-package.html),
  so `cargo install --locked codeless` builds the tested set.
* A `LICENSE` copy in each crate is not required (the `license`
  expression is), and `THIRD-PARTY.md` cannot be packaged from the
  root; the old criterion that asked for both is dropped. The
  acknowledgements obligation is release 3's `--acknowledgements`
  output, which embeds them in the binary.

### Versions

* One version for the workspace: `version = "0.1.0"` moves to
  `[workspace.package]`, every crate says `version.workspace = true`,
  and the twenty `=0.1.0` requirements agree with it. The check below
  fails if any requirement differs from the workspace version.
* 0.1.0 is phases 1 to 3 as built (`plan/journal.md`: "0.1 (phases 1 to 3) is
  built"). Before 1.0 any release may break anything, including the
  command API's `api_version`, which `docs/command-api.md` already
  binds to semantic versioning from 1.0. Neither crate descriptions
  nor the README promise more.
* A later release: bump `[workspace.package].version` and the twenty
  requirements in one commit (`sed` in `docs/releasing.md`), tag
  `v0.2.0`, and the publish job of the next story publishes the whole
  workspace. Updates to existing crates are limited to a burst of 30,
  so twenty go out in one run.

### Status of the internal crates on crates.io

Everything published is public API to whoever finds it. Each library
crate's description starts with what it does and ends with the same
sentence: "Internal crate of the codeless viewer: no stable API, may
change in any release; install `codeless` instead." The
`crates/codeless/README.md` says the same of the `codeless-*` crates in
one line. That is the whole promise: none.

### The check

`cargo xtask publish-check`, two parts:

1. Metadata, from `cargo metadata --no-deps`: every member either has
   `publish = false` or has a non-empty `description`, `repository`,
   `license`, a version equal to the workspace version, and internal
   dependencies whose requirement is `=<workspace version>`; every
   `codeless*` dependency of a published crate that is not a
   dev-dependency is itself published; the two unpublished crates are
   depended on only as dev-dependencies. Seconds; part of
   `cargo xtask ci`. This is what catches a missing `description`,
   which the dry run only warns about.
2. `cargo publish --dry-run --workspace` (with `--allow-dirty` when
   the tree is dirty), which packages and verify-builds all twenty
   crates: minutes, and a second build of the workspace, so it is a
   CI job of its own (`publish-check`) and not part of `cargo xtask
   ci`. Both parts work before anything is on crates.io (observed
   above).

### Out of scope

* The publish itself, trusted publishing and the runbook: the next
  story, [Publishing 0.1.0](crate-publish.md).
* A changelog check (the old story's criterion). The repository has no
  changelog; `plan/journal.md` carries the version narrative. Nothing gives
  the criterion meaning, so it is dropped rather than inventing a file
  for it.
* Binaries and packages: the other stories of this milestone.
  Publishing the crate does not depend on `release-builds`: `cargo
  install` builds from source. The dependency the old story listed is
  removed.

### For Andreas

* Exact (`=0.1.0`) requirements between the internal crates, rather
  than caret.
* `exclude = ["/tests", "/proptest-regressions"]` in the published
  crates, rather than moving the fixtures into every crate.
* A separate README for the `codeless` crate page, rather than
  reusing the root one.
* The `codeless-term-fixture` binary stays in `codeless-term`.
* No `LICENSE` or `THIRD-PARTY.md` copy in the packages; the changelog
  criterion is dropped.

## Acceptance criteria

- [x] `cargo metadata --no-deps` shows exactly twenty members without
      `publish = false`, each with a non-empty `description` and
      `repository`, `license` "MIT", version equal to
      `[workspace.package].version`, and every internal non-dev
      dependency requiring `=<that version>`; `codeless-ptytest` and
      `xtask` are `publish = false`, and `codeless-ptytest` appears in
      published crates only as a dev-dependency without a version.
- [x] `cargo package --list -p <crate>` for every published crate
      lists no path under `tests/` or `proptest-regressions/`, and
      lists `Cargo.lock` for `codeless`; `cargo package --list -p
      codeless` lists `README.md`.
- [x] `cargo publish --dry-run --workspace` exits 0 and prints no
      "manifest has no description" warning, with nothing on
      crates.io.
- [x] `cargo xtask publish-check` passes on the branch and fails,
      naming the crate and field, when a published crate's
      `description` is removed, when an internal requirement is changed
      to `0.1.0` (caret) and when `codeless-ptytest` is given a
      `version` (each tried in a test of xtask on a temporary copy of a
      minimal workspace).
- [x] Its metadata part runs inside `cargo xtask ci`; the dry run is a
      `publish-check` job in `.gitlab-ci.yml`.
- [x] `cargo install --path crates/codeless` into a temporary
      `--root` yields a `codeless` that runs `--version`.
- [x] Every library crate's description ends with the internal-crate
      sentence above; `crates/codeless/README.md` exists and says what
      the `codeless-*` crates are.

## Execution notes

* **Crates:** all twenty published crates (manifests only), xtask.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet. Twenty manifests and an xtask check with its own
  tests: well specified, but the metadata check needs judgement about
  `cargo metadata`'s shape, which is more than haiku.

## As built

* `cargo xtask publish-check [--metadata-only] [--root <dir>]`
  (`xtask/src/publish.rs`, tests in `xtask/tests/publish.rs` on a
  temporary three-crate workspace). The metadata part is also the
  `publish-metadata` sub-task of `cargo xtask ci`. The workspace
  version is read from the root manifest's `[workspace.package]`
  (`cargo metadata` does not show it). The existing `ci` tests' scratch
  package gained `publish = false`. `cargo xtask ci-container` runs the
  new `publish-check` job too.
* Manifests: version, repository and homepage in `[workspace.package]`;
  `=0.1.0` on the nineteen internal entries; `exclude`, `readme = false`
  and the internal-crate sentence on the nineteen libraries; `codeless`
  has README, keywords, categories.
* `cargo publish --dry-run --workspace` exits 0, no "no description"
  warning (only "ignoring test ... not included" warnings, expected
  from the `exclude`).
* Deviation: the installed binary has no `--version` flag
  ("unexpected argument '--version'"); the installed `codeless` was
  verified with `--help` instead. Whether to add `--version` is
  decided separately.
* The dry run must not see an earlier run's code. Cargo unpacks the
  packaged crates of the dry run into
  `$CARGO_HOME/registry/src/<hash>/<crate>-<version>` and does not
  unpack again while the version stays the same, and the verify build
  reuses compiled libraries of those "registry" crates from the shared
  target directory. After a code change at the same version, the second
  run therefore built against the first run's code (found when
  codeless-core verified against an old codeless-search). `publish-check`
  now runs the dry run with its own target directory
  (`target/publish-check`, emptied first), empties `target/package`, and
  removes the unpacked `<member>-<workspace version>` directories of the
  workspace's published crates from every `registry/src/*/`, nothing else.

## Verified (2026-10-18, the orchestrator)

On main with tree-search and results-document merged: `cargo xtask
ci`, `cargo xtask red`, `cargo xtask publish-check` twice in a row
(both exit 0, every upload aborted), and `cargo install --locked
--path crates/codeless` into a temporary root, whose `codeless
--version` prints `codeless 0.1.0` (version-flag merged meanwhile).
