#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

manifest="services/hub/fuzz/Cargo.toml"
lockfile="services/hub/fuzz/Cargo.lock"
target="append_events_malformed"
mode="${1:-check}"

lint() {
  cargo fmt --manifest-path "$manifest" -- --check
  cargo clippy --locked --manifest-path "$manifest" --bin "$target" -- -D warnings
}

check_lock() {
  local before
  local after
  before="$(git hash-object --no-filters -- "$lockfile")"
  cargo metadata --locked --manifest-path "$manifest" --format-version 1 >/dev/null
  after="$(git hash-object --no-filters -- "$lockfile")"
  if [ "$before" != "$after" ]; then
    printf '%s changed during locked metadata validation.\n' "$lockfile" >&2
    return 1
  fi
}

test_build() {
  cargo check --locked --manifest-path "$manifest" --bin "$target"
}

case "$mode" in
  lint)
    lint
    ;;
  lock)
    check_lock
    ;;
  test)
    test_build
    ;;
  check)
    lint
    check_lock
    test_build
    ;;
  *)
    printf 'Usage: %s {lint|lock|test|check}\n' "$0" >&2
    exit 2
    ;;
esac

printf 'Hub append fuzz %s gate passed.\n' "$mode"
