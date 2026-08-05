#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

report_dir="$repo_root/.cache/ci/reports/contracts"
mkdir -p "$report_dir"

{
  ./scripts/lint.sh
  ./scripts/telemetry.sh test
  ./scripts/docs.sh check
  ./scripts/proto.sh build
  python3 scripts/check_ci_workflows.py
  ./scripts/ci_selftest.sh
} 2>&1 | tee "$report_dir/test.log"

printf 'CI format-independent contract gate passed.\n'
