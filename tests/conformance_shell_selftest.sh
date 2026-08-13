#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
outside="$(mktemp -d "$temp_parent/engram-conformance-cache.XXXXXX")"
link="$repo_root/.cache/conformance-cache-link.$$"

cleanup() {
  rm -f "$link"
  python3 "$repo_root/scripts/remove_temp_dir.py" \
    --target "$outside" \
    --allowed-parent "$temp_parent" \
    --required-prefix engram-conformance-cache.
}
trap cleanup EXIT

expect_containment_rejection() {
  label="$1"
  candidate="$2"
  if output="$(
    ENGRAM_CONFORMANCE_CACHE_DIR="$candidate" \
      "$repo_root/scripts/conformance.sh" lint 2>&1
  )"; then
    printf '%s cache escape unexpectedly passed.\n' "$label" >&2
    exit 1
  fi
  if ! grep -Fq 'must resolve beneath' <<< "$output"; then
    printf '%s failed for an unexpected reason:\n%s\n' "$label" "$output" >&2
    exit 1
  fi
}

expect_containment_rejection \
  'lexical parent traversal' "$repo_root/.cache/../conformance-escape"

if [ -e "$link" ] || [ -L "$link" ]; then
  printf 'selftest cache link already exists: %s\n' "$link" >&2
  exit 1
fi
ln -s "$outside" "$link"
expect_containment_rejection 'symlink escape' "$link"

printf 'Conformance cache containment selftests passed.\n'
