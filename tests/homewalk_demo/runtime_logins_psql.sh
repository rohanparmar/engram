#!/usr/bin/env bash
set -euo pipefail
input_file=""
arguments=()
while (( $# )); do
  case "$1" in
    --file)
      input_file="$2"
      shift 2
      ;;
    *)
      arguments+=("$1")
      shift
      ;;
  esac
done
if [[ -n "$input_file" ]]; then
  docker exec --interactive "$ENGRAM_RUNTIME_LOGINS_CONTAINER" psql "${arguments[@]}" < "$input_file"
else
  docker exec --interactive "$ENGRAM_RUNTIME_LOGINS_CONTAINER" psql "${arguments[@]}"
fi
