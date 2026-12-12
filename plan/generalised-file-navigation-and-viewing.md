# Prestudy: generalised file viewing and navigation

*Written 2026-12-12 by Claude Fable 5.2, from a conversation with
Andreas. A prestudy for future planning: it lies beyond the current
backlog ([backlog.md](backlog.md)) and everything in it. Nothing here
is scheduled, estimated in stories, or decided. It was written from
the contract documents in `docs/`, not from the code; what was not
checked is listed under "Not verified".*

**Who this is for.** Andreas, to decide whether and when this earns
milestones, and a later Claude agent that plans those milestones and
their stories. Andreas can stop after "Decisions for Andreas". The
planner needs the whole file, and starts at "For the planner" at the
end, which says what to read and check before cutting stories.

## The three wishes

Andreas asked how hard three things would be. The question was about
integration and interfacing, not about implementing each format.

* **(a) Viewing.** Open files that are not text through a suitable
  viewer: shared objects (and DLLs), PDF, HTML, config files, SQLite
  and Berkeley DB files, and so on.
* **(b) Navigation.** Follow references in what is shown, whether the
  file is text or a binary presented as text: from a shared object to
  the libraries it needs, hyperlinks, foreign keys.
* **(c) Lookup.** Ask indexes other than language servers, tags files
  and codegraph: plocate for files, the library cache, dpkg and apt,
  rpm and yum, desktop file indexes, database schemas and content,
  other things the operating system knows.

## Conclusion

**The three are one mechanism with three faces:** a rule that runs an
external program and presents its output as a navigable document.

| Face | Keyed by | Example |
|---|---|---|
| Viewer | The file's type | `shop.db` opens as its schema |
| Lookup | The thing under the cursor | The package that owns this path |
| Locator | A link's target | `sqlite:shop.db?table=customer` |

Planned together they are about one milestone in the ext track
(`ext/README.md`), plus one contract change for locators. Planned
apart they would build the same job, the same document and the same
rule table three times.

Each format still needs a program that reads it. Where an existing
tool prints something useful (`pdftotext`, `pandoc`, `readelf`,
`sqlite3`, `dpkg`) the rule is three lines of configuration. Where
none does, it is a script outside codeless, in any language.

## Decisions for Andreas

None is needed now. These are the ones planning will stop at, each
with its background, so they can be answered without rereading the
rest.

1. **Is a viewer the normal way a file opens, or a second view?**
   An HTML file is both readable source and a page; a `.sql` dump is
   text already. *Recommended:* a file with a viewer rule opens
   through it, and one command switches to the plain file and back,
   as the backlog's "a markdown file as its source"
   ([backlog.md](backlog.md), Content) does for markdown.
2. **Are any rules active as shipped?** Every active rule runs a
   parser on files an agent may have written. *Recommended:* none.
   Rules ship as commented examples per distribution, and the reader
   turns on the ones they trust (see "Security").
3. **May any document link to a locator with arguments?** A locator
   is a link target that names a viewer and its arguments, such as
   `sqlite:shop.db?table=customer`. Following one runs a program.
   *Recommended:* only documents a viewer generated may; in any other
   document the target is shown and confirmed first.
4. **Locators are a contract change.** `Location.path`, `nav.follow`
   and the link resolver in `docs/architecture.md` and
   `docs/command-signatures.md` would accept names that are not file
   paths. Contract changes are open before 1.0, but this one reaches
   history, marks and session state, so it deserves a look before it
   is written. *Recommended:* yes, but as its own milestone step,
   after plain viewing works.
5. **Which viewer is the demo?** The mechanism is only proven by one
   real viewer with links. *Recommended:* SQLite with foreign keys,
   because `sqlite3` is everywhere and the links are unambiguous; ELF
   with its needed libraries is the alternative.
6. **Where do the viewer scripts live?** Three-line rules fit in the
   example configuration. A SQLite browser of a hundred lines does
   not. *Recommended:* an `examples/` directory in the repository,
   not installed, as the ext track's example scripts are.

## What exists already

From `docs/architecture.md`, `docs/command-api.md`,
`docs/command-signatures.md` and `docs/configuration.md`.

* **`open_with` rules**, `[open_with.<ext>]` (ext 2). They hand a
  file to an external program by extension. The reader leaves
  codeless, so there is no history, search or navigation in the
  result. The backlog's entry "PDF text" points here.
* **User commands** (ext 1): an external program declared in
  configuration, run as a job, with context in the environment and on
  standard input. Its output is `commands`, `status` or `ignore`.
* **A document from a stream**: `doc.open path=-` parses standard
  input as markdown, source, text or a table, and keeps the colours
  of coloured input.
* **Generated documents named by a scheme**: the git track runs `git`
  as a job and presents the output as `git:show:<id>` or
  `git:diff:<path>`. Search results are `results:search.tree`.
* **The `results` document kind**: a list whose lines link to
  locations. History, marks, search and selection work in it.
* **Links from providers** (architecture, "Links come from
  providers"): `doc.links` collects links from registered providers
  and checks them through a registered resolver. Registration is
  in-process, by a track.
* **Paths in prose are links already**: the navigation track's
  provider finds file names and `path:line` in plain text and
  verifies them against the filesystem.
* **Sanitising**: file content, and so program output shown as a
  document, cannot emit an escape sequence.
* **An external index is a symbol source** (tier 2): a `tags` file or
  `.codegraph/`, with a `stale` flag per candidate.

## (a) Viewing: a viewer rule

The idea of `lesspipe`, producing a real document. It is `open_with`
with the output captured instead of the terminal handed over.

```toml
[view.pdf]
run  = ["pdftotext", "-layout", "{path}", "-"]
kind = "text"

[view.html]
run  = ["pandoc", "-t", "gfm", "{path}"]
kind = "markdown"

[view.so]
run  = ["readelf", "-d", "{path}"]
kind = "text"

[view.sqlite]
run      = ["sqlite3", "{path}", ".schema"]
kind     = "source"
language = "sql"
```

The integration is the same for every format:

1. **A rule table**, parsed as `open_with` is, in `codeless-ext`.
2. **A job** that runs the program with a timeout and a cap on the
   output, as the git commands do.
3. **A document** made from the output, named `view:<path>`, of the
   kind the rule states.
4. **Reload** when the underlying file changes, by running the
   program again.
5. **Detection.** By extension first. SQLite and Berkeley DB files
   often have none, so a small table of magic bytes is needed, and a
   way for a rule to name one.

No change to the document model. Config files need nothing: they are
text, and those with a syntax are `source` documents today.

**Open questions.**

* Does a viewer rule replace the normal opening of a file, or is it a
  second view beside it (as the backlog's "markdown file as its
  source" is)? An HTML file is both readable source and a page.
* Several views of one file: a shared object's dynamic section, its
  symbols, its strings. One rule each, and a way to choose.
* Large output: a database dump or a disassembly is far larger than
  the cap. The backlog's "large files beyond memory" applies.

## (b) Navigation: three levels

In rising cost.

1. **The viewer prints markdown.** Its links work with no new
   mechanism. HTML through pandoc gives followable hyperlinks at
   once. Paths in any viewer's plain text are links through the
   provider that exists.

2. **A link target may be a locator**: a viewer's name with
   arguments, such as `sqlite:shop.db?table=customer&rowid=5` or
   `elf:/lib/x86_64-linux-gnu/libc.so.6`. Then:
   * a foreign key is a link the SQLite viewer prints to another row;
   * a `NEEDED` entry is a link the ELF viewer prints to another
     shared object, which it has resolved itself through the library
     search path.

   Resolution belongs to the viewer, which knows its format. codeless
   follows the link by running the viewer again. Back, forward,
   marks and search work because the result is an ordinary document.

   This is the design choice to make early, and it is a **contract
   change**: `Location.path`, `nav.follow` and the link resolver must
   accept locators, as they accept `git:` and `results:` names today,
   and a locator must survive in history and session state.

3. **Links in output that is not markdown.** For `readelf` text or a
   hex dump the viewer needs a side channel: an envelope holding the
   text and a list of `{range, target}`. That is a link provider
   outside the process, which the contract does not have. It is a
   step towards plugins (ext 5), and should wait until level 2 is
   shown to be too little.

## (c) Lookup: a lookup rule

**The symbol model should not be stretched.** `Symbol` answers one
question: a name in source code, and where it is defined or used. Its
`kind` vocabulary is closed and rejects anything else. "Which package
owns this file" and "which library provides this soname" are other
questions.

Three ways in, by what the index answers:

1. **It finds files by name** (plocate; desktop indexes such as
   recoll and baloo). This fits a command that exists: `search.files`
   walks the project. A second source for it would cover files
   outside the project. The `stale` flag suits an index that is
   rebuilt once a day.

2. **It answers a question about the thing under the cursor.** A
   lookup rule, the viewer rule's sibling:

   ```toml
   [lookup.owner]
   input = "path"            # path | word | selection
   run   = ["dpkg", "-S", "{input}"]

   [lookup.contents]
   input = "word"
   run   = ["dpkg", "-L", "{input}"]
   ```

   The output becomes a text or `results` document. It covers
   packages (`dpkg -S`, `dpkg -L`, `apt-cache show`, `rpm -qf`,
   `rpm -ql`), libraries (`ldconfig -p`, `ldd`, `pkg-config`) and
   other lookups (`man -k`, `systemctl cat`).

3. **It has structure of its own** (a database's schema or content).
   That is a viewer with locators, as in (b). A schema is browsed,
   not searched.

**Why the second way is cheap.** Paths in prose are links already, so
the output of `dpkg -L`, `plocate` or `ldconfig -p` is followable
without the tool knowing codeless. A tool that prints
`path:line:text`, as grep does, gets exact jumps the same way. That
format is the natural protocol: almost every tool can print it.

## What is missing, in one list

| Piece | For | Size |
|---|---|---|
| A program's output captured as a document (a fourth `stdout` value beside `commands`, `status`, `ignore`, or its own rule type) | a, b, c | The core of the milestone |
| The `[view.*]` rule table, and detection by extension and magic bytes | a | Small; magic bytes are the new part |
| The `[lookup.*]` rule table and its `input` (path, word, selection) | c | Small |
| Reload of a generated document by running its program again | a, b | Small; `git:` documents are the precedent |
| Locators as link targets and locations | b | A contract change |
| A source interface for `search.files` | c | Its own story, independent |
| An external link provider (the envelope) | b, level 3 | Deferred; towards ext 5 |

## Security

Security goes before convenience in this project, and this feature
runs programs on files an agent may have written.

* **Parsers run with the reader's privileges.** `pdftotext` or
  `readelf` on a hostile file is an attack surface codeless does not
  have today. Ship the rules as commented examples, not as active
  defaults.
* **No shell.** `run` is an argument list. The path, the input and a
  locator's arguments are each passed as one argument or on standard
  input, never spliced into a command line.
* **A link must not choose a program's arguments unseen.** An
  agent-written markdown file could link to `sqlite:…` with
  arguments of its choosing, and following it runs a program. Only a
  document a viewer generated should link to a locator with
  arguments, or the target is shown and confirmed first.
* **No network.** The hard rule that nothing is downloaded
  automatically applies to shipped examples: `dpkg` and `rpm`
  queries are local, some `apt` and `yum` subcommands fetch.
* **Limits.** A timeout and an output cap on every run, as jobs have.

## How it meets the hard rules

* **Read-only:** viewers and lookups only read. Nothing in the
  mechanism writes a file.
* **Sanitising:** output is file content and takes the same path.
* **No command blocks the main loop:** every run is a job.
* **Platform code only in `codeless-platform`:** the tools differ per
  distribution, so they live in configuration, shipped as example
  sets (Debian, Arch, and so on), not in the core.
* **No C dependencies, pure crates do no I/O:** all of it is in
  `codeless-ext`; no format is parsed in-process.
* **No embedded scripting language:** a viewer is an external
  program, a lookup is a named command.

## Prior art to study before planning

* `lesspipe` and `LESSOPEN`: the preprocessor convention this
  generalises; which formats its rules cover.
* ranger's `scope.sh` and yazi's previewers: rules from file type to
  a preview program.
* Emacs: `doc-view`, `archive-mode`, `ffap`, and info and man pages
  with links, for navigation in generated buffers.
* Acme's plumber: rules from a piece of text to an action, which is
  the lookup rule's ancestor.
* `xdg-open` and MIME types against extensions and magic bytes.

## Not verified

* Whether a user command can already put its output into a new
  document, for example through `doc.open` in its command output and
  a temporary file. The contract's three `stdout` values suggest not.
* What happens today when a binary file is opened.
* How far `Location.path` already tolerates a name that is not a
  file path in history, marks and session state, beyond the `git:`
  and `results:` documents.
* The tools named in the examples were not run; their flags are from
  memory.

## For the planner

What a planning agent should do with this file. It is a starting
point, not a specification: the mechanism is argued for, the stories
are not cut.

**Read first.**

* `docs/architecture.md`: "Document model", "Links come from
  providers", "Positions" (for `Location`), "Extension".
* `docs/command-api.md`, "Extension": user commands, their modes and
  the three `stdout` values.
* `docs/configuration.md`: the `open_with` rules and the user
  commands, which the new rule tables should resemble.
* `docs/command-signatures.md`: `doc.open`, `doc.reload`, `doc.links`,
  `nav.follow`, `search.files`, and the `git.*` commands as the
  precedent for a generated document from a job.
* `ext/README.md` and its milestones 1 (external commands), 2 (editor
  handoff and `open_with`) and 5 (plugins), for what is built and
  what the plugin milestone already promises.
* `docs/research/external-scripting.md`, for why extension is by
  external programs.

**Check against the code before cutting stories.** Everything under
"Not verified" above, and:

* How the git track turns a job's output into a document, and whether
  that path can be shared or must be generalised first. If it must,
  that is the first story.
* How a document's kind is chosen on open today (extension, content,
  both), since viewer detection sits in front of it.
* What state a generated document needs to be reloaded and restored
  with a session.

**Where it belongs.** The ext track: `codeless-ext` owns user
commands, hooks and `open_with`. Locators touch the navigation track
(the resolver, `nav.follow`) and the core (session state), so that
step needs their context packs too. `search.files` with a second
source belongs to the search track and is independent of the rest.

**Contracts touched.** A subagent must not extend these to solve a
story; the orchestrator edits them first.

| Contract | Change |
|---|---|
| `docs/command-api.md`, Extension | Output as a document; the rule tables |
| `docs/configuration.md` | `[view.*]`, `[lookup.*]`, detection |
| `docs/command-signatures.md` | The commands that open a view and run a lookup; `nav.follow` and `doc.reload` for generated documents |
| `docs/architecture.md`, Document model and Positions | Locators in `Link.target` and `Location.path`; possibly a link kind |
| `docs/architecture.md`, Links come from providers | Only at level 3 of (b): a provider outside the process |

**Stories that split roles.** Viewer output reaches the terminal, so
the story that turns output into a document touches sanitising: one
agent writes the failing tests, a second implements
(`docs/execution-guide.md`). The same holds for the story that passes
a path or a locator's arguments to a program, where the property to
test is that no input can add an argument or reach a shell.

**Tests that the design implies.**

* A viewer's output containing escape sequences shows none.
* A file name, a lookup input and a locator argument with spaces,
  quotes, leading dashes and newlines each arrive as one argument.
* A run that exceeds its timeout or its output cap ends as a failed
  job, and the main loop never waits for it.
* Back, forward, marks and session restore return to a generated
  document at the same place.
* A locator in a document that no viewer generated is not followed
  without confirmation (if decision 3 goes as recommended).

**Out of scope, to keep the stories small.** Parsing any format
in-process; images and rendered PDF pages (the backlog's "Images");
editing; fetching anything over the network; the plugin protocol
itself.

## If this is planned

A possible order, each step useful alone:

1. Output as a document, and the viewer rule by extension.
2. The lookup rule.
3. Magic-byte detection and several views of one file.
4. Locators (the contract change), then one real viewer with links
   as the demo: SQLite with foreign keys, or ELF with its libraries.
5. plocate as a source for `search.files`.
6. The external link provider, with or after plugins (ext 5).
