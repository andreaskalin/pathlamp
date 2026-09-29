# Native clipboard

As a reader
I want `clip.copy` to use my desktop's real clipboard when I'm
running codeless locally
so that copying works the same way it does in every other local
program, with no terminal escape sequence involved.

## Refinement

* Implemented as external commands found on `$PATH`, not a linked
  clipboard library: `wl-copy` (Wayland), `xclip` or `xsel` (X11),
  `pbcopy` (macOS), `clip.exe` (Windows/WSL). This matches the track's
  design stance of invoking existing tools rather than reimplementing
  them, and keeps `codeless-term` free of C dependencies.
* Selection order when more than one is available: prefer `wl-copy`
  when `WAYLAND_DISPLAY` is set, otherwise `xclip` then `xsel` when
  `DISPLAY` is set, otherwise the platform-specific command
  (`pbcopy`, `clip.exe`). The first found on `$PATH` for the current
  platform is used; none found is error code 1004 (unavailable), not
  a silent no-op.
* The text is piped to the chosen command's stdin; codeless does not
  parse or rely on any of these commands' stdout.
* This is the mechanism `clipboard-policy` selects for the `native`
  policy value (and for `auto`'s local case); this story implements
  the mechanism in isolation, invoked directly with a fixed policy of
  `native` for its own tests.
* The same size cap from `osc52` (about 74 KB, with the same
  refuse-or-truncate behaviour) applies here too, so behaviour is
  consistent regardless of which mechanism `clip.copy` resolves to.
* Windows's `clip.exe` backend is named here but only exercised in
  milestone 5's `windows` story, where Windows CI actually exists;
  this story's automated tests cover the Unix commands, since the
  harness runs on Linux/macOS CI.

## Acceptance criteria

- [ ] With `xclip` present on `$PATH` (a fake script substituted in
      the test) and no `WAYLAND_DISPLAY`, `clip.copy` under policy
      `native` invokes it with the copied text on stdin.
- [ ] With `wl-copy` present and `WAYLAND_DISPLAY` set, `clip.copy`
      prefers it over `xclip`/`xsel` even if both are present.
- [ ] With no supported command found on `$PATH`, `clip.copy` under
      policy `native` returns error code 1004.
- [ ] `clip.copy` above the size cap under policy `native` refuses (or
      truncates with `truncate=true`) the same way it does under
      `osc52`.
- [ ] `clip.copy` is reachable through `codeless ctl clip.copy
      text=hello` with policy forced to `native` in a headless
      session, using a fake clipboard command on `$PATH`.

## Execution notes

* **Crates:** codeless-term, codeless-platform (clipboard).
* **Commands:** clip.copy (adds the native mechanism; signature owned
  by osc52).
* **Depends on:** clipboard-policy.
* **Model:** sonnet.
