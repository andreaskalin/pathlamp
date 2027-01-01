# Core track

The platform every other track builds on. This track owns the Cargo
workspace itself, plus `pathlamp-text`, `pathlamp-model`,
`pathlamp-command`, `pathlamp-core`, `pathlamp-rpc`, `pathlamp-config`
and the `pathlamp` binary. It delivers text handling, the document
model, the command dispatcher, the command line, sessions, the control
socket, events, jobs and configuration. It builds no terminal UI and
no markdown support; those belong to the `tui` and `markdown` tracks
and consume what this track exposes as commands.

This track exists on its own because everything else in the project
calls into it. Keys, the prompt, scripts and later clients all reach
the same dispatcher this track builds; if the command API is wrong,
every other track inherits the mistake. Keeping it separate also lets
the inside-out method start from the first commit: a script can open a
file and query it before there is a single line of terminal code.

Execution order: milestones 0 and 1 are the very first work in the
whole project, ahead of every other track. Milestone 2 opens phase 2
and is what makes the rest of the project testable from outside, over
a socket, without a terminal. Milestone 3 lands in phase 3, alongside
the tracks that start needing user-facing options. Milestone 4, also
phase 3, is development tooling the orchestrator verifies with.

Design stances:

* **The command API is the product's spine.** Keys, the prompt,
  scripts, tests and later clients all call the same dispatcher.
  Nothing user-facing exists outside it, so a feature is complete only
  once it is a command (see `docs/command-api.md`, Layers).
* **No embedded scripting language.** Scripts are external programs.
  A process spawn from bash costs about 0.4 ms, measured locally,
  while a persistent connection costs microseconds per request (see
  `docs/research/external-scripting.md`, section 9). That gap is why
  the command line client must be native and exit the moment its
  reply arrives, rather than lean on an interpreter embedded in the
  core.
* **Structured data, not strings.** Kakoune's `%sh{}` model passes
  everything as text, so every extension round-trips through nested
  shell, kak and script quoting, and the kak-tree-sitter author
  reports the design "shows its limit" once two integrations stream
  real data over it (`docs/research/external-scripting.md`, section
  1). pathlamp answers with JSON in and JSON out, with `--raw` kept
  as a convenience for shell pipelines, not as the wire format.
* **The dispatcher is synchronous and single-threaded.** State lives
  on the main thread and commands execute one at a time, in arrival
  order. This is what neovim and kakoune's own testing lessons
  recommend: an in-process `dispatch(method, params)` is fast,
  deterministic and needs no locks (`docs/research/external-scripting.md`,
  section 4-5). Long work becomes a job instead of blocking a call.
* **Self-describing.** `rpc.discover` is generated from the Rust
  types behind the registry, not hand-maintained. The research survey
  found no actively maintained Rust crate that already does this well
  for a socket transport, which is why pathlamp generates its own
  OpenRPC document from `schemars` (`docs/research/external-scripting.md`,
  section 7). Documentation and any client bindings are generated
  from that document.
* **Licence hygiene is enforced by tooling** from the first commit.
  Several attractive dependencies surveyed for later tracks carry
  MPL-2.0 or GPL terms (`docs/research/code-intelligence.md`, section
  9), so the allow-list has to reject the wrong licence automatically
  rather than rely on a reviewer noticing.
* **Hand-rolled wire layer.** `serde_json` over a line-delimited Unix
  socket. The JSON-RPC crates surveyed are either HTTP/WebSocket
  oriented with the IPC transport issue still open, or unmaintained
  since 2021 (`docs/research/external-scripting.md`, section 7), so
  the dispatcher, framing and client are written directly against
  `serde_json` and a `UnixListener`.

## Milestones

* [x] **Milestone 0 — Foundation** ([milestone-0-foundation.md](milestone-0-foundation.md)) — 11 pts
  The workspace, the toolchain pin, `cargo xtask ci`, the licence
  allow-list and the fixture corpus every later story's tests draw on.
  Demo: `cargo xtask ci` passes on a walking skeleton, and fails the
  moment a GPL-licensed crate is added to any `Cargo.toml`.
* [x] **Milestone 1 — Text, model and commands** ([milestone-1-text-model-commands.md](milestone-1-text-model-commands.md)) — 29 pts
  The text store, the document model and the command dispatcher as
  pure libraries, plus `pathlamp run` as the first client to reach
  them.
  Demo: `pathlamp run doc.parse path=prompt.md | jq '.document.blocks | length'`.
* [x] **Milestone 2 — Sessions and sockets** ([milestone-2-sessions-sockets.md](milestone-2-sessions-sockets.md)) — 46 pts
  A long-lived session reachable over a control socket from any
  language, with events and jobs.
  Demo: a headless `pathlamp serve`, driven end to end by `pathlamp
  ctl` from bash, including a live event subscription.
* [x] **Milestone 3 — Configuration** ([milestone-3-configuration.md](milestone-3-configuration.md)) — 13 pts
  Typed, layered configuration that is never required and is always
  inspectable.
  Demo: start with no configuration file, add a profile, then run
  `pathlamp run config.sources` to show where each value came from.

* [x] **Milestone 4 — Development tooling** ([milestone-4-dev-tooling.md](milestone-4-dev-tooling.md)) — 6 pts
  Hosted CI reproduced locally in its own image, and red commits
  checked by a command.
  Demo: `cargo xtask ci-container` passes both jobs; `cargo xtask red`
  lists a story branch's red commits and their failing tests.

* [x] **Milestone 5 — Hardening** ([milestone-5-hardening.md](milestone-5-hardening.md)) — 6 pts
  A session's memory stays bounded whatever its socket clients do:
  bounded event queues, bounded request lines.
  Demo: a subscriber that stops reading; the server's memory stays
  flat and the subscriber sees a gap in `seq`.

* [ ] **Milestone 6 — Upkeep before the language servers** ([milestone-6-upkeep.md](milestone-6-upkeep.md)) — 9 pts
  Phase 9, or earlier when a version needs one (P144): one language table, `view.rs` and `sym.rs` split, large
  files opened faster.
  Demo: a 2 MiB markdown file opens with no wait to notice.

* [ ] **Milestone 7 — Fewer faults** ([milestone-7-fewer-faults.md](milestone-7-fewer-faults.md)) — 32 pts
  Phase 6 (0.4, P139, P144): tests that find slow commands and lost places by
  themselves; the reader's place is brought over a change in one way.
  Demo: a command that is made slow on purpose fails the tests by name.
* [ ] **Milestone 8 — One owner for each thing** ([milestone-8-one-owner.md](milestone-8-one-owner.md)) — 45 pts
  Phase 9 (0.7, P143, P144): one owner of the reader's place, messages that
  know whose they are, one way to ask for a job.
  Demo: a file is written over and over while the terminal changes its size, and the reader's line stays.

Total: 197 pts across 9 milestones.
