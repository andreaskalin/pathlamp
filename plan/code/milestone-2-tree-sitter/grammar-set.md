# The grammar set

As a maintainer
I want a curated, statically linked, licence-audited set of
tree-sitter grammars
so that code navigation works out of the box for the languages Andreas
actually uses, without the binary growing out of proportion or a GPL
grammar slipping in.

## Refinement

* New crate `codeless-index` (owned by this track) gains a grammar
  registry: language name → compiled `tree-sitter` grammar, `tags.scm`,
  `locals.scm`. Highlighting is explicitly not this crate's job (that
  stays in the markdown track's `codeless-highlight`); this registry
  is for structure only.
* Proposed set, pending Andreas's decision (⚠️ in the milestone
  header, decision D6): Rust, Python, TypeScript, JavaScript, Go, C,
  C++, Java, C#, Julia, Bash, TOML. This story implements whatever set
  Andreas confirms; it does not decide the set itself.
* `tree-sitter` and `tree-sitter-tags` are both 0.27.0, MIT
  (`docs/research/code-intelligence.md`, section 2). Per-grammar
  licences are audited individually, recorded in `THIRD-PARTY.md`; a
  grammar with no permissive licence, or a `tags.scm` outside the
  allow-list, is dropped rather than included with an exception.
* `tags.scm` coverage per grammar is unverified in the research. For
  each confirmed language: check whether the grammar's own repository
  ships one; if not, write one covering at least function/method and
  class/struct definitions, or drop the language.
* Binary size is measured in CI, not estimated: a CI step builds the
  release binary with the grammars linked and reports its size. The
  only concrete figure in the research is a different project's
  22 MB → 171 MB growth with 96 grammars (section 1); this project's
  figure for ~12 is unmeasured until this story measures it.
* The static musl build must still pass with the grammars linked in,
  proving the generated-C exception (decision D7) holds in practice.
* Out of scope: highlighting via tree-sitter (staying with
  syntect/two-face for v1, section 1) and any language not in the
  confirmed set — no "best effort" partial support.

## Acceptance criteria

- [ ] `cargo build --release` links the confirmed grammar set
      statically; `codeless run` on a fixture in each supported
      language returns a non-empty `sym.outline` result.
- [ ] `cargo build --target x86_64-unknown-linux-musl` succeeds with
      the grammar set linked in.
- [ ] CI reports the release binary's size as a build output; a
      regression test asserts the figure is present and numeric (not
      that it is under any specific limit, which is Andreas's call).
- [ ] `THIRD-PARTY.md` lists every grammar crate and its `tags.scm`
      source, each with an allow-listed licence; a fixture manifest
      naming a GPL-only grammar fails `cargo deny check`.
- [ ] For each language in the set, a test records whether its
      `tags.scm` came from the grammar's own repository or was
      written for this project — none silently missing either.

## Execution notes

* **Crates:** codeless-index.
* **Commands:** none (registry consumed by later stories' commands).
* **Depends on:** none.
* **Model:** opus.
