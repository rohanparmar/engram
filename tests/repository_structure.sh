#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

required_files='Cargo.toml
Cargo.lock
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
scripts/check-migration-history.sh
scripts/check-migration-sources.sh
scripts/check_migration_sources.py
scripts/conformance.sh
scripts/check_docs_links.py
scripts/generate_docs_reference.py
tests/database_migrations.sh
tests/database_security.sql
tests/database_catalog_fingerprint.sql
tests/migration_safety_selftest.sh
tests/compose_contracts.py
tests/compose_lifecycle.sh
tests/dev_reset_scope.sh
tests/docs_build.sh
tests/docs_link_selftest.py
tests/docs_reference_selftest.py
tests/proto_contracts.py
tests/proto_contracts_selftest.py
tests/proto_negative.sh
tests/conformance_shell_selftest.sh
tests/conformance/python/golden_event.py
tests/conformance/rust/Cargo.toml
tests/conformance/typescript/package.json
tests/conformance/cpp/CMakeLists.txt
tests/fixtures/golden_event.pb
tests/fixtures/golden_event.json
tests/fixtures/manifest.sha256
docs/engineering-ledger.md
docs/repository-layout.md
docs/supported-platforms.md
docs/index.md
docs/product-principles.md
docs/architecture.md
docs/database.md
docs/glossary.md
docs/decisions.md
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
db/migrations/manifest.sha256
db/migrations/0001_database_foundation.sql
db/migrations/0002_core_schema.sql
db/migrations/0003_rls_privileges_and_immutability.sql
deploy/compose/docker-compose.yml
deploy/compose/.env.example
deploy/compose/nats/nats-server.conf
deploy/compose/migrator/Dockerfile
deploy/compose/migrator/run.sh
deploy/compose/otel/Dockerfile
deploy/compose/otel/collector.yaml
deploy/compose/temporal/dynamicconfig.yaml
deploy/compose/temporal/setup-postgres.sh'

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

for recipe in bootstrap fmt lint test doctor toolchain-check lock-check container-digest-check docs docs-check docs-serve proto proto-lint proto-build proto-breaking proto-check db-verify db-up db-status db-health db-schema-check db-test dev dev-down dev-restart dev-health dev-status reset-dev compose-test golden-fixtures golden-fixtures-check conformance-lint conformance conformance-offline; do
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
