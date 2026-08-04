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

mise_root="$("$script_dir/mise.sh" --print-root)"
receipt="$mise_root/engram-toolchain.env"
mkdir -p "$mise_root"
receipt_temporary="$(mktemp "$receipt.XXXXXX")"
trap 'rm -f "$receipt_temporary"' EXIT
"$script_dir/mise.sh" env --shell bash > "$receipt_temporary"
{
  printf 'export COREPACK_HOME=%q\n' "$mise_root/corepack"
  printf 'export ENGRAM_MISE_BIN=%q\n' "$("$script_dir/mise.sh" --print-path)"
  printf 'export ENGRAM_MISE_ROOT=%q\n' "$mise_root"
} >> "$receipt_temporary"
chmod 0600 "$receipt_temporary"
mv "$receipt_temporary" "$receipt"
trap - EXIT

ENGRAM_DOCTOR_STRICT=1 "$script_dir/doctor.sh"

printf '\nEngram toolchain bootstrap complete.\n'
