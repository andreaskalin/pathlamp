# Milestone 3 — External indexes: notes

Working notes of [the milestone](../milestone-3-external-indexes.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **There is no provider interface yet, and tier 1 is not a
  provider.** `sym.search`, `sym.definition` and `sym.references`
  (`crates/codeless-core/src/commands/sym.rs`) all go through
  `symbols_named(context, root, name, role, matching, limit)`, which
  takes the open `source` documents' extracted symbols
  (`Highlights::symbols_where`) and the session's `Index`
  (`Indexing::index`, `Index::lookup` by role and name), then `rank`
  (`codeless_index::rank`: same file, same directory, the rest),
  `checked` (every candidate's position verified against its file,
  read only under the canonical root, `read_under`; the first
  `READ_AT_MOST` = 200), `entries` (`path:line: text` with a link) and
  `results_document`. `ensure_index` starts `sym.index` the first time
  a session needs the project. This path **is** the tier 1 provider;
  provider-interface names it so and puts the tier 2 answers beside
  it, instead of refactoring `codeless-index` around a trait that
  tier 1 would then implement from outside the crate (the open
  documents live in core). `Symbol` (`codeless-model`) has no `stale`
  and no source name; the results of the three commands have no
  `source` field (only `sym.outline` has one).
* **codegraph, as installed.** `codegraph` 0.7.4 on Andreas's machine
  (`~/.nvm/.../bin/codegraph`) has `query`, `status`, `files` with
  `--json`, `context`, `index`, `sync`, `serve --mcp` (an MCP server
  on stdio) — and **no `callers`, `callees`, `node` or `impact`
  subcommand**; those are tools of the MCP server, which is where the
  research's list came from. Measured on this repository on
  2026-10-28: `codegraph status --json` and `codegraph query dispatch
  --json --limit 2` take 0.07 s wall each, so the CNV of the research
  is closed: spawning per query is fine, but 70 ms is more than a
  frame, so in a session it is a job (later-answers) and under
  `codeless run`, which has no loop, it runs in the calling thread.
  `query` is a fuzzy search with a `score` and `--limit` (default 10,
  so the provider passes a large limit and keeps the exact names);
  each node has `kind` (`enum`, `enum_member`, `file`, `function`,
  `import`, `method`, `struct`, `trait`, `type_alias`, `variable` on
  this repository), `name`, `qualifiedName`, `filePath` (relative to
  the project), `startLine`/`startColumn` (the node's start, not the
  name's: `pub fn` begins at column 4 for a method), `endLine`, and
  `updatedAt` (milliseconds since the epoch). `status --json` has no
  index time, only `pendingChanges`, and it reported none while the
  index put `Session::dispatch` at line 39 where the file has it at
  line 73: codegraph's own freshness is not trusted; staleness
  compares `updatedAt` with the file's modification time.
* **Running a program.** `codeless-platform::spawn` has `start(argv)`
  only (null stdio, no waiting). ext 1's user-commands adds
  `spawn::run` (captured streams on threads, a timeout, kill), and
  ext 1 is phase 4, before this milestone in the plan's order;
  codegraph-provider uses it (question 12). The name on the command
  line: only an identifier (`[A-Za-z0-9_]+`, what `identifier_at`
  reads from a document) is ever passed to `codegraph`; a `name=`
  with anything else gets no tier 2 answer. The root goes as
  `--path <root>`. The program is `codegraph` on `$PATH`, never a file
  of the repository; a repository's `.codegraph/` is read by
  codegraph itself, not by codeless.
* **`--wait` and job handles.** `codeless ctl --wait` waits for a
  result that `codeless_core::jobs::handle_job` accepts: it needs
  both `job` and `state`. A `sym.callers` that answers at once from
  tier 1 and starts a codegraph job can carry `job` and `state:
  "running"` beside its answer (question 2), so the demo's `--wait`
  prints the upgraded answer; `job.wait` and the tui's re-ask after a
  job (`crates/codeless-tui/src/indexing.rs`, built for `sym.index`)
  work the same way.
* **Tier 1 callers need extents.** The scope tier gives no extents
  (`located`: level 1, no extent); tree-sitter (code 5, built before
  this milestone) does. "The enclosing definition of a reference,
  from `locals.scm`" is wrong twice: `locals.scm` is out of scope in
  code 5, and the enclosing definition is the innermost definition
  whose `extent` contains the reference's offset, which the `Index`
  can compute for files read by tree-sitter and not for the others.
* **`tags` files, as they are.** The extended format
  (`docs/research/code-intelligence.md`, section 3): header lines
  `!_TAG_...` (among them `!_TAG_FILE_SORTED` 0, 1 or 2 for
  case-folded), then `name<TAB>file<TAB>address;"<TAB>fields`. The
  address is a line number (`--excmd=number`) or an ex pattern
  (`/^...$/`, the default, with `\/` and `\\` escaped); the fields are
  `kind` as one letter (or `kind:name` with `--fields=+K`) and
  `line:N` only with `--fields=+n`. So a reader needs: binary search
  when sorted (a few dozen small reads at most), a linear scan when
  not; the line from `line:` or the number, else by searching the
  file for the pattern, which is the same read `checked` does for
  every candidate; and a kind table (question 7). File names are
  relative to the tags file's directory; nothing in a tags file is
  trusted: every candidate goes through `checked` and `read_under`
  as index candidates do, so a crafted `tags` in a checked-out
  repository can point nowhere outside the project.
* **Waves.** Wave 1: provider-interface alone (the trait, the slot,
  the merge, `source`, tier 1 named). Wave 2, in parallel worktrees:
  later-answers (`commands/sym.rs`'s job path, `jobs/`, the tui's
  `indexing.rs`) and tags-provider (`codeless-index/src/tags.rs`, its
  registration in core's `providers.rs`). Wave 3: codegraph-provider
  (needs later-answers). Wave 4: call-hierarchy, then staleness
  (both edit `commands/sym.rs` and `codegraph.rs`; parallel only with
  a rebase). `commands/mod.rs` one-liners and `docs/configuration.md`
  sections are expected overlaps.
* **Split roles:** none of the six by the guide's triggers (no
  sanitising, no layout source mapping, no main loop). Subprocesses
  are "external commands", an escalation trigger of the guide: the
  orchestrator reviews codegraph-provider's diff with the security
  notes above and in the story, and runs `cargo xtask stress` before
  merging later-answers (jobs, threads) and codegraph-provider (a
  child process).
* **Contracts.** `sym.callers` and `sym.callees` are in
  `command-api.md`'s `sym` row and `command-signatures.md` ("`name`;
  a `results` document"); their result's fields (as
  `sym.references`: `name`, `complete`, `source`, `document`, and
  `job`/`state` per question 2) are a row edit by the orchestrator.
  Four things touch a contract and are the orchestrator's: `source`
  on five results (question 3), `stale?` on `Symbol` (question 4), a
  result that is also a job handle (question 2), and the rows above.
  The tiers table of `docs/architecture.md` needs no change; SCIP
  stays in the backlog.
* **2026-10-31, question 1's check:** the installed codegraph is still
  0.7.4 (Andreas). The latest on npm is 1.6.2 (MIT), whose README
  lists `codegraph callers <symbol>` and `codegraph callees <symbol>`
  with `--json`, and `impact`; so option (a) can be written against
  the command line once Andreas upgrades (verify the JSON shape first).
  1.6.2 also has anonymous usage telemetry, asked about by its
  installer, off with `codegraph telemetry off` or `DO_NOT_TRACK=1`.
  **Upgraded the same day** (Andreas: 1.6.2, telemetry off). Checked
  by the orchestrator on this repository: `codegraph callers <symbol>
  --json` (and `callees`, the same shape with `callees`) prints one
  object: `symbol`, `targets` (each `name`, `kind`, `filePath`,
  `startLine`, `id`, `qualifiedName`, `language`), `ambiguous`,
  `aggregation`, `filteredOut`, `total`, `truncated`, `limit`, and
  `definitions`, each with `definition` (as a target), `roots`,
  `callers` (each `id`, `name`, `kind`, `filePath`, `startLine`,
  `relationships`, such as `["calls"]`), `edges`, `total`,
  `truncated`, `limit`. Options `--path`, `--file` (narrow the
  definitions), `--limit` (default 20). A symbol not found prints
  `ℹ Symbol "…" not found` as text, not JSON, and exits 0: the
  provider must not take exit 0 for an answer. `codegraph status`
  warned of references awaiting `codegraph sync` from an interrupted
  run (some edges missing): stale-index handling matters.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) ⚠️ **codegraph has no callers on the command line.** The
  installed 0.7.4 cannot answer `sym.callers`; the research's
  `callers|callees|impact` are MCP tools. Options: (a) Andreas
  upgrades codegraph himself (`npm install -g
  @colbymchenry/codegraph@latest`; codeless downloads nothing) and
  runs `codegraph callers --help`; if the subcommand exists, the
  story is written against it, verifying the JSON shape first; if
  not, callers and callees come from tier 1 only and the demo
  becomes `sym.definition name=dispatch` with `source: "codegraph"`;
  (b) codeless speaks MCP over stdio to `codegraph serve --mcp`: a
  protocol to implement and a server per session, two of which
  exhausted inotify on 2026-10-27 [(a); blocks codegraph-provider,
  call-hierarchy and the demo]. (2) **A result that is also a job
  handle.** When a tier 2 provider works as a job, the command's
  result carries `job` and `state: "running"` beside the tier 1
  answer, so `codeless ctl ... --wait`, `job.wait` and the tui's
  re-ask give the upgraded answer with no new command. The
  alternative is the demo as two commands [yes; blocks
  later-answers]. (3) **`source` on `sym.search`, `sym.definition`,
  `sym.references`, `sym.callers`, `sym.callees`:** one string naming
  the sources whose candidates are in the result, sorted and joined
  with `+` (`scopes`, `tree-sitter`, `scopes+tree-sitter`, `tags`,
  `codegraph`, `tags+codegraph`), the same word for the tier 1 index
  as `sym.outline` uses; rows by the orchestrator [yes; blocks
  provider-interface]. (4) **`stale?: bool` on `Symbol`**, present on
  tier 2 candidates only, and ` (stale)` at the end of the results
  line; the orchestrator edits the Symbols section and the rows [yes;
  blocks staleness]. (5) **What a higher tier replaces.** The design
  note says a higher tier's candidates replace a lower tier's. A
  tier 2 index that has no entry for the name would then replace
  three scope candidates with nothing. Default: an empty answer is
  no answer, the lower tier stays; a non-empty higher answer replaces
  [yes; blocks provider-interface]. (6) **Tags generation.** Running
  Universal Ctags to make a `tags` file, with its detection probe and
  a configuration option, is a third of tags-provider; the milestone
  is about indexes that exist, and Andreas's machine has only
  `etags-ctags`, so he could not demo it. Default: generation and
  detection go to the backlog, tags-provider 5 → 4 [yes; blocks
  tags-provider]. (7) **Tag kinds.** Letters differ per language;
  the table: `f` function, `m` method, `c` `s` `g` `u` class, `i`
  interface, `t` type, `d` macro, `v` `l` variable, `e` `C` constant,
  `n` `p` `M` module, the long `kind:` form by name, anything else
  `variable` (the vocabulary rejects an unknown kind, and a
  definition with a wrong kind beats a dropped one) [yes; blocks
  tags-provider]. (8) **Where the lookups run.** A tags lookup in the
  calling thread, no job (a few dozen small reads); codegraph as a
  job in a session and in the calling thread under `codeless run`,
  with a 5 s timeout after which the child is killed [yes; blocks
  tags-provider and codegraph-provider]. (9) **Where a tags file is
  looked for:** `tags` in the project root of the file asked about
  (`project_root`, the root `sym.index` uses), nothing else (`TAGS`
  is Emacs's format, out of scope; no parent directories) [yes;
  blocks tags-provider]. (10) **What `sym.callees` lists:** at tier 1
  the call sites inside the function's extent (one line per site,
  the called name); from codegraph its callee nodes, one line per
  definition [yes; blocks call-hierarchy]. (11) **The upgrade in the
  viewer:** the tui re-asks the command when the job in the answer
  finishes, as it does after `sym.index` (`indexing.rs` generalised
  to any job an answer names), with a message `codegraph: N callers`
  as `indexed: N definitions` today; a single followed jump is never
  redone [yes; blocks later-answers]. (12) **`spawn::run` from
  ext 1.** codegraph-provider uses ext 1's runner; if ext 1 is not
  merged when the story starts, the story adds the minimal runner
  (captured stdout, a timeout, kill) to `codeless-platform::spawn`,
  which ext 1 then takes over [yes; blocks codegraph-provider].
  Only (2), (3), (4) and the rows touch a contract.
* **Points 21 → 24**: provider-interface 5 → "Symbol providers" 5 +
  "Answers that arrive later" 3 (split: the merge and the job are
  two mechanisms with their own red commits); tags-provider 5 → 4
  (question 6); codegraph-provider 5 unchanged; call-hierarchy 3 → 4
  (the tier 1 approximation from extents is real work, not a
  by-product); staleness 3 unchanged. Models: opus for
  provider-interface and later-answers (the seam every later tier
  uses; jobs and the viewer's re-ask), sonnet for the rest.

## Re-checked 2026-11-15 (against the code, before the first dispatch)

* **Decided by Andreas on 2026-11-15: every question of this re-check as
  recommended (P86 in `docs/decisions.md`).**

Each story has an "Adjusted (2026-11-15)" section. Andreas's decisions
of 2026-10-31 (questions 1 to 12, P82) stand. What applies to the
milestone:

* **What changed under the plan since 2026-10-28.** ext 1 brought
  `spawn::run`, `spawn::resolve` and job follow-ups (`Jobs::after`:
  run on the main thread with the registry, and what it returns is
  the job's result); code 5 brought extents, the source name per
  indexed file and tree-sitter on by default (P81). `commands/sym.rs`
  has the shape the plan describes; nothing of the provider interface
  exists yet, and the three results still have no `source`.
  codegraph is 1.6.2 here (checked today: `query`, `callers`,
  `callees`, `status` with `--json`; 0.15 to 0.25 s a run).
* **Dispatch order**, two at a time at most:
  1. **provider-interface** (opus, 5), alone. `codeless-index`:
     `lib.rs`, `provider.rs`; core: `commands/sym.rs`,
     `commands/providers/mod.rs`, `commands/mod.rs`, `session.rs`.
     Everything else waits for it.
  2. **later-answers** (opus, 5) beside **tags-provider** (sonnet,
     4). later-answers: core `commands/sym.rs`,
     `commands/providers/mod.rs`; `crates/codeless-tui/src/indexing.rs`;
     `crates/codeless/tests/ctl.rs`. tags-provider: `codeless-index`
     `tags.rs`, `lib.rs`; core `commands/providers/tags.rs`;
     `docs/configuration.md`. They meet in one line of
     `providers/mod.rs` only.
  3. **codegraph-provider** (sonnet, 4), after later-answers; it may
     start while tags-provider still runs (they meet in one line each
     of `codeless-index`'s `lib.rs` and `providers/mod.rs`, and in
     `docs/configuration.md`). `codeless-index` `codegraph.rs`; core
     `commands/providers/codegraph.rs`, `commands/user.rs` (the
     shared wait). No file of `codeless-platform`.
  4. **call-hierarchy** (sonnet, 5), alone: `codeless-index`
     `calls.rs`, `codegraph.rs`; core `commands/sym.rs`,
     `commands/providers/codegraph.rs`.
  5. **staleness** (sonnet, 3), last: it edits `provider.rs`,
     `tags.rs`, `codegraph.rs`, `locate`, `entries` and `Symbol`,
     which every earlier story has open. Not beside call-hierarchy
     (`codegraph.rs`, `providers/codegraph.rs`, `sym.rs`).
* **Before wave 1, the orchestrator's contract edits** (decided, P82):
  `source` on five results (question 3), a result that is also a job
  handle, with `failed` beside it when the provider failed (question
  2), the `sym.callers` and `sym.callees` rows; `stale?` on `Symbol`
  (question 4) before staleness.
* **Points:** no story is over 8, none is split. Proposed 24 → 26:
  later-answers 3 → 5, codegraph-provider 5 → 4, call-hierarchy
  4 → 5. The milestone file, the track README and the plan's totals
  still say 24 and 153: the orchestrator's to change.
* **Split roles:** none by the guide's triggers. Three things for the
  orchestrator itself: read the red test of provider-interface's
  last criterion (text from an external index never reaches a result
  raw); `cargo xtask stress` before merging later-answers and
  codegraph-provider; the security review of codegraph-provider's
  diff (argv fixed, the name an identifier, `PATH` only, the caps,
  the timeout and the kill, the child's environment).
* **New questions for Andreas** (numbered on from the twelve of
  2026-10-28; recommended defaults in brackets):
  (13) **A name tier 1 does not have, while codegraph is still
  running.** Today `sym.definition` with no candidate is error 1001
  `sym.not_found`, with `complete: false` in its data while the
  index is not built, and the viewer asks again by itself when the
  index is. Question 2 put the job's handle in a *result*; an error
  has no result. Options: (a) the error stays, with `job` beside
  `complete` in its data; the viewer asks again when that job
  finishes; `codeless ctl sym.definition --wait` prints the error at
  once, as it does today before the index is built, and `codeless
  run` is not affected (there the provider answers in the calling
  thread); (b) no candidates while a job runs is a result with an
  empty `candidates` and the job's handle, so `--wait` waits, at the
  price of a result that means "nothing yet" and a new message in
  the viewer. `sym.references`, `sym.callers` and `sym.callees`
  always return a document and are not affected [(a); blocks
  later-answers; the `sym.definition` row of
  `docs/command-signatures.md`].
  (14) **codegraph's telemetry.** 1.6.2 sends anonymous usage data
  unless it is switched off (`codegraph telemetry off`, or
  `DO_NOT_TRACK=1` in its environment). Andreas switched it off on
  his machine; another reader may not have. Should codeless set
  `DO_NOT_TRACK=1` for the `codegraph` it starts, so that reading a
  file in codeless never causes a network call the reader did not
  ask for? [yes; one line in codegraph-provider and a sentence in
  `docs/configuration.md`; blocks codegraph-provider].
  (15) **codegraph on Windows.** npm installs it there as
  `codegraph.cmd`. `spawn::resolve` finds exact file names only, and
  starting a `.cmd` goes through `cmd`, which P83 and P85 moved away
  from. Default: no codegraph provider on Windows in this milestone
  (the program is not found, tier 1 answers), said in
  `docs/configuration.md`, with a backlog entry [yes; blocks
  nothing; codegraph-provider writes the sentence].
  (16) **A large unsorted `tags` file.** A sorted file is searched
  with a few dozen small reads. An unsorted or case-folded one has
  to be read whole, in the calling thread, which in the viewer is
  the main loop. Default: an unsorted file over 8 MiB gives no
  answer (tier 1 stays), said in `docs/configuration.md`; Universal
  Ctags and Exuberant Ctags write sorted files unless told not to
  [yes; blocks tags-provider].
* **⚠️ Human dependencies** (checks on real tools, not questions):
  * **The codegraph daemon and inotify (2026-10-27).** codegraph
    servers of other sessions exhausted the inotify watches
    (524 288) more than once and failed the four file-watch test
    targets. Today a daemon runs for this repository
    (`.codegraph/daemon.pid`, started 07:51 by an agent's MCP
    server; `codegraph daemons` lists them). Before a stress or
    `ci` run of this milestone, check that the watches are free.
  * **Does the plain command line start a daemon or a scan?** Not
    checkable here while one runs. In a project with `.codegraph/`
    and no daemon: run `codegraph query x --json` and `codegraph
    status --json`, then see that no `daemon.pid` appeared and
    `lastIndexed` did not move. If it does start one,
    codegraph-provider needs a way to switch the provider off, and
    that is a question then. Needed before codegraph-provider is
    merged, not before it is dispatched.
  * **The installed codegraph is 1.6.2** (`codegraph --version`),
    telemetry off (Andreas, 2026-10-31). Question 1's ⚠️ is closed.
    `codegraph status --json` here: `initialized: true`,
    `lastIndexed`, 798 files, 20 716 nodes, no pending changes,
    `index.state: "complete"`.
  * **No real `tags` file can be made on this machine:** `ctags` is
    GNU Emacs's (`ctags (GNU Emacs 29.3)`). tags-provider is tested
    on fixtures written by hand to the format; a file from a real
    Universal Ctags, on another machine, is worth one look before
    the milestone's demo.
  * **The demo** (`codeless ctl sym.callers name=dispatch --wait`)
    on this repository: `dispatch` has 56 definitions and 662
    callers in codegraph's index, so the list is the first 200 and
    a line counting the rest.

## staleness, verified 2026-12-08

* ci, both clippy runs, red 2 of 2, stress 10 of 10.
* Review: the `codegraph status --json <root>` run goes through the
  same runner as the query (argv fixed, `PATH` only, 5 s, 1 MiB, the
  child's environment); it runs only after a non-empty callers or
  callees list, and a failure leaves the entries without `stale`.
  `sym.search`'s `Definition` gained `stale` too, so `sym.outline` is
  unchanged.
* Known, not a bug: when `tags` and codegraph both have a candidate at
  the same place, the merge keeps the first source's `stale` (the key
  is path, offset and name). The two can disagree only when one index
  is newer than the file and the other older.
* Existing tests changed by the story: struct literals gained
  `stale: None` and `indexed_at: None`; two binary tests of
  `sym.callers` (`crates/codeless/tests/sym_calls.rs`) expect the
  status call after the callers call.

## Mutants, 2026-12-08

Run on `main` at d7cb883b (in the `verify-main` worktree), `-j 2`,
`CARGO_PROFILE_DEV_DEBUG=0`, an empty `XDG_CONFIG_HOME`. The
milestone's code is the lines still in `main` that came from the six
stories' own commits (41 commits; `git blame` at HEAD).
codeless-index with `--test-package codeless`; codeless-core with
`--features tree-sitter` and `fs_root.rs`'s working-directory test
skipped (the copy has no `.git`). No baseline test failed.

| crate | found | caught | missed | unviable | timeouts |
|---|---|---|---|---|---|
| codeless-model | 0 | | | | |
| codeless-index | 311 | 105 | 123 | 30 | 53 |
| codeless-tui | 27 | 23 | 3 | 1 | 0 |
| codeless-core | 211 | 152 | 14 | 45 | 0 |

Most of the index crate's survivors are in staleness's `utc` (the
`lastIndexed` parser: no test asserts a parsed value) and in the tags
reader's parsing; the timeouts in loops hang and are detected, the
others are to be re-run alone. Stories code-3-mutants-index (5) and
code-3-mutants-core (3) add the tests; the milestone is ticked after
them and its demo.

**Correction (2026-12-08, found by code-3-mutants-index):** the run of
codeless-index passed `--test-package codeless` only, so the index
crate's own tests never ran against its mutants; most of its 123
"missed" were caught by tests that existed. A library crate's run
names its own package and the binary's: `--test-package <crate>
--test-package codeless`. The story's own scoped run used the crate's
package and found a real bug besides (a long line in a sorted `tags`
file hid the entries before it).

## The form of codegraph's callers (Andreas, 2026-12-11)

release 2 callers-list-stable found `sym.callers` alternating between
codegraph's answer (one definition line per calling function, as
call-hierarchy specified) and the files' answer (each call line with
its function). Andreas chose the call-line form: codegraph says which
functions call, the files say where; a function with no call line the
files can find keeps its definition line. For callees, call lines are
matched by name alone. A later answer now replaces the results list
its own question made current. call-hierarchy's criteria on
definition lines are superseded by this; the code 3 demo shows call
lines four times in a row.

## Demo, 2026-12-26

Andreas ran the demo on 0.2.0, from his laptop: the callers of `dispatch` from `.codegraph/`, the same list each time, following a call and back. All as specified. Found: a list asked for while the index is built is not filled in later; it is to be (release 5, callers-list-fills-itself).
