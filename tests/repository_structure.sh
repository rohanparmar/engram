#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

required_files='Cargo.toml
Cargo.lock
VERSION
CHANGELOG.md
rust-toolchain.toml
pyproject.toml
uv.lock
.python-version
package.json
pnpm-lock.yaml
pnpm-workspace.yaml
.node-version
mise.toml
mise.lock
versions.lock
engram
.trivyignore
deny.toml
.clang-format
.github/dependabot.yml
.github/workflows/ci.yml
.github/workflows/security.yml
config/README.md
config/actions.lock.json
config/ci-source-gaps.json
config/container-vulnerability-policy.json
config/grafana-tempo.openvex.json
config/go-module-provenance/nats.json
docs/security/receipts/M0-011-grafana-vex-arm64.json
config/license-policy.json
config/osv-scanner.toml
config/property-tests.json
config/required-checks.json
config/version-metadata.toml
config/trivy-secret.yaml
buf.yaml
buf.gen.yaml
CMakeLists.txt
colcon.meta
justfile
scripts/bootstrap.sh
scripts/doctor.sh
scripts/format.sh
scripts/lint.sh
scripts/test.sh
scripts/mise.sh
scripts/check-lockfiles.sh
scripts/check-container-digests.sh
scripts/docs.sh
scripts/proto.sh
scripts/db.sh
scripts/dev.sh
scripts/telemetry.sh
scripts/check-migration-history.sh
scripts/check-migration-sources.sh
scripts/check_migration_sources.py
scripts/conformance.sh
scripts/check_docs_links.py
scripts/generate_docs_reference.py
scripts/check_ci_workflows.py
scripts/check_dependency_licenses.py
scripts/check_secrets.py
scripts/remove_temp_dir.py
scripts/ci_contracts.sh
scripts/ci_format.py
scripts/ci_language_tests.sh
scripts/ci_report_manifest.py
scripts/property_test_report.py
scripts/ci_security.sh
scripts/ci_selftest.sh
scripts/osv-scanner.sh
scripts/security.sh
scripts/verify_container_image_inventory.py
scripts/verify_container_runtime.py
scripts/verify_container_scan_reports.py
scripts/verify_go_module_provenance.py
scripts/verify_vulnerability_fixture.py
scripts/resolve_ci_base.py
scripts/version.sh
tests/database_migrations.sh
tests/database_security.sql
tests/database_catalog_fingerprint.sql
tests/migration_safety_selftest.sh
tests/compose_contracts.py
tests/compose_lifecycle.sh
tests/collector_hostile_fixture.py
tests/temporal_archive_guard.py
tests/dev_reset_scope.sh
tests/telemetry_contracts.py
tests/docs_build.sh
tests/docs_link_selftest.py
tests/docs_reference_selftest.py
tests/proto_contracts.py
tests/proto_contracts_selftest.py
tests/proto_negative.sh
tests/ci_acceptance_selftest.py
tests/ci_base_selftest.py
tests/ci_fixture_branch_selftest.py
tests/ci_security_selftest.py
tests/ci_workflow_selftest.py
tests/property_report_selftest.py
tests/property/Cargo.toml
tests/property/README.md
tests/property/src/lib.rs
tests/property/src/main.rs
tests/property/claims/properties.rs
tests/property/claims/fixtures/regressions/correction-preserves-history.json
tests/property/beliefs/properties.rs
tests/property/beliefs/fixtures/regressions/disputed-lineage.json
tests/property/tests/runner.rs
tests/version_contracts.py
tests/sync_protocol_contracts.py
tests/sync_generated_contracts.py
tests/security_baseline_selftest.py
tests/remove_temp_dir_selftest.py
tests/conformance_shell_selftest.sh
tests/conformance/python/golden_event.py
tests/conformance/python/test_golden_event_unit.py
tests/conformance/rust/Cargo.toml
tests/conformance/rust/tests/golden_event_unit.rs
tests/conformance/typescript/package.json
tests/conformance/typescript/src/golden_event.test.ts
tests/conformance/cpp/CMakeLists.txt
tests/conformance/cpp/golden_event_unit.cpp
tests/fixtures/ci/broken_format.rs.txt
tests/fixtures/ci/broken_test.py.txt
tests/fixtures/ci/disallowed-license.json
tests/fixtures/security/vulnerable-requirements.txt.fixture
tests/fixtures/golden_event.pb
tests/fixtures/golden_event.json
tests/fixtures/manifest.sha256
tests/fixtures/sync/README.md
tests/fixtures/sync/backpressure.json
tests/fixtures/sync/cursor_resume.json
tests/fixtures/sync/evidence_milestones.json
tests/fixtures/sync/manifest.sha256
tests/fixtures/sync/operation_idempotency.json
tests/fixtures/sync/package_update.json
tests/fixtures/sync/partial_batch.json
tests/fixtures/sync/version_negotiation.json
docs/task-reports/M2-011.md
docs/engineering-ledger.md
docs/repository-layout.md
docs/supported-platforms.md
docs/index.md
docs/product-principles.md
docs/architecture.md
docs/observability.md
docs/database.md
docs/glossary.md
docs/decisions.md
docs/ci.md
docs/versioning.md
docs/security/threat-model.md
docs/task-reports/M0-006.md
docs/task-reports/M0-009.md
docs/task-reports/M0-011.md
docs/task-reports/M0-012.md
docs/adr/README.md
docs/adr/0000-template.md
docs/reference/index.md
mkdocs.yml
.devcontainer/Dockerfile
.devcontainer/devcontainer.json
db/README.md
db/health.sql
db/schema.sql
db/container/Dockerfile
db/container/README.md
db/container/gosu-wrapper.sh
db/migrations/manifest.sha256
db/migrations/0001_database_foundation.sql
db/migrations/0002_core_schema.sql
db/migrations/0003_rls_privileges_and_immutability.sql
deploy/compose/docker-compose.yml
deploy/compose/.env.example
deploy/compose/nats/nats-server.conf
deploy/compose/nats/Dockerfile
deploy/compose/nats/Dockerfile.dockerignore
deploy/compose/migrator/Dockerfile
deploy/compose/migrator/Dockerfile.dockerignore
deploy/compose/migrator/run.sh
deploy/compose/otel/Dockerfile
deploy/compose/otel/collector.yaml
deploy/compose/temporal/admin-tools.Dockerfile
deploy/compose/temporal/admin-tools.Dockerfile.dockerignore
deploy/compose/temporal/server.Dockerfile
deploy/compose/temporal/server.Dockerfile.dockerignore
deploy/compose/prometheus/prometheus.yml
deploy/compose/grafana/Dockerfile
deploy/compose/grafana/Dockerfile.dockerignore
deploy/compose/grafana/provisioning/datasources/engram.yaml
deploy/compose/grafana/provisioning/dashboards/engram.yaml
deploy/compose/grafana/dashboards/engram-foundation.json
config/otel/conventions.json
config/otel/README.md
crates/engram-telemetry/Cargo.toml
crates/engram-telemetry/src/lib.rs
python/engram/telemetry/__init__.py
services/hello-telemetry/main.py
deploy/compose/temporal/dynamicconfig.yaml
deploy/compose/temporal/setup-postgres.sh
crates/engram-version/Cargo.toml
crates/engram-version/build.rs
crates/engram-version/src/lib.rs
crates/engram-version/src/main.rs
python/engram/__init__.py
python/engram/version.py
python/engram/pyproject.toml'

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
tests/property
tests/property/beliefs
tests/property/claims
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

for recipe in bootstrap fmt lint test doctor version toolchain-check lock-check container-digest-check docs docs-check docs-serve proto proto-lint proto-build proto-breaking proto-check db-verify db-up db-status db-health db-schema-check db-test dev dev-down dev-restart dev-health dev-status reset-dev compose-test telemetry-test telemetry-hello golden-fixtures golden-fixtures-check conformance-lint conformance conformance-offline ci-format-check ci-contracts ci-unit-rust ci-unit-python ci-unit-typescript ci-unit-cpp ci-unit ci-selftest property-test property-test-nightly ci-secrets ci-licenses dependency-scan dependency-vulnerability-fixture container-security ci-security-policy security-all ci-fast-local ci-check; do
  if ! grep -Eq "^${recipe}:" justfile; then
    printf 'missing just recipe: %s\n' "$recipe" >&2
    failure=1
  fi
done

grep -Eq '^ci-secrets-history base:' justfile || {
  printf 'missing parameterized just recipe: ci-secrets-history\n' >&2
  failure=1
}

if [ "$failure" -ne 0 ]; then
  printf 'Repository structure check failed.\n' >&2
  exit 1
fi

printf 'Repository structure check passed.\n'
