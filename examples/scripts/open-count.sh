#!/usr/bin/env bash
# Demonstrates: doc.open and doc.text against a running session, reading
# a field out of the JSON result with plain shell tools.
. "$(dirname "$0")/lib/common.sh"
start_server

opened=$(ctl doc.open path=fixtures/markdown/blocks.md)
blocks=$(printf '%s' "$opened" | sed 's/.*"blocks":\([0-9]*\).*/\1/')
echo "blocks: $blocks"

# --raw prints the string result without JSON quoting.
echo "first line: $(ctl doc.text --raw | head -n 1)"

# A command error is exit status 1 with the error object on stderr.
status=0
ctl doc.open path=fixtures/no-such-file.md 2>/dev/null || status=$?
echo "missing file: exit $status"
