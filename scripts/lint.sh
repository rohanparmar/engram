#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

bash -n scripts/*.sh tests/*.sh
shellcheck scripts/*.sh tests/*.sh
just --fmt --check
python3 -c 'import pathlib, tomllib; tomllib.loads(pathlib.Path("pyproject.toml").read_text())'
python3 -c 'import ast, pathlib; [ast.parse(pathlib.Path(path).read_text()) for path in ("scripts/check_docs_links.py", "scripts/generate_docs_reference.py", "tests/docs_link_selftest.py", "tests/docs_reference_selftest.py", "tests/proto_contracts.py", "tests/proto_contracts_selftest.py")]'
node -e 'JSON.parse(require("node:fs").readFileSync("package.json", "utf8")); JSON.parse(require("node:fs").readFileSync("colcon.meta", "utf8"));'
python3 tests/toolchain_conformance.py
./scripts/check-container-digests.sh
./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh
./scripts/docs.sh links
./scripts/proto.sh lint
# Generator-owned bytes may contain upstream formatting that must remain exact.
# The proto hash/idempotence gates own whitespace and drift below gen/.
git diff HEAD --check -- . ':(exclude)gen/**'

printf 'Static checks completed.\n'
