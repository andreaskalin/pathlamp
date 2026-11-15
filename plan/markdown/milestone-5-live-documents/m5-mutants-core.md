# markdown 5's surviving mutants, in the core

As a maintainer
I want a test for each mutant that survived markdown 5's milestone-end
run in codeless-core
so that reading standard input and choosing a document's parser are
pinned.

## Refinement

* The run of 2026-11-15 (`notes.md`, "Mutants, 2026-11-15") left 21
  survivors in codeless-core (lines of `main` at 4fef9369):
  * `crates/codeless-core/src/stream.rs:30:25: replace * with +`
  * `crates/codeless-core/src/stream.rs:30:25: replace * with /`
  * `crates/codeless-core/src/stream.rs:90:9: replace Stream::should_start -> bool with true`
  * `crates/codeless-core/src/stream.rs:84:9: replace Stream::set_poster with ()`
  * `crates/codeless-core/src/stream.rs:90:9: replace Stream::should_start -> bool with false`
  * `crates/codeless-core/src/stream.rs:90:31: replace && with || in Stream::should_start`
  * `crates/codeless-core/src/stream.rs:95:9: replace Stream::is_open -> bool with false`
  * `crates/codeless-core/src/stream.rs:120:70: delete ! in Stream::start`
  * `crates/codeless-core/src/stream.rs:136:9: replace Stream::set_kind with ()`
  * `crates/codeless-core/src/stream.rs:145:9: replace Stream::take -> Option<Taken> with None`
  * `crates/codeless-core/src/stream.rs:152:18: replace == with != in Stream::take`
  * `crates/codeless-core/src/stream.rs:165:9: replace Stream::shown -> Option<Taken> with None`
  * `crates/codeless-core/src/stream.rs:177:5: replace read_all with ()`
  * `crates/codeless-core/src/stream.rs:184:14: replace == with != in read_all`
  * `crates/codeless-core/src/stream.rs:187:12: delete ! in read_all`
  * `crates/codeless-core/src/stream.rs:200:14: replace == with != in read_all`
  * `crates/codeless-core/src/commands/doc.rs:347:49: replace match guard has_no_outline(document.kind) with true in register`
  * `crates/codeless-core/src/commands/doc.rs:634:5: replace stream_document -> Option<Document> with None`
  * `crates/codeless-core/src/commands/doc.rs:652:17: delete ! in stream_parse`
  * `crates/codeless-core/src/commands/doc.rs:1146:9: delete match arm DocumentKind::Markdown in parse_as`
  * `crates/codeless-core/src/commands/doc.rs:1147:9: delete match arm DocumentKind::Source in parse_as`
* **First, rerun with the binary's tests.** The run tested
  codeless-core with its own tests only (`--package codeless-core`),
  and standard-input streaming is tested by the binary's tests
  (`crates/codeless/tests/stdin_*.rs`, `stream*.rs`). Whole functions
  surviving (`read_all` with `()`, `take` with `None`) point that
  way. Rerun these lines with `--test-package codeless-core
  --test-package codeless` (check the flag's form with `cargo mutants
  --help`) and work only on what still survives.
* Then a test for each, at the level that fits: a unit test of
  `Stream`, a command test through `dispatch` (`doc.open` of a
  stream, `doc.parse` as markdown or source), or a binary test.
* Tests only; a real bug gets a `red:` commit and its fix after it.
  An equivalent mutant is named with the reason.
* **Split roles:** none (tests only). **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each survivor that the rerun with the binary's tests
      still leaves, or a stated reason why it is equivalent; a scoped
      `cargo mutants` run catches the rest.

## Execution notes

* **Crates:** codeless-core (`stream.rs`, `commands/doc.rs` tests),
  perhaps codeless (binary tests).
* **Depends on:** none. Can run beside m5-mutants-libs.

## As built

* **Rerun first.** The 33 mutants of `stream.rs` and `doc.rs` that
  concern streaming and parser choice, run with
  `--test-package codeless-core --test-package codeless`: 25 caught,
  6 unviable, 2 missed. All 16 survivors in `stream.rs` and the three
  in `stream_document`, `stream_parse` and `parse_as`'s Markdown and
  Source arms were caught by the binary's standard-input tests
  (`crates/codeless/tests/stdin_*.rs`), as the story guessed. Two
  survived:
  * `doc.rs:1148` `has_sgr(text.text())` guard in `parse_as` with
    `true` (not in the first list). A text stream parsed as coloured
    even when plain gave a document whose lines carry spans. New unit
    test `parse_as_text_is_coloured_only_when_the_text_has_sgr`:
    plain text has no spans, text with SGR has styled spans.
  * `doc.rs:347` `has_no_outline(document.kind)` guard with `true` in
    `register` (`doc.outline`): **equivalent.** The arm is reached only
    for a document `asked` parsed from a path, after the Markdown arm
    and after Source went to `Asked::Source`. `parse` of a path gives
    only Markdown, Source, Table or Text (a directory is an error;
    Results, Directory and Help are made by other commands, never by
    parsing a path), and `has_no_outline` is true for exactly Text and
    Table. So the guard is true whenever it is reached.
* No bug found, so no `red:` commit (the orchestrator uses
  `--allow-none`).
