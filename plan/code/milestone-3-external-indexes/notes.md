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
