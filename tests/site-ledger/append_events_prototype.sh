#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
append_cli="$repo_root/services/hub/bin/append-events"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-m1-004-prototype-$PPID-$$"

fail() {
  printf 'Site-ledger prototype test failed: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  docker rm --force --volumes "$container" >/dev/null 2>&1 || true
}
trap cleanup EXIT

command -v docker >/dev/null 2>&1 || fail "Docker is required"
[[ -x "$append_cli" ]] || fail "missing executable append CLI: $append_cli"

if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build --tag "$image" "$repo_root/db/container"
fi

docker run --detach --name "$container" \
  --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres \
  --volume "$repo_root:/workspace:ro" \
  "$image" >/dev/null

for _ in {1..100}; do
  if docker logs "$container" 2>&1 \
      | grep -Fq 'PostgreSQL init process complete' \
      && docker exec "$container" psql \
        --no-psqlrc \
        --username postgres \
        --dbname engram \
        --command 'SELECT 1' >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done
docker exec "$container" psql \
  --no-psqlrc \
  --username postgres \
  --dbname engram \
  --command 'SELECT 1' >/dev/null 2>&1 \
  || fail "PostgreSQL did not become ready"

docker exec "$container" psql \
  --no-psqlrc \
  --username postgres \
  --dbname engram \
  --set ON_ERROR_STOP=1 \
  --command "
    CREATE SCHEMA engram_meta;
    CREATE TABLE engram_meta.schema_migrations (
      version integer PRIMARY KEY CHECK (version > 0),
      name text NOT NULL UNIQUE,
      checksum text NOT NULL,
      applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
      applied_by name NOT NULL DEFAULT session_user,
      server_version integer NOT NULL
        DEFAULT current_setting('server_version_num')::integer
    );
  " >/dev/null

for migration in "$repo_root"/db/migrations/*.sql; do
  docker exec --interactive "$container" psql \
    --no-psqlrc \
    --username postgres \
    --dbname engram \
    --set ON_ERROR_STOP=1 \
    --single-transaction \
    --file - < "$migration" >/dev/null
done

docker exec "$container" psql \
  --no-psqlrc \
  --username postgres \
  --dbname engram \
  --set ON_ERROR_STOP=1 \
  --command "
    INSERT INTO engram.tenants (tenant_id, display_name)
    VALUES ('01910000-0000-7000-8000-000000000001', 'Prototype tenant');
    INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
    VALUES (
      '01910000-0000-7000-8000-000000000101',
      '01910000-0000-7000-8000-000000000001',
      'Prototype site',
      ARRAY['maintenance']
    );
    INSERT INTO engram.actors (
      actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
    ) VALUES (
      '01910000-0000-7000-8000-000000000201',
      '01910000-0000-7000-8000-000000000001',
      '01910000-0000-7000-8000-000000000101',
      'ROBOT',
      'Prototype robot',
      ARRAY['maintenance']
    );
  " >/dev/null

batch='[
  {
    "event_id": "01910000-0000-7000-8000-000000000401",
    "source_actor_id": "01910000-0000-7000-8000-000000000201",
    "robot_id": "01910000-0000-7000-8000-000000000201",
    "robot_boot_id": "01910000-0000-7000-8000-000000000501",
    "source_sequence": 1,
    "observed_at": "2026-08-05T00:00:00Z",
    "clock_uncertainty_ms": 0,
    "hlc_physical_ms": 1785888000000,
    "hlc_logical": 0,
    "hlc_node_id_hex": "726f626f742d61",
    "hlc_source_clock_uncertainty_ms": 0,
    "event_type": "engram.prototype.observation",
    "schema_version": "1",
    "payload_hex": "0a0178",
    "content_hash_hex": "1111111111111111111111111111111111111111111111111111111111111111",
    "privacy_class": "SITE_INTERNAL",
    "retention_class": "AUDIT_REQUIRED",
    "purpose_scope": ["maintenance"]
  },
  {
    "event_id": "01910000-0000-7000-8000-000000000402",
    "source_actor_id": "01910000-0000-7000-8000-000000000201",
    "robot_id": "01910000-0000-7000-8000-000000000201",
    "robot_boot_id": "01910000-0000-7000-8000-000000000501",
    "source_sequence": 2,
    "observed_at": "2026-08-05T00:00:01Z",
    "clock_uncertainty_ms": 0,
    "hlc_physical_ms": 1785888001000,
    "hlc_logical": 0,
    "hlc_node_id_hex": "726f626f742d61",
    "hlc_source_clock_uncertainty_ms": 0,
    "event_type": "engram.prototype.observation",
    "schema_version": "1",
    "payload_hex": "0a0179",
    "content_hash_hex": "2222222222222222222222222222222222222222222222222222222222222222",
    "privacy_class": "SITE_INTERNAL",
    "retention_class": "AUDIT_REQUIRED",
    "purpose_scope": ["maintenance"]
  }
]'

append() {
  printf '%s' "$batch" | docker exec --interactive "$container" env \
    ENGRAM_PSQL_BIN=psql \
    /workspace/services/hub/bin/append-events \
    postgresql://postgres:postgres@127.0.0.1:5432/engram \
    01910000-0000-7000-8000-000000000001 \
    01910000-0000-7000-8000-000000000101 \
    01910000-0000-7000-8000-000000000201 \
    maintenance
}

accepted="$(append)"
expected_accepted=$'1|01910000-0000-7000-8000-000000000401|ACCEPTED\n2|01910000-0000-7000-8000-000000000402|ACCEPTED'
[[ "$accepted" == "$expected_accepted" ]] \
  || fail "first append returned unexpected statuses: $accepted"

duplicate="$(append)"
expected_duplicate=$'1|01910000-0000-7000-8000-000000000401|DUPLICATE\n2|01910000-0000-7000-8000-000000000402|DUPLICATE'
[[ "$duplicate" == "$expected_duplicate" ]] \
  || fail "duplicate append returned unexpected statuses: $duplicate"

row_count="$(docker exec "$container" psql \
  --no-psqlrc \
  --username postgres \
  --dbname engram \
  --tuples-only \
  --no-align \
  --command "SELECT count(*) FROM engram.events")"
[[ "$row_count" == "2" ]] \
  || fail "duplicate append created extra rows; expected 2, found $row_count"

printf 'Site-ledger prototype: ACCEPTED then DUPLICATE; durable row count = 2.\n'
