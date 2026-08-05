#!/bin/sh
set -eu

# The upstream entrypoint needs exactly one privilege transition: root to the
# image's existing postgres account. Keep that boundary smaller than the
# general-purpose, stale Go-based gosu binary shipped by the pinned base image.
if [ "$#" -lt 2 ] || [ "$1" != "postgres" ]; then
  printf 'Engram gosu wrapper only permits: gosu postgres COMMAND [ARG...]\n' >&2
  exit 64
fi

shift
exec setpriv --reuid=postgres --regid=postgres --init-groups -- "$@"
