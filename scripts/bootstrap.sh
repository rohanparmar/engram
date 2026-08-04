#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

printf 'Bootstrapping the exact Engram toolchain...\n'
"$script_dir/mise.sh" trust --yes "$repo_root/mise.toml"
"$script_dir/mise.sh" install --yes --locked

"$script_dir/mise.sh" exec node@24.19.0 -- corepack enable pnpm
"$script_dir/mise.sh" exec node@24.19.0 -- corepack install

printf '\nValidating lockfiles and installed versions...\n'
"$script_dir/check-lockfiles.sh"
"$script_dir/check-container-digests.sh"
ENGRAM_DOCTOR_STRICT=1 "$script_dir/doctor.sh"

printf '\nEngram toolchain bootstrap complete.\n'
