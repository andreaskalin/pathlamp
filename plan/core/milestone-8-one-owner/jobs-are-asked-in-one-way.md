# A job for an old text is always dropped and asked again

As a reader of files that change while I read
I want links, outlines, colours and drawings to be those of the text I see
so that nothing is missing or old after a quick change.

## Refinement

* **Why:** some 35 stories were about the order of jobs and events. Links, outlines, colours, formatting and lists each
  have a rule of their own for a job that runs when the text changes, and for one that failed.
* **One small part in the core** for a question about a document at a revision: at most one job for each document and thing asked for (links, outline); an ask
  for a newer revision is carried out when the old job has ended or been cancelled; an answer for an old revision is
  dropped; a job that failed is not started again by itself; whoever asks learns "made", "still at it" or "failed" in one
  look that starts nothing.
* **A question about a place** (a definition, references; the language servers of 0.5) may have several under way at
  once, each with its own job handle. It takes the other rules without that limit.
* This story makes it and moves two users to it, links and outlines, whose faults are the best known.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** nothing; not beside the place stories in the same files
* **Points:** 5. **Model:** opus (scheduling); a stress run

## Adjusted (2026-12-31)

**What exists**

* `Jobs` (`crates/pathlamp-core/src/jobs/mod.rs`): `when_done` (323, only when done), `after` (329), `after_end` (339), `cancel`
  (346), `collect` (355), `follow_up` (478). `Session::settle` (`session.rs:907`) runs what waits.
* **A cancelled job is noted as ended at once, but its thread runs on** until it looks.
* `Formats::look` (`crates/pathlamp-core/src/format.rs`) is already the "one look that starts nothing". It is the model.

**Today's users and their rules**

| User | About | A newer text while it runs | After a failure or cancel | Fits the one part |
|---|---|---|---|---|
| links, `doc.implicit_links` (`links.rs`; `ask_detection`, `carry_out_asks`, `start_detection` in `commands/doc.rs:1907-1973`) | document, revision | waits for the old job, then one more | not started again | **yes, this story** |
| outline of JSON and XML, `doc.data_outline` (`data_outline.rs:111-154`) | document, revision, depth; up to 256 KiB made at once | cancelled, a new one started | **the next ask starts it again** | **yes, this story** |
| outline of source | made by the colour job (`extract`, `commands/sym.rs:177`) | with the colours | with the colours | next story |
| colours, `doc.highlight` (`highlight.rs`; viewer: `tokens.rs`) | document, revision, viewport, rules | cancelled; also for another viewport | not by an outline (`first_ask`, 394) | next story |
| formatting, `doc.format` (`format.rs`; viewer: `format.rs`) | document, revision, longest line | cancelled | `look` starts none; a reader's own ask does | next story |
| changed lines, `git.marks` (`commands/git_marks.rs`) | document, revision | cancelled | not until the work tree changes | next story |
| drawings, `doc.draw` (`draw.rs`, `draw/`) | a diagram's text and size, kept over a reload; four threads | goes on if its text is still there | not started again | no: not about a revision |
| reading, `doc.read` (`reading.rs`) | the path; it **makes** the next revision | one more afterwards | leaves the document | no |
| `sym.index` (`index.rs`) | a project | cancelled | not started again | no: no document |
| later providers (`commands/providers/`) | a place | – | – | as a question about a place, when 0.5 needs it |
| lists that fill themselves (`sym/fill.rs`; viewer: `indexing.rs`) | start no job, wait for the two above | – | – | no |
| `dir.preview`, `search.*`, `git.*`, `user.*` | one command of the reader's each | the new cancels the old | – | no |

**Wrong or missing in the story**

* **"Outlines" are two things.** The outline of source has no job of its own; it comes with the colours. Moving it here would
  bring the colours along. So here: links and the outline of JSON and XML. (That of markdown needs no job.)
* **The rule "a failed job is not started again by itself" is broken today** by the outline of JSON and XML: each ask starts
  another. So this story mends a fault, and its test is red first.
* **The rule "at most one job" and "when the old job has ended or been cancelled" do not go together** if a cancelled job's
  thread runs on: many quick reloads leave many threads. Settled: the next job starts when the old **thread** has ended.
  `draw.rs` counts threads so already (`Begin.thread`). Whether the old job is cancelled or left to finish is each user's
  choice: links leave it, the outline cancels it.
* "Not started again by itself" needs a way for a reader's own ask to start it again: `restart`.

**A way to do it**

* New `crates/pathlamp-core/src/jobs/asks.rs`, a pure table by path, without threads:
  `ask(path, version) -> Start | Waits | Running(job) | Made | Failed`, `look` (the same answers, starts nothing),
  `ended(job, how)`, `restart`, `close(path)`. The version is the user's: a revision, or a revision and a depth.
* Carrying out what waits stays in `Session::settle`, in one place for all users.
* A question about a place is not built now, since nothing would use it. The part's comment says how it would fit.

**Acceptance criteria, corrected**

- [ ] The five rules, by property tests of the table against a small model: asks, reloads, cancels, failures, ends and
      closing in any order. No thread and no clock in them.
- [ ] The same through a session for both users, with the jobs held at a gate (`hold_implicit_links`, `hold_outlining`).
- [ ] At most one thread works for a document and thing asked for, also after ten quick reloads, counted in the test.
- [ ] A failed or cancelled outline of JSON or XML is not started again by the next ask for the same text; a reload starts it.
- [ ] The rules of their own (`waiting` and `first_ask` of the links, `running` of the outline) are gone.
- [ ] `doc.links`, `doc.outline` and `job.list` answer a script as `docs/command-signatures.md` says today. The tests
      `links_reload*`, `outline_reload*`, `outline_without_colour*` and `data_outline*` pass unchanged, but for one that held
      the fault above, if there is one.

**Files:** `crates/pathlamp-core/src/jobs/{mod,asks}.rs`, `links.rs`, `data_outline.rs`, `commands/doc.rs`, `session.rs`.
**Roles:** one implementer, an opus reviewer and a stress run: it changes when jobs start, not the main loop itself.
**Points:** 5, right with this scope. **Beside:** what-each-action-ends.
