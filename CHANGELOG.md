# Changelog

What a user notices in each version of pathlamp, newest first.

## 0.3.0 (not released)

* **Your settings, bookmarks, visited files and search history from 0.2.2 are read as they are.** No setting and no
  command is renamed or gone. The symbol index is made anew: until `sym.index` has run again,
  `pathlamp run sym.search` answers from nothing, with `complete: false`. The viewer indexes by itself when you ask for a
  definition. What follows is what works differently with the same files.
* **A damaged file of bookmarks, visited files or search history is no longer written over.** One that cannot be
  parsed is kept as `<name>.json.damaged` and the status line says where; one that cannot be read stays as it is, and
  the `bookmark.*` commands say why. A write that fails is told of too. 0.2.2 and older took such a file as empty and
  replaced it, and said nothing of a write that failed.
* **Two viewers in one project no longer lose each other's bookmarks, visited files and searches.** Each command reads
  the file anew, and a write adds only what its own viewer did, so what you set or delete in one is so in the other at
  its next command. 0.2.2 and older wrote the whole list they had in memory, and the last to write won.
* **The diagrams, formulas and images of a markdown file are drawn**, where the terminal can show them (diagrams are
  text and need no more than any terminal). To see the source as before, set `view.draw = false`; `view.images = false`
  turns off the images alone. 0.2.2 knows neither setting and says so if you go back to it.
* **`S` sends what is selected to another pane**, in all three key profiles (`view.send`; see
  `docs/configuration.md`). A key of your own on `S` stays yours.
* **In the less profile `enter` follows a link and opens an entry of a list**, and `tab` and `shift-tab` select the
  links on the screen. Where there is nothing to follow, `enter` is a line down as before. For a line down always, put
  `"enter" = "view.scroll unit=line"` under `[keys.link]`.
* **A list of search results is wrapped also with `view.wrap = false`** (`-S`). `W` cuts it to one row for each result.
* **A send template gets `{selection}` without its last line end where the template goes on with one**, so that whole
  lines are followed by one blank line and not two. A template of your own that relied on the second blank line needs
  one more `\n` after `{selection}`.
* **Lines selected with `V` are sent and copied whole.** In a narrow window `V` marks one row of a long line, and `S` or
  `y` took only that row, cut in the middle of a word. Now they take every line of the file that a marked row shows a
  part of, from its start to its end. In the record view they take each value marked whole. A triple click counts as
  `V`, also when you drag on from it, but without the last line end, so that a command pasted into a shell does not run by
  itself (`sel.set` takes a `mode` for a script to do the same). A selection by characters,
  a double click or a drag is taken as marked, and so are the rows of a formatted JSON or XML file. A script finds the
  lines at `taken` in what `sel.get` answers; a declared command with `stdin = "selection"` gets them too.
* **A click that only brings you back to the viewer leaves your selection as it is.** When you marked lines, went to
  another pane and came back with a click, the selection could reach to where you had clicked, and the next `S` sent
  something else than you had marked. Now such a click does nothing else than bring you back, also when nothing is
  selected. The click after it ends the selection, also one made with `v` or `V`, which it used to extend; the
  cursor then goes where you clicked. Inside tmux, and in a terminal that does not tell which pane has the focus, a
  click leaves the selection as it is; `esc` ends it.
* **`&` with an empty line shows the whole file again, as in `less`.** It closed the prompt and left the filtered list.
  Now it goes to the file, at the line you were on in the list, however many filters you had made on top of each other;
  `left` goes back to the list. The entries of a list filtered twice now open the file too.
* **`doc.links` takes a `range`** and lists the links there, as its documentation said it would.
* **In the less profile `y` copies what you selected with the mouse.** It scrolled a line up and copied nothing. Now
  `y` copies a selection and `esc` ends it, as in the vi profile. With a selection `esc` does only that: press it
  again for `esc u`, `esc v` and the other `esc` keys. `v` opens the editor, as in `less`.
* **A hit opens its file, whatever the file is called.** Enter in a list of results, and `pathlamp FILE:LINE`, failed
  or opened another file for names such as `c#/a.txt` or `My%20notes.md`. In a markdown link, `%23` and `%3A` are now
  a `#` and a `:` of the file's name, no longer the start of a heading or a line.
* **Ignore files are read as git reads them**, a `.ignore` too. `{a,b}` is the name of a file and leaves out neither `a`
  nor `b`, a tab at the end of a line belongs to the rule, and a rule after a line that is not UTF-8 holds. A line `*.{o,a}`,
  which left out both kinds, is to be written as two lines. What still differs from git is in `docs/configuration.md`.
* **`fs.list` with `ignore=true` is a job**, so that a project with many or slow ignore files does not hold up the
  viewer, and `job.cancel` ends it. A script that uses it has to change: it gets `{"job":"j1","state":"running"}` where
  it got `entries`. On the command line, add `--wait`: `pathlamp run --wait fs.list path=. ignore=true` prints
  `{"entries":[...]}` as before. A program that talks to the socket asks `job.wait` for the result. Without `ignore`
  the answer comes at once, as before, and a `path` that cannot be listed is an error at once in both.
* **A search or a finder that you cancel stops also among files that the ignore files leave out.** It went on until it
  came to a file that they do not, which could take seconds in a directory with many of them.
* **Lines read straight from the control socket are safe to print.** A program that reads the socket itself and prints
  the raw lines got DEL, C1 controls, bidi controls and tag characters unescaped: those of a viewed file in the answers
  of `job.wait` and in events, and its own in the answers of `events.subscribe` and `events.unsubscribe`. `pathlamp ctl`
  was not affected. Now all of them are escaped.
* **Messages about a session or its socket are safe to print.** A session name or a path
  that holds control characters was written to standard error as it was, and could clear or colour your terminal.

## 0.2.2 (2026-12-28)

* **A named pipe that you open by its path no longer stops the viewer.** pathlamp took its own reading of the pipe for a
  change of the file, read it again and waited for another writer, and no key ended the viewer. This was so in all
  versions before. Now a pipe is read once, and `doc.reload` of it is an error (1003 `doc.unreadable`).

**A known fault that remains in 0.2.2:** a small markdown file can use up the memory with a table that has one very wide
cell, about 1.3 GB for 128 KB and 5 GB for 256 KB. It comes mended with 0.3. Until then, do not open markdown files you do
not trust without a memory limit (`ulimit -v`).

## 0.2.1 (2026-12-27, not on crates.io: 0.2.2 has all of it)

A security fix. All versions from 0.1.0 to 0.2.0 have the faults with git and with a project's settings files. If you
open files of projects that others wrote, update, above all if you use `git.status`, `git.diff`, `git.blame` or
`git.show` there. The mends were tried on Linux and macOS;
on Windows the one of git was tried with an unpacked folder.

* **Asking git about a file no longer runs a program that the project chose.** A project can name programs in a git
  configuration of its own: in the `.git` of a folder that was unpacked from an archive, in a submodule, or in a
  directory that has the files of a bare repository, which `git clone` brings along. When you asked pathlamp for
  `git.status`, `git.diff`, `git.blame` or `git.show` there, git ran such a program, with your rights. For the change
  marks it did so again each time a file of that repository was opened or reloaded later in the session. Opening
  files without having asked git ran nothing. Now pathlamp asks git first what the project's own configuration sets,
  and switches off all that is not known to be harmless; no hook is run and nothing is fetched. What you may notice:
  * A `filter` that only the project's configuration names does not run, so a diff may show a short pointer in the
    place of a large file, or the whole file as changed. What your own configuration names, such as Git LFS, runs as
    before.
  * A submodule is listed when it is at another commit, and no longer for changes inside it.
  * A directory that has the files of a bare repository but no `.git` is no repository; name it in `GIT_DIR` to look
    into it.
  * The git commands need git 2.26 or later, and 2.31 or later where a project sets something that must be switched
    off. With an older git, and when git does not answer what is configured, the command ends with an error
    (1000 `git.failed`) and git does no more.
  * A project can still make git wait, with a named pipe in the place of a file that git reads. Nothing is run then.
    Cancel the job.
* **A project's settings files can no longer use up the computer's memory or stop pathlamp.** pathlamp reads
  `.editorconfig`, `.gitignore`, `.ignore` and `.git/info/exclude` of a project without being asked. Each of them can
  be a link to a device without an end, a pipe, or very large, and pathlamp read whatever it was, to its end: it took
  memory until the system stopped it, or waited for ever, as soon as a file beside it was opened or the project was
  searched. This fault leaked nothing and ran nothing. Now such a file is read only when it is a regular file of at
  most 128 KiB, with a limit for several together (`docs/configuration.md`). One that is left out is named in the
  status line of the viewer, and on standard error elsewhere; so is one that is there and cannot be read, for want of
  permission or because another program keeps it to itself.
* **An `.editorconfig` with patterns made to be slow no longer stops pathlamp.** A small file could hold it for ever,
  take hundreds of megabytes or make it crash. pathlamp now matches the patterns itself, in a time that the size of
  the file bounds. Sections now hold that were passed over by mistake, such as `[src/*/x.rs]`, `[?/x]`, `[!a]` and
  `[part-{1..3}]`, and `[\]` is for no file instead of every file.
* **An ignore file with rules made to be costly no longer stops a search or takes the memory.** One file of 128 KiB
  could take many gigabytes, and one rule too many made all rules of its file count for nothing, without a word. Now
  the first 2,000 rules with a wildcard (`*`, `?`, `[` or `{`) of a file hold, and the first 4,000 that are in force
  in one directory. Rules without a wildcard hold in any number. A line that is longer than 4,096 bytes or opens more
  than 32 braces is no rule; many thousands of braces made pathlamp crash. When a part of a file is left out, pathlamp
  says so, as it does for a whole file.
* **A `tags` file can no longer stop pathlamp or take the memory.** A line without an end held it, a tag that named a
  huge file had that file read whole, and a name very many times on one line took minutes. Now a question reads at
  most 8 MiB of the `tags` file, source files of at most 8 MiB each (2 MiB to look for a pattern), and at most 32 MiB
  of them together. What is above gives no answer from `tags`, and is said to be left out; so is a `tags` file that is
  a pipe, a socket or a device, or may not be read. A sorted `tags` file may have any size, as before. One above 8 MiB
  that is not sorted never gave an answer, and now pathlamp says so.
* `sym.callers` and `sym.callees` answer soon in a file with very many calls. The time grew with the square of them.
* **A link to a named pipe no longer stops the viewer.** Following such a link in a document, Enter on a pipe in a
  directory list, the step to the next file of a directory and `doc.links` with `check=true` waited for ever, and a
  preview of a pipe never came. Now the answer is an error that says what it is
  (1003 `doc.unreadable`), for a socket and a device too, and nothing is opened. `doc.links` with `check=true` says
  `broken` of such a link, and the step to the next file of a directory passes over a pipe. A pipe whose path you type
  is read as before.
* A file that says it is empty and never ends, such as `/proc/self/pagemap`, is refused with an error.
* **A small markdown file can no longer take gigabytes of memory because of a table.** Short rows of a table are
  filled up with empty cells, and pathlamp now does that only as long as there are not very many of them for the
  size of the file. A file whose tables lack more than 500,000 cells together is shown as it is written, in one
  code block, so it has no headings, links or outline. The message line, or `pathlamp render` on standard error,
  says so. Cells that are there do not count, however large the table is, but some lines right after a table
  count as short rows of it if no empty line is between.
* **A markdown file with very deep nesting can no longer keep pathlamp busy without end.** At most 16 quotes and
  list levels are drawn inside each other. Deep indent counts too, two columns as one level, so a list that is
  indented by four columns or by tabs has at most 8 levels. What is nested deeper is shown as text with its marks;
  before, text more than 100 levels deep was left out.
* **A small CSV file can no longer take hundreds of megabytes or more.** One very wide row beside many short ones had
  every row filled up to that width. Now a row is drawn as far as it has cells.
* A code block at the very start of a file with a byte order mark no longer loses a space at the start of its
  lines.
* `fs.classify` answers for a named pipe, a socket and a device with an error that says what it is
  (1003 `fs.unreadable`). It waited for ever on a pipe.
* A configuration file of your own that is a pipe, a socket or a device is reported like other faults in the
  configuration, and is not opened. `/dev/null` is an empty one.
* The symbol index leaves out files over 8 MiB, as a project search does.
* Building pathlamp needs Rust 1.90. The documents said 1.88, with which the build failed.
