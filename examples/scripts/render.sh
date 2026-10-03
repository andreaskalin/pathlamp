#!/usr/bin/env bash
# Demonstrates: doc.open followed by view.render, the screen as text
# (here 40 columns by 8 rows), and codeless run, which needs no server.
. "$(dirname "$0")/lib/common.sh"
start_server

ctl doc.open path=fixtures/markdown/blocks.md >/dev/null
ctl view.render --raw

echo "--- without a server"
codeless run doc.open path=fixtures/markdown/links.md | plain
