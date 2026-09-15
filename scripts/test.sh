#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

observe_validation_disk() {
  [[ "${GITHUB_ACTIONS:-}" == true ]] || return 0
  printf 'Validation resource snapshot: %s\n' "$1"
  df -h . || true
  df -i . || true
  for directory in "${CARGO_TARGET_DIR:-$repo_root/target}" "$repo_root/.cache"; do
    if [[ -d "$directory" ]]; then du -sh "$directory" || true; fi
  done
  docker system df || true
}

python3 tests/inspector_ui.py
python3 tests/native_db_restart.py
python3 tests/pg_build_identity.py
python3 tests/native_import_wheelhouse.py


./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh
./scripts/ci_selftest.sh
python3 tests/toolchain_conformance.py --installed
python3 tests/toolchain_conformance_selftest.py
python3 tests/version_contracts.py
python3 tests/native_source_review_test.py
python3 tests/sync_protocol_contracts.py
PYTHONDONTWRITEBYTECODE=1 uv run --frozen --group conformance --group docs \
  python -m unittest discover -s tests/homewalk_demo -v
ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION=1 python3 tests/native_import_package.py
python3 tests/homewalk_demo/generate_fixtures.py
python3 tests/homewalk_demo/generate_responses.py
python3 tests/homewalk_demo/generate_operations.py
python3 tests/homewalk_demo/generate_manifest.py
PYTHONPYCACHEPREFIX=.cache/sync-python-bytecode \
  uv run --frozen --group conformance python tests/sync_generated_contracts.py
uv run --frozen --group docs python3 tests/openapi_append_events_contract.py --runtime
python3 tests/entity_registry_schema_contract.py
python3 tests/identity_resolution_schema_contract.py
python3 tests/claim_schema_contract.py
python3 tests/claim_lineage_schema_contract.py
python3 tests/bitemporal_claim_query_contract.py
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python \
  uv run --frozen python -m unittest -v engram.proposers.tests.test_vlm
python3 tests/demo_ownership_contract.py
python3 tests/persistent_demo.py
python3 tests/belief_projection_schema_contract.py
python3 tests/robot_manifest_schema_contract.py
python3 tests/sync_control_schema_contract.py
python3 tests/sync_control_admission_contract.py
python3 tests/openapi_sync_control_contract.py
python3 tests/openapi_sync_inspector_contract.py
python3 tests/openapi_native_identity_contract.py
uv run --frozen --group conformance --group docs python tests/openapi_native_measurement_contract.py
uv run --frozen --group conformance --group docs python tests/openapi_native_evidence_contract.py
python3 tests/model_proposal_schema_contract.py
python3 tests/inspector_accessibility_contract.py
node --test ui/inspector/tests/*.test.mjs
node --test sdk/typescript/native-source/tests/*.test.mjs
./scripts/hub-fuzz.sh test
python3 tests/container_digest_selftest.py
./scripts/check-container-digests.sh
./scripts/check-lockfiles.sh
./tests/lockfile_drift.sh
python3 tests/remove_temp_dir_selftest.py
./tests/docs_build.sh
./scripts/proto.sh check
python3 tests/postgres_readiness_contract.py
./tests/migration_safety_selftest.sh
./tests/database_migrations.sh
observe_validation_disk after-migrations
./tests/site-ledger/postgres.sh
./tests/site-ledger/postgres.sh native_startup::cold_client::native_installed_client_reconciles_after_database_process_restart
observe_validation_disk after-site-ledger
bash tests/homewalk_demo/projection_guard_suite.sh
observe_validation_disk after-projection
python3 tests/mcap_fixture_contracts.py
python3 tests/compose_contracts.py
./tests/dev_reset_scope.sh
./scripts/telemetry.sh check
observe_validation_disk before-conformance
./scripts/conformance.sh check
pnpm --filter @engram/golden-conformance exec tsc --noEmit --strict \
  --module NodeNext --moduleResolution NodeNext --target ES2023 --lib ES2023,DOM \
  "$repo_root/sdk/typescript/native-source/tests/client.typecheck.ts"
cargo run --locked -p engram-property-tests -- \
  --profile smoke \
  --cases 256 \
  --seed a782d05facbf842afbbfb160af1c6a8cd19b4d4d64143714a45ff5213dfd3bc3 \
  --report-dir .cache/ci/property/smoke
python3 scripts/property_test_report.py verify --report-dir .cache/ci/property/smoke
python3 scripts/property_test_report.py require-pass --report-dir .cache/ci/property/smoke

printf 'Foundation test gate completed.\n'
