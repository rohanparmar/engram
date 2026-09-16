#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

python3 tests/inspector_ui.py


compose_shell_scripts=(
  deploy/compose/migrator/run.sh
  deploy/compose/temporal/setup-postgres.sh
)
homewalk_postgres_scripts=(
  tests/site-ledger/postgres.sh
  tests/homewalk_demo/*_postgres.sh
  tests/homewalk_demo/current_identity_cases.sh
  tests/homewalk_demo/e_05.sh
)
bash -n scripts/*.sh tests/*.sh "${compose_shell_scripts[@]}" "${homewalk_postgres_scripts[@]}"
shellcheck scripts/*.sh tests/*.sh "${compose_shell_scripts[@]}" "${homewalk_postgres_scripts[@]}"
just --fmt --check
python3 -c 'import pathlib, tomllib; tomllib.loads(pathlib.Path("pyproject.toml").read_text())'
python3 -c 'import ast, pathlib; [ast.parse(path.read_text()) for root in (pathlib.Path("scripts"), pathlib.Path("tests")) for path in root.rglob("*.py")]'
python3 adapters/mcap/fixtures/generate_synthetic_fixture.py --check
node -e 'JSON.parse(require("node:fs").readFileSync("package.json", "utf8")); JSON.parse(require("node:fs").readFileSync("colcon.meta", "utf8"));'
python3 tests/toolchain_conformance.py
python3 tests/version_contracts.py --static
python3 tests/sync_protocol_contracts.py
python3 tests/openapi_append_events_contract.py
python3 tests/entity_registry_schema_contract.py
python3 tests/identity_resolution_schema_contract.py
python3 tests/claim_schema_contract.py
python3 tests/claim_lineage_schema_contract.py
python3 tests/bitemporal_claim_query_contract.py
python3 tests/belief_projection_schema_contract.py
python3 tests/robot_manifest_schema_contract.py
python3 tests/sync_control_schema_contract.py
python3 tests/sync_control_admission_contract.py
python3 tests/openapi_sync_control_contract.py
python3 tests/openapi_sync_inspector_contract.py
python3 tests/openapi_native_identity_contract.py
uv run --frozen --group conformance --group docs python tests/native_import_package.py
uv run --frozen --group conformance --group docs python tests/openapi_native_measurement_contract.py
uv run --frozen --group conformance --group docs python tests/openapi_native_evidence_contract.py
uv run --frozen --group conformance --group docs python tests/openapi_native_teaching_contract.py
python3 tests/model_proposal_schema_contract.py
python3 tests/inspector_accessibility_contract.py
./scripts/hub-fuzz.sh lint
./scripts/check-container-digests.sh
python3 tests/remove_temp_dir_selftest.py
./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh
python3 scripts/check_ci_workflows.py
python3 scripts/check_secrets.py
./scripts/docs.sh links
./scripts/proto.sh lint
./scripts/db.sh verify-source
./tests/migration_safety_selftest.sh
python3 tests/compose_contracts.py
./tests/dev_reset_scope.sh
./scripts/telemetry.sh lint
./scripts/conformance.sh lint
pnpm --filter @engram/golden-conformance exec tsc --noEmit --strict \
  --module NodeNext --moduleResolution NodeNext --target ES2023 --lib ES2023,DOM \
  "$repo_root/sdk/typescript/native-source/tests/client.typecheck.ts"
git diff HEAD --check

printf 'Static checks completed.\n'
