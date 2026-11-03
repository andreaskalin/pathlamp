#!/usr/bin/env bash
# Demonstrates: the typed examples of docs/user-guide.md. Each command
# line of a `# examples/scripts/user-guide.sh` block there is a line
# here, and each output line the guide shows is in user-guide.expected.
# No server is needed, and an empty configuration is used so that the
# reader's own keys cannot change what is printed.
. "$(dirname "$0")/lib/common.sh"
export CODELESS_CONFIG=/dev/null
unset CODELESS

# The headings of a file, as a script reads them (the slug of each).
codeless run doc.outline path=fixtures/markdown/outline.md | grep -o '"slug":"[^"]*"' | head -n 3

# The same file, laid out as text, 40 columns wide.
codeless render --width 40 fixtures/markdown/outline.md | head -n 6

# The key `t` is a command: ask which key runs `pane.toggle name=toc`.
codeless run keys.effective context=document | grep -o '"command":"pane.toggle name=toc"[^}]*"keys":"[^"]*"'
