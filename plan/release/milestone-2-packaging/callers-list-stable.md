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

- [ ] Asked repeatedly in one session, `sym.callers` (and
      `sym.callees`) give the same lines each time, in the call-line
      form `call-hierarchy` specifies (red before the fix).
- [ ] An answer with `complete:true` has the full list in its results
      document; while the index is being built the answer is
      `complete:false` with `waiting_for`, never `complete:true` with
      "yet (indexing)" (red before the fix).
- [ ] The code 3 demo (2026-12-08 file, section 1) gives the same list
      four times in a row.

## Execution notes

* **Files:** `crates/codeless-core/src/commands/sym/calls.rs`,
  `sym.rs`, tests in `crates/codeless-core/tests/sym_calls.rs` and
  `sym_later.rs`.
* **Depends on:** nothing. Blocks code 3's tick.
