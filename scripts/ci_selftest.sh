#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

python3 tests/ci_base_selftest.py --quiet
python3 tests/ci_workflow_selftest.py --quiet
python3 tests/ci_security_selftest.py --quiet
python3 tests/security_baseline_selftest.py --quiet
python3 tests/ci_acceptance_selftest.py --quiet
python3 tests/ci_fixture_branch_selftest.py --quiet
python3 tests/property_report_selftest.py --quiet

printf 'CI positive and negative selftests passed.\n'
