# Changelog

What a user notices in each version of pathlamp, newest first.

## 0.2.1 (not published yet)

A security fix. If you open files of repositories that others wrote, update.

* **A project can no longer make pathlamp use up the computer's memory.** pathlamp reads `.editorconfig`,
  `.gitignore`, `.ignore` and `.git/info/exclude` of a project without being asked. In a repository each of
  them can be a link to something else, or very large, and pathlamp read whatever it was, to its end. A link
  to a device without an end made it take memory until the system stopped it, as soon as a file beside it was
  opened or the project was searched. Nothing was leaked and nothing was run. Now such a file is read only when
  it is a regular file of at most 1 MiB; anything else counts as not there.
* `fs.classify` answers for a named pipe, a socket and a device with an error that says what it is
  (1003 `fs.unreadable`). It waited for ever on a pipe.
