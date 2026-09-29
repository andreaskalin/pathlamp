We've discussed a tool for viewing files while doing agentic coding. Summary by fable here:
@idea-review.md

I want a detailed plan for the project. You may make independent decisions on the way.
Humans do not like to make big planning upfront these days, but you are an AI and can do it in less time.
I will use the plan not just for implementation, but also as a feasibility study of sorts.
You may use web search freely.
There is no need to use brainstorming, but do chat with me to clarify intents or other issues.

What I like with markless:

* Excellent formatting
* Excellent dyntax highlighting not only of md, but also of code
* Navigating links and directories
* Open side pane with TOC or directories with a simple key press
* Mouse support. In terminal!
* Edit mode
* ...

What I don't like as much:

* No navigation history. I cannot go to previous place.
* Navigate only first 9 links
* No search in TOC or directory pane
* No suspend to background with ctrl-z
* shift-B opens directory, but does not close; inconsistent with T/t
* left arrow/h in dir view does not focus on the dir we just left, but rather the 1st file

What I like with helix:

* language support
* good for (neo)vi(m) users
* edit mode, with advanced features such as multiple cursors
* debugger
* space for kind of menu; completion in command mode (:)
* 

What I like less:

* I like bash and emacs like autocomplete better (expand part of word, not tab through alternatives)
* Not built for navigating/exploring a project with md and source code files as first objective
* Feels like vi, but { and } don't appear to work for jumping a paragraph
* For our pursposes, it is primarily an editor, while we want to focus on *navigation*!

What I like with vscode:

* can access remote over ssh
* support for many languages via plugins
* support for markdown, with preview
* Debugging
* Code navigation
* Call hierarchy (although it does not always work)
* Agent integration; not just autocomplete, but I can ask to refactor a large function I have in front of me
* Syntax highlighting
* Often recover ssh sessions after suspend

What I have issues with:

* Very heavy
* Does everything, integrated, not very Uni\*x.
* Needs to load a server on ssh access
* Not TUI
* Occasionally does not recover ssh sessions after suspend
* For our pursposes, it is an IDE, while we want to focus on *navigation*!

What I want, or at least want to discuss:

* Keyboard first, mouse supported
* Search in (plan, cs/ci, word/part, regex)
  * Current document
  * Subtree
  * All files of certain types
  * All text files (i.e. not e.g. so/dll/pyc)
  * (There'd not be an equivalent to "open fileS", but perhaps "visited files"?)
* Navigation
  * Directory or TOC view, like marlkess, but more consistent
  * Navigation history, including position in file or directory. Both back and forth.
  * Breadcrumbs view (can be hidden)
  * Navigation history view
  * Navigate links by keyboard
  * Navigate links by mouse (if supported by terminal)
  * Identify symbols in code files for navigation
  * Identify symbols and file names in md files (and perhaps also i code comments) for navigation
  * Back/forward in file by line, paragraph, half screen, full screen, %, top/bottom
  * Navigate by incremental search in file
* UI
  * markdown presented as in markless
  * syntax highlighting
  * sane tab presentation.
  * perhaps read .editorconfig
  * Open/close side pane for toc and dir to optimise screen utilisation
  * Indicate current line
* Key bindings
  * vi to start with
  * emacs next step
  * then configurable as stacked profiles
* Primary interface is terminal. Compatibility:
  * kitty
  * ssh
  * mosh
  * eternal terminal
  * tmux
  * zellij
* Web interface addon
* LSP
* Investigate potential benefits of codegraph and ctags/etags
* Future
  * Markdown editor
  * Integration to web shell (see ../web-shell)
  * Send ... as input to other kitty terminal, e.g. running claude code? E.g. "refactor this method...".
  * Debugger?

General:

* Development with superpowers, orchestrated by opus
* TDD detroit style (outside-in)
* Scriptable
  * All levels accessible by script (same principle as e-lisp). Granular on low level, less so closer to the ui.
  * when building outside-in, the first thing to test is script access to a feature/functionality
  * In other projects, I've used ts as script language so as no have to invent a new language. This choice depends on dev stack.
* Strict respect for licenses, of course
* SRP; each module does one thing and does it well.
* This one is a bit vague, but, as a general principle, the more unix feel we can get regarding doing one thing well and integrate with other things, the better.
  * For one thing, we do not need to implement a terminal, ssh connection, or terminal multiplexer.
  * Modules have clean interfaces.
  * The script engine can combine modules where it makes sense.

