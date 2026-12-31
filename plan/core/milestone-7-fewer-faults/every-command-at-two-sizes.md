# Every command is tried on a small and on a large document

As a maintainer
I want a test that runs every command on documents of two sizes and compares their work
so that a new command whose work grows with the file fails before it is merged.

## Refinement

* **Why:** the 58 budget test files each hold one case that somebody thought of. Most faults of this kind were in cases that
  nobody had.
* **The commands are taken from the registry**, not from a list in the test, so a new one is tried without anybody
  remembering it. One that needs parameters or a state has an example in the test; one without an example fails.
* Documents of about 1 and 10 MB, of the kinds that differ: ordinary markdown, source, one long line, a table, a
  results list, JSON. At the top and at 90 %. What is compared is the ratio of the two sizes, by turns-are-measured.
* **Known faults are a list in the test**, each with the reason. It gets shorter only: an entry that passes fails the
  test until it is taken out. The slowness with large files that waits for 0.7 begins there.
* It must not make `ci` much longer: how much is run for each story, and how much weekly, is settled when it is adjusted.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui (tests)
* **Depends on:** turns-are-measured
* **Points:** 5. **Model:** opus

## Adjusted (2026-12-31)

**What exists**

* `Registry::commands()` (`crates/pathlamp-command/src/registry.rs:410`) gives each command with its name and the schema of
  its parameters. `crates/pathlamp-core/tests/commands.rs` and `crates/pathlamp-tui/tests/front_end.rs` go through it already.
* **Seen in a run:** 156 commands in 0.2.0. About 56 of them have required parameters.
* `test-support/in_turns.rs` measures two things in turns, and `test-support/whole_file.rs` (`read_whole`) waits until a
  large file is parsed. A test file whose name ends in `_budget` runs alone after the others (`runs_alone`,
  `xtask/src/runner.rs:82`).

**Wrong or missing in the story**

* **A test in pathlamp-tui does not see all commands.** `clip.*` (2) and `term.*` (3) are registered by the program
  (`crates/pathlamp/src/clip_commands.rs`, `term_commands.rs`). They are named in the test as left out, and a small test in
  the crate `pathlamp` holds that the program registers no others.
* **The schema shows required parameters, not a needed state.** `hints.type`, `prompt.accept`, `search.next`, `sel.yank`,
  `view.answer` or `nav.back` do nothing, or are refused, without one. **A command that is refused must fail the test**, or
  it passes without having done its work.
* **Some commands answer with the whole document** (`doc.parse`, `doc.text`, `doc.blocks`, `doc.links`, `text.search`).
  Their work must grow. They are a class of their own, "answers with the whole", not known faults.
* **Known slow turns that are no command:** opening, a resize, the turn in which a job's answer is taken in. The harness
  does these as steps beside the commands.
* **1 and 10 MB are too large for `ci`** (below).

**What each command needs in the test**

* One table by name: parameters, the state it is run in, and its class (`compared`, `answers with the whole`, `left out`
  with the reason). A registered name that is missing, and a name that is not registered, fail.
* States, few and shared: plain; cursor mode with a selection; a search made; a search prompt open; hints shown; a pane
  open; a results list; a directory; a history with two places; a mark; a question to answer.
* A command with variants has an example for each that differs: `view.goto` (line, percent, bottom), `view.scroll` (line,
  page), `view.wrap` and `view.format` on and off.
* **Left out, with the reason:** `session.close`, `session.rename`, `term.*`, `clip.*`, `user.*` (they start programs or
  reach other panes), `job.wait`, `git.*` (the time is git's).

**Settled: time, and `ci`**

* In full it is 156 commands × 6 kinds × 2 places × 2 sizes, some 3,700 runs. Known release times at 10 MB are 2 to 6 s for
  one jump or reload in markdown, and `ci` runs the slower debug build. **Estimate:** from tens of minutes to hours.
* For comparison, seen in the log of a GitHub run of 2026-12-29: all 54 budget files took 319 s, the slowest 33 s.
* **In `ci`:** about 100 kB and 1 MB, one viewer for each kind and size used again for all commands, each command run once.
  Only one whose ratio looks bad is measured again, in turns. Under a floor of a few milliseconds nothing is compared.
  Aim: at most 40 s, noted in the story when measured. `ci --affected` runs it for nearly every story of the viewer.
  Files over 256 KiB are parsed by a job, so the test waits with `read_whole` before it measures.
* **Weekly:** the same test with 1 and 10 MB by an environment variable, as `PROPTEST_CASES` does for the random tests. It
  needs its own command: `cargo xtask stress` runs its packages ten times, which is right for the short form only.
* The bound is on the ratio: with sizes 10 to 1, a command fails above about 3. The number is settled by the first run.

**The list of known faults begins with** (all open in `plan/release/milestone-6…`, left from 0.3)

| Story | What is slow |
|---|---|
| page-down-in-a-large-markdown | every scroll and move in markdown |
| exchange-in-scrolled-markdown | the jump to 90 % and the reload there |
| long-list-measured | `G`, `view.wrap` and a resize in a results list |
| code-with-long-lines-coloured, long-line-reload-cost | one long line |
| large-markdown-reload-beside-the-loop | `doc.reload` |
| search-matches-limit | `search.matches` |
| long-line-formatted-in-less-memory | memory, so probably not seen here (suspected) |

An entry is (command or step, kind, place) with the story's name, not a whole command: else it hides new faults.

**Acceptance criteria, corrected**

- [ ] Every command of the registry is run in a state in which it is not refused, or is named with the reason why not.
- [ ] A new command without an entry fails the test, which says what to add.
- [ ] A command registered by the test, whose work grows with the document, fails and is named.
- [ ] A known fault that no longer holds fails the test until it is taken out. It counts as gone only when the ratio is
      clearly under the bound in repeated runs, so that the test does not change its mind from run to run.
- [ ] Opening, a resize, a reload and the taking in of a job's answer are measured as the commands are.
- [ ] The short form adds at most 40 s to `ci`, measured and noted here. The long form has been run once, and what it found
      is filed.

**Files:** new `crates/pathlamp-tui/tests/every_command_budget.rs` with a folder for its table; a small test in
`crates/pathlamp/tests/`; `docs/execution-guide.md` for the weekly run. The story's crates are pathlamp-tui and pathlamp.

**Roles:** one implementer; tests only. **Points:** 5, if the states are those above. **After:** turns-are-measured.
