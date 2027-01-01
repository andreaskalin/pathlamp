# Scripting guide

pathlamp has **no embedded scripting language**. Every feature is a
named command with JSON parameters and a JSON result. A key, the
prompt (`:`) and a script all call the same command in the same way.
So a script can do anything a key can, from bash, Python or any other
language, and you never need to read the Rust source.

This guide shows how to drive pathlamp from a script. It does not list
the commands. The list is the generated command reference,
[`commands.md`](commands.md): every command, its parameters, its
result, its layer and its stability. The key sheet is
[`keys.md`](keys.md). The rules behind both are in the contract,
[`command-api.md`](command-api.md). For the viewer itself, read the
[user guide](user-guide.md).

Every script block below starts with a comment that names a real file
in `examples/scripts/`. `cargo xtask scripts` runs each
one and compares what it prints with `NAME.expected`, and a test keeps
this guide and those files the same. A line in an `.expected` block is
what the script prints.

## Contents

* Words used
* The three layers
* Two ways to run a command: `run` and `ctl`
* Arguments, output and exit status
* A server of your own
* Many commands at once: `--batch`
* Events: `--stream`
* Jobs
* The screen as text
* Sessions
* User commands and hooks
* Python

## Words used

* **command**: one named thing pathlamp can do, written as a
  namespace, a dot and a verb (`doc.open`, `nav.back`). It has named parameters
  and a result. There is no other way to make pathlamp do something.
* **namespace**: the first part of a command name, the group it
  belongs to (`doc`, `nav`, `search`, `view`, `job`). It is lower
  case. The part after the dot is the verb.
* **the dispatcher**: the one place that receives a command by name,
  checks its parameters, runs it and returns the result. Keys, the
  prompt, tests and scripts all go through it.
* **session**: one running pathlamp, with its open documents and its
  place in them. A session has a name: `--session NAME`, else one made
  from the project folder (see [Sessions](#sessions)).
* **socket**: the file a session listens on, so that other programs
  can talk to it: `<runtime dir>/pathlamp/NAME.sock`. Only you can
  open it. On Windows it is a named pipe,
  `\\.\pipe\pathlamp-<USERNAME>\NAME.sock`, and it is yours only as
  the socket is: its security descriptor lets your user, and nobody
  else, connect, and it refuses clients on other machines. The client
  checks the other end too: `ctl` asks which user the pipe's server
  runs as, and refuses (permission denied) before it sends anything if
  that is not you ("the pipe is served by another user") or if it
  cannot tell ("could not tell which user serves the pipe"). An
  elevated server is refused by a client that is not elevated, even
  when it is your own: the client cannot open its token, so run `ctl`
  elevated too. The check trusts the process id the pipe reports for
  its server. Nothing listens on the network.
* **`pathlamp run`**: executes one
  command in a fresh pathlamp that exists for that one command, with
  no server and nothing watched.
* **`pathlamp ctl`**: sends the command to a session that is already
  running, through its socket. It looks like `run` and behaves
  differently: only `ctl` sees what you opened before.
* **layer**: how coarse a command is. Layer 1 (primitives) are pure
  queries and remember nothing, layer 2 (session) navigate and
  remember, layer 3 (view) are what a screen shows. A higher layer is
  built from the layers below it.
* **stability**: how much a command may change: `stable`, `unstable`
  or `internal`. Before version 1.0, any release may change any
  command. The reference shows it for each one.
* **job**: a command that may take long does not hold up pathlamp. It
  starts work in the background and returns a job handle at once.
* **job handle**: the answer a job gives at once, `{"job":"j1",
  "state":"running"}`. You ask the handle how it went (`job.status`),
  wait for it (`job.wait`, or `--wait` on the command line) or stop it
  (`job.cancel`).
* **frame**: one redraw of the screen. It is a time budget, not a sync
  with the terminal: it is how long pathlamp may be busy before it
  must draw and read keys again.
* **why a long command is a job**: no command may hold the main loop
  longer than a frame. A search can take far longer, so it returns a
  handle at once and the viewer never freezes.
* **event**: a message a session sends when something happened, named
  in the past tense: `doc.opened`, `nav.moved`, `job.finished`. A
  script that wants to react, not poll, listens for events.
* **subscription**: asking a session for events, with
  `events.subscribe` and a list of name patterns. A subscription
  keeps at most 1024 events. A subscriber that does not read loses
  the newest events and publishing never waits for it.
* **`seq`**: the number every event carries. It goes up by one for
  each event in a session, so a gap in `seq` shows that events were
  dropped.
* **user command**: a command you define in your configuration. It
  runs an external program, and is then called `user.NAME` from keys,
  the prompt and scripts.
* **hook**: a user command that pathlamp runs for you when an event
  happens. See [User commands and hooks](#user-commands-and-hooks).

## The three layers

All commands live in one namespace and one dispatcher, in three
layers (see `command-api.md`, "Layers"). Start low and go up only when
you want what a user sees.

1. **Primitives** are pure queries on files and documents. They need
   no session. `doc.outline` gives the headings of a file:

   ```bash
   pathlamp run doc.outline path=README.md
   ```

2. **Session commands** navigate and remember. `doc.open` opens a
   document in a session, and `nav.back` goes back to where you were:

   ```bash
   pathlamp ctl doc.open path=docs/commands.md
   pathlamp ctl nav.back
   ```

3. **View commands** are what a screen shows. `view.scroll` moves the
   window, and `view.render` gives the screen as text (see
   [The screen as text](#the-screen-as-text)):

   ```bash
   pathlamp ctl view.scroll unit=line count=5
   ```

A higher layer calls the layers below, so you can always do the same
work in smaller steps. `rpc.discover` returns every command with its
parameters, its layer and its stability, as one OpenRPC document; the
reference is made from it.

## Two ways to run a command: `run` and `ctl`

```
pathlamp run  [--raw] [--json JSON] COMMAND [KEY=VALUE ...]
pathlamp ctl  [--socket P | --session S] [--raw] [--json JSON] COMMAND [KEY=VALUE ...]
```

* `pathlamp run` starts a fresh core for one command, and ends with
  it. There is no server and no state. Use it for queries on a file:
  `doc.outline`, `doc.parse`, `fs.list`, `text.search`.
* `pathlamp ctl` talks to a running session through its socket. Use
  it for anything that remembers: what is open, where you are, the
  history. Start a session with `pathlamp serve --headless --session
  NAME --size WxH` (no terminal, the screen has that size) or just
  open the viewer, and give it a name with `--session`.

The two can print the same thing and still differ. This example, from
`render.sh`, runs `doc.open` once in a session and once with `run`:

```bash
# examples/scripts/render.sh
start_server

ctl doc.open path=fixtures/markdown/blocks.md >/dev/null
ctl view.render --raw | sed -e '1 s/.*/<bar>/' -e '$ s/^ [^ ]* / <path> /'

echo "--- without a server"
pathlamp run doc.open path=fixtures/markdown/links.md | plain
```

The first document stays open in the session. The second is gone when
`run` ends. The output of the whole script:

```text
# examples/scripts/render.expected
# ATX heading
# Setext heading
A paragraph that runs over two lines.
--- without a server
{"blocks":9,"kind":"markdown","path":"<root>/fixtures/markdown/links.md","revision":1}
```

(`start_server`, `ctl` and `plain` come from `lib/common.sh`, below.)

## Arguments, output and exit status

* **`KEY=VALUE`**: the value is read as JSON when it is valid JSON,
  and otherwise as a string. `count=3` is the number 3, `path=a.md`
  the string `a.md`, and `path='"3"'` the string `3`. Quote a value
  with spaces or brackets for your shell: `'patterns=["doc.*"]'`.
* **`--json JSON`** gives the whole parameter object at once.
* **The result** is printed as JSON. **`--raw`** prints a string result
  without quotes, and a list of strings one per line.
* **Exit status:** `0` success; `1` the command returned an error (the
  error object is on stderr); `2` usage error; `3` no session, or it
  cannot connect. An error that ends pathlamp itself is said on
  standard error, as one line `pathlamp: <error>`, before exit status
  `1`; a closed pipe is silent.
  Status `2` also when an argument that starts with a `-`, or both the
  word `run` or `ctl` and the command, are names of files in the working
  directory: start the script in a directory of its own (`cd /`).

This script reads a field with plain shell tools, prints a string with
`--raw`, and checks an error's status:

```bash
# examples/scripts/open-count.sh
start_server

opened=$(ctl doc.open path=fixtures/markdown/blocks.md)
blocks=$(printf '%s' "$opened" | sed 's/.*"blocks":\([0-9]*\).*/\1/')
echo "blocks: $blocks"

echo "first line: $(ctl doc.text --raw | head -n 1)"

status=0
ctl doc.open path=fixtures/no-such-file.md 2>/dev/null || status=$?
echo "missing file: exit $status"
```

```text
# examples/scripts/open-count.expected
blocks: 15
first line: # ATX heading
missing file: exit 1
```

`jq` is handy for reading JSON in your own scripts. The checked
examples do not use it, so that they run where it is not installed.

## A server of your own

A script that needs a session should start its own and close it when
it ends, so that it never touches the session you are reading in.
`examples/scripts/lib/common.sh` is that pattern:

* `start_server` runs `pathlamp serve --headless --session example
  --size 40x8` in the background and polls `rpc.ping` until it
  answers, a bounded number of times.
* `ctl` is `pathlamp ctl --session example`.
* A `trap` on exit sends `session.close`, waits for the server and
  removes the private runtime directory.
* The runtime directory is private (`XDG_RUNTIME_DIR`), so the socket
  of the script is not the socket of your own session.

Source it first in a script of your own, and call `start_server`.

## Many commands at once: `--batch`

`pathlamp ctl --batch` reads one JSON-RPC request per line on stdin
and writes one response per line on stdout, matched by `id`. One
connection serves them all. An unknown command is an error response,
not a failure of the batch:

```bash
# examples/scripts/batch.sh
start_server

ctl --batch <<'REQUESTS' | plain
{"jsonrpc":"2.0","id":1,"method":"rpc.ping"}
{"jsonrpc":"2.0","id":2,"method":"doc.open","params":{"path":"fixtures/markdown/blocks.md"}}
{"jsonrpc":"2.0","id":3,"method":"no.such.command"}
REQUESTS
```

```text
# examples/scripts/batch.expected
{"id":1,"jsonrpc":"2.0","result":{}}
{"id":2,"jsonrpc":"2.0","result":{"blocks":15,"kind":"markdown","path":"<root>/fixtures/markdown/blocks.md","revision":1}}
{"error":{"code":-32601,"data":{"kind":"rpc.unknown_method"},"message":"unknown command `no.such.command`"},"id":3,"jsonrpc":"2.0"}
```

`pathlamp run --batch` does the same in a fresh core that lives for
the whole batch. A job ends with that core, so ask for its result with
`job.wait` before the input ends. The job that the first line starts
is `j1`, so a batch written beforehand can wait for it:

```console
$ pathlamp run --batch <<'REQUESTS'
{"jsonrpc":"2.0","id":1,"method":"search.tree","params":{"pattern":"fn main"}}
{"jsonrpc":"2.0","id":2,"method":"job.wait","params":{"job":"j1"}}
REQUESTS
```

Do not count further than that: the session starts jobs of its own,
such as the one for the change marks of an opened file, and they take
numbers too. For a later job, read the `job` of the answer that started
it, as a script that sends its requests one at a time can.

The error codes are in `command-api.md`.

## Events: `--stream`

To react to what happens in a session, subscribe. Use a connection of
its own for the events: the order between replies and events on one
connection is not guaranteed. `--stream` keeps a connection open and
prints each line it receives. The first line is the reply to the
subscription, and an event line follows when something triggers one.
Here a second connection opens a document, and the first one reads
the `doc.opened` event:

```bash
# examples/scripts/events-stream.sh
start_server

exec 3< <(ctl --stream events.subscribe 'patterns=["doc.*"]')
read -r -t 20 -u 3 response
echo "subscribed: $response"

ctl doc.open path=fixtures/markdown/blocks.md >/dev/null
read -r -t 20 -u 3 event
echo "event: $(printf '%s' "$event" | sed 's/.*"name":"\([^"]*\)".*/\1/')"
```

```text
# examples/scripts/events-stream.expected
subscribed: {}
event: doc.opened
```

Never wait for an event for ever: read with a timeout, as `read -t 20`
does here. An event is a JSON-RPC notification with a `name`, a `seq`
and `data`. The events are `doc.opened`, `doc.reloaded`, `nav.moved`,
`search.progressed`, `search.finished`, `sel.changed`, `job.finished`,
`session.closing` and `sym.upgraded`. A gap in `seq` means events were
dropped because the subscriber read too slowly.

## Jobs

A command that can take longer than a frame returns a job handle at
once. `search.tree` is one:

```bash
# examples/scripts/search-tree.sh
start_server

PROJECT=$XDG_RUNTIME_DIR/project
mkdir -p "$PROJECT/.git" "$PROJECT/crates/a" "$PROJECT/crates/b" "$PROJECT/crates/c"
printf '// a\nfn main() {}\n' >"$PROJECT/crates/a/main.rs"
printf 'fn main() {\n}\n' >"$PROJECT/crates/b/main.rs"
printf 'pub fn c() {}\n' >"$PROJECT/crates/c/lib.rs"

ctl search.tree 'pattern=fn main' path="$PROJECT/crates"

result=$(ctl search.tree 'pattern=fn main' scope=subtree path="$PROJECT/crates" --wait)
echo "$result"
# $(( )) drops the padding macOS's wc puts before the number.
echo "files: $(( $(printf '%s' "$result" | grep -o '"path":' | wc -l) ))"
```

```text
# examples/scripts/search-tree.expected
{"job":"j1","state":"running"}
{"capped":false,"document":"results:search.tree","files":[{"matches":1,"path":"crates/a/main.rs"},{"matches":1,"path":"crates/b/main.rs"}],"matches":2,"searched":3,"skipped_large":0}
files: 2
```

The first call prints the handle. Three ways to follow it:

* **`--wait`** on `pathlamp run` or `pathlamp ctl` waits for the job
  and prints its final result instead of the handle. This is what a
  script normally wants, and the second call above does it.
* **`job.status job=j1`** reports the job: its command, its state
  (`running`, `done`, `error` or `cancelled`) and its result once it
  has finished.
* **`job.wait job=j1 timeout_ms=5000`** waits and returns the result.
  Running out of time is error 1005, and the job goes on; without
  `timeout_ms` there is no limit. Over a socket (`ctl`) the session
  goes on serving others meanwhile, but a `job.wait` in an array of
  requests for a running job is error 1004. In `run --batch` the
  process itself waits, also in an array, and answers the requests
  after it when the wait is over.
* **`job.cancel job=j1`** stops a job. `job.list` lists the running
  jobs and the finished ones still kept.

### Large files

A viewer shows a file of more than 256 KiB as plain text at once and
parses it in a job. A script need not know: over the
socket `doc.open` and `nav.goto` are answered when that job has ended,
so the info is that of the parsed document, and `doc.blocks` after it
gives its blocks. So it is with `ctl`, and with the lines of
`ctl --batch`, where the next line waits too. The viewer goes on with
its keys and other connections meanwhile, and there is no time limit.
`pathlamp run` has always parsed the file when it answers.

* **When the file is not parsed after all**, the answer to `doc.open`
  has the kind `text`; with `parse_failed` true the job failed, without
  it somebody cancelled the job. When somebody closes the file before
  it is parsed, the answer is error 1005: the job was cancelled.
* **`doc.reload` waits in the same way** and answers with the new
  revision, `stage` and `line`. The text it tells of was read after the
  request; when the file changes again meanwhile, that is not waited
  for. When the file cannot be read, or its job fails or is cancelled,
  the answer is an error and the old document stays.
* **While a file is read again** `doc.info` has `complete` false and
  `job` too, but the document is whole: the one from before the change.
  `doc.open` and `nav.goto` do not wait then.
* **In an array of requests** nothing is waited for, since the viewer
  answers the whole array at once: `doc.open` of a large file then has
  `complete` false and `job`, the id of the job. Send one request to a
  line instead, or wait as below.
* **A file that the reader has opened** may still be read when a script
  asks about it. The answer is then about the plain text. A script that
  needs the parsed document asks `doc.info` first; when that has the
  kind `text`, `complete` false and `job`, `job.wait` of that job returns when the
  file is parsed. (`complete` false without `job` is standard input or a
  pipe that has not ended.) `doc.open` of the same path waits too, but
  moves the reader to the start of the file.

### Events of a job

Progress and results also arrive as events: `search.progressed` and
`search.finished`, and `job.finished` for any job. A handle is short
lived, so keep its text only as long as you need it. The scripts do
not show `job.status` because the state of a job that is running is a
race between the script and the worker; its output is not the same on
each run.

## The screen as text

`view.render --raw` returns what a client would draw, as plain text,
at the size of the session (40 by 8 in the examples). This is how you
test what the screen shows. The first row is the breadcrumbs bar and
the last is the status line; both hold the path of the file, which
depends on where you keep the repository, so `render.sh` (shown
above) masks them with `sed`. The rows between are the document.

## Sessions

**Names.** A session started with `--session NAME` has that name, and
if a running session already has it, pathlamp refuses to start.
Without `--session`, the name is made from the project folder: the
last part of the project root of the first file on the command line
(as `fs.root` finds it), else of the working directory. The name
is first composed (Unicode NFC), so a folder spelled with separate
accents gives the same name as one spelled with composed letters.
Letters and digits of any script, `.`, `_` and `-` stay; every other
character (spaces, symbols, control, direction and other format
characters, accents without a letter) becomes `-`; a leading `.` or
`-` is dropped and at most 32 characters are kept, so the folder
`my project` gives `my-project` and `åtgärder` stays `åtgärder`. When that name is taken by
a running session, the next viewer is `my-project-2`, then
`my-project-3`, the first that is free; once the first viewer has
quit, its name is free again. The process id is the name only when
no other can be used. The socket is `NAME.sock` in the runtime
directory.

**Renaming.** `session.rename name=NAME` renames a running session:

```sh
pathlamp ctl --session my-project session.rename name=review
pathlamp ctl --session review session.info
```

Connections that are open stay open, and `--session review` finds the
session at once. The name of another running session is refused
(error 1003), as is a name that is not a plain file
name (1001). Programs that pathlamp starts afterwards get the new
`PATHLAMP_SESSION` and `PATHLAMP_SOCKET`; a program started before
keeps the old socket path, which no longer exists.

**Finding a session.** `pathlamp ctl` finds its session in this order:
`--socket`, `--session`, the environment variable `PATHLAMP_SOCKET`,
then the only running session. If there are several and you named
none, it fails with exit status `3` and lists their names.
`session.list` lists the running sessions, each with its `name` and
`socket`, and `root` (the project root it shows) and `current` (the
path of its current document, or null). Every session is asked at
once and given half a second to answer; one that is busy is listed
with its name and socket only. `session.info` tells you the name, the
project root, the open documents and the current place. Programs that
pathlamp starts (user commands and hooks) get `PATHLAMP_SOCKET` and
`PATHLAMP_SESSION`, so they can call back to the session that started
them.

**Telling an agent which viewer to look at.** A name is not a secret
and not a permission: any program of yours can talk to any session.
It only says which one. With several viewers open, tell the agent the
name of the one you mean, for instance "my viewer is `review`; run
`pathlamp ctl --session review sel.get` to see what I have selected".
An agent that is not told can run `pathlamp ctl session.list` and
pick the session by its `root` and `current`.

### Instructions for Codex and Claude Code

You can give both agents the same instructions for reading a selection
and showing a line in a running viewer. The examples use `pathlamp ctl`
and need no hook. Choose one of the following setups. If the files
already exist, append to them.

* **One project.** Put [AGENTS.md](../examples/agents/AGENTS.md) in
  the project root for Codex. In the same directory, put `@AGENTS.md`
  on a line of its own in [CLAUDE.md](../examples/agents/CLAUDE.md) so
  Claude Code imports it.
* **All projects.** Put the instructions in `~/.codex/AGENTS.md` and
  the line `@../.codex/AGENTS.md` in `~/.claude/CLAUDE.md`.

Both imports read the whole file. If it also contains rules meant only
for Codex, copy just the pathlamp section into Claude Code's file instead.

Try it in a project with a README. Run `pathlamp --session review README.md`
in another terminal, select a few lines and ask the agent, "What have
I selected in the review session?" Then ask it to show line 1 of the
README in the same viewer.

## User commands and hooks

A user command is an external program you declare in your
configuration, and it is then callable as `user.NAME` from keys, the
prompt and scripts. A hook binds such a program to an event:

```toml
[hooks."doc.opened"]
run    = "~/.config/pathlamp/bin/on-open.sh"
stdout = "commands"
```

So a script can be the other side of a hook. With `stdout =
"commands"`, each line the program prints is a command string, or a
JSON-RPC request, and pathlamp runs them in order. The program gets
the file, the line and the session in its environment, and large data
on stdin. The full set of fields, the modes and the safety rules are
in [`configuration.md`](configuration.md), "User commands" and
"Hooks". A hook runs with your own authority, and only your own
configuration directory can declare one.

## Python

Anything that can open a Unix socket can talk to a session. This is
not a checked script: there is no Python in the test run. It sends
one JSON-RPC line and reads one line back.

```python
import json, os, socket

path = os.path.join(os.environ["XDG_RUNTIME_DIR"], "pathlamp", "main.sock")
with socket.socket(socket.AF_UNIX) as s:
    s.connect(path)
    request = {"jsonrpc": "2.0", "id": 1, "method": "rpc.ping"}
    s.sendall((json.dumps(request) + "\n").encode())
    print(s.makefile().readline())
```

The socket path, and what a request line may hold, are in
`command-api.md`, "Discovery" and "Wire protocol".
