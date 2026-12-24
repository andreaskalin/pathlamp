# Releasing

How a version of pathlamp gets to crates.io. Steps marked **⚠️** are
the maintainer's by hand: they log in to accounts, create tokens, or
send something to crates.io that can never be taken back. Steps marked
**automated** are done by a script, by CI, or by an agent working in
the repository.

## What cannot be undone

* A published version is permanent. crates.io never lets a version be
  overwritten, and the code cannot be deleted. `cargo yank` only stops
  new dependents from picking the version.
* Deleting a whole crate is allowed only while nothing depends on it.
  Once `pathlamp` is published, every library crate has a dependent, so
  the first publish of 0.1.0 spends that version number for good.
* There is no way to reserve a name. That is why the first publish is
  the real workspace and not placeholders.

## Version numbers

| Part | Goes up when |
|---|---|
| first | 1.0, and later only for a major break |
| second | a milestone is finished, or something breaks for scripts, keys or the configuration |
| third | anything else worth releasing: fixes and small additions |

Below 1.0 cargo reads them the same way: a new second part may break
something, a new third part is safe to upgrade to. Every published number
is permanent, so none is spent on a build: between releases the commit
says which code it is: `pathlamp --version` of a release build from the
repository ends in it, as in `pathlamp 0.1.0 (3f2a91c)`, while the
published crate and a build at the tag of its version say `pathlamp 0.1.0`.
The commit is the one the build was made on, with or without changes not
committed, and a tag made after a build does not by itself change what it
says. All crates of the workspace have one version.

## Rate limit

crates.io lets one account publish a burst of 5 new crates, then one
new crate every 10 minutes. Updates of existing crates: a burst of 30,
then one per minute. The error names the time of the next allowed
publish.

* The first publish has twenty-three new crates: five at once, then eighteen
  at ten-minute intervals, about three hours, nearly all
  waiting. Use the loop below, crate by crate.
* Later releases are updates. Twenty-three fit in one burst, and CI runs one
  `cargo publish --workspace`.

## Crate order

The order is dependency order (it is what cargo itself publishes in),
so an interruption anywhere leaves a consistent registry: every
published crate's dependencies are already up. A test
(`xtask/tests/release.rs`) checks that this list is the published set
of the workspace with dependencies first.

```
pathlamp-command
pathlamp-fs
pathlamp-keymap
pathlamp-platform
pathlamp-text
pathlamp-ext
pathlamp-config
pathlamp-model
pathlamp-search
pathlamp-highlight
pathlamp-markdown
pathlamp-source
pathlamp-theme
pathlamp-index
pathlamp-data
pathlamp-layout
pathlamp-nav
pathlamp-git
pathlamp-term
pathlamp-core
pathlamp-rpc
pathlamp-tui
pathlamp
```

`pathlamp-ptytest` and `xtask` are never published (`publish = false`).

## The steps

### 1. Automated: the tree is ready

On `main`, clean tree: `cargo xtask ci`, `cargo xtask publish-check`
and `scripts/install-smoke.sh --path crates/pathlamp` pass; the
workspace version and the twenty-two `=<version>` requirements agree (the
metadata check of `publish-check` proves it). You see: all green and
`git status` empty.

`publish-check` is the rehearsal. It runs `cargo publish --dry-run
--workspace`, which packages and builds all twenty-three crates against each
other. A dry run of one crate alone (`cargo publish --dry-run -p
pathlamp-core`) fails before the first publish, with "no matching
package named `pathlamp-command` found", because its dependencies are
not on crates.io yet; only the workspace-wide dry run, or one with
dependency-closed `-p` sets, can pass.

### 2. ⚠️ Log in to crates.io with the private GitHub account

crates.io login is by GitHub account only. **Two GitHub accounts exist
and one of them belongs to a customer: `andreaskalin-rs` must never
be used here.** Before "Log in with GitHub", check in the browser which
account GitHub is signed in as, and sign out of the customer account if
it is the one. The crates.io account stays bound to the GitHub identity
you log in with, so a wrong choice is not easily undone.

1. Open https://crates.io, Log in with GitHub, authorise.
2. Account Settings: add and verify an email address (crates.io wants it
   verified before a token works).

### 3. ⚠️ Create the first-publish token

The first publish of a crate needs an API token; trusted publishing
cannot do it.

1. https://crates.io/settings/tokens, New Token. Name `pathlamp first
   publish`, expiry one week.
2. Scopes: `publish-new` and `publish-update`, nothing else.
3. Crates: if the field accepts a pattern, `pathlamp*`; otherwise the
   twenty-three names above.
4. Copy the token once; the page does not show it again. Run `cargo
   login` and paste it. You see: "Login token for `crates-io` saved".

The token goes nowhere else: not into a chat, a file, or CI.

### 4. ⚠️ Publish (permanent)

From a clean `main`, on the commit that is to be 0.1.0. This reads the
crate order from the block above, so run it in the repository root.

```sh
set -eu
order=$(grep -E '^pathlamp[a-z-]*$' docs/releasing.md)
for crate in $order; do
    until out=$(cargo publish -p "$crate" 2>&1); do
        printf '%s\n' "$out" >&2
        case $out in
        *"already exists"*)
            echo "$crate: already published, going on" >&2
            break ;;
        *429*|*"try again after"*)
            when=${out#*try again after }
            when=${when%% or *}
            at=$(date -d "$when" +%s 2>/dev/null || echo 0)
            wait=$((at - $(date +%s) + 5))
            [ "$wait" -ge 5 ] && [ "$wait" -le 3600 ] || wait=600
            echo "$crate: rate limited, sleeping ${wait} s" >&2
            sleep "$wait" ;;
        *)
            echo "$crate: publish failed, stopping" >&2
            exit 1 ;;
        esac
    done
    printf '%s\n' "$out"
done
```

You see: five `Published` lines at once, then one about every ten
minutes. After the start it needs no attention. The first `Published`
is the moment the version can no longer be reused. If the loop stops
on a real error, fix the cause and run it again: crates already up are
skipped.

### 5. Automated: install from crates.io

On a machine or in a container without the repository:

```sh
scripts/install-smoke.sh --container podman
```

(or `--registry` on a machine that has cargo). It runs `cargo install
pathlamp` into a temporary root and checks that `pathlamp --version`
prints `pathlamp <workspace version>` (with `--path`, a commit may follow
it). The install builds the default
features, tree-sitter among them, so the machine needs a C compiler;
`--no-default-features` (a build without tree-sitter and without C) is
not what `cargo install pathlamp` gives. Then tag the published commit
and push the tag: `git tag v0.1.0 && git push origin v0.1.0`.

### 6. ⚠️ Revoke the token, set up trusted publishing

1. Revoke the token at https://crates.io/settings/tokens and run `cargo
   logout`.
2. For each of the twenty-three crates: its Settings page on crates.io,
   Trusted Publishing, Add, GitHub, with exactly these four fields:

   | Field | Value |
   |---|---|
   | Repository owner | `andreaskalin` |
   | Repository name | `pathlamp` |
   | Workflow filename | `ci.yml` |
   | Environment | `release` |

   Twenty-three identical forms.
3. In the GitHub repository settings: a tag ruleset on `v*` that lets
   only the maintainer create, update or delete those tags, and the
   environment `release`, limited to tags `v*` (Deployment branches and
   tags, the rule `v*` of type tag).

### 7. Automated, then ⚠️: the tag run

The `publish` job of `.github/workflows/ci.yml` runs only on tags `v*`,
after every check job of the same run (Linux glibc, musl, without
tree-sitter, arm64, macOS on Intel, Windows, the multiplexer smoke test
and `publish-check`), in the environment `release`: nothing is published
before all tests have run on the tagged commit. The job `macos-arm64` is
not waited for: GitHub often has no such machine, and then the run is
marked as failed though the publish goes on; look whether it was cancelled
or failed. A job marked
`continue-on-error` counts as passed even when it fails, so no job
may carry that mark when a release is tagged. It holds no secret:
it may ask GitHub for a signed id token (`permissions: id-token: write`),
crates.io's own action (`rust-lang/crates-io-auth-action`) trades that
at crates.io for a token that expires after 30 minutes and is revoked
when the job ends, and the job runs `cargo publish --workspace
--no-verify` with it (the verifying dry run already ran in
`publish-check`). Then the `install-smoke` job installs the published
crate and checks its version.

Rehearsal without a new version: push the tag again for the same
version, for instance as `v0.1.0-rehearsal`. `cargo publish
--workspace` is expected to stop at "already exists"; what matters is
that the token exchange succeeded.

⚠️ After a tag run has exchanged a token, switch on "Trusted
Publishing Only" on each of the twenty-three crates, so that token publishing
is disabled.

### 8. Next release

Automated: check that no job in `.github/workflows/ci.yml` has
`continue-on-error`, bump the workspace version and the twenty-two `=<version>`
requirements, run `cargo xtask docs` (the manual pages carry the
version; see below) and commit what it changes, merge. ⚠️ Push the tag. CI publishes. You see: twenty-three
`Published` lines in one job.

## Manual pages and shell completions

`cargo xtask docs` generates them from the same argument definitions the
binary parses, and `cargo xtask docs --check` (in `cargo xtask ci`)
fails when a committed copy is out of date. They are committed so that a
package can use them without building anything:

| File | Install as |
|---|---|
| `docs/man/pathlamp.1`, `docs/man/pathlamp-NAME.1` | `man1/` of the manual path, for example `/usr/share/man/man1/` |
| `completions/pathlamp.bash` | `pathlamp` in `/usr/share/bash-completion/completions/` |
| `completions/_pathlamp` | `_pathlamp` in a directory on zsh's `fpath`, for example `/usr/share/zsh/site-functions/` |
| `completions/pathlamp.fish` | `/usr/share/fish/vendor_completions.d/` |

`cargo install pathlamp` installs only the binary, so these files are
for distribution packages and for people who copy them. The binary
produces them through a hidden option, `pathlamp --generate list` and
`pathlamp --generate KIND`; it is not part of the interface and is not
in `--help`.

## Fallback: a token in CI

If trusted publishing does not work for this project, use a crates.io
token scoped to `publish-update` and the twenty-three crate names, with an
expiry, stored as a secret of the environment `release` named
`CARGO_REGISTRY_TOKEN` (Settings, Environments, `release`, Environment
secrets; never in the repository). The `publish` job is the same with
`secrets.CARGO_REGISTRY_TOKEN` in place of the action's token.
Revoke the token as soon as trusted publishing works.
