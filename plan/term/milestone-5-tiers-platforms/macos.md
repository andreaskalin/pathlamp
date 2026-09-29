# macOS

As a reader
I want codeless to work correctly on macOS, including when its input
is piped
so that the same binary is first-class on my Mac, not just on Linux.

## Refinement

* macOS aarch64 is first-class per `architecture.md`'s platform table:
  tested in CI, not merely best-effort. This story adds the CI job and
  closes the macOS-specific gaps already flagged, rather than
  introducing new platform code outside `codeless-platform`.
* Exercises the `tty-input` caveat on real macOS CI: `/dev/tty` cannot
  be polled with `kqueue` (crossterm #500, mio #1377, `[V]` issue
  titles), and `poll(Duration::ZERO)` can incorrectly return false
  (crossterm #839, `[V]` issue title only, behaviour itself
  unverified). `tty-input` already uses `use-dev-tty`; this story adds
  the macOS CI harness run that actually proves keys still work with
  piped stdin on this platform, turning that story's deferred caveat
  into a tested fact.
* `pbcopy` is exercised here as `native-clipboard`'s macOS backend: CI
  confirms `clip.copy` under policy `native` invokes `pbcopy`
  correctly on macOS, since `native-clipboard`'s own tests only cover
  the Linux commands.
* No new platform abstraction is introduced: any macOS-specific code
  needed lives in `codeless-platform`'s `tty` and `clipboard` modules, consistent
  with the isolation rule that all `cfg(unix)`/`cfg(windows)` code
  stays inside `codeless-platform`.
* This CI job depends on decision D3 (hosted macOS runners), noted as
  a milestone-level ⚠️; if D3 is not yet resolved when this story is
  picked up, that blocks the CI wiring specifically, not the
  underlying code, which can still be written and covered by
  non-macOS-specific harness tests in the meantime.

## Acceptance criteria

- [ ] A macOS CI job runs the full `codeless-ptytest` harness suite
      and passes.
- [ ] The macOS CI job specifically includes the piped-stdin key-input
      test from `tty-input` (`echo body | codeless -` then sending a
      key), and it passes on macOS.
- [ ] A macOS CI job test confirms `clip.copy` under policy `native`
      invokes `pbcopy` with the copied text on its stdin (using a
      substituted script rather than touching the real clipboard).
- [ ] The build succeeds on macOS aarch64 in CI with no additional
      manual steps beyond what the Linux build already requires.
- [ ] The crossterm #500/#839 caveat comment added in `tty-input` is
      updated to state that #839's behaviour is now verified (or still
      unverified, with a note why) based on what the macOS CI run
      actually observes.

## Execution notes

* **Crates:** codeless-term, codeless-platform (tty, clipboard).
* **Commands:** clip.copy (pbcopy backend).
* **Depends on:** term/milestone-1 (tty-input), term/milestone-3
  (native-clipboard).
* **Model:** sonnet.
