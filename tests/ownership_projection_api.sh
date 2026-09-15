#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
http_bin="${ENGRAM_HTTP_BIN:-$repo_root/target/debug/engram-http}"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-m2-projection-$PPID-$$"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
temporary="$(mktemp -d "$temp_parent/engram-m2-projection.XXXXXX")"
server_pid=

fail() {
  printf 'Ownership projection API test failed: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  if [[ -n "$server_pid" ]]; then
    kill "$server_pid" >/dev/null 2>&1 || true
    wait "$server_pid" >/dev/null 2>&1 || true
  fi
  docker rm --force --volumes "$container" >/dev/null 2>&1 || true
  python3 "$repo_root/scripts/remove_temp_dir.py" \
    --target "$temporary" \
    --allowed-parent "$temp_parent" \
    --required-prefix engram-m2-projection.
}
trap cleanup EXIT

command -v docker >/dev/null 2>&1 || fail "Docker is required"
command -v curl >/dev/null 2>&1 || fail "curl is required"
command -v python3 >/dev/null 2>&1 || fail "python3 is required"
[[ -x "$http_bin" ]] || fail "build engram-http first: $http_bin"

if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build --tag "$image" "$repo_root/db/container"
fi

docker run --detach --name "$container" \
  --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres \
  --publish 127.0.0.1::5432 \
  "$image" >/dev/null

for _ in {1..100}; do
  if docker logs "$container" 2>&1 \
      | grep -Fq 'PostgreSQL init process complete' \
      && docker exec "$container" psql \
        --no-psqlrc --username postgres --dbname engram \
        --command 'SELECT 1' >/dev/null 2>&1; then
    break
  fi
  sleep 0.1
done
docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram \
  --command 'SELECT 1' >/dev/null 2>&1 \
  || fail "PostgreSQL did not become ready"

binding="$(docker port "$container" 5432/tcp)"
postgres_port="${binding##*:}"
[[ "$postgres_port" =~ ^[0-9]+$ ]] || fail "unexpected PostgreSQL binding: $binding"
database_url="postgresql://postgres:postgres@127.0.0.1:${postgres_port}/engram"

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<'SQL'
CREATE SCHEMA engram_meta;
CREATE TABLE engram_meta.schema_migrations (
  version integer PRIMARY KEY CHECK (version > 0),
  name text NOT NULL UNIQUE,
  checksum text NOT NULL,
  applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  applied_by name NOT NULL DEFAULT session_user,
  server_version integer NOT NULL DEFAULT current_setting('server_version_num')::integer
);
SQL

for migration in "$repo_root"/db/migrations/*.sql; do
  docker exec --interactive "$container" psql \
    --no-psqlrc --username postgres --dbname engram \
    --set ON_ERROR_STOP=1 --single-transaction --file - \
    < "$migration" >/dev/null
done

tenant_id=01920000-0000-7000-8000-000000000001
site_id=01920000-0000-7000-8000-000000000101
actor_id=01920000-0000-7000-8000-000000000201
event_id=01920000-0000-7000-8000-000000000401
subject_id=01920000-0000-7000-8000-000000000601
alice_id=01920000-0000-7000-8000-000000000602
bob_id=01920000-0000-7000-8000-000000000603
alice_claim_id=01920000-0000-7000-8000-000000000701
bob_claim_id=01920000-0000-7000-8000-000000000702
bob_corroborating_claim_id=01920000-0000-7000-8000-000000000703

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<SQL
INSERT INTO engram.tenants (tenant_id, display_name)
VALUES ('$tenant_id', 'Projection tenant');
INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
VALUES ('$site_id', '$tenant_id', 'Projection site', ARRAY['household']);
INSERT INTO engram.actors (
  actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
) VALUES (
  '$actor_id', '$tenant_id', '$site_id', 'ROBOT', 'Projection robot', ARRAY['household']
);
INSERT INTO engram.events (
  event_id, tenant_id, site_id, source_actor_id, robot_id, robot_boot_id,
  source_sequence, observed_at, recorded_at, clock_uncertainty_ms,
  hlc_physical_ms, hlc_logical, hlc_node_id,
  hlc_source_clock_uncertainty_ms, event_type, schema_version, payload,
  content_hash, privacy_class, retention_class, purpose_scope
) VALUES (
  '$event_id', '$tenant_id', '$site_id', '$actor_id', '$actor_id',
  '01920000-0000-7000-8000-000000000501', 1,
  '2026-08-01T00:00:00Z', '2026-08-01T00:00:00Z', 0,
  1785542400000, 0, decode('726f626f742d61', 'hex'), 0,
  'engram.prototype.ownership_transfer', '1', decode('0a0178', 'hex'),
  decode(repeat('33', 32), 'hex'), 'PERSONAL', 'AUDIT_REQUIRED', ARRAY['household']
);
INSERT INTO engram.entities (
  entity_id, tenant_id, site_id, entity_type, display_name, status,
  privacy_scope, purpose_scope
) VALUES
  ('$subject_id', '$tenant_id', '$site_id', 'object_instance', 'Blue mug', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$alice_id', '$tenant_id', '$site_id', 'person', 'Alice', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$bob_id', '$tenant_id', '$site_id', 'person', 'Bob', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']);
INSERT INTO engram.claims (
  claim_id, tenant_id, site_id, subject_entity_id, predicate,
  object_entity_id, valid_time, recorded_at, source_event_id,
  proposed_by_actor_id, proposer_type, proposer_version,
  initial_confidence, purpose_scope, privacy_class
) VALUES
  (
    '$bob_claim_id', '$tenant_id', '$site_id', '$subject_id', 'owned_by',
    '$bob_id', tstzrange('2026-08-03T00:00:00Z', NULL, '[)'),
    '2026-08-04T08:30:00.654321Z', '$event_id', '$actor_id',
    'ROBOT', 'prototype-1', 0.9, ARRAY['household'], 'PERSONAL'
  ),
  (
    '$alice_claim_id', '$tenant_id', '$site_id', '$subject_id', 'owned_by',
    '$alice_id', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'),
    '2026-08-05T12:00:00.123456Z', '$event_id', '$actor_id',
    'ROBOT', 'prototype-1', 0.7, ARRAY['household'], 'PERSONAL'
  );
INSERT INTO engram.claim_edges (
  tenant_id, site_id, from_claim_id, to_claim_id, edge_kind,
  source_event_id, purpose_scope
) VALUES (
  '$tenant_id', '$site_id', '$bob_claim_id', '$alice_claim_id',
  'SUPERSEDES', '$event_id', ARRAY['household']
);
SQL

set +e
partial_error="$(env \
  -u ENGRAM_DATABASE_URL \
  -u ENGRAM_TENANT_ID \
  -u ENGRAM_SITE_ID \
  -u ENGRAM_ACTOR_ID \
  -u ENGRAM_PURPOSE \
  ENGRAM_PURPOSE=household \
  "$http_bin" \
    --listen 127.0.0.1:0 \
    --database "$temporary/partial.sqlite" \
    --evidence-root "$repo_root/adapters/mcap/fixtures" 2>&1)"
partial_status=$?
set -e
[[ "$partial_status" -ne 0 ]] \
  || fail "partial ownership configuration unexpectedly started"
[[ "$partial_error" == *'incomplete ownership configuration; missing ENGRAM_DATABASE_URL, ENGRAM_TENANT_ID, ENGRAM_SITE_ID, ENGRAM_ACTOR_ID'* ]] \
  || fail "partial ownership configuration error was incomplete: $partial_error"

ENGRAM_DATABASE_URL="$database_url" \
ENGRAM_TENANT_ID="$tenant_id" \
ENGRAM_SITE_ID="$site_id" \
ENGRAM_ACTOR_ID="$actor_id" \
ENGRAM_PURPOSE=household \
  "$http_bin" \
    --listen 127.0.0.1:0 \
    --database "$temporary/edge.sqlite" \
    --evidence-root "$repo_root/adapters/mcap/fixtures" \
    >"$temporary/server.out" 2>"$temporary/server.err" &
server_pid=$!

api_port=
for _ in {1..100}; do
  api_port="$(sed -n 's|^listening=http://127\.0\.0\.1:\([0-9][0-9]*\)$|\1|p' "$temporary/server.out")"
  if [[ -n "$api_port" ]] && curl --silent --fail "http://127.0.0.1:${api_port}/healthz" >/dev/null; then
    break
  fi
  if ! kill -0 "$server_pid" >/dev/null 2>&1; then
    fail "engram-http exited: $(cat "$temporary/server.err")"
  fi
  sleep 0.05
done
[[ -n "$api_port" ]] || fail "engram-http did not report its listener"
api="http://127.0.0.1:${api_port}"

request_body="{\"subject_entity_id\":\"$subject_id\",\"world_at\":\"2026-08-04T00:00:00.000000789Z\"}"
project_status="$(curl --silent --output "$temporary/projected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$request_body" \
  "$api/v1/ownership:project")"
[[ "$project_status" == 200 ]] \
  || fail "projection returned HTTP $project_status: $(cat "$temporary/projected.json")"

get_status="$(curl --silent --output "$temporary/current.json" --write-out '%{http_code}' \
  "$api/v1/ownership/$subject_id")"
[[ "$get_status" == 200 ]] \
  || fail "current trace returned HTTP $get_status: $(cat "$temporary/current.json")"

replay_status="$(curl --silent --output "$temporary/replay.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$request_body" \
  "$api/v1/ownership:project")"
[[ "$replay_status" == 200 ]] \
  || fail "identical replay returned HTTP $replay_status: $(cat "$temporary/replay.json")"

missing_status="$(curl --silent --output "$temporary/missing.json" --write-out '%{http_code}' \
  "$api/v1/ownership/$alice_id")"
[[ "$missing_status" == 404 ]] \
  || fail "missing belief returned HTTP $missing_status: $(cat "$temporary/missing.json")"

python3 - \
  "$temporary/projected.json" "$temporary/current.json" "$temporary/replay.json" \
  "$subject_id" "$alice_id" "$bob_id" "$alice_claim_id" "$bob_claim_id" "$event_id" <<'PY'
import json
import sys

projected_path, current_path, replay_path = sys.argv[1:4]
subject_id, alice_id, bob_id, alice_claim_id, bob_claim_id, event_id = sys.argv[4:]

with open(projected_path, encoding="utf-8") as handle:
    projected = json.load(handle)
with open(current_path, encoding="utf-8") as handle:
    current = json.load(handle)
with open(replay_path, encoding="utf-8") as handle:
    replay = json.load(handle)

assert projected["outcome"] == "PROJECTED"
assert current["outcome"] == "CURRENT"
assert replay["outcome"] == "UNCHANGED"
assert projected["subject"] == {
    "entity_id": subject_id,
    "display_name": "Blue mug",
    "status": "ACTIVE",
}

belief = projected["belief"]
assert belief["predicate"] == "owned_by"
assert belief["status"] == "PROVISIONAL"
assert belief["selected_owner"] == {"entity_id": bob_id, "display_name": "Bob"}
assert belief["alternative_owners"] == []
assert belief["probability"] == 0.9
assert belief["valid_from"] == "2026-08-03T00:00:00.000000000Z"
assert belief["valid_to"] is None
assert belief["projection_version"] == "engram-state/ownership-projector-v0"
assert belief["adjudicator_version"] == "engram-state/owned-by-starter-v0"
assert isinstance(belief["belief_id"], str)
assert isinstance(belief["computed_at"], str)

claims = {claim["claim_id"]: claim for claim in projected["claims"]}
assert list(sorted(claims)) == [alice_claim_id, bob_claim_id]
assert claims[alice_claim_id]["owner"] == {"entity_id": alice_id, "display_name": "Alice"}
assert claims[alice_claim_id]["recorded_at"] == "2026-08-05T12:00:00.123456000Z"
assert claims[alice_claim_id]["source_event_id"] == event_id
assert claims[alice_claim_id]["initial_confidence"] == 0.7
assert claims[alice_claim_id]["relationship"] == "SUPPORTS"
assert claims[alice_claim_id]["verdict"] == "SUPPORT"
assert "SUPERSEDED_AT_LATER_WORLD_TIME" in claims[alice_claim_id]["reason_codes"]
assert claims[bob_claim_id]["owner"] == {"entity_id": bob_id, "display_name": "Bob"}
assert claims[bob_claim_id]["recorded_at"] == "2026-08-04T08:30:00.654321000Z"
assert claims[bob_claim_id]["relationship"] == "SUPPORTS"
assert claims[bob_claim_id]["verdict"] == "SUPPORT"
assert "VALID_OWNERSHIP_TRANSFER" in claims[bob_claim_id]["reason_codes"]

assert projected["history"] == [
    {
        "status": "PROVISIONAL",
        "selected_owner": {"entity_id": alice_id, "display_name": "Alice"},
        "alternative_owners": [],
        "valid_from": "2026-08-01T00:00:00.000000000Z",
        "valid_to": "2026-08-03T00:00:00.000000000Z",
        "supporting_claim_ids": [alice_claim_id],
        "contradicting_claim_ids": [],
    },
    {
        "status": "PROVISIONAL",
        "selected_owner": {"entity_id": bob_id, "display_name": "Bob"},
        "alternative_owners": [],
        "valid_from": "2026-08-03T00:00:00.000000000Z",
        "valid_to": None,
        "supporting_claim_ids": [bob_claim_id],
        "contradicting_claim_ids": [],
    },
]

for candidate in (current, replay):
    candidate_without_outcome = dict(candidate)
    candidate_without_outcome.pop("outcome")
    projected_without_outcome = dict(projected)
    projected_without_outcome.pop("outcome")
    assert candidate_without_outcome == projected_without_outcome
PY

initial_persistence="$(docker exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.beliefs_current)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history)::text || '|' ||
    (SELECT count(*) FROM engram.belief_current_claims)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history_claims)::text")"
[[ "$initial_persistence" == '1|2|1|2' ]] \
  || fail "initial persistence/lineage counts were unexpected: $initial_persistence"

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<SQL
INSERT INTO engram.claims (
  claim_id, tenant_id, site_id, subject_entity_id, predicate,
  object_entity_id, valid_time, recorded_at, source_event_id,
  proposed_by_actor_id, proposer_type, proposer_version,
  initial_confidence, purpose_scope, privacy_class
) VALUES (
  '$bob_corroborating_claim_id', '$tenant_id', '$site_id', '$subject_id', 'owned_by',
  '$bob_id', tstzrange('2026-08-03T00:00:00Z', NULL, '[)'),
  '2026-08-06T09:15:00.111222Z', '$event_id', '$actor_id',
  'ROBOT', 'prototype-1', 0.95, ARRAY['household'], 'PERSONAL'
);
SQL

changed_status="$(curl --silent --output "$temporary/changed.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$request_body" \
  "$api/v1/ownership:project")"
[[ "$changed_status" == 200 ]] \
  || fail "changed reprojection returned HTTP $changed_status: $(cat "$temporary/changed.json")"

python3 - \
  "$temporary/projected.json" "$temporary/changed.json" \
  "$bob_id" "$bob_claim_id" "$bob_corroborating_claim_id" <<'PY'
import json
import sys

projected_path, changed_path, bob_id, bob_claim_id, corroborating_claim_id = sys.argv[1:]
with open(projected_path, encoding="utf-8") as handle:
    projected = json.load(handle)
with open(changed_path, encoding="utf-8") as handle:
    changed = json.load(handle)

assert changed["outcome"] == "PROJECTED"
assert changed["belief"]["belief_id"] == projected["belief"]["belief_id"]
assert changed["belief"]["selected_owner"] == {"entity_id": bob_id, "display_name": "Bob"}
assert changed["belief"]["probability"] == 0.95
assert changed["history"][1]["supporting_claim_ids"] == [bob_claim_id, corroborating_claim_id]
assert changed["claims"][2]["claim_id"] == corroborating_claim_id
PY

changed_persistence="$(docker exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.beliefs_current)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history)::text || '|' ||
    (SELECT count(*) FROM engram.belief_current_claims)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history_claims)::text")"
[[ "$changed_persistence" == '1|4|2|5' ]] \
  || fail "changed persistence/lineage counts were unexpected: $changed_persistence"

printf 'PROJECTED|%s|BOB|0.9\n' "$subject_id"
printf 'HISTORY|ALICE|BOB\n'
printf 'LATE_RECORDED_ALICE|PRESERVED_NOT_SELECTED\n'
printf 'PERSISTENCE|CURRENT=1|HISTORY=2|CURRENT_LINEAGE=1|HISTORY_LINEAGE=2\n'
printf 'REPLAY|UNCHANGED\n'
printf 'REPROJECTED|STABLE_BELIEF_ID|PROBABILITY=0.95\n'
printf 'PARTIAL_CONFIG|REJECTED\n'
