# The callers list is the same each time it is asked

As a reader asking who calls a function
I want `sym.callers` to give the same list each time, and
`complete:true` only when the list is there
so that I can trust what it shows.

## Refinement

* **Found 2026-12-10** while preparing the code 3 demo, on `main`
  694e734d, release build, in this repository (it has `.codegraph/`).
  A headless session (`serve --headless`), `doc.open path=README.md`,
  then `sym.callers name=dispatch --wait` four times, four seconds
  apart, each followed by `doc.text path=results:sym.callers:dispatch`:
  1. `{"complete":true}`, and the list reads `no callers of dispatch
     yet (indexing)`.
  2. `complete:true`, 201 lines that are **definitions**:
     `crates/codeless-command/src/registry.rs:231: pub fn dispatch(...)`,
     `crates/codeless-command/tests/nested.rs:31: fn registry() -> Registry {`.
  3. `complete:true`, the **call lines** with their function:
     `registry.rs:239: in dispatch: let result = self.registry.dispatch(method, params);`,
     `nested.rs:45: in registry: let result = ...` (what
     call-hierarchy specified and the 2026-12-08 demo showed).
  4. Definitions again, as in 2.
* Two producers seem to answer in turn (codegraph's call lines, and
  something that lists the enclosing definitions: the tier-1
  answer, or an upgraded later answer), and the first answer says
  complete while its list says indexing. Read
  `crates/codeless-core/src/commands/sym/calls.rs`, `sym.rs`
  (`upgraded`, `ask_providers`, the later answers) and the code 3
  stories call-hierarchy, later-answers and staleness before choosing.
* **Split roles:** none. **Points:** 3. **Model:** opus (the answer
  merge across providers and later answers).

## Acceptance criteria

- [x] Asked repeatedly in one session, `sym.callers` (and
      `sym.callees`) give the same lines each time, in the call-line
      form `call-hierarchy` specifies (red before the fix).
- [x] An answer with `complete:true` has the full list in its results
      document; while the index is being built the answer is
      `complete:false` with `waiting_for`, never `complete:true` with
      "yet (indexing)" (red before the fix).
- [x] The code 3 demo (2026-12-08 file, section 1) gives the same list
      four times in a row.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/sym/calls.rs`,
  `sym.rs`, tests in `crates/codeless-core/tests/sym_calls.rs` and
  `sym_later.rs`.
* **Depends on:** nothing. Blocks code 3's tick.

## As built (2026-12-11)

* **Cause.** Two things. (1) A later job's follow-up (`upgraded` in
  `commands/sym.rs`) computed the answer with codegraph's, but the
  results document the question had made current kept the files'
  answer: `ctl --wait` printed one answer and `doc.text` showed
  another (the demo's `complete:true` beside "yet (indexing)"). (2)
  The kept answer is taken once (later-answers), so asks alternated
  between the kept answer (codegraph's definitions, at once) and a
  new job (the files' call lines in the document, codegraph's in the
  result).
* **Fix.** `upgraded` replaces the results document in place
  (`Open::replace_derived`, only while it is current) with the job's
  answer. And in `commands/sym/calls.rs`, `as_call_lines`: each
  definition codegraph gives is listed as the tier 1 call sites it
  stands for (callers: the sites whose enclosing function is that
  definition, same name, file and line; callees: the sites calling
  that name), `source` naming both (`codegraph+tree-sitter`); one with
  no such site stays its definition; tier 1 sites in functions
  codegraph does not name are not listed. Without the tree-sitter
  feature there are no sites, so the lines stay definitions as before.
  The command descriptions and `docs/configuration.md` say so.
* **Changed from call-hierarchy:** its tests asserting codegraph's
  definition lines now expect the call lines under the tree-sitter
  feature (`crates/codeless-core/tests/sym_calls.rs`,
  `crates/codeless/tests/sym_calls.rs`).
* **Demo criterion.** `asked_again::four_times_in_a_row_the_callers_and_the_callees_are_the_same_lines`
  (served session, codegraph stub, ask with `--wait` semantics four
  times, the shown list equal each time and in call-line form);
  `an_answer_that_comes_after_the_index_shows_its_own_list` is the
  demo's first ask (index finishes while codegraph runs). Not rerun on
  this repository with the real codegraph.
* **Left as it was:** the kept answer is still taken once, so the
  third ask runs codegraph again (its first, immediate answer is the
  files', `complete:false`). `not listed: N more` counts codegraph's
  functions while the lines are call sites, and a refined list longer
  than 200 adds its own overflow to that count.

## Review fixes (2026-12-11)

* **Main loop.** `as_call_lines` indexes the call sites once, by the
  definition each stands for (callers: path, line and name of the
  function around it; callees: the called name), and looks each
  codegraph definition up once; tier 1's sites are moved out of its
  answer, not cloned, when a provider's answer replaces it. No timing
  test: through a session the time is dominated by indexing and
  reading files, so a bound would be loose and not deterministic.
* **The list of another question.** `Providers` notes the later job
  and the file (`from`) of the question that last made a callers or
  callees list current (`show`, `shows`); `upgraded` replaces the list
  only for that job and file. Tests:
  `asked_again::a_job_of_another_project_s_question_leaves_the_list_shown`,
  `a_job_asked_from_another_place_leaves_the_list_of_the_later_question`.
* **Callees alike.** Call lines are matched to codegraph's callees by
  name alone; a callee whose lines an earlier one of the same name
  took keeps its definition line, and `sym.callees`' description says
  so. Test: `from_codegraph::a_callee_whose_calls_another_took_keeps_its_definition`.
