# Opening at a line

As a keyboard user
I want to open codeless already positioned at a line, a pattern, or a
`file:line:col`, the way an editor's command line lets me
so that jumping straight to the place an error message or a colleague
pointed at takes one command, not a navigation afterward.

## Refinement

* Three argument forms, parsed by the `codeless` binary before it
  opens the file:
  * `+N` — go to line `N` (1-based, matching `file:line` convention).
  * `+/pattern` — go to the first match of `pattern` (a plain regex
    search) in the file.
  * `file:line[:col]` — the file path itself carries the position,
    already the form the document model's `Location` uses internally
    (`docs/architecture.md`, Positions).
* All three forms resolve to the existing layer-2 command `doc.open`,
  called with a target `Pos`/`Location`; `+/pattern` first runs
  `text.search` (existing) and takes the first match's position. No
  new command is added; this story parses arguments and composes
  existing commands.
* `+N` and `file:line:col` use `line`/`col` as defined in
  `docs/architecture.md` (1-based, `col` in Unicode scalar values),
  matching how a compiler or `grep -n` reports a position, so pasting
  a diagnostic line onto the command line works unchanged.
* A line number past the end of the file clamps to the last line,
  matching `less +N` on a short file; `+/pattern` with no match opens
  at the top and reports no match, it does not fail to open.
* Out of scope: interactive incremental search (`search.start`,
  exercised elsewhere) and any key binding for jumping to a line once
  inside the viewer — only startup arguments belong here.

## Acceptance criteria

- [ ] `codeless run doc.open path=src/main.rs` composed with the `+120`
      argument form (via the binary's argument parser, tested at the
      CLI level) yields a result whose location has `line: 120`.
- [ ] `file:line:col` given as `src/main.rs:120:5` yields a location
      with `line: 120, col: 5`.
- [ ] `+/TODO` on a fixture file with one `TODO` comment on line 42
      yields a location at that line; on a fixture with no match, the
      command succeeds and reports no match found, with the location
      at line 1.
- [ ] `+9999` on a fixture file with 50 lines yields a location at
      line 50, not an error.
- [ ] A malformed argument such as `+abc` produces a usage error
      (exit status 2, per `docs/command-api.md`), not a panic or a
      silent no-op.

## Execution notes

* **Crates:** codeless (binary).
* **Commands:** doc.open, text.search (existing, composed, not
  changed).
* **Depends on:** source-documents.
* **Model:** haiku.
