#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
migrations_dir="${1:-$repo_root/db/migrations}"
python_bin="${ENGRAM_PYTHON_BIN:-python3}"

"$python_bin" "$repo_root/scripts/check_migration_sources.py" "$migrations_dir"
