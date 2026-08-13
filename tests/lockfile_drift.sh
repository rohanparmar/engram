#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
probe_root="$(mktemp -d "$temp_parent/engram-lock-drift.XXXXXX")"
trap 'python3 "$repo_root/scripts/remove_temp_dir.py" --target "$probe_root" --allowed-parent "$temp_parent" --required-prefix engram-lock-drift.' EXIT

expect_failure() {
  label="$1"
  expected_pattern="$2"
  shift 2

  if output="$("$@" 2>&1)"; then
    printf '%s accepted a manifest that is absent from its lockfile.\n' "$label" >&2
    exit 1
  fi
  if ! printf '%s\n' "$output" | grep -Eiq "$expected_pattern"; then
    printf '%s failed for an unexpected reason:\n%s\n' "$label" "$output" >&2
    exit 1
  fi
}

mkdir -p "$probe_root/cargo/probe/src" "$probe_root/python" "$probe_root/pnpm"

cp "$repo_root/Cargo.lock" "$probe_root/cargo/Cargo.lock"
printf '[workspace]\nresolver = "2"\nmembers = ["probe"]\n' > "$probe_root/cargo/Cargo.toml"
printf '[package]\nname = "lock-drift-probe"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\nanyhow = "1"\n' > "$probe_root/cargo/probe/Cargo.toml"
printf 'fn main() {}\n' > "$probe_root/cargo/probe/src/main.rs"
expect_failure Cargo 'cannot update the lock file.*--locked was passed|lock file.*needs to be updated' \
  cargo metadata --manifest-path "$probe_root/cargo/Cargo.toml" --locked \
  --format-version 1

cp "$repo_root/uv.lock" "$probe_root/python/uv.lock"
printf '[project]\nname = "lock-drift-probe"\nversion = "0.0.0"\nrequires-python = ">=3.12,<3.13"\ndependencies = ["idna==3.10"]\n' \
  > "$probe_root/python/pyproject.toml"
expect_failure uv 'lockfile.*needs to be updated|lock.*out of date' \
  uv lock --check --project "$probe_root/python"

cp "$repo_root/package.json" "$probe_root/pnpm/package.json"
cp "$repo_root/pnpm-lock.yaml" "$probe_root/pnpm/pnpm-lock.yaml"
node -e 'const fs=require("node:fs"); const p=process.argv[1]; const j=JSON.parse(fs.readFileSync(p)); j.dependencies={"is-even":"1.0.0"}; fs.writeFileSync(p, JSON.stringify(j, null, 2)+"\n")' \
  "$probe_root/pnpm/package.json"
expect_failure pnpm 'ERR_PNPM_OUTDATED_LOCKFILE|frozen-lockfile.*outdated' \
  pnpm --dir "$probe_root/pnpm" install --frozen-lockfile --lockfile-only \
  --ignore-scripts

printf 'Cargo, uv, and pnpm lockfile drift rejection passed.\n'
