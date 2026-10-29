# Passing context

As a script author
I want the file, line, column, language, root and socket available to
my command, and the selection or document text on its input
so that my script can act on exactly what the reader is looking at,
without codeless inventing a second way to pass data.

## Refinement

* Sets exactly the seven environment variables `command-api.md` names:
  `CODELESS_SOCKET`, `CODELESS_SESSION`, `CODELESS_FILE`,
  `CODELESS_LINE`, `CODELESS_COL`, `CODELESS_LANG`, `CODELESS_ROOT`. No
  new variable is introduced by this story. A variable whose value
  does not exist is left unset, never set empty: no socket, no
  `CODELESS_SOCKET`; a document that is not a file on disk (a
  directory, a `results`, `help` or stdin document), no
  `CODELESS_FILE`; a document without a language, no `CODELESS_LANG`.
* `stdin` accepts the three declared values: `selection` (the current
  selection's text, or empty if none), `document` (the whole open
  document's text), `none` (the child's stdin is closed, not inherited
  from codeless's own terminal).
* Large data only ever goes on stdin, never in the environment, per the
  milestone's design note and the research's stated environment-size
  limit (`docs/research/external-scripting.md`, Main risks). This is
  enforced by construction, since the only large values (`selection`,
  `document`) are the two `stdin` options, never environment variables.
* `CODELESS_LINE`/`CODELESS_COL` use the same 1-based convention as
  everywhere else in the API (`docs/architecture.md`, Positions), and
  `CODELESS_LANG` is the same language identifier the document model
  carries (`sym.rules` reports it as `language`).
* `CODELESS_ROOT` is the project root as already resolved for
  `fs`/ignore-rule purposes, not the shell's current working directory.
  The child's working directory is codeless's own, unchanged.
* Applies uniformly to `async`, `filter` and `foreground` commands;
  this story does not add a fourth mode or a fourth `stdin` option.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * The session's location: `Open::location()`
    (`crates/codeless-core/src/commands/open.rs`) gives the current
    `Location { path, pos: Pos { offset, line, col }, .. }`, 1-based;
    `Open::current()` the current `Document`, whose `kind`, `path`
    and `language: Option<String>` (`crates/codeless-model/src/lib.rs`)
    are `CODELESS_FILE` and `CODELESS_LANG`. `doc.info` does not report
    the language (`DocInfo` is `path`, `kind`, `revision`, `blocks`);
    the fifth criterion compares with `sym.rules`'s `language`
    instead, or with the model directly in-process.
  * The root: `commands/fs.rs::project_root(path)` (the document's
    project root, as `fs.resolve` defines it) and `fallback_root()`
    (the working directory, or `CODELESS_ROOT` of codeless's own
    environment, which `fs.rs::ROOT_VARIABLE` already reads — note the
    same name: codeless reads it for its own root and now also sets
    it for children, which is consistent); `sym.rs::default_root`
    composes the two for the no-document case and is the rule to copy.
  * The socket: the session does not know it. `viewer::bind`
    (`crates/codeless/src/viewer.rs`) and `serve::run`
    (`serve.rs`) know the path and the name; `session.info` reports
    `name` as the process id always (`commands/session.rs`), though
    its doc says "`--session NAME`, else the process id". This story
    adds `Session::set_socket(path, name)` (`session.rs`), called by
    both owners after binding, into a slot `user_context.rs` reads;
    `session.info` reports the name from the same slot, which fixes
    its doc. `Discovery`'s row "exported to every program codeless
    starts" is not true today of `spawn::start` (the URL program and
    the clipboard program get nothing); this story exports the two to
    user commands only, and notes the rest for a cleanup story.
  * The selection is the client's, not the session's: `sel.get` is a
    view command in `crates/codeless-tui/src/selection.rs`, 1002
    `sel.none` without a selection, 1006 without a client. The
    handler gets the text by `Context::dispatch("sel.get", {})` and
    treats 1002 and 1006 alike as "no selection": empty stdin. The
    text is the sanitised source text of the range, as `sel.get`
    returns it; "byte for byte" below means equal to that `text`.
  * The document's text: `Document::text` is a `TextStore` (lossy
    UTF-8, `crates/codeless-text`), what `doc.text` returns; the
    child gets that text, not the file's bytes read again (a file
    with invalid UTF-8 differs; a script that wants the bytes has
    `CODELESS_FILE`).
  * The environment goes through `spawn::run`'s `OsString` pairs
    (user-commands), so a path that is not UTF-8 would pass unchanged;
    `Document::path` is a `String` already, so nothing is lost here.
    The stdin bytes are written on a thread (user-commands), and a
    program that exits without reading gets its pipe closed quietly:
    Rust's `Command` resets `SIGPIPE` in the child and codeless's own
    writer sees `EPIPE`, which is ignored.
  * Tests with a selection need a client: `codeless_tui::Client::new_virtual`
    with an `EventLoop`, as `crates/codeless-tui/tests/*.rs` do, or
    `serve --headless` and `codeless ctl sel.set`, as
    `crates/codeless/tests/serve.rs` starts one.
* **What the story got wrong or left open.**
  * Unset versus empty was not said; the refinement now leaves a
    missing fact unset (question 8).
  * `CODELESS_LANG` "matches what `doc.info` reports" named a field
    `doc.info` does not have; corrected above and in the criterion.
  * Where the socket path and session name come from was not said;
    the `Session::set_socket` slot is new.
  * The selection lives in the client; the story assumed the session
    had it. Dispatching `sel.get` keeps the core free of view state.
  * `stdin = "document"` "unmodified" is now "as `doc.text` gives it".
  * `foreground` and `stdin`: foreground-mode's question 7 decides
    whether a foreground child without a stdin wish gets the terminal;
    this story's three values apply to it as to the others.
* **Files touched:** `crates/codeless-core/src/commands/user_context.rs`
  (the environment and the stdin), `session.rs` (`set_socket`),
  `commands/session.rs` (`session.info`'s name),
  `crates/codeless-ext/src/context.rs` (new: the pure assembly of the
  variable set from the facts, with the unset rule, tested with
  property tests), `crates/codeless/src/viewer.rs` and `serve.rs`
  (calling `set_socket`), tests under `crates/codeless-core/tests/`,
  `crates/codeless-tui/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (the variables and the unset rule, in the
  "User commands" section).
* **Split roles:** none.
* **Points:** 3 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [x] A fixture command with `stdin = "none"` that prints its
      environment shows all seven `CODELESS_*` variables set to the
      values of a session with a socket, at a known file, line and
      column, in a `.rs` file under a project root: `CODELESS_SOCKET`
      and `CODELESS_SESSION` are the socket's path and name,
      `CODELESS_FILE` the document's absolute path, `CODELESS_LINE`
      and `CODELESS_COL` 1-based, `CODELESS_LANG` `rust`,
      `CODELESS_ROOT` the project root.
- [x] In a session without a socket (`codeless run`), and with a
      directory or `results` document current, `CODELESS_SOCKET`,
      `CODELESS_SESSION` and `CODELESS_FILE` are unset (absent from the
      environment the fixture prints), not empty; `CODELESS_ROOT` is
      still set.
- [x] A fixture command with `stdin = "selection"` receives exactly the
      `text` `sel.get` reports for a multi-line selection made with
      `sel.set` on a virtual client; without a selection, and in a
      session with no client, it receives empty input and the command
      is not an error.
- [x] A fixture command with `stdin = "document"` receives the whole
      open document's text as `doc.text` reports it, for a file over
      64 KiB (larger than a pipe buffer), so the writer thread is
      exercised.
- [x] A fixture command with `stdin = "none"` reads EOF immediately on
      its stdin (codeless does not leak its own terminal stdin to the
      child).
- [x] `CODELESS_LANG` for an open `.rs` file is `rust`, the document
      model's `language`, and for a markdown or plain-text file it is
      unset.

## Execution notes

* **Crates:** codeless-ext, codeless-core, codeless (viewer, serve).
* **Commands:** none new.
* **Depends on:** user-commands.
* **Model:** sonnet.

## As built (2026-10-29)

* **Where it lives.** The pure assembly is `codeless_ext::context`
  (`VARIABLES`, `Facts`, `Socket`, `environment`; a missing or empty
  fact leaves its variable unset), tested with a property test. The
  handler is `commands/user_context.rs::prepare(ctx, stdin)`; the
  socket slot is `commands/session.rs::SocketSlot`, set by
  `Session::set_socket(path, name)` from `serve::run` and
  `viewer::bind` (which now takes `&mut EventLoop`); `session.info`
  reports that name, else the process id.
* **A file on disk** is a `markdown`, `source`, `text` or `table`
  document whose path is not `-`.
* **`CODELESS_ROOT`** comes from `sym.rs`'s rule (`default_root`): for
  a directory, `results`, `help` or stdin document it is the working
  directory's project root, and always set.
* **Stdin.** `selection` and `document` dispatch `sel.get` and
  `doc.text`; any error (1002, 1006, no document) gives empty input,
  not an error. `none`, or no `stdin` declared, closes it; the two
  `none` tests passed before this story (stdin was already closed) and
  stand as characterisation tests inside the third red commit.
* **Left for a cleanup story:** `spawn::start` (the URL and clipboard
  programs) still exports no `CODELESS_SOCKET` or `CODELESS_SESSION`,
  though `command-api.md`'s Discovery row says every program gets them.
* **Verified by the orchestrator:** red 3 of 3, fmt, clippy, deny; the
  full suite green but the four file-watch targets (`reload`,
  `reload_watch`, `reload_watch_set`, the `codeless-fs` watch tests),
  which failed for inotify watches held by another project's codegraph
  server (453 000 of 524 288), as on 2026-10-28.
