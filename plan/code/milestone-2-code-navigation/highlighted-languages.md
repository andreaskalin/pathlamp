# Every bundled syntax highlights

As a reader
I want every language `codeless` detects to be highlighted when the
bundled syntax set has a syntax for it
so that C#, Julia, Kotlin, Lua, awk and the rest are coloured, and so
that the scope tier, which reads the highlighter's scopes, can see
them at all.

## Refinement

* Today `codeless_highlight::resolve_language` knows eighteen ids
  (`crates/codeless-highlight/src/language.rs`), and
  `SyntectHighlighter::syntax_for` maps a few of them to two-face
  tokens by hand. `codeless_source::detect_language`
  (`crates/codeless-source/src/detect.rs`) names about sixty. A
  detected language the highlighter has no id for is not coloured
  (`plan/journal.md`: `lua`, `php`, …), and would have no scopes for the
  outline. This story closes the gap without listing languages twice.
* `resolve_language` resolves a name it does not have in its alias
  table by asking the syntax set: the name itself, then each extension
  `detect_language`'s table gives it, as two-face tokens
  (`find_syntax_by_token`), then the syntax's own name
  (`find_syntax_by_name`, case-insensitively: `C#`, `Julia`, `Kotlin`,
  `AWK`, `Lisp`). A `LanguageId` stays a canonical lower-case name as
  `detect_language` returns it, so that rule files (`scope-symbols`)
  are named by it. The alias table stays for fence info strings
  (`sh`, `py`, `c++`).
* Since `resolve_language` has no syntax set today and is a free
  function, it may become a method of the highlighter, or the
  highlighter may own the resolution; the `Highlighter` trait and the
  job in `codeless-core` keep taking a `LanguageId`. The pure crate
  stays pure: the syntax set is data compiled in.
* Languages detected that two-face has no syntax for (`zig`, `dart`,
  …: check each) still resolve to `None`: plain text, no error, as
  now. Record the list of detected languages without a syntax in "As
  built".
* Add to `detect_language` what the research named and the table
  lacks: `.jl` (julia), `.awk` (awk), `.lisp`, `.el`, `.scm`, `.ss`
  (lisp, scheme), `.cl`. Nothing else in `codeless-source` changes.
* Out of scope: new syntaxes, user `.sublime-syntax` files (backlog),
  choosing between two syntaxes for one language.

## Acceptance criteria

- [x] For every `(extension, language)` row of `detect_language`'s
      table whose language two-face has a syntax for, highlighting a
      small fixture of that language gives at least one `token.*`
      span; a test iterates the table and lists the languages that
      resolve to `None`, which must equal a fixed expected list
      (recorded in "As built").
- [x] A C# fixture, a Julia fixture, a Kotlin fixture and an awk
      fixture each get `token.keyword` and `token.comment` spans at
      hand-checked ranges.
- [x] `resolve_language("rust")`, `("rs")`, `("c++")`, `("sh")` and
      `("python3")` resolve as before (the alias table's tests pass
      untouched).
- [x] `codeless render --color always` of the C# fixture colours its
      keywords; `codeless run doc.parse path=x.jl` reports `language:
      julia`.
- [x] Property test: for any string, `resolve_language` returns either
      `None` or an id that resolves to the same id again (resolution
      is idempotent), and never panics.

## Execution notes

* **Crates:** codeless-highlight, codeless-source (the extension
  table only).
* **Commands:** none new (`doc.parse`'s `language`, and the
  highlighting job, cover more languages).
* **Depends on:** none.
* **Model:** sonnet.

## As built (2026-10-12)

* **The languages are listed twice, against the refinement.**
  `resolve_language` did not come to ask the syntax set: a
  `LanguageId` holds a `&'static str`, and `codeless-highlight` cannot
  see `detect_language`'s table (the crates do not depend on each
  other). The alias table in `language.rs` gained thirty rows, the
  detected names, and `syntax_for` three tokens (`csharp` → `cs`,
  `batch` → `bat`, `scheme` → `scm`). A test in `codeless-core`, which
  sees both crates, reads `detect.rs`'s table and fails when a
  detected language has no sample or the lists below change. Accepted
  by the orchestrator. What it leaves: a language neither table names
  needs a rebuild, whatever syntax or rule file exists; `user-rules`
  has to say so or lift it.
* Detected and without a syntax (plain text): `powershell` only.
  With a syntax and no `token.*` span: `diff`, whose scopes are
  `markup.*`, which the class table leaves plain; the first
  criterion is wrong for it as written.
* awk's `BEGIN` is `token.constant` (the syntax says
  `constant.language`); `print` is its keyword.
* `detect_language` names `.jl`, `.awk`, `.lisp`, `.el`, `.cl`,
  `.scm`, `.ss`. `highlight_source.rs`'s unknown language is now
  `a.ps1`; Lua is coloured.
* Walked through by the orchestrator: C#, Julia, awk and Lua are
  coloured in `render --color` and in the viewer. Mutants on the
  diff: the change is a table; one mutant, not viable.

