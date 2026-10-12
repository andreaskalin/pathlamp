#!/bin/sh
# Symbols of a shell script.
#
# Definitions:
#   function greet
#   function cleanup
#   function main
NAME=world

greet() {
    echo "hello $1"
}

function cleanup {
    rm -f "$TMPFILE"
}

main() {
    greet "$NAME"
    cleanup
}

main "$@"
