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
ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION=1 uv run --frozen --group conformance --group docs \
  python tests/native_import_package.py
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
uv run --frozen --group conformance --group docs python tests/openapi_native_teaching_contract.py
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
bash tests/homewalk_demo/runtime_logins_postgres.sh
./tests/site-ledger/postgres.sh
./tests/site-ledger/postgres.sh native_startup::cold_client::native_installed_client_reconciles_after_database_process_restart
./tests/site-ledger/postgres.sh native_startup::memory::identity_correction::native_identity_sdk_reconciles_after_committed_loss_and_database_restart
./tests/site-ledger/postgres.sh native_startup::memory::identity_correction::native_identity_corrected_same_sdk_reconciles_after_committed_loss_and_database_restart
./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::original_image_teaching_survives_database_process_restart
if [[ -n "${ENGRAM_PERSONAL_DEVICE_EXPORT:-}" || -n "${ENGRAM_PERSONAL_MANIFEST_VALIDATION:-}" || -n "${ENGRAM_PERSONAL_ORIGINAL_MCAP:-}" ]]; then
  if [[ -z "${ENGRAM_PERSONAL_DEVICE_EXPORT:-}" || -z "${ENGRAM_PERSONAL_MANIFEST_VALIDATION:-}" || -z "${ENGRAM_PERSONAL_ORIGINAL_MCAP:-}" ]]; then
    printf 'Personal original acceptance requires all three explicit artifact paths.\n' >&2
    exit 1
  fi
  ./tests/site-ledger/postgres.sh \
    native_startup::source_import::image_teaching::personal::correction::personal_image_correction_preserves_original_history_after_cold_restart \
    native_startup::source_import::image_teaching::personal::correction::personal_image_correction_rechecks_controller_and_rolls_back_failed_append \
    native_startup::source_import::image_teaching::personal::personal_original_source_and_human_teaching_need_no_participant_journal \
    native_startup::source_import::image_teaching::personal::personal_startup_rejects_participant_fields_and_missing_policy_without_writes \
    native_startup::source_import::image_teaching::personal::personal_documents_exceeding_policy_limits_stop_before_material_reads
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::personal_original_teaching_survives_database_process_restart
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::correction::personal_image_correction_survives_database_process_restart
  if [[ -n "${ENGRAM_HOMEWALK_HISTORY_BASELINE_BINARY:-}" || -n "${ENGRAM_HOMEWALK_HISTORY_BASELINE_SHA256:-}" ]]; then
    if [[ -z "${ENGRAM_HOMEWALK_HISTORY_BASELINE_BINARY:-}" || -z "${ENGRAM_HOMEWALK_HISTORY_BASELINE_SHA256:-}" ]]; then
      printf 'Previous receiver acceptance requires both executable and SHA256.\n' >&2
      exit 1
    fi
    ./tests/site-ledger/postgres.sh \
      native_startup::source_import::image_teaching::personal::correction::personal_image_correction_waits_for_frozen_reader_before_commit \
      native_startup::source_import::image_teaching::personal::correction::personal_image_correction_fences_frozen_reader_after_commit
  else
    printf 'Previous receiver image-history compatibility NOT_RUN: pinned executable and SHA256 are absent.\n'
  fi
else
  printf 'Personal original configured acceptance NOT_RUN: explicit private artifact paths are absent.\n'
fi
if [[ -n "${ENGRAM_PERSONAL_B830C82_EXPORT:-}" || -n "${ENGRAM_PERSONAL_B830C82_MANIFEST_VALIDATION:-}" || -n "${ENGRAM_PERSONAL_B830C82_ORIGINAL_MCAP:-}" ]]; then
  if [[ -z "${ENGRAM_PERSONAL_B830C82_EXPORT:-}" || -z "${ENGRAM_PERSONAL_B830C82_MANIFEST_VALIDATION:-}" || -z "${ENGRAM_PERSONAL_B830C82_ORIGINAL_MCAP:-}" ]]; then
    printf 'Personal b830 original acceptance requires all three explicit artifact paths.\n' >&2
    exit 1
  fi
  cargo test --locked -p engram-hub --test homewalk_personal_b830_material -- --ignored --test-threads=1
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::b830c82::personal_b830_receiver_rejects_old_pair_and_participant_configuration
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::b830c82::personal_b830_original_teaching_survives_database_process_restart
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::b830c82::personal_b830_history_survives_database_process_restart
else
  printf 'Personal b830 original configured acceptance NOT_RUN: explicit private artifact paths are absent.\n'
fi
if [[ -n "${ENGRAM_PERSONAL_BOUNDED_EXPORT:-}" || -n "${ENGRAM_PERSONAL_BOUNDED_MANIFEST_VALIDATION:-}" || -n "${ENGRAM_PERSONAL_BOUNDED_ORIGINAL_MCAP:-}" ]]; then
  if [[ -z "${ENGRAM_PERSONAL_BOUNDED_EXPORT:-}" || -z "${ENGRAM_PERSONAL_BOUNDED_MANIFEST_VALIDATION:-}" || -z "${ENGRAM_PERSONAL_BOUNDED_ORIGINAL_MCAP:-}" ]]; then
    printf 'Personal bounded acceptance requires all three explicit artifact paths.\n' >&2
    exit 1
  fi
  cargo test --locked -p engram-core \
    --test homewalk_native_archive --test homewalk_app_inventory --test homewalk_native_seal \
    --test homewalk_bounded_manifest --test homewalk_personal_bounded_material \
    bounded -- --include-ignored --test-threads=1
  cargo test --locked -p engram-hub \
    --test homewalk_personal_bounded_app_material --test homewalk_personal_bounded_cases \
    -- --ignored --test-threads=1
  ./tests/site-ledger/postgres.sh \
    native_startup::source_import::image_teaching::personal::bounded::personal_bounded_receiver_rejects_mixed_profiles_without_writes \
    native_startup::source_import::image_teaching::personal::bounded::personal_bounded_receiver_preserves_declared_and_operator_byte_limits
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::bounded::personal_bounded_teaching_survives_database_process_restart
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::bounded::personal_bounded_history_survives_database_process_restart
  ./tests/site-ledger/postgres.sh native_startup::source_import::image_teaching::personal::identity::personal_image_identity_preserves_teaching_after_database_restart
  ./tests/site-ledger/postgres.sh \
    native_startup::source_import::image_teaching::personal::identity::refusals::personal_image_identity_refuses_substitutions_and_revoked_review_without_effects \
    native_startup::source_import::image_teaching::personal::identity::refusals::personal_image_identity_is_explicit_and_legacy_receivers_stay_closed
else
  printf 'Personal bounded configured acceptance NOT_RUN: explicit private artifact paths are absent.\n'
fi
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

# Native construction/energy/control regressions; never selects LIVE.
uv run --frozen --group swarm --group conformance python -B tests/swarm/native/run.py
uv run --frozen --group swarm --group conformance python -B tests/swarm/fleet/run.py
