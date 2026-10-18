# `g d` asks again once the index is built

As a reader
I want `g d` in a fresh viewer to jump to the one definition once the
index it started is built
so that the first `g d` in a session does what the second one does.

Found in code 2's demo by Andreas (2026-10-17): in a fresh viewer, the
first `g d` in the cursor mode flashed a message and then showed a
list, where the second `g d` went straight to the one candidate.

## Refinement

* *Reproduced on `main`* (2026-10-18) on the virtual client, in a
  throwaway project (`README.md` naming `rust`, `crates/h/tests/lazy.rs`
  defining `fn rust()`, a `.git`): with the column cursor on `rust` in
  the README, `g d` answers `no definition of \`rust\` yet: the
  project is not indexed` and starts `sym.index`; that job finishes
  `done`, and nothing follows. The viewer stays on the README with
  the same message, and the history has one entry. The same holds
  with the project's index cached on disk but not yet loaded in this
  session.
* reask-after-indexing (code 2, P56) says the client asks again when
  the `sym.index` job the key started has finished `done`, unless a
  key was pressed meanwhile, and that one candidate is then followed.
  So either the record is not made (for example, the job is not yet in
  `job.list` when `keys_ran` reads it, or a result with no candidate
  is not recorded), or it is dropped before `sym.finished`. Find out
  which first, and say so in the story.
* The reproduction is on branch `gd-first-list`
  (`crates/codeless-tui/tests/gd_first_list.rs`, a diagnosis test,
  both tests fail on `main`). Make the red commit from it: keep the
  two tests and their project, and drop the diagnosis switches
  (`GD_KEYS`, `GD_SECOND`, `GD_AGAIN`), the `eprintln!`s and the
  ignored test over this repository.
* Andreas saw a list rather than nothing because this repository
  defines `rust` more than once; the throwaway project defines it
  once, so the missing re-ask shows as nothing happening.

## Acceptance criteria

- [ ] In a fresh viewer with no index on disk, `g d` on a name the
      project defines once in another file: once the `sym.index` job
      it started is `done`, the viewer shows that file at the
      definition, and `nav.back` returns to where the key was pressed.
- [ ] The same with the project's index cached on disk but not loaded
      in this session.
- [ ] A key pressed before the job finishes still cancels the re-ask
      (reask-after-indexing's rule is unchanged).

## Execution notes

* **Crates:** codeless-tui (`front_end::keys_ran`, `indexing.rs`),
  perhaps codeless-core if the job is not listed yet when the key's
  command returns.
* **Model:** opus.
* **Points:** 3.
* **Split roles:** yes if the fix touches the main loop's turn
  (`dispatched`); decide when the cause is known.

## Cause

The record was not made. `indexing::keys_ran` noted only an `Ok`
answer of `sym.definition` or `sym.references` with `complete: false`.
In the reproduced case the open documents define nothing of the name,
so the key's answer is the 1001 `sym.not_found` error (`complete:
false` in its data), and nothing was noted. That was as specified:
reask-after-indexing listed this answer under *Not re-asked*. The job
was listed in time and nothing dropped a record; the test harness
drives the loop as a terminal does (keys as `Event::Key`, commands as
`Event::Command`, which drop nothing).

## As built

* `crates/codeless-tui/src/indexing.rs`: `noted_answer` takes the
  key's result or error; a `sym.not_found` error with `complete: false`
  is noted with its `name`, as an incomplete result is. `Asked` gains
  `found` (false for the error), so a re-ask that follows the one
  definition says `indexed: 1 definition`, not `indexed: no other
  definition`. The rest (dropping by a key or gesture, the place
  check, asked once) is reask-after-indexing's, unchanged; the main
  loop's turn is not touched.
* Tests: `crates/codeless-tui/tests/reask_not_found.rs` (the two cases
  of the reproduction and a key pressed meanwhile), unit tests in
  `indexing.rs`.
* `docs/configuration.md` says the viewer asks again after a 1001 too.
