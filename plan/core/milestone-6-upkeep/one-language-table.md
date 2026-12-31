# One language and extension table

As a maintainer
I want one table of languages and file endings
so that a new language is added in one place.

## Refinement

From the backlog, as it stood 2026-12-26:

* **One language and extension table** (refactoring review,
  2026-12-05): pathlamp-source, pathlamp-highlight and pathlamp-fs keep
  separate lists that have drifted. One table, with a test that keeps
  fs's classification in step. Before the next language is added.

## Acceptance criteria

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-source, pathlamp-highlight, pathlamp-fs.
* **Depends on:** nothing.
* **Split roles** (P100).
* **Model:** sonnet.

## Adjusted (2026-12-31, against the code)

* **Read.** The lists are in more places than the story says:
  * `crates/pathlamp-source/src/detect.rs`: EXTENSIONS (l. 8–93), FILE_NAMES, INTERPRETERS, MODE_ALIASES, PROSE_EXTENSIONS; `detect_language` l. 154.
  * `crates/pathlamp-highlight/src/language.rs`: LANGUAGES, `resolve_language` (the word after a fence). `src/syntect.rs` ~l. 153–170 (`syntax_for`) and `src/rules.rs` ~l. 333 (SHIPPED) go from a language to a highlighter.
  * `crates/pathlamp-fs/src/classify.rs`: MARKDOWN_EXTENSIONS l. 15, SOURCE l. 17, TABLE, TEXT, BINARY; `classify` l. 62.
  * `crates/pathlamp-data/src/kind.rs` (JSON Lines, XML) and `crates/pathlamp-index/src/tree_sitter/registry.rs` l. 50 (GRAMMARS). These two say what a parser can do, not what a file is: leave them, and let the test check their names.
* **The lists differ today** (compared by a script):
  * a language is known, but fs does not list the extension as source: awk, cl, cts, dockerfile, hxx, ksh, mk, mts, ss. fs then looks at the content;
  * fs says source, but no language is known: asm, cfg, conf, gql, gradle, graphql, lock, m, mm, nim, nix, proto, rkt, s, svelte, tf, v, vim, vue. This is right (they open as plain source) and must stay sayable in the table;
  * a file extension that is not known as a fence word: pyi, cjs, jsx, mts, cts, tsx, hh, hxx, ksh, ps1, jsonc;
  * the language `powershell` is detected, but no highlighter has it.
* **Where the table goes.** pathlamp-source and pathlamp-highlight both depend on pathlamp-model, so the table goes there (pure data, no I/O). pathlamp-fs depends on pathlamp-platform only. **Default:** fs keeps its own list, and a test in pathlamp-core, which sees both, holds it equal to the table. That needs no change of the crate table.
* **Changes for a reader:** a fence ` ```tsx ` or ` ```jsonc ` gets colours; `fs.classify` says source for the nine extensions of the first list. Both are wanted.

Acceptance criteria (replace):

- [ ] One table in pathlamp-model gives for each language its name, extensions, file names, interpreters, editor mode names and fence words. pathlamp-source and pathlamp-highlight have no list of their own.
- [ ] A test in pathlamp-core fails when `classify` and the table disagree on an extension, and when a grammar of the index or a highlighter names a language the table has not.
- [ ] Each extension of a language is also a fence word for it: ` ```tsx `, ` ```jsonc `, ` ```pyi ` are coloured as the file is.
- [ ] Every extension, file name and shebang known today gives the same language as before (table test, written first from today's lists).
- [ ] An extension that is source without a known language still opens as `source`.

* **Crates:** model, source, highlight, fs; the test in core. **Split roles:** no. **Points:** 3. **Model:** sonnet (haiku is not enough: the lists must be joined with judgement).
* **Parallel:** with everything outside these crates. 0.5's server table (`crates/pathlamp-lsp/src/servers/table.rs`, on its branch) uses the names from pathlamp-source; keep the names.
