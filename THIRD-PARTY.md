# Third-party software

Every crate that pathlamp depends on, directly or transitively, must be
listed here with its version and licence. `cargo xtask third-party`
(part of `cargo xtask ci`) compares this table with `cargo metadata`
and fails if a dependency is missing or a listed crate is no longer a
dependency. The licence allow-list itself lives in `deny.toml`.

`crates/pathlamp/acknowledgements.md`, which `pathlamp
--acknowledgements` prints, is generated from this file: pathlamp's
licence, this file, and the licence files of every dependency's package
(identical texts once). `cargo xtask third-party` fails when it is out
of date; regenerate it with `XTASK_BLESS=1 cargo xtask third-party`.

## Dependencies

| Crate | Version | Licence |
|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| aho-corasick | 1.1.5 | Unlicense OR MIT |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 |
| anstyle | 1.0.14 | MIT OR Apache-2.0 |
| anyhow | 1.0.104 | MIT OR Apache-2.0 |
| approx | 0.5.1 | Apache-2.0 |
| arraydeque | 0.5.1 | MIT/Apache-2.0 |
| arrayref | 0.3.9 | BSD-2-Clause |
| arrayvec | 0.7.9 | MIT OR Apache-2.0 |
| autocfg | 1.5.1 | Apache-2.0 OR MIT |
| bincode | 1.3.3 | MIT |
| bit-set | 0.8.0 | Apache-2.0 OR MIT |
| bit-vec | 0.8.0 | Apache-2.0 OR MIT |
| bitflags | 1.3.2 | MIT/Apache-2.0 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 |
| bstr | 1.13.1 | MIT OR Apache-2.0 |
| by_address | 1.2.1 | MIT OR Apache-2.0 |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| byteorder-lite | 0.1.0 | Unlicense OR MIT |
| caseless | 0.2.2 | MIT |
| castaway | 0.2.4 | MIT |
| cc | 1.10.0 | MIT OR Apache-2.0 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 |
| cfg_aliases | 0.1.1 | MIT |
| clap | 4.6.7 | MIT OR Apache-2.0 |
| clap_builder | 4.6.7 | MIT OR Apache-2.0 |
| clap_complete | 4.6.11 | MIT OR Apache-2.0 |
| clap_derive | 4.6.7 | MIT OR Apache-2.0 |
| clap_lex | 1.1.1 | MIT OR Apache-2.0 |
| clap_mangen | 0.3.3 | MIT OR Apache-2.0 |
| compact_str | 0.9.1 | MIT |
| comrak | 1.4.0 | BSD-2-Clause |
| console | 0.16.6 | MIT |
| crc32fast | 1.5.2 | MIT OR Apache-2.0 |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 |
| crossterm | 0.29.0 | MIT |
| crossterm_winapi | 0.9.1 | MIT |
| csv-core | 0.1.13 | Unlicense OR MIT |
| darling | 0.24.1 | MIT |
| darling_core | 0.24.1 | MIT |
| darling_macro | 0.24.1 | MIT |
| data-url | 0.3.2 | MIT OR Apache-2.0 |
| deranged | 0.5.8 | MIT OR Apache-2.0 |
| document-features | 0.2.12 | MIT OR Apache-2.0 |
| downcast-rs | 1.2.1 | MIT/Apache-2.0 |
| dyn-clone | 1.0.20 | MIT OR Apache-2.0 |
| ec4rs | 1.2.0 | Apache-2.0 |
| either | 1.18.0 | MIT OR Apache-2.0 |
| encode_unicode | 1.0.0 | Apache-2.0 OR MIT |
| encoding_rs | 0.8.35 | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| entities | 1.0.1 | MIT |
| equivalent | 1.0.2 | Apache-2.0 OR MIT |
| errno | 0.3.14 | MIT OR Apache-2.0 |
| euclid | 0.22.14 | MIT OR Apache-2.0 |
| fancy-regex | 0.16.2 | MIT |
| fastrand | 2.5.0 | Apache-2.0 OR MIT |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| fearless_simd | 1.4.0 | Apache-2.0 OR MIT |
| fearless_simd_macros | 0.1.0 | Apache-2.0 OR MIT |
| filedescriptor | 0.8.3 | MIT |
| filtra | 0.1.1 | Apache-2.0 OR MIT |
| filtra_core | 0.1.1 | Apache-2.0 OR MIT |
| filtra_kernels | 0.1.1 | Apache-2.0 OR MIT |
| filtra_types | 0.1.1 | Apache-2.0 OR MIT |
| find-msvc-tools | 0.1.15 | MIT OR Apache-2.0 |
| finl_unicode | 1.5.0 | (MIT OR Apache-2.0) AND Unicode-DFS-2016 |
| flate2 | 1.1.10 | MIT OR Apache-2.0 |
| float-cmp | 0.9.0 | MIT |
| fnv | 1.0.7 | Apache-2.0 / MIT |
| foldhash | 0.2.0 | Zlib |
| getrandom | 0.3.4 | MIT OR Apache-2.0 |
| gif | 0.14.2 | MIT OR Apache-2.0 |
| globset | 0.4.20 | Unlicense OR MIT |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 |
| hashlink | 0.12.2 | MIT OR Apache-2.0 |
| heck | 0.5.0 | MIT OR Apache-2.0 |
| ident_case | 1.0.1 | MIT/Apache-2.0 |
| ignore | 0.4.33 | Unlicense OR MIT |
| image-webp | 0.2.5 | MIT OR Apache-2.0 |
| imagesize | 0.15.0 | MIT |
| indexmap | 2.14.2 | Apache-2.0 OR MIT |
| indoc | 2.0.7 | MIT OR Apache-2.0 |
| inotify | 0.11.5 | ISC |
| inotify-sys | 0.1.8 | ISC |
| insta | 1.48.0 | Apache-2.0 |
| instability | 0.3.14 | MIT |
| itertools | 0.14.0 | MIT OR Apache-2.0 |
| itoa | 1.0.18 | MIT OR Apache-2.0 |
| kasuari | 0.4.12 | MIT OR Apache-2.0 |
| kqueue | 1.2.1 | MIT |
| kqueue-sys | 1.1.2 | MIT |
| kurbo | 0.13.2 | Apache-2.0 OR MIT |
| lazy_static | 1.5.0 | MIT OR Apache-2.0 |
| libc | 0.2.189 | MIT OR Apache-2.0 |
| libm | 0.2.16 | MIT |
| line-clipping | 0.3.8 | MIT OR Apache-2.0 |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| litrs | 1.0.0 | MIT OR Apache-2.0 |
| lock_api | 0.4.14 | MIT OR Apache-2.0 |
| log | 0.4.34 | MIT OR Apache-2.0 |
| lru | 0.18.5 | MIT |
| mathra | 1.12.0 | (MIT OR Apache-2.0) AND OFL-1.1 |
| memchr | 2.8.3 | Unlicense OR MIT |
| memchr-n | 0.1.10 | MIT OR Apache-2.0 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| mio | 1.2.3 | MIT |
| nix | 0.28.0 | MIT |
| notify | 8.2.2 | CC0-1.0 |
| notify-types | 2.1.0 | MIT OR Apache-2.0 |
| num-conv | 0.2.2 | MIT OR Apache-2.0 |
| num-traits | 0.2.19 | MIT OR Apache-2.0 |
| num_threads | 0.1.7 | MIT OR Apache-2.0 |
| objc2-core-foundation | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| objc2-core-services | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| once_cell | 1.21.4 | MIT OR Apache-2.0 |
| palette | 0.7.7 | MIT OR Apache-2.0 |
| palette_derive | 0.7.7 | MIT OR Apache-2.0 |
| palette_math | 0.7.7 | MIT OR Apache-2.0 |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 |
| phf | 0.14.0 | MIT |
| phf_codegen | 0.14.0 | MIT |
| phf_generator | 0.14.0 | MIT |
| phf_shared | 0.14.0 | MIT |
| pico-args | 0.5.0 | MIT |
| png | 0.18.1 | MIT OR Apache-2.0 |
| polycool | 0.4.0 | MIT OR Apache-2.0 |
| portable-atomic | 1.15.0 | Apache-2.0 OR MIT |
| portable-pty | 0.9.0 | MIT |
| powerfmt | 0.2.0 | MIT OR Apache-2.0 |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| proptest | 1.11.0 | MIT OR Apache-2.0 |
| quick-error | 2.0.1 | MIT/Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| rand | 0.9.5 | MIT OR Apache-2.0 |
| rand_chacha | 0.9.0 | MIT OR Apache-2.0 |
| rand_core | 0.9.5 | MIT OR Apache-2.0 |
| rand_xorshift | 0.4.0 | MIT OR Apache-2.0 |
| ratatui | 0.30.2 | MIT |
| ratatui-core | 0.1.2 | MIT |
| ratatui-widgets | 0.3.2 | MIT |
| redox_syscall | 0.5.18 | MIT |
| ref-cast | 1.0.27 | MIT OR Apache-2.0 |
| ref-cast-impl | 1.0.27 | MIT OR Apache-2.0 |
| regex | 1.13.1 | MIT OR Apache-2.0 |
| regex-automata | 0.4.18 | MIT OR Apache-2.0 |
| regex-syntax | 0.8.11 | MIT OR Apache-2.0 |
| resvg | 0.51.0 | Apache-2.0 OR MIT |
| rgb | 0.8.53 | MIT |
| roff | 1.1.1 | MIT OR Apache-2.0 |
| roxmltree | 0.20.0 | MIT OR Apache-2.0 |
| roxmltree | 0.21.3 | MIT OR Apache-2.0 |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT |
| rustix | 1.1.5 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| rustversion | 1.0.23 | MIT OR Apache-2.0 |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| same-file | 1.0.6 | Unlicense/MIT |
| schemars | 1.2.2 | MIT |
| schemars_derive | 1.2.2 | MIT |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive_internals | 0.30.0 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| serde_spanned | 1.1.1 | MIT OR Apache-2.0 |
| serial2 | 0.2.38 | BSD-2-Clause OR Apache-2.0 |
| shared_library | 0.1.9 | Apache-2.0/MIT |
| shell-words | 1.1.1 | MIT/Apache-2.0 |
| shlex | 2.0.1 | MIT OR Apache-2.0 |
| signal-hook | 0.3.18 | Apache-2.0/MIT |
| signal-hook-mio | 0.2.5 | MIT OR Apache-2.0 |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| similar | 2.7.0 | Apache-2.0 |
| simplecss | 0.2.2 | Apache-2.0 OR MIT |
| siphasher | 1.0.4 | MIT OR Apache-2.0 |
| smallvec | 1.16.7 | MIT OR Apache-2.0 |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 |
| streaming-iterator | 0.1.9 | MIT OR Apache-2.0 |
| strict-num | 0.1.1 | MIT |
| strsim | 0.11.1 | MIT |
| strum | 0.28.0 | MIT |
| strum_macros | 0.28.0 | MIT |
| svgtypes | 0.16.2 | Apache-2.0 OR MIT |
| syn | 2.0.119 | MIT OR Apache-2.0 |
| syn | 3.0.6 | MIT OR Apache-2.0 |
| syntect | 5.3.0 | MIT |
| tempfile | 3.27.0 | MIT OR Apache-2.0 |
| terminal_size | 0.4.4 | MIT OR Apache-2.0 |
| thiserror | 1.0.69 | MIT OR Apache-2.0 |
| thiserror | 2.0.21 | MIT OR Apache-2.0 |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 |
| time | 0.3.55 | MIT OR Apache-2.0 |
| time-core | 0.1.9 | MIT OR Apache-2.0 |
| tiny-skia | 0.12.0 | BSD-3-Clause |
| tiny-skia-path | 0.12.0 | BSD-3-Clause |
| tinyvec | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| toml | 1.1.6+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_datetime | 1.1.1+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_parser | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| toml_writer | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 |
| tree-sitter | 0.27.1 | MIT |
| tree-sitter-bash | 0.25.1 | MIT |
| tree-sitter-c | 0.24.2 | MIT |
| tree-sitter-cpp | 0.23.4 | MIT |
| tree-sitter-go | 0.25.0 | MIT |
| tree-sitter-java | 0.23.5 | MIT |
| tree-sitter-javascript | 0.25.0 | MIT |
| tree-sitter-language | 0.1.9 | MIT |
| tree-sitter-python | 0.25.0 | MIT |
| tree-sitter-rust | 0.24.2 | MIT |
| tree-sitter-tags | 0.27.1 | MIT |
| tree-sitter-toml-ng | 0.7.0 | MIT |
| tree-sitter-typescript | 0.23.2 | MIT |
| ttf-parser | 0.25.1 | MIT OR Apache-2.0 |
| tui-input | 0.15.5 | MIT |
| two-face | 0.4.5 | MIT OR Apache-2.0 |
| typed-arena | 2.0.2 | MIT |
| unarray | 0.1.4 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| unicode-normalization | 0.1.25 | MIT OR Apache-2.0 |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 |
| unicode-truncate | 2.0.1 | MIT OR Apache-2.0 |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 |
| usvg | 0.51.0 | Apache-2.0 OR MIT |
| vt-canvas | 0.2.0 | MIT |
| vt-mermaid | 0.6.1 | MIT |
| vt100 | 0.16.2 | MIT |
| vte | 0.15.0 | Apache-2.0 OR MIT |
| walkdir | 2.5.0 | Unlicense/MIT |
| wasi | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| wasip2 | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| weezl | 0.1.12 | MIT OR Apache-2.0 |
| winapi | 0.3.9 | MIT/Apache-2.0 |
| winapi-i686-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 |
| winapi-util | 0.1.11 | Unlicense OR MIT |
| winapi-x86_64-pc-windows-gnu | 0.4.0 | MIT/Apache-2.0 |
| windows-link | 0.2.1 | MIT OR Apache-2.0 |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 |
| winnow | 1.0.4 | MIT |
| winreg | 0.10.1 | MIT |
| wit-bindgen | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| yaml-rust2 | 0.13.0 | MIT OR Apache-2.0 |
| zerocopy | 0.8.59 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zerocopy-derive | 0.8.59 | BSD-2-Clause OR Apache-2.0 OR MIT |
| zlib-rs | 0.6.8 | Zlib |
| zmij | 1.0.23 | MIT |
| zune-core | 0.5.6 | MIT OR Apache-2.0 OR Zlib |
| zune-jpeg | 0.5.19 | MIT OR Apache-2.0 OR Zlib |

## Syntax definitions embedded by two-face

two-face 0.4.5 embeds bat's Sublime syntax definitions, each with its
own licence. This list is two-face's own acknowledgement output
(`two_face::acknowledgement::listing().for_syntaxes()`, 59 entries; full
licence texts at
<https://github.com/CosmicHorrorDev/two-face/blob/v0.4.5/generated/acknowledgements_full.md>).
Re-check it when two-face is upgraded. Only syntaxes are used; two-face's
themes are not.

* MIT (48): Rust, AWK, Ada, AsciiDoc, CFML, CMake, CoffeeScript, Crontab
  (and its cron_descriptor), Dart, Docker, DotENV, Elixir, Elm, Email,
  Fish, Groff, JavaScript (Babel), Julia, LLVM, LiveScript, MediaWiki,
  Nginx, Ninja, Nix, PowerShell, Protobuf, Puppet, PureScript, QML,
  Robot, SCSS_Sass, Slim, Stylus, SublimeEthereum, Svelte, Swift, TOML,
  Terraform, VimL, Vue, Zig, cmd-help, gnuplot, hosts,
  http-request-response, varlink, vscode-wgsl
* Apache-2.0 (8): Crystal, Jsonnet, Kotlin, Lean, NSIS, SLS,
  SystemVerilog, TypeScript
* BSD-2-Clause (2): Org mode; Apache (FreeBSD variant)
* BSD-3-Clause (1): HTML (Twig)

## The font in mathra, and mathra

Formulas are set by mathra 1.12.0 (commit
48a36964c7ee62171a77063a1572166d5f0fe337 of its repository) in STIX Two
Math, which is built into the crate and so into pathlamp's binary. An SVG
of a formula holds the outlines of its letters. The font is unmodified and
under the SIL Open Font License 1.1, which asks for its notice and text
with every copy:

```
Copyright 2001-2021 The STIX Fonts Project Authors (https://github.com/stipub/stixfonts), with Reserved Font Name "TM Math". STIX Fonts™ is a trademark of The Institute of Electrical and Electronics Engineers, Inc.

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded, 
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

mathra itself is under the MIT licence, chosen of its two:

```
MIT License

Copyright (c) 2026 Matheus Mota

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Mermaid's grammars, in vt-mermaid

vt-mermaid 0.6.1 (MIT) reads diagrams as mermaid 12.3.0 does. Its lexers
and grammars are written by hand after mermaid's, and one table of letters
is copied from them (its `src/source/unicode.rs`). Mermaid's own licence,
as vt-mermaid's package has it:

```
The MIT License (MIT)

Copyright (c) 2014 - 2022 Knut Sveidqvist

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Tree-sitter grammars and queries

The `tree-sitter` feature of `pathlamp-index` (on by default in the
`pathlamp` binary crate, off in the library, D7) brings `cc`,
`find-msvc-tools`, `shlex`, `streaming-iterator`, `tree-sitter`,
`tree-sitter-language`, `tree-sitter-tags` and the ten grammar crates
above; a build with `--no-default-features` has none of them. The grammars
are generated C, compiled into the binary.

* The tags queries of Rust, Python, JavaScript, TypeScript, Go, C, C++
  and Java are the grammar crates' own `tags.scm` (their `TAGS_QUERY`),
  MIT with the grammar. TypeScript's is JavaScript's followed by
  TypeScript's, as the grammar extends JavaScript's.
* Written for pathlamp, MIT: the queries of shell
  (`crates/pathlamp-index/queries/shell/tags.scm`, for tree-sitter-bash)
  and TOML (`queries/toml/tags.scm`, for tree-sitter-toml-ng), and the
  two patterns that make Rust's `impl` blocks definitions
  (`src/tree_sitter/registry.rs`). No line is taken from Helix's queries
  (MPL-2.0) or aerial.nvim's.

### Notices of the grammar crates that ship no licence file

Four grammar crates declare MIT but their packages hold no licence
file, so the generated notices cannot find their copyright lines. Their
licence files, from each repository at the released tag (checked
2026-10-31):

#### tree-sitter-cpp 0.23.4 (`github.com/tree-sitter/tree-sitter-cpp`, tag `v0.23.4`)

```text
The MIT License (MIT)

Copyright (c) 2014 Max Brunsfeld

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

#### tree-sitter-java 0.23.5 (`github.com/tree-sitter/tree-sitter-java`, tag `v0.23.5`)

```text
MIT License

Copyright (c) 2017 Ayman Nadeem

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

#### tree-sitter-toml-ng 0.7.0 (`github.com/tree-sitter-grammars/tree-sitter-toml`, tag `v0.7.0`)

```text
The MIT License (MIT)

Copyright (c) Ika <ikatyang@gmail.com> (https://github.com/ikatyang)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

#### tree-sitter-typescript 0.23.2 (`github.com/tree-sitter/tree-sitter-typescript`, tag `v0.23.2`)

```text
The MIT License (MIT)

Copyright (c) 2017 Max Brunsfeld

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

`ec4rs` (Apache-2.0) and `yaml-rust2` (MIT OR Apache-2.0, taken as
Apache-2.0) ship no licence file either and have no NOTICE file; the
Apache-2.0 text is in the notices.

`ec4rs` is a dependency of the tests alone, which compare what
pathlamp-fs reads in an `.editorconfig` with it; no program that is
built has it.

## Ported code

Code copied or adapted from other projects, with its licence and origin.

* `wrap_spans` (greedy word wrap over styled tokens, with a prefix for
  the first line and another for the others), from markless 0.9.29
  (`src/document/parser.rs`), https://github.com/jvanderberg/markless,
  MIT, Copyright (c) 2026 Josh V. Ported to
  `crates/pathlamp-layout/src/wrap.rs` (`wrap_items`), with the notice
  in the module docs there. Changes: it wraps units (a rendered grapheme
  with its source range, class and link) instead of styled strings, so
  the position map stays exact; a word longer than the line is broken at
  grapheme boundaries instead of overflowing; whitespace that overflows
  or ends a wrapped line is dropped without starting an empty line;
  prefixes are applied by the layout builder as unmapped units.
* `adjust_fg_for_background` (foreground readability adjustment: on dark
  backgrounds luma is compressed toward 175 at ratio 0.45, on light
  backgrounds bright colours are scaled by 0.42), from markless 0.9.29
  (`src/highlight/mod.rs`), https://github.com/jvanderberg/markless,
  MIT, Copyright (c) 2026 Josh V. Ported to
  `crates/pathlamp-theme/src/adjust.rs`, with the notice in a comment
  above the function. Changes: it takes and returns `Color` and adjusts
  only `Rgb` (named colours pass through) instead of markless's
  `InlineColor`.
* `emit_code_block` (the shape of a framed code block: `┌ lang ───┐`,
  `│ code │`, `└───┘`), from markless 0.9.29
  (`src/document/parser.rs`), https://github.com/jvanderberg/markless,
  MIT, Copyright (c) 2026 Josh V. Ported to
  `crates/pathlamp-layout/src/code.rs` (`frame_line`), with the notice
  in its doc comment. Changes: the frame is exactly the layout width
  instead of the longest line plus three columns, long lines wrap inside
  it instead of being clipped, a label too long is cut, an ASCII glyph
  set, and a source mapping for the border lines.
* `render_table`, `render_table_row` and `render_table_inner_divider`
  (the borderless table look: cells padded one space either side,
  columns separated by `│`, one `─`/`┼` divider under the header only,
  per-column alignment), from markless 0.9.29
  (`src/document/parser.rs`), https://github.com/jvanderberg/markless,
  MIT, Copyright (c) 2026 Josh V. Ported to
  `crates/pathlamp-layout/src/table.rs`, with the notice in the module
  docs. Changes: cells are laid out as units with source ranges, so the
  position map stays exact; column widths are display cells of the
  rendered cells; an ASCII glyph set (`|`, `-`, `+`).
