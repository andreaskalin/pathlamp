# Publishing 0.1.0

As the maintainer
I want the twenty crates on crates.io, published once by hand and
afterwards from GitHub Actions without a long-lived secret
so that `cargo install pathlamp` works, the names are ours, and the
next release is a tag.

## Refinement

Written 2026-10-13. Sources are named per fact; what could not be
checked says so. Adjusted 2026-12-13 for the move of the repository and
CI to GitHub ([github-move](github-move.md), P93): trusted publishing,
the protected tags and the fallback are GitHub's now; the As built
section and the ticked criteria stay as they were done. The workspace side (metadata, versions, the check) is
the previous story, [Publishable workspace](publishable-workspace.md);
this story does not start before it is merged.

### What cannot be undone

* "a publish is generally permanent. The version can never be
  overwritten, and the code cannot be deleted" (Cargo book,
  https://doc.rust-lang.org/cargo/reference/publishing.html). `cargo
  yank` only stops new dependents: "A yank does not delete any code".
* crates.io's usage policy allows an owner to delete a whole crate
  only if "the crate has been published for less than 72 hours", "only
  has a single owner", "has been downloaded less than 1000 times for
  each month it has been published" and "is not depended upon by any
  other crate on crates.io" (https://crates.io/policies, read from its
  source `svelte/src/routes/policies/+page.svelte` in
  rust-lang/crates.io, since the page renders in the browser). For
  this workspace the last condition fails for every library crate the
  moment `pathlamp` is published; so in practice: the first publish is
  permanent, and 0.1.0 is a version number that is spent.
* The same policy forbids a package that "exists only to reserve a
  name for a prolonged period of time". That is why D4 says publish
  the real workspace rather than placeholders: there is no reservation
  mechanism (the Cargo book's "first-come-first-serve" is the whole
  rule), and an empty `pathlamp` could be removed by the crates.io
  team.

### Rate limit, and what it does to the order

* crates.io: "a burst of 5 new crates published at once by a single
  user account" and "1 crate every 10 minutes allowed after that
  burst"; updates to existing crates: a burst of 30, then 1 per
  minute; exceptions "only in exceptional circumstances", through the
  support page (https://crates.io/docs/rate-limits, read from
  `svelte/src/routes/docs/rate-limits/+page.svelte`; the numbers agree
  with `src/rate_limiter.rs`: `PublishNew => 5` and `10 * 60`). The
  error names the time of the next allowed publish.
* Twenty new crates are therefore 5 at once and 15 more at ten-minute
  intervals: about two and a half hours, nearly all waiting. A single
  `cargo publish --workspace` would stop at the sixth crate: nothing
  in cargo's documentation says it waits for a rate limit (unverified
  either way), and a stop leaves the workspace "in a partially
  published state" (Cargo changelog 1.90). Whether a rerun
  of `--workspace` skips versions that are already up is unverified
  (cargo issue 14789 shows a warning "crate X already exists on
  crates.io index" for a dry run only). So the first publish goes
  crate by crate with `-p`, in cargo's order, from a loop that retries
  on the rate-limit error (the runbook). Later releases are updates:
  twenty fit in one burst and one `cargo publish --workspace`.
* The order is dependency order, so an interruption anywhere leaves a
  consistent registry: every published crate's dependencies are up.

### Token first, trusted publishing after

* crates.io login is by GitHub account only (D4). ⚠️ Andreas has two
  GitHub accounts and one belongs to a customer: before "Log in with
  GitHub" on crates.io, he checks which account the browser is signed
  in to, and uses his private one. The crates.io account is bound to
  that GitHub identity afterwards.
* crates.io "will also need to provide and verify your email address"
  before a token can be used (Cargo book, publishing.html).
* The first publish of a crate needs an API token: "Your crate must
  already be published to crates.io (initial publish requires an API
  token)" (https://crates.io/docs/trusted-publishing, read from
  `svelte/src/routes/docs/trusted-publishing/+page.svelte`). The token
  is created on https://crates.io/settings/tokens with an expiry and
  the scopes `publish-new` and `publish-update`; crates.io tokens can
  be "limited to only work for specific crate names"
  (https://blog.rust-lang.org/2023/06/23/improved-api-tokens-for-crates-io/);
  whether that field takes a pattern such as `pathlamp-*` is
  unverified, so the runbook lists the twenty names if it does not.
  `cargo login` stores it in `~/.cargo/credentials.toml`; the token is
  revoked on crates.io when the publish is done, and never stored
  anywhere in the repository or in CI.
* Later releases use trusted publishing from GitHub Actions
  (https://crates.io/docs/trusted-publishing). The configuration is
  per crate, on each crate's Settings page under Trusted Publishing,
  GitHub: Repository owner `andreaskalin`, Repository name `pathlamp`,
  Workflow filename `ci.yml`, Environment `release`. Twenty crates,
  twenty identical forms; Andreas's, since they are owner actions. The
  publish job may ask GitHub for an OIDC token (`permissions:
  id-token: write`); crates.io's own action
  `rust-lang/crates-io-auth-action` exchanges it for a crates.io token
  that "automatically expire[s] after 30 minutes", and the job passes
  it to `cargo publish` as `CARGO_REGISTRY_TOKEN`. Thirty minutes is
  short for twenty verify builds on a shared runner, so the
  `publish-check` job of the tag run does the verifying dry run first,
  and the publish job runs `cargo publish --workspace --no-verify`
  right after the exchange.
* Fallback if trusted publishing does not work for this project: a
  crates.io token scoped to `publish-update` and the twenty names,
  with an expiry, as a secret `CARGO_REGISTRY_TOKEN` of the GitHub
  environment `release`, never in the repository. The job is the same
  without the exchange.
* The publish job runs only on tags `v*`, which a repository ruleset
  on GitHub lets only Andreas push, in the environment `release`.
  Nothing publishes from a branch.
* "Trusted Publishing Only" (crate setting that disables token
  publishing, same blog post) is switched on for all twenty crates
  once the first CI publish has worked. Until then a token must stay
  possible.

### The runbook

The ordered list below is `docs/releasing.md`, which outlives the
plan. ⚠️ marks Andreas's steps; the rest an agent or CI does. "You
see" is what success looks like; "permanent" marks the point of no
return.

1. Agent: the previous story is merged; `cargo xtask ci`, `cargo
   xtask publish-check` and the dry run pass on `main`; `HANDOFF.md`
   names 0.1.0 as the version being published; the tree is clean. You
   see: all green, `git status` empty.
2. ⚠️ Andreas: in the browser, check which GitHub account is signed in
   (the private one). Open https://crates.io, Log in with GitHub,
   authorise. Add and verify the email address under Account
   Settings. About 10 minutes.
3. ⚠️ Andreas: https://crates.io/settings/tokens, New Token: name
   `pathlamp first publish`, expiry one week, scopes `publish-new` and
   `publish-update`, crates: the twenty names if the field takes no
   pattern. Copy it once; the page will not show it again. Run `cargo
   login` and paste it. You see: "Login token for `crates-io` saved".
   Never paste it into a chat, a file or CI.
4. ⚠️ Andreas, permanent: from a clean `main`, run the publish loop
   in `docs/releasing.md`: for each crate in cargo's order
   (pathlamp-command, pathlamp-fs, pathlamp-keymap, pathlamp-platform,
   pathlamp-text, pathlamp-config, pathlamp-model, pathlamp-search,
   pathlamp-highlight, pathlamp-markdown, pathlamp-nav,
   pathlamp-source, pathlamp-theme, pathlamp-index, pathlamp-layout,
   pathlamp-term, pathlamp-core, pathlamp-rpc, pathlamp-tui,
   pathlamp), `cargo publish -p <crate>`; on the rate-limit error
   sleep until the time it names and retry the same crate. You see:
   five "Published" lines at once, then one every ten minutes; about
   two and a half hours, unattended after the start. The first
   `Published` is the moment 0.1.0 can no longer be reused.
5. Agent or Andreas: on a machine or container without the
   repository, `cargo install pathlamp` and `pathlamp --version`. You
   see: twenty crates downloaded, one binary, `pathlamp 0.1.0`. Then
   tag `v0.1.0` on the published commit and push the tag.
6. ⚠️ Andreas: revoke the token on crates.io (`cargo logout` locally).
   Then, for each of the twenty crates, Settings, Trusted Publishing,
   Add, GitHub, the four fields above. About 20 minutes. Protect the
   tags `v*` with a ruleset and set up the environment `release` in
   the GitHub repository settings.
7. Agent: the `publish` job exists in `.github/workflows/ci.yml` (the
   agent's part, below) and the next tag run runs `publish-check`, then
   `publish` with trusted publishing. Rehearsal without a new
   version: a tag run on `v0.1.0` itself, where `cargo publish
   --workspace` is expected to stop at "already exists"; what matters
   is that the token exchange succeeded. ⚠️ Andreas then enables
   Trusted Publishing Only on each crate.
8. Next release, agent: bump the workspace version and the twenty
   requirements, update `HANDOFF.md`, merge. ⚠️ Andreas: push the tag.
   CI publishes. You see: twenty "Published" lines in one job.

Andreas's hands-on time: about 45 minutes, plus the waiting in step 4.

### Agent's part, in this story

* `docs/releasing.md`: the runbook above as prose with the exact
  commands, the publish loop as a shell snippet, the crate order, the
  GitLab settings, and the fallback. The loop is a snippet in the
  document, not an xtask: it sends to crates.io and only Andreas runs
  it.
* The `publish` job in `.gitlab-ci.yml`: tags `v*` only, environment
  `release`, `id_tokens` with audience `crates.io`, the exchange with
  `curl` and `jq` as in crates.io's GitLab documentation, `cargo
  publish --workspace --no-verify`, after `publish-check` in the same
  pipeline. The job never runs on a branch, and holds no secret.
* The install smoke test as a script (`cargo install pathlamp` in a
  clean container, `pathlamp --version`), run by hand after step 4
  and in the tag pipeline from then on.
* `HANDOFF.md` and `docs/decisions.md` D4 updated with the dates and
  the outcome; this story's ⚠️ criterion ticked only by the
  orchestrator after Andreas reports step 4 done.

### Out of scope

* Binaries, packages, AUR and Homebrew: the other stories. The
  source-based AUR package of [Packages](../milestone-4-installing/packages.md) builds from the
  published crate and so waits for this story.
* Publishing `pathlamp-ptytest` or `xtask`: no.
* A changelog: dropped in the previous story.

### For Andreas

* 0.1.0 as the first published version, of `main` as it is when the
  previous story merges (the handoff, now `plan/journal.md`, left open whether the first publish
  waits for phase 4). The number is spent once published.
* The first publish from his machine with a one-week token, not from
  CI with a token in a variable.
* Trusted publishing for later releases (twenty forms, once) with
  the scoped-token variable as the fallback, and Trusted Publishing
  Only after the first CI publish.
* No request to crates.io support for a raised new-crate limit; the
  loop waits instead. If two and a half hours is unacceptable, the
  support page is the alternative, and it may be refused.

## Acceptance criteria

- [x] `docs/releasing.md` exists, with the numbered steps above, the
      crate order, the publish loop as a runnable snippet, the four
      GitLab trusted-publishing fields, the fallback, and every step
      marked ⚠️ or automated; `plan/` is not referenced from it.
- [x] `.gitlab-ci.yml` has a `publish` job that runs only on tags
      matching `v*`, declares `environment: release` and an
      `id_tokens` entry with audience `crates.io`, contains no token
      and no variable that holds one, and runs after `publish-check`;
      a test in xtask parses the file and checks these facts.
- [x] The install smoke test script runs `cargo install pathlamp` in
      a container without the repository and asserts `pathlamp
      --version` prints the workspace version; before the publish it
      is exercised against a local registry stand-in or `cargo install
      --path`, and the tag pipeline runs it after the publish.
- [x] A publish dry rehearsal: `cargo xtask publish-check` (a
      `cargo publish --dry-run --workspace` from a clean target
      directory) on a clean `main` packages and verifies all twenty
      crates and exits 0. Changed on 2026-10-18 by the orchestrator:
      the criterion first asked for `cargo publish --dry-run -p
      <crate>` over the twenty names one by one, which cannot pass
      before the first publish (a crate's internal dependencies are
      not on crates.io yet; see As built).
- [x] ⚠️ Andreas has published 0.1.0 (step 4) and `cargo install
      pathlamp` works from crates.io (step 5); the tag `v0.1.0`
      exists; `docs/decisions.md` D4 and `HANDOFF.md` record the date.
- [x] ⚠️ Trusted publishing (GitHub Actions) is configured for all
      twenty crates and a tag run has exchanged a token successfully
      (step 7).

## Execution notes

* **Crates:** none (CI configuration, a script, documentation);
  xtask for the test of the job file.
* **Commands:** none.
* **Depends on:** publishable-workspace.
* **Model:** sonnet. A job file, a script and a document from a
  complete specification, but the job's security facts (no secret, no
  branch run) must be read carefully, so not haiku.

## As built

The agent's part, 2026-10-18. Nothing was published and no
authenticated request was made. Criteria 1 to 3 are done (not ticked:
the orchestrator ticks); criterion 4 is not met as written (below);
criteria 5 and 6 are Andreas's.

* `docs/releasing.md`: the eight steps each marked automated or ⚠️,
  the crate order once (a fenced block; the publish loop reads it with
  `grep`), the rate limit, the four trusted-publishing fields, the
  fallback, the warning about the customer's GitHub account, token
  scopes and revoking. The order is cargo's own, from `cargo publish
  --dry-run --workspace` (it differs a little from the order in the
  refinement: nav comes after layout). The loop retries a 429 and
  sleeps until the time the error names (600 s if it cannot read it),
  skips a crate that "already exists", stops on any other error. It was
  run against a fake `cargo` on `PATH` that answers 429 once, "already
  exists" once and an error once; it behaved as described.
* `.gitlab-ci.yml`: stages `check`, `publish`, `install-smoke`; the
  `publish` job (rules on `$CI_COMMIT_TAG =~ /^v.+/` only,
  `environment: release`, `id_tokens` `CRATES_IO_ID_TOKEN` with
  audience `crates.io`, `needs: [publish-check]`, the token exchange
  with `curl` and `jq`, `cargo publish --workspace --no-verify`, no
  `variables`); the `install-smoke` job after it. The exchange request
  (`{"jwt": ...}`, response field `token`) is written from memory of
  crates.io's documentation and not checked against a live exchange:
  step 7 of the runbook is where it is proved.
* `xtask/tests/release.rs` (red commit first): parses the file and
  checks the tag-only rule, the environment, the id token, `needs` and
  stage order, no job variables and no token variable, the smoke job;
  and that the documented crate order is exactly the published set with
  dependencies first (from `cargo metadata`); and that the document
  does not mention the plan directory.
* `xtask ci-container`: accepts `rules`, `needs`, `environment`,
  `id_tokens`; a job whose rules all test `$CI_COMMIT_TAG` is
  `tags_only` and skipped when no job is named (it says so); naming it
  runs it anyway.
* `scripts/install-smoke.sh` (`--registry`, `--path <dir>`,
  `--container <engine>`, `--expect <version>`): installs into a
  temporary `--root`, compares `pathlamp --version` with `pathlamp
  <workspace version>`, retries the registry install for ten minutes
  (index lag after a publish). The `--path crates/pathlamp` mode ran
  here and printed `ok: pathlamp 0.1.0`; a wrong `--expect` fails. The
  `--registry` and `--container` modes cannot run before the publish.
* Deviation, the rehearsal (criterion 4). `cargo publish --dry-run -p
  <crate>` over the twenty names does not exit 0 for all twenty: for
  pathlamp-core it fails with "no matching package named
  `pathlamp-command` found, location searched: crates.io index",
  because a single-crate dry run resolves internal dependencies from
  crates.io, where they are not yet. Only crates without internal
  dependencies pass (pathlamp-fs did); `-p pathlamp-command -p
  pathlamp-core` fails too, as the set is not closed under dependencies
  (pathlamp-config is missing); `cargo publish --dry-run --workspace`
  passes, and that is `cargo xtask publish-check`, which is the
  rehearsal. The loop's own logic is rehearsed with the fake `cargo`
  above. The criterion text should be amended to say so.

**0.1.0 is published (2026-12-24, 14:23 to 17:27 UTC):** Andreas ran the loop; 23
crates from commit `b2bce82d`, no error but the rate limit. `cargo install
pathlamp` in a clean `rust:1` container: `pathlamp 0.1.0`, 22 s. The tag `v0.1.0` is
on that commit; its CI run was cancelled, since the version was up already and
trusted publishing is not set up. Left: steps 6 and 7 of `docs/releasing.md`.
The same evening, at his word: the ruleset "release tags" (only an administrator, he
alone, makes, moves or deletes a tag `v*`) and the environment `release`, for tags
`v*` only. Andreas set up trusted publishing for the 23 crates with a script on the API
of crates.io, and revoked both tokens. Left then: a tag run that exchanges a token.

**The rest (2026-12-26):** the tag runs of 0.1.1 and 0.2.0 published all 23 crates by
trusted publishing (crates.io's API shows it for each version). Andreas switched on
"Trusted Publishing Only" for all 23 with a script on the API and says he is done; the API
shows `trustpub_only` true for each.
