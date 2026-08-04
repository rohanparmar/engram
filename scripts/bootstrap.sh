#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

printf 'Validating the Engram local toolchain...\n'
ENGRAM_DOCTOR_STRICT=1 "$script_dir/doctor.sh"
printf '\nFoundation bootstrap complete. Version pinning and lockfiles are owned by M0-002.\n'
