#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
probe_root="$(mktemp -d "${TMPDIR:-/tmp}/engram-lock-drift.XXXXXX")"
trap 'rm -rf "$probe_root"' EXIT

mkdir -p "$probe_root/cargo/probe/src" "$probe_root/python" "$probe_root/pnpm"

cp "$repo_root/Cargo.lock" "$probe_root/cargo/Cargo.lock"
printf '[workspace]\nresolver = "2"\nmembers = ["probe"]\n' > "$probe_root/cargo/Cargo.toml"
printf '[package]\nname = "lock-drift-probe"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\nanyhow = "1"\n' > "$probe_root/cargo/probe/Cargo.toml"
printf 'fn main() {}\n' > "$probe_root/cargo/probe/src/main.rs"
if cargo metadata --manifest-path "$probe_root/cargo/Cargo.toml" --locked \
  --format-version 1 >/dev/null 2>&1; then
  printf 'Cargo accepted a manifest that is absent from its lockfile.\n' >&2
  exit 1
fi

cp "$repo_root/uv.lock" "$probe_root/python/uv.lock"
printf '[project]\nname = "lock-drift-probe"\nversion = "0.0.0"\nrequires-python = ">=3.12,<3.13"\ndependencies = ["idna==3.10"]\n' \
  > "$probe_root/python/pyproject.toml"
if uv lock --check --project "$probe_root/python" >/dev/null 2>&1; then
  printf 'uv accepted a manifest that is absent from its lockfile.\n' >&2
  exit 1
fi

cp "$repo_root/package.json" "$probe_root/pnpm/package.json"
cp "$repo_root/pnpm-lock.yaml" "$probe_root/pnpm/pnpm-lock.yaml"
node -e 'const fs=require("node:fs"); const p=process.argv[1]; const j=JSON.parse(fs.readFileSync(p)); j.dependencies={"is-even":"1.0.0"}; fs.writeFileSync(p, JSON.stringify(j, null, 2)+"\n")' \
  "$probe_root/pnpm/package.json"
if pnpm --dir "$probe_root/pnpm" install --frozen-lockfile --lockfile-only \
  --ignore-scripts >/dev/null 2>&1; then
  printf 'pnpm accepted a manifest that is absent from its lockfile.\n' >&2
  exit 1
fi

printf 'Cargo, uv, and pnpm lockfile drift rejection passed.\n'
