# markdown 5's surviving mutants, in the libraries

As a maintainer
I want a test for each mutant that survived markdown 5's milestone-end
run in the library crates
so that the live-documents code is pinned.

## Refinement

* The run of 2026-11-15 (`notes.md`, "Mutants, 2026-11-15") left 26
  survivors in the library crates (the line numbers are those of
  `main` at 4fef9369; find each by its code if lines moved):
  * `crates/codeless-text/src/store.rs:197:69: replace < with <= in complete_prefix_len`
  * `crates/codeless-model/src/lib.rs:398:9: replace SpanStyle::is_plain -> bool with true`
  * `crates/codeless-model/src/lib.rs:398:15: replace == with != in SpanStyle::is_plain`
  * `crates/codeless-model/src/lib.rs:398:9: replace SpanStyle::is_plain -> bool with false`
  * `crates/codeless-platform/src/fs.rs:29:9: replace imp::is_device -> bool with true`
  * `crates/codeless-nav/src/lib.rs:118:9: replace HistoryStack::map_path with ()`
  * `crates/codeless-nav/src/lib.rs:118:64: replace == with != in HistoryStack::map_path`
  * `crates/codeless-nav/src/anchor.rs:158:27: replace || with && in exact`
  * `crates/codeless-nav/src/anchor.rs:189:28: replace < with <= in by_snippet`
  * `crates/codeless-nav/src/anchor.rs:194:22: replace > with >= in by_snippet`
  * `crates/codeless-nav/src/anchor.rs:204:19: replace < with <= in by_snippet`
  * `crates/codeless-nav/src/marks.rs:53:9: replace Marks::map_path with ()`
  * `crates/codeless-nav/src/marks.rs:58:49: replace == with != in Marks::map_path`
  * `crates/codeless-source/src/ansi.rs:66:34: replace || with && in has_sgr`
  * `crates/codeless-source/src/ansi.rs:168:17: delete match arm Some(0x30..= 0x7e) in sequence`
  * `crates/codeless-source/src/ansi.rs:168:43: replace + with - in sequence`
  * `crates/codeless-source/src/ansi.rs:168:43: replace + with * in sequence`
  * `crates/codeless-source/src/ansi.rs:205:20: replace match guard bel with true in string`
  * `crates/codeless-source/src/ansi.rs:207:20: replace match guard line.get(at + 1) == Some(&b'\\') with false in string`
  * `crates/codeless-source/src/ansi.rs:207:32: replace + with * in string`
  * `crates/codeless-source/src/ansi.rs:241:13: replace < with <= in apply`
  * `crates/codeless-layout/src/builder.rs:93:9: replace Styles::id -> u32 with 1`
  * `crates/codeless-layout/src/builder.rs:93:9: replace Styles::id -> u32 with 0`
  * `crates/codeless-layout/src/builder.rs:103:9: replace Styles::style -> &SpanStyle with Box::leak(Box::new(Default::default()))`
  * `crates/codeless-layout/src/heights.rs:149:5: replace plain_line -> Option<usize> with None`
  * `crates/codeless-layout/src/heights.rs:153:36: replace || with && in plain_line`
* `codeless-source/src/ansi.rs` turns SGR input into styles and drops
  every other escape sequence: it is where coloured input is made
  safe, so its survivors (an OSC string ended by BEL or ST, a CSI
  final byte, `has_sgr`) are tested first and with hostile input
  (`fixtures/` has hostile files).
* Tests only. If a test shows a real bug, the fix comes in its own
  commit after a `red:` commit, and "As built" says so. A mutant
  that cannot change behaviour (equivalent) is named with the reason.
* Proof: `cargo mutants --in-diff` over a diff of the touched lines,
  or `--file` and `--re` per function, one crate at a time, `-j 2`.
* **Split roles:** none (tests only). **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A test for each survivor, or a stated reason why it is
      equivalent; a scoped `cargo mutants` run catches the rest.

## Execution notes

* **Crates:** codeless-text, codeless-model, codeless-platform,
  codeless-nav, codeless-source, codeless-layout (tests).
* **Depends on:** none. Can run beside m5-mutants-core.
