#!/usr/bin/env bash
set -euo pipefail

actual_head="$(git -c safe.directory=/workspace -C /workspace rev-parse --verify HEAD)"
expected_head="${ENGRAM_EXPECTED_HEAD:-}"

if [[ -n "$expected_head" && "$actual_head" != "$expected_head" ]]; then
  printf 'Migration source mismatch: container HEAD %s != host HEAD %s\n' \
    "$actual_head" "$expected_head" >&2
  exit 70
fi

printf 'Migration source HEAD: %s\n' "$actual_head"
exec "$@"
