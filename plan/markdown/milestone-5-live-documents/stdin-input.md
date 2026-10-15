# Documents from a pipe

As a script author
I want to open a document from standard input using `-` as the path
so that I can pipe another command's output straight into codeless
the way I would into `less`.

## Refinement

* `-` as the path argument, and reading standard input implicitly
  when no path is given and stdin is not a tty, opens a document
  from piped bytes instead of a file.
* Kind detection from content only, since there is no filename or
  extension: reuse the content-sniffing fallback already built in
  the `parse-command` story for extensionless files, falling back to
  a generic `text` kind when nothing markdown-like is recognised.
* Reading from a pipe means interactive keys must still come from
  the terminal, not standard input — opening `/dev/tty` for input
  while stdin holds the piped document is the term track's job; this
  story only makes the document layer accept piped bytes as its
  source and does not itself try to read keys from stdin.
* Piped input has no filesystem path to re-read on reload:
  `doc.reload` on a stdin-sourced document is not permitted, since
  there is nothing left to re-read once the pipe has been consumed.
  Document this limitation rather than pretending reload works.
* Large piped input must not require buffering the whole stream
  before the first frame, the same requirement the `large-files`
  story states for files with a known size.

## Adjusted (2026-10-15, against the code)

Checked against `main` at `96a4297`.

* **What exists already.** Most of the story is built. `doc.open
  path=-` reads all of standard input (`commands/doc.rs::load`,
  `STDIN`, `parse_bytes`) and keys the document `-`; the kind comes
  from the content, since `-` has no extension: markdown when the text
  starts with a front matter line or its first non-blank line is an
  ATX heading (`sniff_markdown`, the first 4 096 bytes), `source` when
  `codeless_source::is_source` finds a shebang or a mode line, else
  `text` (`Document::from_text`; `DocumentKind::Text` exists). The
  viewer accepts it: `codeless -` goes through `Viewing::open` →
  `doc.open`, and term 1's tty-input (built) reads the keys from
  `/dev/tty`, with a PTY test `echo body | codeless -` in
  `crates/codeless/tests/lifecycle.rs`. The term track's part is
  therefore done, not pending. `doc.info path=-` finds the document
  (`resolve_lenient` keeps `-`).
* **What is missing.** `doc.parse path=-` fails `1001 doc.not_found`:
  `parse` reads a file by path. So `codeless render -` and
  `cmd | codeless - | less` (stdout not a terminal, which is `render`)
  fail too, and `render_file_styled` goes through `doc.open`, so
  `render --color=always -` happens to work while the plain path does
  not. `codeless` with no FILE is the usage error "a FILE is required"
  (`opening.rs::parse`) whatever stdin is. Nothing refuses a character
  device: `doc.open /dev/zero` reads without end
  (`std::fs::read`); `codeless_fs::list::stat` knows `Kind::Other` but
  `doc.open` does not ask. `doc.reload` does not exist yet (reload).
* **What the story got wrong.** `codeless-markdown` and `codeless-fs`
  are not touched; the content sniffing is in core and the `text`
  kind is in the model. "Large piped input must not require buffering
  the whole stream" is not a matter of this story: `load` reads to
  EOF, and showing a first screen before EOF means a document that
  grows by revisions, which is reload's and re-anchor's machinery. That
  criterion moves to the new story `stdin-streaming`. The character
  device criterion of large-files (external review, 2026-10-06) moves
  here: it is about what `doc.open` and `doc.parse` accept.
* **Where the work goes.**
  1. *`commands/doc.rs`*: one `source_of(path) -> Result<Source>`
     used by `parse`, `load`, `read` and `doc.text`: `-` reads
     standard input once (a second `doc.parse path=-` in the same
     process gets an empty document, which is what `cat -` does;
     `doc.open` keeps the open one); a path is `symlink_metadata`'d
     after `canonicalize`: a character device or a block device is
     `1003 doc.unreadable` with the message "is a device"; a FIFO
     and a socket are read as a file is (a FIFO blocks until its
     writer closes, as `cat` does). The check costs one `stat` per
     open and sits before the read. No `cfg(unix)`: `std::fs::FileType`
     has `is_file`, `is_dir`, `is_symlink`; "neither a file nor a
     directory nor a symlink" after following the link is refused, so
     the check is the same on every platform.
  2. *`crates/codeless/src/opening.rs` and `main.rs`*: with no FILE
     and standard input not a terminal (`std::io::IsTerminal`), the
     request is `-`; with a terminal on stdin the usage error stands.
     `+N` and `+/PATTERN` apply as for a file. `render` with no FILE
     likewise. The `FILE:LINE` suffix is not tried on `-`.
  3. *Docs*: `docs/configuration.md` (or the usage text) says `-` and
     the no-argument form, and that a stdin document cannot be
     reloaded; the reference is generated.
* **Tests.** `crates/codeless-core/tests/stdin.rs` cannot pipe into
  the test process's stdin; the content detection is tested through
  `parse_bytes` by a unit test in `doc.rs` and the device refusal
  through `doc.open` and `doc.parse` on `/dev/null`'s siblings where
  they exist (`/dev/zero`; skipped when the path does not exist, so
  the test runs on every platform) and a FIFO made in a temporary
  directory (`mkfifo` through `std::process::Command`, skipped where
  it is missing). The black-box tests in `crates/codeless/tests/run.rs`
  and `render.rs` pipe into `codeless run doc.parse path=-`, `codeless
  render -`, `codeless render` and `codeless` with stdout piped.
* **Contract:** none. `doc.open`'s row already says `-`; `doc.parse`
  is a layer-1 command that takes `path`, and `-` is a path value.
* **Split roles: no.** Nothing in the main loop, sanitising or layout.
* **Points:** 3, as estimated (`-` for `doc.parse` and the CLI, the
  no-argument form, the device check, the reload refusal with reload's
  command).

## Acceptance criteria

- [ ] `codeless run doc.parse path=-` with markdown piped on stdin
      returns a document with `kind: "markdown"`; `codeless render -`
      renders it; `codeless -` with stdout piped prints the same plain
      rendering.
- [ ] Piping content with no markdown markers (plain prose) opens as
      `kind: "text"`; a shebang line opens as `source`.
- [ ] Running with no path argument, with stdin redirected from a
      file or a pipe, behaves identically to passing `-` explicitly,
      for the viewer path (stdout piped) and for `render`; with a
      terminal on stdin it is still the usage error.
- [ ] Calling `doc.reload` on a stdin-sourced document returns
      `1003 doc.not_a_file` rather than panicking or silently doing
      nothing (with reload's command; until it is merged, the test is
      written against the error and sits in reload's test file).
- [ ] Opening a character device (`codeless /dev/zero`, `doc.open
      path=/dev/urandom`, `doc.parse`) is refused with `1003
      doc.unreadable` instead of reading without end; a FIFO and `-`
      still open. (External review, 2026-10-06; moved from
      large-files.)

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`: the one source
  function, the device check), codeless (`opening.rs`, `main.rs`,
  `render.rs`), docs.
* **Commands:** none new; `doc.parse`, `doc.text` and `render` accept
  `-`; `doc.open` and `doc.parse` refuse devices.
* **Depends on:** markdown/milestone-1. The reload refusal criterion
  needs reload's command; everything else can run in parallel with it
  (both edit `commands/doc.rs`, in different functions: the second to
  merge rebases).
* **Model:** sonnet.
* **Points:** 3.

## As built

* `commands/doc.rs`: `read_as_declared` is the one source function for
  `parse`, `read` (so `doc.text` and search) and `load`: `-` reads
  standard input to its end (a second read in the same process is
  empty; no `.editorconfig` applies); a path that is a character or a
  block device is `1003 doc.unreadable`, "is a device", checked with one
  `stat` before the read. A FIFO and a socket are read as a file is.
  The old `parse_bytes` and the stdin branch of `load` are gone; `load`
  goes through `parse`.
* The device check needs the FIFO to be told apart from a character
  device, which `std` does only through `FileTypeExt` (unix), so the
  check is `codeless_platform::fs::is_device` (new module; always false
  on Windows). The story's "no `cfg(unix)`" was not possible.
* `opening::parse` takes whether stdin is a terminal: no FILE and stdin
  not a terminal is `-`; with a terminal it is the usage error "a FILE
  is required". `-` is not split at a `:LINE` suffix. `render` takes an
  optional FILE the same way. clap's `arg_required_else_help` was
  removed (it printed help for a bare `codeless` whatever stdin was), so
  a bare `codeless` on a terminal is now the usage error with a pointer
  to `--help` instead of the help text; the exit status is 2 as before.
* Tests: `crates/codeless-core/tests/devices.rs`,
  `crates/codeless/tests/stdin_input.rs` (black box and one PTY test),
  unit tests in `opening.rs` and `codeless-platform/src/fs.rs`. They use
  `/dev/null` for the device refusal: it is a character device that ends
  at once, so a build without the check fails the test instead of
  reading `/dev/zero` until memory is gone (the first run of the red
  tests against `/dev/zero` was killed by the kernel). `/dev/zero` and
  `/dev/urandom` take the same path.
* The `doc.reload` refusal criterion is not done here: `doc.reload` is
  not in this branch. It is a test and a check in reload's story, which
  must refuse a document keyed `-`. Note that the criterion names `1003
  doc.not_a_file`, while the device refusal is `1003 doc.unreadable`;
  the error-kind name `doc.not_a_file` is not in `docs/command-api.md`
  as far as this story could tell, so reload decides it.
