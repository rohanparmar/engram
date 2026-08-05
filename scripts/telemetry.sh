#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

export PYTHONPATH="$repo_root/python${PYTHONPATH:+:$PYTHONPATH}"

lint() {
  cargo fmt --all --check
  cargo clippy --locked -p engram-telemetry --all-targets --all-features -- -D warnings
  uv run --frozen --group ci ruff check \
    python/engram/telemetry \
    services/hello-telemetry/main.py \
    tests/collector_hostile_fixture.py \
    tests/telemetry_contracts.py
  uv run --frozen python tests/telemetry_contracts.py
}

test_telemetry() {
  cargo test --locked -p engram-telemetry --all-features
  uv run --frozen python -m unittest discover \
    --start-directory python/engram/telemetry/tests \
    --pattern 'test_*.py' \
    --verbose
}

runtime_telemetry() {
  ./tests/telemetry_transport_runtime.sh
}

case "${1:-check}" in
  lint)
    lint
    ;;
  test)
    test_telemetry
    ;;
  check)
    lint
    test_telemetry
    ;;
  runtime)
    runtime_telemetry
    ;;
  *)
    printf 'Usage: %s {lint|test|check|runtime}\n' "$0" >&2
    exit 2
    ;;
esac

printf 'Telemetry %s completed.\n' "${1:-check}"
