#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

./tests/repository_structure.sh
./tests/dco_signoff.sh
./tests/license_scanner_smoke.sh
./tests/repository_metadata.sh
./scripts/ci_selftest.sh
python3 tests/toolchain_conformance.py --installed
python3 tests/toolchain_conformance_selftest.py
python3 tests/version_contracts.py
uv run --frozen --group docs python3 tests/openapi_append_events_contract.py --runtime
python3 tests/entity_registry_schema_contract.py
python3 tests/identity_resolution_schema_contract.py
python3 tests/claim_schema_contract.py
python3 tests/claim_lineage_schema_contract.py
python3 tests/bitemporal_claim_query_contract.py
python3 tests/belief_projection_schema_contract.py
python3 tests/inspector_accessibility_contract.py
node --test ui/inspector/tests/*.test.mjs
./scripts/hub-fuzz.sh test
python3 tests/container_digest_selftest.py
./scripts/check-container-digests.sh
./scripts/check-lockfiles.sh
./tests/lockfile_drift.sh
./tests/docs_build.sh
./scripts/proto.sh check
./tests/migration_safety_selftest.sh
./tests/database_migrations.sh
./tests/site-ledger/postgres.sh
python3 tests/mcap_fixture_contracts.py
python3 tests/compose_contracts.py
./tests/dev_reset_scope.sh
./scripts/telemetry.sh check
./scripts/conformance.sh check

printf 'Foundation test gate completed.\n'
