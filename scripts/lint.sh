#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

compose_shell_scripts=(
  deploy/compose/migrator/run.sh
  deploy/compose/temporal/setup-postgres.sh
)
bash -n scripts/*.sh tests/*.sh "${compose_shell_scripts[@]}"
shellcheck scripts/*.sh tests/*.sh "${compose_shell_scripts[@]}"
just --fmt --check
python3 -c 'import pathlib, tomllib; tomllib.loads(pathlib.Path("pyproject.toml").read_text())'
python3 -c 'import ast, pathlib; [ast.parse(pathlib.Path(path).read_text()) for path in ("scripts/check_docs_links.py", "scripts/check_migration_sources.py", "scripts/generate_docs_reference.py", "tests/compose_contracts.py", "tests/docs_link_selftest.py", "tests/docs_reference_selftest.py", "tests/proto_contracts.py", "tests/proto_contracts_selftest.py")]'
node -e 'JSON.parse(require("node:fs").readFileSync("package.json", "utf8")); JSON.parse(require("node:fs").readFileSync("colcon.meta", "utf8"));'
python3 tests/toolchain_conformance.py
./scripts/check-container-digests.sh
./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh
./scripts/docs.sh links
./scripts/proto.sh lint
./scripts/db.sh verify-source
./tests/migration_safety_selftest.sh
python3 tests/compose_contracts.py
./tests/dev_reset_scope.sh
git diff HEAD --check

printf 'Static checks completed.\n'
