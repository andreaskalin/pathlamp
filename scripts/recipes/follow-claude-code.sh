#!/bin/sh
# Claude Code PostToolUse hook: after an Edit or Write, tell the running
# pathlamp session to go to the edited file and line.
#
# Reads the hook's JSON payload on standard input and runs
#   pathlamp ctl nav.goto --json '{"path": FILE, "line": LINE}'
# Needs `jq`. The payload is untrusted text, so nothing from it is ever
# a shell word that is split, a glob, an option or a KEY=VALUE: values
# are read into variables, quoted at every use, and reach pathlamp as
# one JSON object built by jq.
#
# The hook never blocks the agent: whatever goes wrong (no jq, no
# pathlamp, no session, a payload without a file, a file pathlamp
# will not open) the exit status is 0.
set -eu

command -v jq >/dev/null 2>&1 || exit 0
command -v pathlamp >/dev/null 2>&1 || exit 0

payload=$(cat) || exit 0

# jq -j prints without a newline, and the trailing x keeps the shell
# from stripping a newline that ends the value.
field() {
    printf '%s' "$payload" | jq -j "$1"'
        | ., "x"' 2>/dev/null || return 1
}

file=$(field '(.tool_input.file_path | strings) // empty') || exit 0
file=${file%x}
[ -n "$file" ] || exit 0
case $file in
/*) ;;
*) file=$PWD/$file ;;
esac
[ -f "$file" ] || exit 0

# The line, first from the patch the agent reports, else from where the
# new text starts in the file, else line 1 (a Write has no new_string).
# newStart is where the hunk starts, and a hunk begins with up to three
# lines of context, so the edit is below the leading lines that start
# with a space. Without a list of lines, it is newStart itself.
line=$(field '.tool_response.structuredPatch[0] as $h
    | [$h.newStart? | select(type == "number" and . >= 1 and . == floor)][0] as $start
    | if $start == null then empty else
        ($h.lines? | if type == "array" and all(.[]; type == "string") then . else [] end
            | reduce .[] as $l ({n: 0, done: false};
                if .done then .
                elif ($l | startswith(" ")) then .n += 1
                else .done = true end)
            | .n) as $context
        | $start + $context | tostring
      end') || line=x
line=${line%x}
case $line in
'' | *[!0-9]*) line= ;;
esac

if [ -z "$line" ]; then
    new=$(field '(.tool_input.new_string | strings) // empty') || new=x
    new=${new%x}
    newline='
'
    first=${new%%"$newline"*}
    if [ -n "$first" ]; then
        hit=$(grep -nF -e "$first" -- "$file" 2>/dev/null | head -n 1) || hit=
        case $hit in
        [0-9]*:*) line=${hit%%:*} ;;
        esac
    fi
fi
[ -n "$line" ] || line=1

params=$(jq -n --arg path "$file" --argjson line "$line" '{path: $path, line: $line}') || exit 0
pathlamp ctl nav.goto --json "$params" >/dev/null 2>&1 || true
exit 0
