# Packaging for the web shell

As a maintainer
I want codeless-web built and described in the shape the web shell
project expects an app to arrive in
so that adding it to that shell is dropping in a build output, not a
bespoke integration each time either project changes.

## Refinement

* The exact packaging contract the web shell expects (a manifest
  format, an expected build output layout, a versioning scheme) is
  part of that project's own, not-yet-written plan — the same
  external unknown noted in `runtime-shim` and `intents`. This story
  scopes to what codeless controls: producing a well-defined,
  reproducible build output for `codeless-web` (standalone assets:
  static JS/CSS from the `html-rendering` and `web-keys` stories, plus
  the binary or its container) that a manifest can point at, without
  guessing the manifest's own schema.
* Builds on the release track's static-binary approach
  (`plan/release`) rather than inventing a second build pipeline: the
  same target list and static-linking approach apply to
  `codeless-web` as to the main binary, since both are part of the
  same workspace.
* Documents, in this track's own README or a short note the release
  track's documentation stories can link to, what a host integration
  needs to run `codeless-web` in embedded mode: the flag/environment
  variable from `runtime-shim`, the static asset paths, and the
  security properties from `web-security` that a host must not
  weaken (loopback bind, CSP, root confinement).
* Out of scope: publishing anything into the web shell repository
  itself, or registering the app in that project's own app registry —
  those are that project's stories, once it exists.

## Acceptance criteria

- [ ] A documented build command produces `codeless-web`'s binary and
      static assets in a fixed, named output directory, checked by a
      CI step that asserts the expected files are present.
- [ ] The build output's static assets (JS/CSS from `html-rendering`
      and `web-keys`) are content-hashed or versioned in their
      filenames, so a host can cache them safely across releases.
- [ ] A documentation file lists every environment variable and flag
      an embedding host must set to run `codeless-web` correctly,
      cross-checked against the actual flags `codeless-web --help`
      reports (a test fails if the two drift apart).
- [ ] Building `codeless-web` for the same targets the release track
      defines (Linux x86_64/aarch64 glibc and static musl, macOS
      aarch64) succeeds in CI.

## Execution notes

* **Crates:** codeless-web.
* **Commands:** none.
* **Depends on:** runtime-shim, intents, release/milestone-2.
* **Model:** sonnet.
