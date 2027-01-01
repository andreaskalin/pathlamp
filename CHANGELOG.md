# Changelog

What a user notices in each version of pathlamp, newest first.

## 0.2.4 (not released)

A security fix for Windows. All versions before have the fault. If you use pathlamp on Windows in folders that others
made, such as an unpacked archive or a shared disk, update. Linux and macOS do not have it.

* **On Windows a link in a folder no longer makes pathlamp contact another computer before you open it.** A symbolic
  link or a junction can lead to a folder on a server. pathlamp looked through such links by itself, when it opened a
  document in the folder or listed it, and Windows then contacts that server and normally offers to sign you in: the
  server learns that you were there, your user name, and an answer from which a weak password can be guessed. No file
  was sent, and no program was run. Now pathlamp reads what a link says before it looks behind it, and follows none to
  another server until you open it. A listing shows where it leads.

  What you may notice on Windows: git is not started for a project whose `.git` is, or names, a repository on another
  server than the project's; an `.editorconfig`, `.gitignore` or `tags` file behind such a link is left out, and you are
  told; the same goes for a link of which pathlamp cannot tell where it leads. Links that stay on your computer, or on
  the server that the project is on, work as before. Not covered is what git itself follows once you have asked
  pathlamp about a project's git: links and names inside a `.git` directory, and the `.git` of folders below the
  project. Nor is, in every case, a file or a folder that somebody replaces with such a link while you have it open.
  See `docs/configuration.md`.

Also new, as text only: instructions that you can give to Codex or Claude Code, so that the agent shows you code in the
pathlamp you have open. They are in `examples/agents/`, and `docs/scripting-guide.md` says how to use them. Thanks to
bernhauser on GitHub, who wrote them.

## 0.2.3 (2026-12-31)

A security fix. All versions before have the fault. If you open files with `pathlamp *` in folders that others made, such
as an unpacked archive or a cloned project, update.

* **File names are no longer taken for options or commands.** With `pathlamp *` the shell gives pathlamp the names of
  the files, and pathlamp could read them as an option, or as a subcommand and its command. Whoever made the folder could
  so have a program run with your rights, either as soon as the viewer opened, or in another pathlamp that you had open.
  You had to run `pathlamp *` there, or another pattern such as `*/*`; opening its files by name, or the folder itself,
  was safe. Now pathlamp stops with status 2 before it reads anything, and says which names it means, when
  * an argument that starts with a `-` is also the name of a file in the working directory, or
  * after `run` or `ctl`, both that word and the command are names of files there.

  To open such files write `pathlamp ./*`, and `./*/*` for `*/*`. With an older version write it always.

  What you may notice: an option or a command that you do mean is refused in a folder that has files of the same
  names, or that you may not enter; start pathlamp in another directory then. Not covered are names that another
  program lists, also of this folder, as in `pathlamp $(ls)` or with `xargs`: pathlamp cannot always tell them from
  what you typed. Put `--` before them.

## 0.2.2 (2026-12-28)

* **A named pipe that you open by its path no longer stops the viewer.** pathlamp took its own reading of the pipe for a
  change of the file, read it again and waited for another writer, and no key ended the viewer. This was so in all
  versions before. Now a pipe is read once, and `doc.reload` of it is an error (1003 `doc.unreadable`).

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
