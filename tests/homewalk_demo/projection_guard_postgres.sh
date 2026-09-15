#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-homewalk-projection-$PPID-$$"
test_name="${1:-homewalk_generic_supports_cannot_project_without_source_qualification}"
cleanup() {
  status=$?
  trap - EXIT
  docker logs "$container" 2>&1 || true
  docker rm --force --volumes "$container" || true
  exit "$status"
}
docker image inspect "$image" >/dev/null
docker run --detach --name "$container" --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres --publish 127.0.0.1::5432 "$image"
trap cleanup EXIT
ready=false
for ((attempt=0; attempt<600; attempt+=1)); do
  if docker exec "$container" psql --no-psqlrc --host=127.0.0.1 -U postgres -d engram -c 'SELECT 1' >/dev/null 2>&1; then
    ready=true
    break
  fi
  sleep 0.1
done
[[ "$ready" == true ]] || { printf 'projection guard PostgreSQL readiness failed\n' >&2; exit 1; }
docker exec "$container" psql --no-psqlrc -U postgres -d engram --set ON_ERROR_STOP=1 -c "
  CREATE SCHEMA engram_meta;
  CREATE TABLE engram_meta.schema_migrations (
    version integer PRIMARY KEY CHECK (version>0), name text NOT NULL UNIQUE,
    checksum text NOT NULL, applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    applied_by name NOT NULL DEFAULT session_user,
    server_version integer NOT NULL DEFAULT current_setting('server_version_num')::integer
  );
"
port="$(docker inspect --format '{{(index (index .NetworkSettings.Ports "5432/tcp") 0).HostPort}}' "$container")"
[[ "$port" =~ ^[0-9]+$ ]]
database=engram
cd "$repo_root"
run_case() {
  local output
  if ! output="$(ENGRAM_SITE_LEDGER_TEST_ADMIN_URL="postgresql://postgres:postgres@127.0.0.1:$port/$database" \
  ENGRAM_SITE_LEDGER_TEST_URL="postgresql://engram_projection_test:synthetic-projection-only@127.0.0.1:$port/$database" \
    ./scripts/mise.sh exec -- cargo test --locked -p engram-projection-engine --test homewalk_guard \
      "$1" -- --ignored --exact --nocapture --test-threads=1 2>&1)"; then
    printf '%s\n' "$output" >&2
    return 1
  fi
  printf '%s\n' "$output"
  # The Inspector subprocess may print between the test name and its verdict.
  [[ "$output" == *"test $1 ..."* && "$output" == *"test result: ok. 1 passed; 0 failed; 0 ignored;"* ]] || {
    printf 'Projection guard did not execute exactly one passing case: %s\n' "$1" >&2
    return 1
  }
}
for migration in "$repo_root"/db/migrations/*.sql; do
  printf 'Applying %s\n' "${migration##*/}"
  docker exec --interactive "$container" psql --no-psqlrc -U postgres -d engram \
    --set ON_ERROR_STOP=1 --single-transaction --file - < "$migration"
  if [[ "${migration##*/}" == 0001_database_foundation.sql ]]; then
    docker exec "$container" psql --no-psqlrc -U postgres -d engram --set ON_ERROR_STOP=1 -c "
    CREATE ROLE engram_projection_test LOGIN PASSWORD 'synthetic-projection-only'
    NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
    GRANT engram_app TO engram_projection_test;"
  fi
  if [[ "${migration##*/}" == 0010_entity_registry.sql && "$test_name" == historical_* ]]; then
    run_case seed_genuine_pre_0011_claim
  fi
done
if [[ "$test_name" == restored_* ]]; then
  docker exec "$container" pg_dump --username postgres --dbname engram \
    --format custom --file /tmp/projection-guard.dump
  docker exec "$container" createdb --username postgres engram_restored
  docker exec "$container" pg_restore --username postgres --dbname engram_restored \
    --exit-on-error --single-transaction /tmp/projection-guard.dump
  database=engram_restored
  test_name="${test_name#restored_}"
fi
if [[ "$test_name" == inspector_* ]]; then
  ./scripts/mise.sh exec -- cargo build --locked -p engram-inspector-api --bin engram-http
  export ENGRAM_HTTP_BIN="${CARGO_TARGET_DIR:-$repo_root/target}/debug/engram-http"
fi
run_case "$test_name"
