#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

required_files='Cargo.toml
pyproject.toml
package.json
pnpm-workspace.yaml
CMakeLists.txt
colcon.meta
justfile
scripts/bootstrap.sh
scripts/doctor.sh
scripts/format.sh
scripts/lint.sh
scripts/test.sh
docs/engineering-ledger.md
docs/repository-layout.md'

required_directories='adapters
api
benchmarks
config
crates
db
deploy
docs
examples
gen
model-plugins
proto
python
sdk
services
specs
tests
ui
validators'

failure=0

while IFS= read -r path; do
  if [ ! -f "$path" ]; then
    printf 'missing required file: %s\n' "$path" >&2
    failure=1
  fi
done <<EOF
$required_files
EOF

while IFS= read -r path; do
  if [ ! -d "$path" ]; then
    printf 'missing required directory: %s\n' "$path" >&2
    failure=1
  fi
done <<EOF
$required_directories
EOF

for script in scripts/*.sh tests/*.sh; do
  if [ ! -x "$script" ]; then
    printf 'script is not executable: %s\n' "$script" >&2
    failure=1
  fi
done

for language in rust python cpp typescript; do
  if [ ! -d "gen/$language" ]; then
    printf 'missing generated-code boundary: gen/%s\n' "$language" >&2
    failure=1
  fi
done

grep -Fq '[workspace]' Cargo.toml || failure=1
grep -Fq '[tool.uv.workspace]' pyproject.toml || failure=1
grep -Fq 'ui/*' pnpm-workspace.yaml || failure=1
grep -Fq 'CMAKE_CXX_STANDARD 20' CMakeLists.txt || failure=1

for recipe in bootstrap fmt lint test doctor; do
  if ! grep -Eq "^${recipe}:" justfile; then
    printf 'missing just recipe: %s\n' "$recipe" >&2
    failure=1
  fi
done

if [ "$failure" -ne 0 ]; then
  printf 'Repository structure check failed.\n' >&2
  exit 1
fi

printf 'Repository structure check passed.\n'
