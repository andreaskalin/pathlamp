# Release track

What turns a working program into something installed with one
command on Ubuntu, Arch and macOS, usable as `$PAGER`, and documented
well enough that someone other than its author can start, extend and
run it over their own multiplexer. This track owns no crate of its
own: pager behaviour lives in the `pathlamp` binary crate and
`pathlamp-term`, packaging is build tooling and CI, and documentation
is generated output plus a handful of hand-written guides.

The track exists separately because distribution and documentation are
cross-cutting concerns that only make sense once the functionality
they describe or ship is largely stable — but pager integration is the
exception that proves the rule: it makes pathlamp usable as a daily
`$PAGER`/`git`/`man` replacement early, well before the rest of the
project is finished, which is why it is scheduled as its own first
milestone rather than folded into packaging.

Execution order: milestone 1 (pager integration) is phase 4, as soon
as the markdown and terminal pipelines it depends on are ready.
Milestones 2 and 3 (packaging and documentation) are also phase 4, but
after the first release candidate exists — there is nothing to package
or fully document before that point.

Design stances:

* **A single static binary.** No C dependencies in the default build
  means a static musl build is trivial (`docs/architecture.md`, hard
  rules), and deploying to a remote host is copying one file. This is
  what makes the packaging milestone's "static binary copied to a
  fresh remote host runs" demo possible at all.
* **A drop-in for less where it costs nothing.** Standard input, `+N`,
  `+/pattern`, quitting when the content fits on one screen — the
  conventions `docs/research/web-and-navigator-ux.md` (section B3)
  lists as worth keeping. Explicitly not `LESSOPEN`, which the same
  research notes "has security history"; skipping it is a deliberate
  simplification, not an oversight.
* **Fast to first frame.** A pager that is slow to start is not used
  for `git log` or `man` in practice, which is why the pager milestone
  carries its own start-up budget as a story with a CI benchmark
  rather than leaving performance to be noticed later.
* **Documentation is generated where it can be.** The command
  reference, the key cheat sheet, the manual page and shell
  completions all come from the program itself — `rpc.discover` for
  the command reference (`docs/command-api.md`), and the same argument
  parser that drives the CLI for the man page and completions — so
  documentation cannot drift from what the code actually does.
* **Acknowledgements are complete.** Embedded syntaxes and grammars
  carry their own licences, and `docs/research/code-intelligence.md`
  (section 9) is explicit that shipping `two-face` and bat's bundled
  syntaxes obliges pathlamp to "ship an `--acknowledgements` output";
  this is a licence-compliance requirement, not a courtesy.

## Milestones

* [x] **Milestone 1 — Pager integration** ([milestone-1-pager.md](milestone-1-pager.md)) — 18 pts
  `-F`, `-X`, `-R` and the less-style command-line conventions, with a
  start-up budget enforced in CI.
  Demo: `git log --color | pathlamp`, `PAGER=pathlamp man ls`, and
  `pathlamp -F short-file.md` printing and exiting when it fits on
  one screen.
* [x] **Milestone 2 — Packaging** ([milestone-2-packaging.md](milestone-2-packaging.md)) — 630 pts
  Publishing the workspace to crates.io, and the bugs mended before
  0.2.0. Release builds and packages are milestone 4.
  Demo: `cargo install pathlamp`.
* [x] **Milestone 3 — Documentation** ([milestone-3-documentation.md](milestone-3-documentation.md)) — 19 pts
  A user guide, a scripting guide with a generated command reference,
  a terminal set-up guide, and licence acknowledgements.
  Demo: the terminal set-up guide, followed on a fresh zellij
  configuration, gives working clipboard and colours.
* [ ] **Milestone 4 — Installing without cargo** ([milestone-4-installing.md](milestone-4-installing.md)) — 16 pts
  Release builds for every target platform, distribution packages, and
  the user guide's install section.
  Demo: an Arch package; a Debian package; a static binary copied to a
  fresh remote host runs.
* [ ] **Milestone 5 — After 0.2.0** ([milestone-5-after-0-2.md](milestone-5-after-0-2.md)) — 309 pts
  The bugs and small findings open when 0.2.0 was published, mended
  before 0.3.
* [ ] **Milestone 6 — Left from 0.3** ([milestone-6-left-from-0-3.md](milestone-6-left-from-0-3.md)) — 69 pts
  What 0.3 did not wait for, what is found from 2026-12-31 on, and what
  is open when 0.3 is published (0.7, P136, P138).
  Demo: a record taller than the screen is scrolled, and its formulas
  are drawn.

Total: 1061 pts across 6 milestones.
