#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh

printf 'Foundation test gate completed.\n'
