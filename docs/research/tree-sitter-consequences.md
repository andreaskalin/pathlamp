# Tree-sitter's C: consequences, alternatives, adding a language

Research for decisions D6 and D7, 2026-10-12, by an Opus agent; asked
for by Andreas ("negative consequences are what is important, not some
no C dependencies dogma"). Measurements are from one machine (x86_64,
32 cores, gcc 13.3, cargo 1.98.1), with a throwaway crate depending on
the twelve grammars. It extends `code-intelligence.md`, sections 1
and 2.

## A. Consequences of C compiled by Cargo

### What the user who builds needs

- **Native Linux: nothing new.** A pure-Rust hello-world with no `cc`
  on the path already fails with `error: linker 'cc' not found`.
  Whoever can `cargo install` any Rust program on Linux gnu can build
  the grammars.
- **macOS and Windows-MSVC: same reasoning, not tested.** rustc needs
  the Xcode command line tools or the MSVC Build Tools to link, and
  those bring `cc` / `cl.exe`.
- **Windows-gnu is the likely exception** (a MinGW `cc` on the path;
  not checked).
- **The musl target is where it costs.** With the rustup musl target
  and no `musl-gcc`, the pure-Rust build succeeds and the grammar
  build fails in every grammar's build script with `ToolNotFound:
  failed to find tool "x86_64-linux-musl-gcc"`, buried in a long dump
  of the environment.
- **Our GitLab `linux-musl` job will break** until its image has
  `musl-tools` (the contents of `rust:1` were not checked).
- A workaround, verified: `CC_x86_64_unknown_linux_musl=gcc` plus
  `CFLAGS_x86_64_unknown_linux_musl="-U_FORTIFY_SOURCE
  -D_FORTIFY_SOURCE=0"` gives a working static binary that parses all
  the languages. It is a hack; `musl-gcc` is the proper fix.
- The `cross` musl image sets its own musl gcc (its Dockerfile).
  `cargo-zigbuild` was not verified.
- **No C++ anywhere.** All twelve published crates have a `scanner.c`
  or no scanner, built as C11. No libstdc++.

### Versions

- A grammar crate depends only on `tree-sitter-language = "0.1"`
  (0.1.9, which exports `LanguageFn`). `tree-sitter` itself is a
  dev-dependency there, so Cargo's resolution cannot conflict.
- What must agree is the ABI number. The runtime 0.27.1 accepts ABI
  13 to 15.
- **All twelve resolve together against tree-sitter 0.27.1, and every
  language loaded and parsed.**
- Crates do lag (tree-sitter-julia is 0.23.1 on crates.io, 0.25.0
  upstream). The risk is a future runtime dropping ABI 14, not today.

| Crate | Version (date) | ABI | `parser.c` | Static lib | `tags.scm` in the crate |
|---|---|---|---|---|---|
| rust | 0.24.2 (2026-03) | 15 | 6.5 MB | 1.15 MB | yes |
| python | 0.25.0 (2025-09) | 15 | 3.4 MB | 0.53 MB | yes |
| typescript (+tsx) | 0.23.2 (2024-11) | 14 | 2 × 8.7 MB | 2.9 MB | yes |
| javascript | 0.25.0 (2025-09) | 15 | 2.9 MB | 0.45 MB | yes |
| go | 0.25.0 (2025-08) | 15 | 1.6 MB | 0.24 MB | yes |
| c | 0.24.2 (2026-04) | 15 | 3.9 MB | 0.65 MB | yes |
| cpp | 0.23.4 (2024-11) | 14 | 17.3 MB | 3.5 MB | yes |
| java | 0.23.5 (2024-12) | 14 | 2.6 MB | 0.45 MB | yes |
| c-sharp | 0.23.5 (2026-04) | 15 | 29.7 MB | 5.4 MB | yes, but broken |
| julia | 0.23.1 (2024-11) | 14 | 54.7 MB | 6.5 MB | **no** |
| bash | 0.25.1 (2025-12) | 15 | 9.9 MB | 1.4 MB | **no** |
| toml-ng | 0.7.0 (2024-12) | 14 | 0.13 MB | 0.05 MB | **no** |

- All are MIT, as are `tree-sitter` and `tree-sitter-tags` 0.27.1.
- TOML is `tree-sitter-toml-ng`; the crate `tree-sitter-toml` is dead
  (2022).
- **C#'s tags are broken as shipped**: `tree-sitter-tags` 0.27.1
  rejects the crate's `tags.scm` with `InvalidCapture("module")`.
- **Julia, Bash and TOML need queries from elsewhere.** Helix has a
  `tags.scm` for all twelve and for Kotlin, Scheme and Common Lisp
  (not awk), but under MPL-2.0 and written for its pinned grammar
  revisions. aerial.nvim (MIT) has queries for eleven of the twelve
  (not C#).
- Later languages: `tree-sitter-kotlin-ng` 1.1.0, `tree-sitter-scheme`
  0.24.7, `tree-sitter-commonlisp` 0.4.1, all MIT. There is no
  `tree-sitter-awk` crate (a git dependency, or vendored).

### Build time, size, security

- **Build time**: a clean release build of everything took 12 s wall,
  63 s CPU, 0.7 GB peak memory. On a two-core host, about a minute
  more.
- **Size**: the stripped probe is 0.35 MB without grammars and
  **22.9 MB with them** (23.0 MB on musl); codeless's release binary
  is 14.4 MB today. 21.5 MB of it is parse tables in `.rodata`;
  `opt-level=s` changes nothing. It compresses to 2.2 MB (gzip) or
  1.3 MB (xz). Julia, C#, C++ and TypeScript are 18 MB of the 22.6.
- **Security**: parsing untrusted files in C is a new attack surface.
  The hand-written external scanners are the weak part (bash's is
  45 kB of C). Upstream fuzzes. No CVE against the runtime itself was
  found, in a search that was not exhaustive.

### Release binaries

A release binary removes all of the build questions for its users.
What stays: the release pipeline's own musl C toolchain, the size, and
the attack surface.

## B. Alternatives

1. **Grammars as WebAssembly: not realistic.** tree-sitter's `wasm`
   feature pulls in wasmtime with Cranelift and compiles C glue against
   it: the runtime stays C and a JIT is added. A batch of CVEs filed
   under tree-sitter in May 2026 (CVE-2026-34941 and following) is
   wasmtime's. Nothing was found that runs grammars under wasmi.
2. **Pure-Rust runtimes do not solve it.** `tree-sitter-c2rust` 0.25.2
   translates only the runtime; grammars are still `parser.c`.
   `rust-sitter` is for writing new grammars in Rust.
3. **Shared libraries loaded at run time (Helix, Neovim):
   incompatible with a static musl binary**, and needs a compiler or a
   download on the user's host.
4. **The highlighter's scopes: better than expected for an outline.**
   `entity.name.*` scopes from our own syntect and two-face setup,
   against tree-sitter's tags, one real file per language:

   | Language | syntect | tree-sitter tags | Difference |
   |---|---|---|---|
   | Rust | 34 | 33 | all 33 matched |
   | Go | 13 | 13 | identical |
   | Python | 21 | 26 | tags adds module constants |
   | C | 14 | 15 | one missed |
   | JavaScript | 16 | 14 | syntect adds two |

   - C#, shell, Julia and TOML gave sensible outlines from scopes
     alone (92, 20, 30 and 5 entries).
   - Noisy: awk (158 hits, `if` and `for` among them), TypeScript
     (`entity.name.type` on every type reference, 759 hits), C++ with
     macros. These need a filter per language.
   - References exist as `variable.function` tokens, in counts like
     the tags' (Rust 57 against 60, JavaScript 122 against 123). That
     is name matching, which is all `tags.scm` gives too.
   - Slower: 20 to 230 ms per file against 0.4 to 6 ms. The
     highlighter pays that already.
   - No nesting and no extent of a definition without more work.
5. **A cargo feature: workable.** The probe built both ways.

## C. Adding a language

- **Compiled-in tree-sitter**: one crate dependency, one line in a
  registry, one `tags.scm`. A user cannot add a grammar without
  rebuilding. A user can override or repair a `tags.scm` from the
  configuration directory, since queries are compiled at run time; the
  C# bug shows why that matters.
- **Scopes**: two-face carries about 140 syntaxes, so awk, Kotlin and
  Lisp cost no code. A language needs at most a few lines of data:
  which scopes are definitions, which to ignore. A user adds a
  language with no rebuild if codeless loads `.sublime-syntax` files
  and that rule file from the configuration directory. This is the
  only approach here with simple rule files, loadable as modules.
- **Wasm or `.so` grammars** would be loadable, at the costs in B1 and
  B3.

## D. The agent's recommendation

One `SymbolSource` interface with two implementations.

1. **A scope-based source first, always compiled in.** Pure Rust,
   driven by a small rule table per language that the user can
   override. Every language two-face knows on the first day; `cargo
   install` and the musl build stay as trivial as today.
2. **Tree-sitter as a cargo feature, on in release binaries.** It wins
   per language where a grammar and a working query exist, and adds
   nesting, extents, and better C++ and TypeScript.
3. **Consider leaving Julia and C# on the scope tier**: 12 MB of the
   22.6 MB, no usable tags query, and their scope outlines looked fine.

A user without a C toolchain then never gets an error and always gets
an outline.

**To measure before committing:** scope outlines on a larger corpus
per language (TypeScript, C++, awk above all); the musl CI job with
`musl-tools`; the cold start of a 22 MB binary over ssh; whether
Helix's (MPL-2.0) or aerial's (MIT) queries match the crates.io
grammar versions for Julia, Bash and TOML; a fuzz run over the bash
scanner.

**Not verified:** macOS and Windows; `cargo-zigbuild`; the contents of
the `rust:1` image; build time per grammar on slow hosts; whether any
wasmi-based host exists.

## Sources

- crates.io for each crate named, and the crate sources (`Cargo.toml`,
  `build.rs`, `api.h`, `queries/`)
- <https://docs.rs/cc/latest/cc/>
- <https://docs.rs/tree-sitter-language>
- <https://docs.rs/tree-sitter/latest/tree_sitter/struct.WasmStore.html>
- <https://tree-sitter.github.io/tree-sitter/using-parsers/7-abi-versions.html>
- <https://github.com/shadaj/tree-sitter-c2rust>
- <https://github.com/cross-rs/cross/blob/main/docker/Dockerfile.x86_64-unknown-linux-musl>
- <https://github.com/helix-editor/helix> (`book/src/building-from-source.md`,
  `runtime/queries/*/tags.scm`)
- <https://github.com/stevearc/aerial.nvim>
- <https://www.sublimetext.com/docs/scope_naming.html>
- NVD, CVE-2026-34941; <https://lwn.net/Articles/1073533/>
