#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-current-consent-$PPID-$$"
cleanup() {
  status=$?
  trap - EXIT
  docker logs "$container" 2>&1 || true
  docker rm --force "$container" || true
  exit "$status"
}
docker image inspect "$image" >/dev/null
docker run --detach --name "$container" --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres --publish 127.0.0.1::5432 "$image"
trap cleanup EXIT
ready=false
for ((attempt=0; attempt<600; attempt+=1)); do
  # Do not accept the entrypoint's temporary Unix-socket-only server.
  if docker exec "$container" psql --no-psqlrc --host=127.0.0.1 -U postgres -d engram -c 'SELECT 1' >/dev/null 2>&1; then
    ready=true
    break
  fi
  sleep 0.1
done
[[ "$ready" == true ]] || { printf 'consent PostgreSQL readiness failed\n' >&2; exit 1; }
docker exec "$container" psql --no-psqlrc -U postgres -d engram --set ON_ERROR_STOP=1 -c "
  CREATE SCHEMA engram_meta;
  CREATE TABLE engram_meta.schema_migrations (
    version integer PRIMARY KEY CHECK (version>0), name text NOT NULL UNIQUE,
    checksum text NOT NULL, applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    applied_by name NOT NULL DEFAULT session_user,
    server_version integer NOT NULL DEFAULT current_setting('server_version_num')::integer
  );
"
for migration in "$repo_root"/db/migrations/*.sql; do
  printf 'Applying %s\n' "${migration##*/}"
  docker exec --interactive "$container" psql --no-psqlrc -U postgres -d engram \
    --set ON_ERROR_STOP=1 --single-transaction --file - < "$migration"
done
docker exec "$container" psql --no-psqlrc -U postgres -d engram --set ON_ERROR_STOP=1 -c "
  CREATE ROLE engram_consent_test LOGIN PASSWORD 'synthetic-receiver-only'
    NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
  CREATE ROLE engram_consent_import_test LOGIN PASSWORD 'synthetic-import-only'
    NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS;
  GRANT engram_app,engram_consent_receiver TO engram_consent_test;
  GRANT engram_app TO engram_consent_import_test;
  ALTER ROLE engram_consent_import_test SET default_transaction_isolation='repeatable read';
"
port="$(docker inspect --format '{{(index (index .NetworkSettings.Ports "5432/tcp") 0).HostPort}}' "$container")"
[[ "$port" =~ ^[0-9]+$ ]]
cd "$repo_root"
ENGRAM_CURRENT_CONSENT_ADMIN_URL="postgresql://postgres:postgres@127.0.0.1:$port/engram" \
ENGRAM_CURRENT_CONSENT_OWNER_URL="postgresql://engram_consent_test:synthetic-receiver-only@127.0.0.1:$port/engram" \
ENGRAM_CURRENT_CONSENT_IMPORT_URL="postgresql://engram_consent_import_test:synthetic-import-only@127.0.0.1:$port/engram" \
  ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_current_consent \
    "${1:-current_consent_receiver}" -- --ignored --exact --nocapture --test-threads=1
