# Command signatures

Status: proposed 2026-09-27 (Claude, planning session). A **contract**,
and part of [`command-api.md`](command-api.md): that document gives the
protocol and the command names; this one gives each command's
parameters.

It exists because the stories were written in parallel, and their
authors had to guess parameter names and guessed differently. Where a
story and this document disagree, this document wins and the story is
corrected.

Once code exists, `rpc.discover` is authoritative and this file is
generated from it.

## Conventions

| Matter | Rule | Example |
|---|---|---|
| What a thing is called | `name` | `pane.toggle name=toc`, `config.set name=view.wrap value=true` |
| Which file | `path` | `doc.open path=README.md` |
| Stepping to the next or previous thing | `direction=next\|prev` | `view.goto target=heading direction=next` |
| Direction of a search | `direction=forward\|backward` | `prompt.open kind=search direction=backward` |
| Repetition | `count`, a signed integer, default 1 | `nav.back count=2` |
| On or off | `enabled=true\|false`; omitted means toggle, where the command says so | `term.mouse enabled=false` |
| A position | `line` and `col` (1-based), or `offset` (bytes) | `nav.goto path=a.md line=40` |
| The document acted on | The session's current document. Commands of layer 1 take `path` instead, since they have no session. | |
| The position acted on | The session's cursor (the current location), which the client reports with `nav.update`. | `dir.enter`, `nav.breadcrumbs` |

**Counts from the keyboard.** A count typed before a key (`5 j`) is
passed to the bound command as `count`. If the binding already gives a
`count`, the two are multiplied: with `k` bound to
`view.scroll unit=line count=-1`, typing `5 k` scrolls up five lines.
A command whose parameters have no `count` gets none: `5 q` quits.
A digit that the context in effect binds as a single key, directly or
through a `<char>` row, is that key and starts no count: digits typed
in the prompt, in a hint label or to answer a question are digits
(keys 1, digits-in-text-contexts).

Two targets of `view.goto` take a position, not a repetition:
`target=percent` and `target=line` read `value`. For these, a typed
count replaces `value`. `target=line` with no `value` means the last
line.

Eight targets of `view.goto` move the column cursor (P45, P48) and need it
on (`view.column`); with it off they are error 1002 `view.no_column`.
`char`, `word` (the start of the next or previous word), `word_end`
and `row` (the row drawn below or above, keeping the column; every
blank row is one, a frame row or a rule is not, P53) take
`direction=next|prev` and `count`; `line_start` and `line_end` take
neither and go to the ends of the row the cursor is drawn on; `find`
and `till` take `value`, one character, and `direction`, and move
onto it or next to it on the cursor's row (at the last one they do
nothing). A motion scrolls the view only when the cursor would leave
it (P48). They move over what the view shows, a
character at a time, never onto markup that is not drawn, and with a
selection started they move its free end.

| Binding | Bare key | With a count |
|---|---|---|
| `%` = `view.goto target=percent` | nothing to do (error 1002) | `50 %` goes to the middle |
| `G` = `view.goto target=line` | the last line | `120 G` goes to line 120 |
| `g g` = `view.goto target=line value=1` | the first line | `120 g g` goes to line 120 |

**Key notation** in bindings and in `keys.feed` is lower case, with
modifiers spelled out and a space between the keys of a sequence:
`j`, `G`, `g g`, `space`, `enter`, `esc`, `tab`, `f1`, `ctrl-o`,
`alt-left`, `ctrl-w w`. Not `Esc`, `C-o`, `gg` or `F1`.

## Moving between things

One command moves between things of a kind, whatever the kind:

```
view.goto target=<kind> direction=next|prev [count=N]
```

| `target` | Moves to | Added by |
|---|---|---|
| `top`, `bottom` | The ends of the document | tui 1 |
| `line` | The line given by `value` | tui 1 |
| `percent` | The position given by `value`, 0 to 100 | tui 1 |
| `block` | The next or previous block (paragraph motion) | tui 1 |
| `heading` | The next or previous heading; in a `source` document, the next or previous entry of its outline (a symbol is the heading of code, P50) | tui 1; code 2, contents-pane-for-code |
| `link` | The next or previous link in view; it becomes the focused link | tui 2 |
| `match` | The next or previous search match, down or up whatever the direction of the search (not built; `search.next` and `search.prev` go by that direction) | tui 4 |
| `result` | The next or previous result of the last project search | tui 7 |
| `hunk` | The next or previous hunk of a diff | git 2 |

`nav.jump` is not this. It moves to an entry of the history by index.

## Layer 1: primitives

No session. Each takes `path`.

| Command | Parameters | Result | Owner |
|---|---|---|---|
| `rpc.ping` | — | `{}` | core 1, run-cli |
| `rpc.discover` | — | `methods[]`, `api_version` | core 1, discover |
| `doc.parse` | `path` | `document`; with `parse_failed: true` and of the kind `text` when the markdown parser failed on it | core 1, run-cli; kinds added by markdown 1 and code 1 |
| `doc.blocks` | `path` | `blocks[]` | markdown 1, parse-command |
| `doc.text` | `path`, `range?` (whole file when absent) | `text`, sanitised. A `path` that is open (a file, or the id of a `results` document) gives the open document's text, as loaded or last reloaded; otherwise the file is read from disk | core 1, run-cli; release 2, doc-text-results-id |
| `doc.outline` | `path?` | `headings[]`: `level`, `slug`, `text`, `location`, and for a `source` document `kind`; `complete` (false while a `source` document's symbols are still being extracted, P50). A `path` that is open (a file, or the id of a generated document such as a `diff` or `results` one) gives the open document's headings, as loaded or last reloaded, as `doc.text` does; a path that is not open is parsed from disk. A JSON document's headings are its keys, and an XML document's its elements, down to the option `format.outline_depth`: `level` the depth, `text` the key or the element's name, `kind` `section`; whether a view shows it formatted makes no difference; an array's elements are named `[0]`, `[1]`, …; at most 2 000 headings, then one `… N more`; a large document answers `complete: false` at once and its full outline comes in `sym.upgraded`; they are not symbols, and `sym.*` does not list them | markdown 1, outline; code 2, source-outline; code 6, format-outline |
| `doc.draw` | `path?`, `block` (a block id of `doc.blocks`), `as=text\|svg?` (default what the block can be: `text` for a diagram, `svg` for a formula; the other of the two gives the reason `unsupported`), `width?` (in cells; default 80), `glyphs=unicode\|ascii` (default `unicode`) | a job, for any size of diagram: `job`. The job's result is `{block, width, rows}`: `rows[]` a list of `{text, role}`, `role` one of `node`, `edge`, `label`, `group` and `blank`, `width` what the widest row takes; or `{block, reason, needs?}` when it is not drawn: `unsupported` (a kind of diagram that is not drawn), `invalid`, `too_large`, or `too_narrow` with a width in `needs` that is enough. For a `math` block the result is `{block, svg, width, height, depth}`: `svg` an SVG of outlines in `currentColor`, but for the colours the formula itself names, with no text, script or reference to anything outside it, `width`, `height` and `depth` its size in em, `depth` the part of `height` below the baseline; or `{block, reason}`: `invalid` (wrong TeX, a command that is unknown or not drawn, a definition that is more than an abbreviation, a character the font lacks, or nothing to draw), `too_large`, or `unsupported` (also in a build without the feature `pictures`). The parameters `width` and `glyphs` do nothing to an SVG. Error 1002 (doc.not_a_diagram) for a block that is neither a code block in the language `mermaid` nor a `math` block, 1001 (doc.block_not_found) for a block id the document does not have | markdown 6, mermaid-diagrams, formula-svg |
| `doc.links` | `path?`, `check=false`, `range?` (the links that share a character with it or begin where it begins, so that an empty range gives the link at that place; all when absent) | `links[]`: `id`, `kind`, `target`, `broken?`, `unchecked?` (true instead of `broken` for a target on another server than the document's, which is not looked at); `target` is as written in the document; in a `results` document it is a path with `%` as `%25` and `#` as `%23`, mostly followed by `:LINE:COL`: give it to `fs.resolve` rather than cut it; in a directory document it is the entry's absolute path as it is; `complete` (false while the document's `doc.implicit_links` job runs or has not been collected; implicit links come when it ends, P57; asked after a reload while the job still looks at the text before, it is followed by one for the new text, and the `revision` in the result that `doc.finished` has of a job says which it was); `path=` of an open `results` document (its id, as `results:search.tree`) answers from the session | markdown 1, links; nav 4; tui 7, results-view |
| `text.search` | `path`, `pattern`, `mode=plain\|regex`, `case=smart\|sensitive\|insensitive`, `word=false` | `ranges[]` | search 1, matcher |
| `text.fuzzy` | `pattern`, `candidates[]` | `matches[] {index, score, positions}`, best first, ties in input order; smart case; an empty pattern gives every candidate with score 0 | search 3, fuzzy-matcher |
| `fs.list` | `path`, `hidden=false`, `ignore=false`, `sort?` | `entries[]` | nav 3, listing |
| `fs.stat` | `path` | one entry | nav 3, listing |
| `fs.classify` | `path` | `text`, `document_kind` | nav 3, classify |
| `fs.resolve` | `target`, `from` | `path`, `exists`, `anchor`, `pos`, `outside_root` | nav 2, resolve |
| `fs.root` | `path?` (default the current document's file, else the working directory) | `root`: the project root of `path`, absolute and canonical where it exists, as `search.tree`, `sym.index` and links find it (the nearest ancestor with `.git`, else `PATHLAMP_ROOT`, else the working directory) | release 2, project-prompt-presets |

`doc.outline`, `doc.links`, `doc.text` and `doc.blocks` are also
usable in a session without `path`, on the current document (core 2,
session-state).

For a command that only reads a `path` (`doc.parse`, `doc.blocks`,
`doc.links`, `doc.outline`, `doc.text`, `text.search`, `mark.set`,
`sym.outline`, and `sym.definition`, `sym.references`, `sym.callers` and
`sym.callees` at a position), `-` in a session with a change poster (the
viewer, `serve`) is the open document, and 1001 `doc.not_open` when it is
not open. In a session without one (`pathlamp run`), `-` is standard
input read to its end, once (release 2, stdin-read-on-loop).
When standard input is a terminal, opening `-` in a session with a change
poster is 1003 `doc.unreadable` ("standard input is a terminal") and reads
nothing, so the viewer's keys stay its own (release 2, stdin-is-the-terminal).
In `pathlamp run --batch`, where standard input holds the requests, a command
that would read `-` is 1003 `doc.unreadable` too, saying that standard input
holds the requests (release 2, run-batch-reads-dash).

A `path` of `-` is standard input to every command that takes it, whatever
the working directory holds; a file or directory of that name is `./-`.
`bookmark.set` refuses it with 1003 `doc.not_a_file`. A link's target is not
such a path (release 2, file-named-dash).

A bookmarks file that is there and cannot be read is 1003 `fs.unreadable` for
every `bookmark.*` command, `data.path` the file, and it is not written over.
One that cannot be parsed counts as empty, and is copied beside itself before
the first write. A write that fails otherwise is told of and is no error: the
session keeps its list (release 5, damaged-state-is-kept).

The bookmarks, visited files and search history of a project are read from the
state directory at every command that lists or changes them, and a write adds
only the session's own change: what another session set, deleted, visited or
searched is there at the next command. Of one bookmark name set in two sessions
the last stands (release 5, sessions-keep-each-others-state).
`/dev/stdin`, `/dev/fd/0` and `/proc/self/fd/0` are `-` too.
A path that somebody typed and that leads to a pipe (a named one, or
`/dev/fd/N`, as a shell gives it for `<(command)`) is read as `-` is: in a
session with a change poster it is streamed by a reader thread that opens it
once, `doc.info` has `complete`, and `doc.reload` takes what has arrived; it is
no file. Its path is the one typed, made absolute. A session without one reads
it to its end, once (release 5, process-substitution-opens).
The one exception is a hit in standard input, a link `-:LINE[:COL]` of a
`results` document: `nav.follow` goes to that line of `-` (release 2,
follow-hit-in-stdin).

## Layer 2: session

| Command | Parameters | Result | Owner |
|---|---|---|---|
| `session.info` | — | name, documents (as `doc.list` gives them, a large file that is still being parsed with `complete` false and `job`), current document, `root`: the project root of the current document, else of the working directory (as `fs.root`) | core 2, session-state; ext 3, session-names |
| `session.list` | — | running sessions, each `name`, `socket`, and `root?` and `current?` (the current document's path, or null) asked of that session with `session.info`, all at once, waiting at most half a second for each; a session that does not answer in time gives `name` and `socket` only; answered by the client from the runtime directory, without a socket 1004 | core 2, ctl-client; ext 3, session-names |
| `session.close` | — | — | core 2, serve-headless |
| `session.rename` | `name` | `name`, `socket`: the session's socket file renamed, connected clients staying connected; programs started afterwards get the new `PATHLAMP_SESSION` and `PATHLAMP_SOCKET`; its own name changes nothing; 1001 `session.invalid_name` for a name that is not a plain file name or is too long for a socket path, 1003 `session.name_taken` for the name of another running session or of a file that is not a socket, 1004 `session.no_socket` in a session without a socket, 1000 `session.rename_failed` when the file system refuses the rename | ext 3, session-names |
| `session.register` | `name`, `schema?` | — | ext 5, client-commands |
| `session.unregister` | `name` | — | ext 5, client-commands |
| `doc.open` | `path` (`-` for standard input) | the document's info; a file of more than 256 KiB that is not plain text opens at once as a `text` document in a session with a change poster, with `complete` false and `job`, and is exchanged by a `doc.reload` of its own, one revision higher, when the job `doc.read` has parsed it (also by `nav.goto`; release 5, large-file-parsed-beside-the-loop, P128). On a socket the connection thread waits for that job, as for `job.wait`, and answers `doc.open` with the info of the parsed document and `nav.goto` with its location, so a script never gets the text's; not in an array of requests, which one turn of the loop answers (release 5, large-file-answers-a-script); a file that is open and only read again (`doc.reload`) is not waited for. The hook on `doc.opened` of a file that a job parses starts when that job has ended, however it ends, and not if the document was closed before. The `doc.reloaded` by which the parsed document takes the place of the text runs no hook; the event is published as before. A reload that several asked for is caused by a hook only if each of them was (release 5, programs-wait-for-a-large-file); a directory opens as a `directory` document (tui 8). In a session with a change poster `-` is streamed: only a reader thread reads it, and opening it again after `doc.close` shows everything that has arrived (release 2, stdin-read-on-loop) | core 2, session-state; tui 8, open-directory |
| `doc.close` | `path?` | — | core 2, session-state |
| `doc.list` | — | open documents | core 2, session-state |
| `doc.info` | `path?` | `path`, `kind`, `revision`, block count; `parse_failed?`: true for a markdown file on which the parser failed, whose `kind` is then `text` (a fault of ours, never of the file: every text is markdown), and for a large file whose job `doc.read` failed, absent for any other; for standard input (`-`) also `complete`, false until the stream has ended; for a file that is still being parsed, or parsed again since it changed (`doc.reload`; its document is whole meanwhile), `complete` false and `job`, both absent once it is, or when the job ended without a document; `unwatched?`: why the file is not watched for changes, so it is shown without live reload (`inotify watch limit reached`, or the system's own text), absent when it is watched, for what is no file, and in a session with no change poster; retried after every command, and gone once watching succeeds. The viewer says `not watched: <reason>` in the status line, once per file and reason | core 2, session-state; release 1, pager-mode |
| `doc.reload` | `path?` (an open document; default the current one) | the document's info with the new `revision`, one higher, also for an unchanged file, and `stage` (`exact`, `text`, `heading` or `line`: how the current location was found again in the new text, when it is in the document; absent otherwise); and `line`: the first line of the new text that differs from the revision before (the shorter text's end when one is a prefix of the other), absent when no line differs and for standard input; publishes `doc.reloaded` (`path`, `revision`, `stage?`, `line?`). In a session with a change poster a text of more than 256 KiB that is not plain is parsed by the job `doc.read`: the open document stays until then, and the answer is its info with `complete` false and `job`, whose result is the answer above. A reload that comes while a job reads the file answers with that job, and the file is read once more when it has ended: the job's result then has the next `job`, or `unread`, the error object, when the file cannot be read then (the job itself is `done`). `job.cancel` drops that too. A job that fails or is cancelled leaves the document. On a socket the connection waits for the job, and for the next one if there is one, but for none after it, and answers with the document that came last, without `complete` and `job`; `unread` of the first job, and a job that ends without a document, are answered as the error (1005 `job.cancelled` after a cancel or a close); not in an array of requests (release 5, large-file-read-again). 1001 `doc.no_current` with no path and no document, 1001 `doc.not_open` for a path not open, 1001 `doc.not_found` / 1003 `doc.unreadable` when the file cannot be read again (the document stays as it was), 1003 `doc.not_a_file` for a directory, results or help document, and for `-` when no stream is open. With a stream open (`doc.open path=-` in a session with a change poster), `doc.reload path=-` takes what has arrived on standard input, up to its last complete character (all of it after the end), parses it as the kind found on the first text, and gives the next revision; with nothing new it returns the info and publishes nothing. The session posts it by itself as text arrives, debounced 100 ms. A session with a change poster (the viewer, `serve`) reloads its open files by itself when they change on disk, debounced 100 ms, through the same command. The highlighted matches of an accepted search stay when the text is more of standard input or of a pipe, and when a large file's parsed document takes the place of its text; after a changed file they are gone | markdown 5, reload |
| `dir.open` | `path` | the directory document | nav 3, directory-document |
| `help.open` | `context?` (default `document`: the key context whose keys come first), `columns?` (1 to 4, default 1: groups side by side in the key sheet) | the `help` document's info; it becomes the current document (a jump) | tui 9, help-readable (P43) |
| `dir.sort` | `by=name\|size\|mtime\|kind`, `reverse=false` | — | nav 3, directory-document |
| `dir.toggle_hidden` | `enabled?` | — | nav 3, directory-document |
| `dir.enter` | — (the entry under the cursor; a file entry opens the file) | the location | nav 3, cursor-memory; files: nav 3, up-and-enter |
| `dir.up` | — (from a file: its directory, cursor on the file) | the location | nav 3, cursor-memory; files: nav 3, up-and-enter |
| `dir.expand`, `dir.collapse` | `path?` (default: the entry under the cursor) | — | nav 3, tree |
| `dir.filter` | `text`, `mode=substring\|fuzzy` | — | nav 3, filter-and-find; `fuzzy` by search 3 |
| `dir.find` | `text`, `direction=next\|prev` | — | nav 3, filter-and-find |
| `dir.sibling` | `direction=next\|prev` | the location | nav 5, sibling-step |
| `dir.preview` | — | a job | nav 5, preview |
| `nav.goto` | `path`, `line?`, `col?`, `offset?` | the location; `-` is opened as `doc.open` opens it; the path of an open document that is no file (results, help, git) is that document (release 2, goto-open-generated) | nav 1, history |
| `nav.follow` | `link` | `kind`, and `location`, `url`, or for an image `path`, `width`, `height` | nav 2, follow |
| `nav.update` | `line?`, `col?`, `offset?`, `top_line?`, `hscroll?`, `top_row?`, `cursor_row?` | — | nav 1, history (the client reports its cursor and view; no history entry); release 2, back-keeps-cursor-entry (`top_row`: the rows of `top_line` above the screen, 0 when left out; `cursor_row`: the cursor's row on the screen; without `top_line` both are ignored) |
| `nav.back`, `nav.forward` | `count=1` | the location | nav 1, history |
| `nav.history` | — | `entries[]`, `index` | nav 1, history-list |
| `nav.jump` | `index` | the location | nav 1, history-list |
| `nav.breadcrumbs` | — | `segments[]`, `heading_trail[]` | nav 3, breadcrumbs |
| `nav.visited` | — | `entries[]` | nav 5, visited |
| `mark.set` | `name`, `path?`, `line?`, `col?` | — | nav 1, marks |
| `mark.get`, `mark.jump` | `name` | the location; `mark.jump` to a mark in `-` opens it as `doc.open` does | nav 1, marks |
| `mark.delete` | `name` | — | nav 1, marks |
| `mark.list` | — | marks | nav 1, marks |
| `bookmark.set` | `name`, `path?` | — | nav 5, bookmarks |
| `bookmark.delete` | `name` | — | nav 5, bookmarks |
| `bookmark.jump` | `name` | the location | nav 5, bookmarks |
| `bookmark.list` | — | bookmarks | nav 5, bookmarks |
| `search.start` | `pattern`, `mode`, `case`, `word`, `direction=forward\|backward` | first match | search 1, search-session |
| `search.update` | `pattern` | `pattern_valid` | search 1, search-session |
| `search.accept`, `search.abort` | — | the location | search 1, search-session |
| `search.next`, `search.prev` | `count=1` | the location, `wrapped` | search 1, next-and-previous |
| `search.matches` | `range?`, `ranges?` (several, in order and apart; needs `index=false`, and not beside `range`), `index=true\|false` (default true) | `matches[]`; with `index=false` each has its `range` only, and only the matches in `range` or `ranges` are looked for, one in two of them given once | search 1, matches |
| `search.clear` | — | —. The client draws again the blocks that the search had it show as their source: a client that draws blocks (`view.draw`), as text or as pictures, shows one (a block, or a formula in a text) as its source from when the location is on a match in it, by any `search.*` command, until `search.clear` or until another document is shown, also when the search goes on elsewhere or a new one begins; while a search is in progress, a block that only an earlier pattern of it led into is drawn again. `search.abort` gives back the drawings as they were when the search began, but for a `search.clear` since, which stands; a search that begins over one in progress begins with what is open then | search 1, matches; markdown 6, mermaid-source |
| `search.filter_lines` | `path?`, `pattern`, `mode`, `case`, `word` | a `results` document, each line with a link to that line of the source; of a `results` document, each line keeps the link it had, and a line without one has none (release 5, filtered-hits-open-their-files) | search 1, filter-lines |
| `search.tree` | `pattern`, `mode`, `case`, `word`, `scope=subtree\|types\|text\|visited`, `path?`, `types?`, `ignore=true` | a job; then a `results` document. Each file is matched line by line (a pattern that can match a newline reads it whole); a file larger than the option `search.max_file_size` (default 8 MiB, `0` for no limit) is not searched, and the job's result counts it in `skipped_large`, which the results document's notice line names (P86). With the default `path` and `ignore`, when the current document lies in a directory the ignore rules leave out, the outermost such directory below the project root is searched too, with the ignore rules off inside it only; the job's result names it in `also` (a path relative to the project root) and the notice line says so | search 2, tree-search; release 2, tree-search-file-size, search-reading-place |
| `search.history` | — | queries, newest first | search 2, search-history |
| `search.recall` | `index` (of the list that `search.history` last gave this session; without one, or once the session has searched itself since, of the list as it is) | a job | search 2, search-history |
| `search.files` | `pattern`, `path?`, `refresh=false`, `limit=100` | `matches[] {path, score, positions}`, `root`, `files`, `complete`, `capped` (at 100 000 paths); while the walk or the scoring runs, also `job` and `state` (the answer is the job handle until it is done); error 1001 `search.root_not_found`, 1003 `search.not_a_directory` | search 3, file-finder (P67) |
| `search.headings` | `pattern` | `headings[]`, each as `doc.outline` gives it plus `score`, `positions`; `complete` as `doc.outline` gives it (a `source` document's definitions are its headings, P50); no outline or no document: `{headings: [], complete: true}` | search 3, heading-finder (P67) |
| `clip.copy` | `text`, `truncate=false` | `bytes` sent, and `truncated`; 1003 `clip.too_large` above 74 994 bytes of text without `truncate`, with every mechanism. With the mechanism `osc52+native` (P51) the one text goes both ways, the copy succeeds when either leg does, and `failed?` (`mechanism`, `kind`, `message`) names the leg that did not go while the other did; both failing is the OSC 52 leg's error (1006 `term.no_terminal` with no terminal entered) with the native leg's as `data.native`; 1004 `clip.osc52_unsupported` when the terminal is known to lack OSC 52 (the console class, `dumb`, and VTE, told by `VTE_VERSION` or by its reply: `caps.osc52` false with source `env` or `query`), which in `osc52+native` is the OSC 52 leg's `failed` entry instead | term 3, osc52; term 3, clipboard-in-a-multiplexer; term 5, tier-c |
| `clip.policy` | `policy?` (sets the option `clipboard` for the session: `auto`, `osc52`, `native`, `osc52+native`, `command:<cmd>`, `off`) | `policy` and the `mechanism` in effect (`osc52`, `native`, `osc52+native`, `command`, `off`); `auto` is `osc52+native` inside a multiplexer (`ZELLIJ`, `TMUX`, `STY`) with a display or on macOS and Windows, `osc52` inside one with no display on a Unix, and outside one `osc52` in a remote session and `native` otherwise (P51) | term 3, clipboard-policy; term 3, clipboard-in-a-multiplexer |
| `config.get` | `name` | the value; an unknown name is 1001 `config.unknown_option`, whose `data.did_you_mean` names the closest known option when one is close | core 3, options-registry; release 2, option-did-you-mean |
| `config.set` | `name`, `value` | —; an unknown name is 1001 `config.unknown_option`, whose `data.did_you_mean` names the closest known option when one is close | core 3, options-registry; release 2, option-did-you-mean |
| `config.toggle` | `name` | the new value; error 1001 if the option is unknown, -32602 if it is not boolean | core 3, options-registry |
| `config.list` | — | options | core 3, options-registry |
| `config.reload` | — | failures per file | core 3, profiles |
| `config.sources` | — | origin of each value | core 3, profiles |
| `keys.effective` | `context?` (default `document`), `format?` (`json` default, `markdown`) | `bindings[]`: `keys`, `command`, `origin`, `context` (where a fall-through binding comes from), and `label` and `group` when `profiles/labels.toml` has the command string (P43); with `format=markdown`, `markdown` instead | keys 1, layers; tui 9, key-labels |
| `keys.bind` | `context`, `keys`, `command` | — | keys 1, layers |
| `keys.unbind` | `context`, `keys` | — | keys 1, layers |
| `keys.profile` | `name` (`vi`, `emacs` or `less`; it sets the option `keys.profile`, which the keymap follows, so `config.set` and `config.reload` swap the profile too; -32602 `keys.unknown_profile`) | `{}` | keys 1, layers; keys 3, key-profile-option (P52) |
| `keys.lint` | `profiles?` | problems | keys 2, keymap-lint |
| `events.subscribe` | `patterns` (on a socket connection only; elsewhere 1004) | — | core 2, events-over-socket |
| `events.unsubscribe` | `patterns?` | — | core 2, events-over-socket |
| `job.status`, `job.cancel` | `job` | state | core 2, jobs |
| `job.wait` | `job`, `timeout_ms?` | the job's result; on a socket the connection thread waits, in `pathlamp run` the process does | core 2, jobs |
| `job.list` | — | jobs | core 2, jobs |
| `user.<name>` | as declared; a declaration named `open_editor` or `open_with` replaces the shipped command of that name | as declared | ext 1, user-commands |
| `user.open_editor` | — | a job handle; the editor has exited when the command returns: the handle says `running`, as every handle does, but the job's result is settled, a `foreground` user command's (`exit`, empty `stdout` and `stderr`), and `job.wait` returns it at once. The program is `$VISUAL`, else `$EDITOR`, else the option `editor.command`, else the platform's default found on `PATH`: `editor` (Debian's alternative), else `vi`; `notepad` on Windows (P84). It is opened on the current document at the current line and column in that editor's form (`<config>/editors.toml` over the shipped table). When the file's size or modification time changed while the program ran, `doc.reload path=` runs before the command returns, so `doc.reloaded` comes before `user.finished`. 1004 `editor.none` when none of these is set or found, its message naming what was tried; 1001 `doc.no_current`; 1003 `doc.not_a_file`; 1004 `user.program_missing` as for any user command | ext 2, open-in-editor; return-and-reload; release 2, editor-fallback |
| `user.changes` | `state?` (`start` or `stop`) | with `state=start`: starts the change feed on the project root of the current document, else of the working directory, and returns once the root is watched; with `state=stop`: stops it, keeping the entries. Every call returns `watching`, `scanning` (true until the tree has been walked once), `unwatched?` (the reason, when the watcher says part of the tree is not watched) and `entries[]` (`path`, `kind` `created`, `modified` or `removed`, `line?`), most recent first, at most the option `changes.limit` (default 200; the oldest drop off). Without `state` it also opens `results:user.changes` as the current document, one line per entry linking to that line of the file, refreshed in place without a history entry. While watching, each change is published as `user.changed` (`path`, `kind`, `line?`: 1 for a file not open; for an open document the line its reload found, published after that `doc.reloaded`; none for `removed`); writes to one path in one debounce window are one change; files the project's ignore rules match make none. A shipped `user.*` command: a `[commands.changes]` declaration replaces it. 1004 `changes.unwatchable` when the root cannot be watched | ext 4, change-feed |
| `user.follow` | `state?` (`start`, `stop`, `pause` or `resume`) | `following`, `paused`. `start` starts the change feed (as `user.changes state=start`) if it is not running and follows it: after each drain of the feed, the location moves (`nav.goto`, an ordinary history entry) to the last published change that is not `removed`, at its `line`; a change that cannot be opened is skipped. `pause` and `resume` stop and restart moving; any key given to the session (`keys.feed`, the viewer's keys; not a key timeout) pauses, and so does a mouse gesture that did something. `stop` ends following and leaves the feed running. Without `state` it only reports. A shipped `user.*` command: a `[commands.follow]` declaration replaces it. 1002 `follow.not_following` for `pause` or `resume` when not following; 1004 `changes.unwatchable` from `start` | ext 4, follow-mode |
| `user.open_with` | `path?` (default the current document's file; resolved as `nav.goto` resolves one) | a job handle (`async` unless the rule says otherwise; the job's result a user command's; the output of the opener, and of an `async` rule with `stdout = "ignore"`, goes nowhere, so that the program can go on when pathlamp has ended: `stdout` and `stderr` are then empty). The program is the `[open_with.<ext>]` rule for the file's extension (lower case, without the dot), else the platform's opener (`xdg-open`, `open`), with the path as the last argument; on Windows the shell's `open` (`ShellExecuteW`), whose failure is `exit` 1 with the reason in `stderr`. On Windows, a file of a type that Windows runs as a program (in `PATHEXT`, or a program, script or shortcut type; case-insensitive), that may contact a server or that it mounts as a disk is not opened without an `[open_with.<ext>]` rule for its extension (P85). The path as given and the path it leads to (a link, a short name) are both judged, and each part of a name between `:`; the rule is chosen by the path as given, and the program gets that path. Where the path it leads to cannot be found, the file is not opened without a rule (1003 `fs.unreadable`). 1001 `fs.not_found`, 1003 `fs.unreadable`; without a path 1001 `doc.no_current` or 1003 `doc.not_a_file`; 1003 `open_with.executable` (a file of such a type, with no rule for its extension) | ext 2, open-with; release 2, windows-open-executables |
| `user.send_zellij` | `text`, `pane?` | a job handle; the job's result is a user command's (`exit`, `stdout`, `stderr`, `truncated`), that of the first of the tool's calls that exited nonzero, else of the last. When every call succeeded its `status` says where the text went: `sent to PANE (COMMAND)`, the command where the pane check gave it. The text is made safe first: every control character but tab and line feed is replaced as `doc.text` replaces it, CR LF becomes a line feed, and the characters U+E0000 to U+E007F become U+FFFD. Before the paste, in the same job and within its ten seconds, it lists the panes (as `user.send_panes`): the pane must be there, a terminal pane that has not exited and not the viewer's own (1004 `send.pane_gone`), and for the paired pane its command must be the one recorded when it was paired (1004 `send.pane_changed`, both commands in `data`); a send with its own `pane` gets the first check only; a list call that exits nonzero ends the send with that call's result, as any failed call of a send does, and output that cannot be read is 1004 `send.panes_unreadable`; nothing is pasted then. It is sent as a bracketed paste to `pane` (`terminal_N`, `plugin_N` or `N`), else the pane `user.send_pane` set for zellij in this session, by `zellij action paste`; with `submit = true` in `[send.zellij]` an Enter follows as a call of its own. Ten seconds for the whole send. 1002 `send.empty`; 1003 `send.too_long` (over 65536 bytes; `data.bytes` and `data.limit`); 1004 `send.no_target`; 1004 `user.program_missing`; 1005 `user.timeout`. A declaration of the same name replaces it | ext 3, send-adapters, send-panes-zellij |
| `user.send_tmux` | `text`, `pane?` | a job handle; the job's result is a user command's (`exit`, `stdout`, `stderr`, `truncated`), that of the first of the tool's calls that exited nonzero, else of the last. `status` as `user.send_zellij`'s, with the pane's id. The text is made safe first: every control character but tab and line feed is replaced as `doc.text` replaces it, CR LF becomes a line feed, and the characters U+E0000 to U+E007F become U+FFFD. Before the paste, in the same job and within its ten seconds, it lists the panes and checks the pane as `user.send_zellij` does (1004 `send.pane_gone`, `send.pane_changed`, `send.panes_unreadable`; a list call that exits nonzero ends the send with that call's result); a `pane` that is not `%N` is first resolved to its id, and the paste goes to that id. It is sent as a bracketed paste to `pane` (what `tmux -t` takes), else the pane `user.send_pane` set for tmux in this session, by `tmux load-buffer` into a buffer of its own and `paste-buffer -p -d`, the buffer deleted also when the paste fails, or the send is cancelled or over its time; with `submit = true` in `[send.tmux]` an Enter follows as a call of its own. Ten seconds for the whole send. 1002 `send.empty`; 1003 `send.too_long` (over 65536 bytes; `data.bytes` and `data.limit`); 1004 `send.no_target`; 1004 `user.program_missing`; 1005 `user.timeout`. A declaration of the same name replaces it | ext 3, send-adapters, send-panes-tmux |
| `user.send_kitty` | `text`, `pane?` | a job handle; the job's result is a user command's, as `user.send_zellij`'s (`status`: `sent to PANE`), and the text is made safe as there. It is sent as a bracketed paste to the windows `pane` names, else the pane `user.send_pane` set for kitty in this session (a kitty `--match` expression, `id:N`; a pattern may match more than one), by `kitten @ [--to TO] send-text --match MATCH --bracketed-paste enable --stdin`, the text on its input; `--to` is `[send.kitty] to`, or left out when `KITTY_LISTEN_ON` is set; with `submit = true` a carriage return follows as a call of its own. Ten seconds for the whole send. 1002 `send.empty`; 1003 `send.too_long`; 1004 `send.no_target`; 1004 `send.kitty_no_socket` (neither `to` nor `KITTY_LISTEN_ON`: nothing is started); 1004 `user.program_missing`; 1005 `user.timeout`. A declaration of the same name replaces it | ext 3, send-adapters-kitty-wezterm |
| `user.send_wezterm` | `text`, `pane?` | a job handle; the job's result is a user command's, as `user.send_zellij`'s (`status`: `sent to PANE`), and the text is made safe as there. It is sent as a paste to `pane` (a number), else the pane `user.send_pane` set for wezterm in this session, by `wezterm cli send-text --pane-id N`, the text on its input; with `submit = true` a carriage return follows by `wezterm cli send-text --no-paste --pane-id N`. Ten seconds for the whole send. 1002 `send.empty`; 1003 `send.too_long`; 1004 `send.no_target`; 1004 `user.program_missing`; 1005 `user.timeout`. A declaration of the same name replaces it | ext 3, send-adapters-kitty-wezterm |
| `user.send` | `target?` (`zellij`, `tmux`, `kitty` or `wezterm`; default the last used this session, else the only tool with a pane set), `pane?` (for this send only; else the pane set for the target), `template?` (a `[send.templates.<name>]`; default the last used), `dry?` (default false) | renders the template with the selection (`sel.get`'s `taken` where present, else its `range` and `text`; `{line}` is the first line of that) and the current document's values (`{path}`, `{line}`, the language, the root; `{path}` empty for a document that is not a file; a line feed at the end of the selection is left out where the template goes on with one, so that a blank line in it stays one) and sends it through `user.send_<target>`, whose `Body` alone makes it safe. Returns the job handle, `target`, `template`, `lines`, `bytes` and `warnings` (unknown placeholders, rendered as they are); remembers `target` and `template` for the next call. With `dry=true`: the same fields and `text`, the body a send would deliver; starts nothing and remembers nothing. The schema enumerates the four targets and the template names (so completion offers them), the names refreshed on `config.reload`. A shipped `user.*` command: a `[commands.send]` declaration replaces it. 1001 `send.unknown_target`, `send.unknown_template` (`data` lists the names there are); 1002 `sel.none`, `sel.no_document`; 1004 `send.no_target` (no pane set for any tool, or for several and none used yet; `data.targets`); 1006 without a client; and the adapter's errors (for zellij and tmux, the pane check before the paste: 1004 `send.pane_gone`, `send.pane_changed`, `send.panes_unreadable`) | ext 3, send-ui |
| `user.send_pane` | `tool?` (`zellij`, `tmux`, `kitty` or `wezterm`), `pane?` | with `tool` and `pane`: sets the pane that tool's sends go to in this session, replacing an earlier one, kept in memory only (never in a file) until the viewer quits; returns `tool` and `pane`. With `tool` alone: that tool's pane, or none. With neither: `panes`, every tool with a pane set. For zellij and tmux, setting a pane is a job: it lists the viewer's own session's panes (for tmux a `pane` that is not `%N`, such as `work:1.2`, is first resolved to its id with `tmux display-message -p -t PANE '#{pane_id}'`, and the id is what is set) and pairs only a terminal pane that is there, has not exited and is not the viewer's own (`ZELLIJ_PANE_ID`, `TMUX_PANE`), recording its command; the job's result is `tool`, `pane`, `command`, `directory`; 1004 `send.pane_gone`, 1001 `send.own_pane`, 1004 `send.panes_unreadable`, nothing set then. The pane is checked as a send checks it: empty, starting with `-`, holding a control character, or a zellij id of another shape is 1001 `send.invalid_pane` and nothing is set. A send to a tool with no pane set, and no `pane` given, is 1004 `send.no_target`, never a guess (P92). Of several pairings of a tool under way (a pick in the list of panes too) the one started last of those that succeed holds; one that is refused, fails or is cancelled changes nothing. A shipped `user.*` command: a `[commands.send_pane]` declaration replaces it | ext 3, send-pane, send-panes-zellij, send-panes-tmux |
| `user.send_panes` | `tool?` (default the multiplexer the viewer runs in: `ZELLIJ` set, zellij; else `TMUX` set, tmux), `open?` (default true; false opens no document, and the job's result is `panes[]` alone) | a job handle. The job runs the tool's pane list (`zellij action list-panes --json --all`; for tmux `tmux list-panes -s -F FORMAT`, the fields separated and each record ended by a marker made new for each call, cut at the marker, never at line ends) and opens the `results` document `results:user.send_panes`: a first line on how to pair (`user.send_pane tool=TOOL pane=ID`, naming the tool listed), then one line per terminal pane of the viewer's own session that has not exited, the viewer's own pane (`ZELLIJ_PANE_ID`, `TMUX_PANE`), plugin and dead panes left out, with the id, the command, the directory (relative to the home directory under it) and the title; the lines link nowhere. Order: panes whose command's program is a known agent (`claude`, `codex`, `gemini`, `aider`, `opencode`) first, then those whose directory is under the viewer's root, then by id; the paired pane is marked. The job's result is the document's info and `panes[]` (`id`, `command`, `directory`, `title`, `tab`, `paired`). Every string from the list is untrusted: made safe as `doc.text` makes text, the title then cut to 60 characters and never matched on; a zellij row whose id is not `terminal_N` is dropped; for tmux a record with another number of fields, or an id that is not `%N`, makes the whole output unreadable; a missing field is empty. 1001 `send.no_pane_list` (a tool that cannot list: kitty, wezterm; or no tool and none detected, or both `ZELLIJ` and `TMUX` set; `data` names the tools that can list); 1004 `send.panes_unreadable` (output over 1 MiB, or not the JSON expected); 1004 `user.program_missing`; 1005 `user.timeout`. A shipped `user.*` command: a `[commands.send_panes]` declaration replaces it | ext 3, send-panes-zellij, send-panes-tmux |

A project search makes its `results` document the current document as
soon as the job starts, and pushes history, so that going back returns
to where the search was started. The document fills in as results
arrive.

## Layer 3: view

These act on the calling client. In a session with no client they
return error 1006. `view.*` act on the view of the session's current
document, wherever the client draws it (P29).

| Command | Parameters | Result | Owner |
|---|---|---|---|
| `view.scroll` | `unit=line\|half_page\|page`, `count=1` | top line. In a list (a `results` or `directory` document) `unit=line` steps whole entries and shows the entry gone to whole; one taller than the view is scrolled through first (P105) | tui 1, motions; release 2, list-cursor-by-entry |
| `view.goto` | `target`, `direction?`, `value?`, `count=1` | the position; for `target=result` (a jump to the next or previous match of the project search, through `nav.goto`) the location, error 1002 `view.no_result`; the matches are those of the project search's list, or of the list filtered from it that the reader was last in | tui 1, motions; tui 7, results-view |
| `view.follow` | — | the location; with no focused link, or in a directory or `results` document with one of which nothing is on the screen (P121), a directory document enters the entry under the cursor and a `results` document follows the first link on the cursor line (P72); error 1002 if no link is focused and there is none to fall back to | tui 2, link-focus; tui 7, results-enter |
| `view.send` | `template?` | the send job's handle (`job`, `target`), or nothing when it opened the list of panes. Sends the selection as `user.send` does, to the pane that is paired (with several and none used yet, that of the multiplexer the viewer runs in); with none paired it opens `prompt.open kind=panes` with the same `template`. When the send is refused because the pane is gone or changed (`send.pane_gone`, `send.pane_changed`) nothing was pasted, and that list opens with the reason on the status line, no row selected, and the text rendered at the call. A call less than a second after one that sent or opened the list, or after another dropped one, is dropped (a key held down): it returns nothing and leaves the message on the status line; so is one while its send is under way (not for a declared `user.send`, which may run for long). 1002 `sel.none`, `sel.no_document`; 1001 `send.no_pane_list` with none paired and no list to be had; else the errors of `user.send`. A declared `user.send` is run instead, and the answer has no `target` then. With nothing selected it is `sel.none` whatever else is wrong. `S` in every shipped profile (P119) | release 5, send-key |
| `view.cursor` | `line?`, `col?`, `index?` | the cursor line; `index` (a layout line, from 0, as in the result; not with `line` or `col`: -32602 `view.cursor_params`) makes that line current and scrolls nothing when it is on the screen; with the column cursor on also `col` and `offset`. `col` (from 1, in characters of the source line) places the column cursor and turns it on; a place that is not drawn is the nearest drawn one | tui 1, cursor-line; tui 11, column-cursor |
| `view.column` | `enabled?` | `{enabled}`, and `line`, `col`, `offset` when on. Omitted: toggles. Turned on, the column cursor stands on the first character drawn of the cursor line, or, where search marks are shown and one starts on that line, on the first of them; in the record view (`view.record`) on the first character of the record's first value: there it stands on values only, never on a label or the separator, and its motions move over the record's lines drawn and stop at their ends; in a record with no value character it cannot be turned on (error 1002, and `sel.start` likewise), and one that is on is turned off when such a record is shown; turned off, a selection is cleared as by `sel.clear` | tui 11, column-cursor; release 2, record-cursor, record-cursor-empty-row |
| `view.info` | — | size, top line, cursor, percent, panes; `document`: the rows and columns the document is shown in (tui 2); `hscroll`: the horizontal offset in cells (tui 6); `format?`: for a document of formatted data or of markdown, what `view.format` returns without `job`, absent for any other (code 6; markdown 6) | tui 1, document-view |
| `view.render` | — | the screen as text; where a picture is, the rows are blank | tui 1, document-view |
| `view.redraw` | — | — | term 1, resize-and-redraw |
| `view.resize` | `width`, `height` | — | core 2, serve-headless (the virtual client) |
| `view.hscroll` | `count` (columns, signed), or `offset` | horizontal offset. In a wrapping source, text or results document, as in less, an offset above 0 shows the lines chopped from that column, and back at 0 they wrap again. A match that is off the screen sideways is scrolled to by the `search.*` commands that go to it, also while the search is typed; one that is on the screen moves nothing, and `search.abort` gives the sideways scroll back. A jump from the results of a project search scrolls to its match in the same way; `nav.goto` does not | tui 6, horizontal-scroll; release 2, wrap-long-lines; release 5, search-shows-a-far-hit |
| `view.wrap` | `enabled?` | `{block?, kind, enabled, reason?}`: the table or code block under the cursor (`kind` `table` or `code`, its `block` id), or, with the cursor outside one, the whole document shown (`kind` `document`, no `block`), kept while the same revision is shown; `enabled` whether it wraps now. A source or text document wraps by the option `view.wrap` (default true, `-S` false) until this flips it. A results document starts wrapped whatever the option says; flipped, each entry is one row, scrolled sideways. A directory document starts cut (long names cut in the middle) whatever the option says; flipped, its names wrap in the directory pane too, the wrapped rows hanging under the name. When wrapping was asked for and a table still scrolls, because its columns' minimum widths do not fit, `reason` is `too_wide` and the message line says so and names the key of `view.record` | tui 6, wrap-toggle; release 2, wrap-long-lines; tui 12, dir-wrap; release 2, wrap-too-wide-says-why |
| `view.format` | `enabled?` | `{kind, enabled, formatted, reason?, job?}`: whether the document shown is laid out as formatted data, or a markdown document rendered. `kind` is `json`, `jsonl`, `xml` or `markdown`. Omitted `enabled` flips it. A markdown document starts rendered (`enabled` and `formatted` true); with `enabled` false the view shows the file's text as it is written, one source line to a line, as a source file is shown: line numbers by `view.line_numbers`, wrapping by `view.wrap`, links that can be selected and followed. It is the same document: its `doc.info`, outline, links, history and marks do not change, and `reason`, `job` and the `format.*` options are not for it. A view of data starts as the option `format.auto` says, as long as `view.format` has not been called for the document. The choice made with it is kept for the document, of markdown and of data alike, while the viewer runs: over a reload, when another is shown in between, and when it was closed (P122). A choice that cannot be shown (`reason`) holds too, and is shown when it can be. `formatted` is whether the view shows the rows now; when it was asked for and does not, `reason` says why and the message line too: `invalid` (the text is not valid; the message names the line and column where the check stopped), `pending` (the plan is being made as a job, `job`, and the view switches when it is done; when the job is cancelled or fails, the document stays as written, `enabled` is false without a `reason`, and it is tried again when `view.format` turns it on, an option `format.*` changes, or the document is reloaded or shown anew) or `too_long` (a line is longer than the option `format.max_line`). The file is never changed, and every position stays a position in the file. 1002 `view.not_data` for a document that has only one view: any other kind; 1006 `view.no_client` | code 6, view-format-command; format-large-job; markdown 6, markdown-as-written, format-choice-kept |
| `view.record` | `enabled?` | —; while it is on, the key context `record` is in effect (above `document`, falling through to it; under `select` while a selection stands without the column cursor), and the column cursor and a selection stand on the record's lines (`view.column`, `sel.start`). Turning it on or off, or another row shown, clears a selection | tui 6, record-view-ui; release 2, record-row-step; release 2, record-cursor, record-selection |
| `view.record_step` | `count=1` (negative: up) | `{row?, line}`: the cursor moved to the first layout line of the table row `count` rows on, so the record view shows that row; past the last row it moves to the first line after the table, before the header to the line before it (`row` absent outside a table); outside a table, or with the record view off, it steps `count` layout lines as `view.scroll unit=line` does | release 2, record-row-step |
| `view.answer` | `answer=yes\|no` | what the asked action returned on yes, `{}` on no; 1002 `view.no_question` when no question is open | term 3, external-url-policy (P44) |
| `pane.toggle` | `name` | — | tui 3, pane-framework |
| `pane.close` | `name?` (default: the focused pane) | — | tui 3, pane-framework; `name?`: tui 3, history-view |
| `pane.open` | `name`, `focus=true` | — | tui 3, pane-framework |
| `pane.focus` | `name`, or `direction=next\|prev` to cycle; `name=document` is the document view | — | tui 3, pane-framework |
| `pane.resize` | `name`, `width` | — | tui 3, pane-framework |
| `pane.list` | — | panes, focus | tui 3, pane-framework |
| `pane.move` | `direction=next\|prev`, `count=1`, or `index` (from 0; negative counts from the end, `-1` the last); `name?` (default: the focused pane) | `index` | tui 3, history-view |
| `pane.pick` | `name?` | what the pane did: `nav.jump`'s location for `history`, `dir.enter`'s for `dir`, focus to the document for `toc` | tui 3, history-view |
| `toc.expand`, `toc.collapse` | `slug?` (default: the heading under the pane's cursor) | — | tui 3, toc-pane |
| `pane.filter` | `text`, `mode=substring\|fuzzy`, `name?` | — | tui 3, pane-filter |
| `pane.find` | `text`, `direction=next\|prev`, `name?` | — | tui 3, pane-filter |
| `hints.show` | — | labels | tui 2, link-hints |
| `hints.type` | `key` (one key per call) | — | tui 2, link-hints |
| `hints.cancel` | — | — | tui 2, link-hints |
| `prompt.open` | `kind=command\|search\|lines\|filter\|find\|files\|headings\|project\|panes` (`lines` runs `search.filter_lines` on accept with the line as `pattern`, a regular expression; an empty line on a filtered list goes to what was filtered: to the file, or on a filtered list of a `results` document to that list, at the line of the entry; `filter` and `find` are for the focused pane's list; `project` starts `search.tree` on accept, P68), `direction?` for `search`; for `project` only, the presets `path?`, `ignore?`, `scope?`, `types?`, `mode?`, `case?`, `word?`, which `search.tree` gets on accept with the line as `pattern`; a relative preset `path` is taken from the project root of the current document, not the working directory (any of them with another `kind` is 1002, naming them); `panes` is a finder over the terminal panes that `user.send_panes` lists, in its order, agents first: what is typed is matched against the command, the directory and the id, never the title. It renders the template that `user.send` would use with the selection when it opens (1002 `sel.none`, `sel.no_document`, `send.empty`; 1003 `send.too_long`; 1004 `user.program_missing`; 1001 `send.no_pane_list`, whose message then says to pair with `user.send_pane tool=TOOL pane=PANE`; and nothing opens); `template?`, for `panes` only, names another (1001 `send.unknown_template`; with another `kind` it is 1002). It lists and sends by the shipped commands, also when a declaration replaces `user.send_panes` or `user.send_TOOL` | — | tui 4, command-prompt; release 2, project-prompt-presets |
| `prompt.edit` | `action` (incl. `complete`, P42; `select` with `direction=next\|prev`, moving a finder's selection, 1002 `prompt.no_list` without a list, P68), `text?`, `direction?` (`direction=forward\|backward\|next\|prev`, also `back`: `forward` and `next` are one, the others the other; the default depends on the action) | `text`, `cursor` | tui 4, line-editor |
| `prompt.complete` | `line`, `cursor` | `prefix`, `candidates[]` | tui 4, completion |
| `prompt.accept`, `prompt.abort` | — | — ; `prompt.accept` of a `project` prompt gives the `search.tree` job handle (`job`, P75); of a `panes` prompt it pairs with the row's pane as `user.send_pane` does and then sends the text rendered at the opening there, one job handle (`job`); a pane that is gone (`send.pane_gone`), or whose command is not the one its row showed (`send.pane_changed`), is told, not paired, nothing is sent, and the list is read again, with no row selected until the reader moves or types; with no row to take (the list still read or not drawn yet, none selected, or none matches) it is 1002 `prompt.no_match` and the prompt stays; a second one while the job runs gives that job; `prompt.abort` stops the send until the pane has been checked, and not after; the key that picked is dropped for a second after the list has closed, so that one held down does nothing in the document | tui 4, command-prompt; tui 7, results-view |
| `sel.start` | `mode=char\|line` | —; it turns the column cursor on if it is off, and anchors at its character (`char`) or at its row (`line`: whole rows as drawn, from the anchor's row to the cursor's; a row contributes the source it shows, an empty source line its line end, a blank row of the layout's own nothing, P53). In the record view a selection covers values only: `char` the values' characters between the ends as shown, `line` the values on the record's lines from the anchor's to the cursor's; its text (`sel.get`, `sel.yank`) is the selected part of each value, in the order shown, one value per line, an empty value between two selected ones an empty line, no line end after the last. `sel.yank` and `user.send` take each value of a selection by lines whole | tui 5, select-mode; tui 11, cursor-select; tui 11, blank-rows; release 2, record-selection; release 5, send-takes-whole-lines |
| `sel.extend` | `to` (a position) | the range | tui 5, select-mode |
| `sel.set` | `range`, `mode?` (`char`, the default, or `line`) | —. With `line` it is a selection made by lines: `range` is marked as given (widened to whole characters) and taken as whole lines without the last one's line end (in the record view as whole values). Once its free end moves it is by rows; the line end stays left out until a new `sel.set` or `sel.start`. A triple click selects this way | tui 5, select-mode; release 5, send-takes-whole-lines |
| `sel.get` | — | `range`, `text` (what is marked; sanitised, as `doc.text` of the range; in the record view the values' parts, one per line, as `sel.start` says), and `taken?` (`range`, `text`): what `sel.yank` copies and `user.send` sends, present only when it differs. A selection by lines takes the whole source lines that its rows show, the last one's line end included; one made by `sel.set` with `mode=line`, as a triple click makes it, leaves that last line end out; in the record view it takes each value it has a part of, whole, one per line. One by characters, and any in a formatted view (`view.format`), is taken as marked (P130). A drawing, of text or a picture, is selected whole: a selection by characters or by lines, however it was made, that covers any of the source of a block shown as a drawing (`view.draw`), or of a formula shown as one in a text, covers its whole source range, its fences or marks included, and by lines the whole lines of the file it is on (in a quote or a list with what stands before the fence), but for a formula within a line, which is a word of its row and does not widen a selection by lines beyond what the rows show; that is what is painted, returned and copied. One that only ends where the block begins, or begins where it ends, does not touch it. The byte order mark that a file starts with is left out of `text`, though `range` counts it and `doc.text` returns it; a U+FEFF elsewhere is text. A selection of nothing but that mark is 1002 `sel.none` | tui 5, select-mode; release 2, record-selection; markdown 6, mermaid-copy; release 5, first-line-copied-without-its-mark, send-takes-whole-lines |
| `sel.clear` | — | — | tui 5, select-mode |
| `sel.yank` | `target=selection\|line\|link\|location` | what `clip.copy` returns (`bytes`, `truncated`), and its errors; 1002 with nothing to yank; 1003 `sel.unsafe_text` for a link target or location that holds a control, bidi or line-end character. `target=selection` copies `sel.get`'s `taken.text` where there is one, else its `text`. On a drawing, of text or a picture, `target=line` is the lines of the file its block is on, fences included, or those the formula is on where it has lines of its own in a paragraph; a formula within a line is a part of the line of the file the cursor is on, which is copied as any other: no more lines for a formula written over two. In a formatted view (`view.format`) `target=line` is the row the cursor is on, not the whole source line; `target=selection` is the file's text of the range with the option `format.copy` at `source`, and the rows as shown, indent included, at `shown`. Both leave out the byte order mark that the file starts with, as `sel.get` does | tui 5, yank; code 6, format-copy-source; markdown 6, mermaid-copy; release 5, first-line-copied-without-its-mark, send-takes-whole-lines |
| `keys.feed` | `keys`, `wait=false` (true: let the pending timeout elapse at once; never sleeps) | `dispatched[]`: `command`, and `result` or `error`; a typed count sets `count`, or multiplies a bound integer `count` | keys 1, feed |
| `term.caps` | — | capabilities, each with its source; `images` (`none` or `kitty`) and `cell_size` (`{width, height}` in pixels, or null when it is not known) come from the terminal's replies only, or from an override | term 1, env-caps; markdown 6, picture-capability |
| `term.suspend` | — | `{}` once continued; 1004 `term.no_job_control` when there is no job-control shell to return to; 1006 `term.no_terminal` when no terminal is in use; with neither, 1006 | term 1, suspend |
| `term.mouse` | `enabled?`, `toggle=false` | `{enabled}`, the state after the call; with neither it reports it; `toggle=true` flips it (-32602 with `enabled`); 1004 `term.mouse_never` turning it on in a session that does not use the mouse (`--mouse=never`, option `term.mouse = "never"`, or a terminal without mouse reporting); 1006 `term.no_terminal` changing it when no terminal is entered | term 4, mouse-modes |

Names of panes: `toc`, `dir`, `history`, `results`. Help is a
document, opened with `help.open` (P43). The
breadcrumbs bar is not a pane. It is the option `tui.breadcrumbs`, and
its key is bound to `config.toggle name=tui.breadcrumbs`. Until core 3
brings options, the bar is always shown.

## Later phases

The namespaces `sym`, `lsp` and `git` arrive in phases 5 and 6.

| Command | Parameters | Result | Owner |
|---|---|---|---|
| `sym.outline` | `path?` | `symbols[]` (the definitions, in source order: `name`, `kind`, `level`, `location`, `extent?`), `source` (`scopes`, `tree-sitter`, or `none` for a language with neither), `complete`. For an open document: what its highlighting job has extracted, `complete: false` and no symbols until it finishes; for a path not open: extracted in the calling thread, as `doc.parse` parses | code 2, source-outline |
| `sym.rules` | `language?` (default: the current document's) | `language`, `source` (`builtin`, or the path of the user's file), `rules` (the file's text); with the feature `tree-sitter` and a grammar for the language also `query`, `query_source` (`builtin`, or the path of the user's query file) and `grammar` (the grammar crate and its version, as `tree-sitter-rust 0.24.2`); 1001 `sym.no_rules` for a language without a rule file | code 2, user-rules; code 5, query-overrides |
| `sym.index` | `path?` (a directory; default the project root of the current document, else of the working directory), `rebuild=false` (true: ignore the cache) | a job; progress `sym.progressed` (`files`, `symbols` so far); result `root`, `files` (walked), `symbols`, `cached` (files taken from the cache unchanged); 1001 `sym.root_not_found` when `path` does not exist, 1003 `sym.not_a_directory` when it is a file, 1003 `sym.unreadable` when it cannot be looked up otherwise, each with `data.path` | code 2, symbol-index |
| `sym.search` | `name`, `match=exact\|prefix`, `limit=100` | `symbols[]` (definitions, each with its `location.path`, and `stale` as `sym.definition`'s candidates), `complete` (false while `sym.index` runs or has not run for the root), `source`: the sources whose candidates are in the result, sorted and joined with `+` (`scopes`, `tree-sitter`, `scopes+tree-sitter`, `tags`, `codegraph`, `tags+codegraph`; the tier 1 words are `sym.outline`'s; `none` when nothing was found); a higher tier's non-empty answer replaces a lower tier's, an empty one leaves it (P82). | code 2, symbol-index; code 3, provider-interface |
| `sym.definition` | `name`, or a position (`path?`, `line`, `col`), or nothing (the identifier at the session cursor) | `name`, `followed`, `candidates[]` (ranked `Symbol`s, a tier 2 one with `stale` when its index gives a time), `source`: the sources whose candidates are in the result, sorted and joined with `+` (`scopes`, `tree-sitter`, `scopes+tree-sitter`, `tags`, `codegraph`, `tags+codegraph`; the tier 1 words are `sym.outline`'s; `none` when nothing was found); a higher tier's non-empty answer replaces a lower tier's, an empty one leaves it (P82). One candidate: followed at once, a jump. Several: a `results` document of them becomes current, a jump, and `followed` is false. 1002 `sym.no_identifier` when there is none at the position; 1001 `sym.not_found` when the index has no definition of the name. When a provider answers later (it runs an external program), the result also has `job` and `state` (`running`) and `complete` false, and `waiting_for`: what the answer still waits for, `index` while `sym.index` runs and the name of each provider whose later job runs (`codegraph`), in that order; the job, named `sym.definition`, ends with the merged result and publishes `sym.upgraded`; the same query while it runs gets that job's handle and starts nothing; a provider that fails ends the job `done` with the earlier answer and `failed` (`<provider>: <reason>`). A name no tier has yet while a later job runs is 1001 `sym.not_found` with `job` and `complete` in its data. A viewer whose reader asked, by a key or at the `:` prompt, fills the list in when `sym.index` is done, as long as it is the document shown; what a script asks is answered once. | code 2, goto-definition; code 3, provider-interface, later-answers; release 2, followed-unindexed-message |
| `sym.references` | `name`, or a position, or nothing (as `sym.definition`) | `name`, `complete`, `source`: the sources whose candidates are in the result, sorted and joined with `+` (`scopes`, `tree-sitter`, `scopes+tree-sitter`, `tags`, `codegraph`, `tags+codegraph`; the tier 1 words are `sym.outline`'s; `none` when nothing was found); a higher tier's non-empty answer replaces a lower tier's, an empty one leaves it (P82); `document`: a `results` document `results:sym.references:<name>`, one entry per reference with its line's text (ending in ` (stale)` for a stale tier 2 entry), which becomes current as a jump (also for one reference; not opened when no document is). Zero entries is a document with one notice line, not an error. 1002 `sym.no_identifier` when there is no name at the position. A viewer whose reader asked, by a key or at the `:` prompt, fills the list in when `sym.index` is done, as long as it is the document shown; what a script asks is answered once. | code 2, find-references; code 3, provider-interface |
| `sym.callers`, `sym.callees` | `name` | `name`, `complete`, `source` (as `sym.references`'s), `document`: a `results` document, which becomes current as a jump; an entry from an external index ends in ` (stale)` when its file is newer than the index. While not complete also `waiting_for`, and while a provider answers later `job` and `state`, as `sym.definition`'s. A viewer whose reader asked, by a key or at the `:` prompt, fills the list in when `sym.index` is done, as long as it is the document shown; what a script asks is answered once. | code 3, call-hierarchy, staleness |
| `sym.declaration`, `sym.type_definition`, `sym.implementation` | a position (`path?`, `line`, `col`) | `followed`, `candidates[]`; error 1004 without a language server | code 4, lsp-navigation |
| `lsp.servers` | — | the server table, and which were found | code 4, server-table |
| `lsp.status` | — | servers running, and their indexing state | code 4, progress-and-upgrade |
| `lsp.hover` | `path?`, `line`, `col` | a small markdown document | code 4, lsp-hover |
| `git.blame` | `path?` | a job; its result the info of the `blame` document, as `doc.open` gives it. 1005 `git.timeout` when git got no further, for instance at a named pipe in the place of a file of the project | git 1, blame-view |
| `git.show` | `id` | a job; its result the info of the `diff` document (`git:show:<id>`: the commit's header lines `diff.meta`, author and committer dates as `YYYY-MM-DD HH:MM ±hhmm` in the commit's own zone (a line that does not parse as git wrote it), its message lines `diff.context`, then each file's diff), `parents` and `truncated`. 1005 `git.timeout` when git got no further, for instance at a named pipe in the place of a file of the project | git 1, commit-show; git 2, diff-document |
| `git.status` | — | a job; its result the info of the `results` document `results:git.status` (one line per changed file, linking to it; a deleted file's line links nowhere) and `entries[]` (`path`, `status`: `added`, `modified`, `deleted`, `renamed`, `untracked` or `conflicted`, `old_path?` for a rename, `staged`, `unstaged`), and `truncated` when git's output was cut. 1005 `git.timeout` when git got no further, for instance at a named pipe in the place of a file of the project | git 2, changed-files |
| `git.diff` | `path?` (default the current document's file; on a `diff` document, that document's file again; 1003 `doc.not_a_file` for `-`, a directory or another generated document; a path that no longer exists is asked of git) | a job; its result the info of the `diff` document `git:diff:<absolute path>` (`HEAD` against the work tree, staged changes included), and `old_path` for a renamed file. A binary file is its one `Binary files ... differ` line, an unchanged one the notice line `no changes`, an untracked file or any file while `HEAD` is unborn one hunk of added lines; none of these is an error. 1005 `git.timeout` when git got no further, for instance at a named pipe in the place of a file of the project | git 2, diff-document |

`doc.outline` on a document of kind `source` gives what `sym.outline`
gives, in the shape of headings, so that the table of contents pane
works for code without knowing the difference: `level` is the symbol's
level, `slug` its name made unique as heading slugs are, `text` its
name, `location` its location, and `kind` its kind. `complete` is
`sym.outline`'s.

Event `sym.upgraded`: a better answer to a `sym.*` query than the one
already given, from a higher tier, or from the scope tier after the
tier-0 answer (an open `source` document's outline, once its
highlighting job has extracted the symbols), or the outline of a large
JSON or XML document once its job has read it (`doc.outline`, code 6).
It carries `command` (the command whose answer improved, `sym.outline`
or `doc.outline`), `query` (its
parameters, `path` resolved) and `result` (the full new result, as the
command would return it now).

A `sym.*` command that takes "a position" names the identifier there:
the longest run of identifier characters (letters, digits, `_`, and
what the language's syntax treats as a word) around the position. With
no `name` and no position it uses the session cursor, which the client
reports with `nav.update` (exact with the column cursor on, tui 11).

The `sym.*` commands and the outline of a `source` document answer
from the symbol sources that exist in the build: the scope tier
always; tree-sitter, for the languages it covers, when the binary was
built with the feature `tree-sitter` (P50). The results say which in
`source`, and nothing else differs.

## Decisions recorded here

| Question | Decision |
|---|---|
| `view.scroll lines=5` or `unit=line count=5` | `unit` and `count`. Half a page is `unit=half_page`, not `pages=0.5`. |
| Paragraph and heading motion | `view.goto target=block\|heading`, not `nav.jump`. |
| `/` and `?` | Bound to `prompt.open kind=search direction=…`. The prompt drives `search.start` and `search.update`. |
| Filter and find in a pane | `pane.filter` and `pane.find`, the same for every pane. In a pane `f` opens the filter prompt and `/` the find prompt. |
| The history view and the help screen | The history is a pane, named `history`, opened with `pane.toggle`. The help is a document, opened with `help.open` (P43; a pane until tui 9). |
| Following the focused link | `view.follow`. The focused link is state of the client, so the command is in the view layer; it calls `nav.follow link=…`. |
| Enter | `view.follow` in the vi and emacs profiles. In the `less` profile, `view.follow` in the context `link`, where there is something to follow, and `view.scroll unit=line` in `document` (P121). No command follows or else scrolls: the context decides. |
| A generic toggle for options | `config.toggle name=…`, in the `config` namespace. There is no `view.toggle`. |
| `enable` or `enabled` | `enabled`. |
| Who owns `clip.copy` | term 3, osc52. The native, macOS and Windows stories add mechanisms behind it. |
| A story that adds a mechanism behind a command it does not own | Its "Commands" line says so: `clip.copy (adds the native mechanism)`. It does not restate the signature. |
| An option that a command also sets (`clipboard` and `clip.policy`, `keys.profile` and `keys.profile`) | The option is the source of truth: the command sets it, and whatever consumes it follows the option, so `config.set` and `config.reload` have the same effect as the command (P52). |
| `dir.expand` with no `path` and no cursor yet | The cursor of a directory document starts on its first entry, so there is always one. |
| `text.at`, `text.word_at` | Dropped. No story needs them yet. |
| Who holds the cursor | The session (`nav.update`); see `docs/decisions.md`, P1. A pane showing a session document (`dir`, `results`) has no selection of its own: the session cursor, moved with `view.*`. A pane listing what the client fetched (`history`, `help`) has a client cursor: `pane.move`, `pane.pick`. The `toc` has none (P28, P29). |
| `nav.follow` on an external URL | Returns `kind=external` and the `url`, and does nothing else until term 3 brings copying and the open policy. |
| A name with several definitions | `sym.definition` opens the candidates as a `results` document, a jump, as a bare file name with several matches does (nav 4); `enter` on one follows it. No picker widget. (P50) |
| A key for definition and references with nothing to type | `sym.definition` and `sym.references` with no parameters take the identifier at the session cursor; `g d` and `g r` in vi. (P50) |
| Documents are keyed by | Their resolved absolute path. |
