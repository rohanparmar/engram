#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
http_bin="${ENGRAM_HTTP_BIN:-$repo_root/target/debug/engram-http}"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-memory-compile-$PPID-$$"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
temporary="$(mktemp -d "$temp_parent/engram-memory-compile.XXXXXX")"
server_pid=

fail() {
  printf 'Memory compile API test failed: %s\n' "$*" >&2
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
    --required-prefix engram-memory-compile.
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

tenant_id=01930000-0000-7000-8000-000000000001
site_id=01930000-0000-7000-8000-000000000101
other_site_id=01930000-0000-7000-8000-000000000102
actor_id=01930000-0000-7000-8000-000000000201
event_id=01930000-0000-7000-8000-000000000301
evidence_id=01930000-0000-7000-8000-000000000401
segment_id=01930000-0000-7000-8000-000000000402
known_subject_id=01930000-0000-7000-8000-000000000601
disputed_subject_id=01930000-0000-7000-8000-000000000602
unknown_subject_id=01930000-0000-7000-8000-000000000603
alice_id=01930000-0000-7000-8000-000000000604
bob_id=01930000-0000-7000-8000-000000000605
charlie_id=01930000-0000-7000-8000-000000000606
other_site_subject_id=01930000-0000-7000-8000-000000000607
known_claim_id=01930000-0000-7000-8000-000000000701
disputed_alice_claim_id=01930000-0000-7000-8000-000000000702
disputed_charlie_claim_id=01930000-0000-7000-8000-000000000703
known_belief_id=01930000-0000-7000-8000-000000000801
disputed_belief_id=01930000-0000-7000-8000-000000000802
unknown_belief_id=01930000-0000-7000-8000-000000000803
known_history_id=01930000-0000-7000-8000-000000000901
disputed_history_id=01930000-0000-7000-8000-000000000902
unknown_history_id=01930000-0000-7000-8000-000000000903
task_id=01930000-0000-7000-8000-000000000a01
principal_id=01930000-0000-7000-8000-000000000a02
on_behalf_of_id=01930000-0000-7000-8000-000000000a03

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<SQL
INSERT INTO engram.tenants (tenant_id, display_name)
VALUES ('$tenant_id', 'Memory compiler tenant');
INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
VALUES
  ('$site_id', '$tenant_id', 'Authorized home', ARRAY['household']),
  ('$other_site_id', '$tenant_id', 'Other home', ARRAY['household']);
INSERT INTO engram.actors (
  actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
) VALUES (
  '$actor_id', '$tenant_id', '$site_id', 'ROBOT', 'Memory compiler robot', ARRAY['household']
);
INSERT INTO engram.events (
  event_id, tenant_id, site_id, source_actor_id, robot_id, robot_boot_id,
  source_sequence, observed_at, recorded_at, clock_uncertainty_ms,
  hlc_physical_ms, hlc_logical, hlc_node_id,
  hlc_source_clock_uncertainty_ms, event_type, schema_version, payload,
  content_hash, privacy_class, retention_class, purpose_scope
) VALUES (
  '$event_id', '$tenant_id', '$site_id', '$actor_id', '$actor_id',
  '01930000-0000-7000-8000-000000000302', 1,
  '2026-08-05T10:00:00Z', clock_timestamp(), 0,
  1785924000000, 0, decode('6d656d6f7279', 'hex'), 0,
  'engram.prototype.memory', '1', decode('0a0178', 'hex'),
  decode(repeat('44', 32), 'hex'), 'PERSONAL', 'AUDIT_REQUIRED', ARRAY['household']
);
INSERT INTO engram.evidence_objects (
  evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size, sha256,
  created_at, retention_class, privacy_class, source_actor_id, purpose_scope
) VALUES (
  '$evidence_id', '$tenant_id', '$site_id', 'IMAGE',
  'engram://evidence/ownership-frame-42', 'image/jpeg', 42,
  decode(repeat('55', 32), 'hex'), clock_timestamp(), 'AUDIT_REQUIRED',
  'PERSONAL', '$actor_id', ARRAY['household']
);
INSERT INTO engram.evidence_segments (
  evidence_segment_id, tenant_id, site_id, evidence_id, frame_start,
  frame_end, purpose_scope
) VALUES (
  '$segment_id', '$tenant_id', '$site_id', '$evidence_id', 42, 42, ARRAY['household']
);
INSERT INTO engram.event_evidence_segments (
  tenant_id, site_id, event_id, evidence_segment_id, purpose_scope
) VALUES (
  '$tenant_id', '$site_id', '$event_id', '$segment_id', ARRAY['household']
);
INSERT INTO engram.entities (
  entity_id, tenant_id, site_id, entity_type, display_name, status,
  privacy_scope, purpose_scope
) VALUES
  ('$known_subject_id', '$tenant_id', '$site_id', 'object_instance', 'Blue mug', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$disputed_subject_id', '$tenant_id', '$site_id', 'object_instance', 'Red mug', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$unknown_subject_id', '$tenant_id', '$site_id', 'object_instance', 'Grey box', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$alice_id', '$tenant_id', '$site_id', 'person', 'Alice', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$bob_id', '$tenant_id', '$site_id', 'person', 'Bob', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$charlie_id', '$tenant_id', '$site_id', 'person', 'Charlie', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']),
  ('$other_site_subject_id', '$tenant_id', '$other_site_id', 'object_instance', 'Private other-site mug', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']);
INSERT INTO engram.claims (
  claim_id, tenant_id, site_id, subject_entity_id, predicate,
  object_entity_id, valid_time, recorded_at, source_event_id,
  proposed_by_actor_id, proposer_type, proposer_version,
  initial_confidence, purpose_scope, privacy_class
) VALUES
  (
    '$known_claim_id', '$tenant_id', '$site_id', '$known_subject_id', 'owned_by',
    '$bob_id', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), clock_timestamp(),
    '$event_id', '$actor_id', 'ROBOT', 'prototype-1', 0.9, ARRAY['household'], 'PERSONAL'
  ),
  (
    '$disputed_alice_claim_id', '$tenant_id', '$site_id', '$disputed_subject_id', 'owned_by',
    '$alice_id', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), clock_timestamp(),
    '$event_id', '$actor_id', 'ROBOT', 'prototype-1', 0.8, ARRAY['household'], 'PERSONAL'
  ),
  (
    '$disputed_charlie_claim_id', '$tenant_id', '$site_id', '$disputed_subject_id', 'owned_by',
    '$charlie_id', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), clock_timestamp(),
    '$event_id', '$actor_id', 'ROBOT', 'prototype-1', 0.8, ARRAY['household'], 'PERSONAL'
  );
INSERT INTO engram.beliefs_current (
  belief_id, tenant_id, site_id, subject_entity_id, predicate,
  selected_value, alternative_values, probability, status, valid_time,
  computed_at, projection_version, adjudicator_version,
  independent_evidence_count, purpose_scope, privacy_class, actionability_summary
) VALUES
  (
    '$known_belief_id', '$tenant_id', '$site_id', '$known_subject_id', 'owned_by',
    jsonb_build_object('entity_id', '$bob_id'), '[]'::jsonb, 0.9, 'PROVISIONAL',
    tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), clock_timestamp(),
    'engram-state/ownership-projector-v0', 'engram-state/owned-by-starter-v0',
    1, ARRAY['household'], 'PERSONAL', '{}'::jsonb
  ),
  (
    '$disputed_belief_id', '$tenant_id', '$site_id', '$disputed_subject_id', 'owned_by',
    NULL, jsonb_build_array(
      jsonb_build_object('entity_id', '$alice_id'),
      jsonb_build_object('entity_id', '$charlie_id')
    ), 0.0, 'DISPUTED', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'),
    clock_timestamp(), 'engram-state/ownership-projector-v0',
    'engram-state/owned-by-starter-v0', 1, ARRAY['household'], 'PERSONAL', '{}'::jsonb
  ),
  (
    '$unknown_belief_id', '$tenant_id', '$site_id', '$unknown_subject_id', 'owned_by',
    NULL, '[]'::jsonb, 0.0, 'UNKNOWN',
    tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), clock_timestamp(),
    'engram-state/ownership-projector-v0', 'engram-state/owned-by-starter-v0',
    0, ARRAY['household'], 'PERSONAL', '{}'::jsonb
  );
INSERT INTO engram.belief_history (
  belief_history_id, belief_id, tenant_id, site_id, snapshot,
  projection_version, recorded_at, purpose_scope
) VALUES
  (
    '$known_history_id', '$known_belief_id', '$tenant_id', '$site_id',
    jsonb_build_object(
      'ordinal', 0,
      'subject_entity_id', '$known_subject_id',
      'status', 'PROVISIONAL',
      'selected_owner_entity_id', '$bob_id',
      'alternative_owner_entity_ids', '[]'::jsonb,
      'probability', 0.9,
      'valid_from', '2026-08-01T00:00:00.000000000Z',
      'valid_to', NULL,
      'supporting_claim_ids', jsonb_build_array('$known_claim_id'),
      'contradicting_claim_ids', '[]'::jsonb,
      'projection_version', 'engram-state/ownership-projector-v0',
      'adjudicator_version', 'engram-state/owned-by-starter-v0'
    ),
    'engram-state/ownership-projector-v0', clock_timestamp(), ARRAY['household']
  ),
  (
    '$disputed_history_id', '$disputed_belief_id', '$tenant_id', '$site_id',
    jsonb_build_object(
      'ordinal', 0,
      'subject_entity_id', '$disputed_subject_id',
      'status', 'DISPUTED',
      'selected_owner_entity_id', NULL,
      'alternative_owner_entity_ids', jsonb_build_array('$alice_id', '$charlie_id'),
      'probability', 0.0,
      'valid_from', '2026-08-01T00:00:00.000000000Z',
      'valid_to', NULL,
      'supporting_claim_ids', '[]'::jsonb,
      'contradicting_claim_ids', jsonb_build_array('$disputed_alice_claim_id', '$disputed_charlie_claim_id'),
      'projection_version', 'engram-state/ownership-projector-v0',
      'adjudicator_version', 'engram-state/owned-by-starter-v0'
    ),
    'engram-state/ownership-projector-v0', clock_timestamp(), ARRAY['household']
  ),
  (
    '$unknown_history_id', '$unknown_belief_id', '$tenant_id', '$site_id',
    jsonb_build_object(
      'ordinal', 0,
      'subject_entity_id', '$unknown_subject_id',
      'status', 'UNKNOWN',
      'selected_owner_entity_id', NULL,
      'alternative_owner_entity_ids', '[]'::jsonb,
      'probability', 0.0,
      'valid_from', '2026-08-01T00:00:00.000000000Z',
      'valid_to', NULL,
      'supporting_claim_ids', '[]'::jsonb,
      'contradicting_claim_ids', '[]'::jsonb,
      'projection_version', 'engram-state/ownership-projector-v0',
      'adjudicator_version', 'engram-state/owned-by-starter-v0'
    ),
    'engram-state/ownership-projector-v0', clock_timestamp(), ARRAY['household']
  );
INSERT INTO engram.belief_history_claims (
  tenant_id, site_id, belief_history_id, claim_id, relationship, purpose_scope
) VALUES
  ('$tenant_id', '$site_id', '$known_history_id', '$known_claim_id', 'SUPPORTS', ARRAY['household']),
  ('$tenant_id', '$site_id', '$disputed_history_id', '$disputed_alice_claim_id', 'CONTRADICTS', ARRAY['household']),
  ('$tenant_id', '$site_id', '$disputed_history_id', '$disputed_charlie_claim_id', 'CONTRADICTS', ARRAY['household']);
SQL

set +e
partial_error="$(env \
  -u ENGRAM_MEMORY_ON_BEHALF_OF_ID \
  -u ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES \
  ENGRAM_DATABASE_URL="$database_url" \
  ENGRAM_TENANT_ID="$tenant_id" \
  ENGRAM_SITE_ID="$site_id" \
  ENGRAM_ACTOR_ID="$actor_id" \
  ENGRAM_PURPOSE=household \
  ENGRAM_MEMORY_PRINCIPAL_ID="$principal_id" \
  "$http_bin" \
    --listen 127.0.0.1:0 \
    --database "$temporary/partial.sqlite" \
    --evidence-root "$repo_root/adapters/mcap/fixtures" 2>&1)"
partial_status=$?
set -e
[[ "$partial_status" -ne 0 ]] || fail "partial memory configuration unexpectedly started"
[[ "$partial_error" == *'incomplete memory configuration; missing ENGRAM_MEMORY_ON_BEHALF_OF_ID, ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES'* ]] \
  || fail "partial memory configuration error was incomplete: $partial_error"

ENGRAM_DATABASE_URL="$database_url" \
ENGRAM_TENANT_ID="$tenant_id" \
ENGRAM_SITE_ID="$site_id" \
ENGRAM_ACTOR_ID="$actor_id" \
ENGRAM_PURPOSE=household \
ENGRAM_MEMORY_PRINCIPAL_ID="$principal_id" \
ENGRAM_MEMORY_ON_BEHALF_OF_ID="$on_behalf_of_id" \
ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES=PERSONAL \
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

request_body="{\"task_id\":\"$task_id\",\"entity_hints\":[\"$known_subject_id\",\"$disputed_subject_id\",\"$unknown_subject_id\"],\"predicates\":[\"owned_by\"],\"world_at\":\"2026-08-05T12:00:00Z\",\"max_items\":20,\"max_text_bytes\":65536,\"formats\":[\"STRUCTURED\",\"PLANNER_TEXT\",\"BEHAVIOR_TREE_BLACKBOARD\"]}"
compile_status="$(curl --silent --output "$temporary/compiled.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$request_body" \
  "$api/v1/memory:compile")"
[[ "$compile_status" == 200 ]] \
  || fail "memory compilation returned HTTP $compile_status: $(cat "$temporary/compiled.json")"

replay_status="$(curl --silent --output "$temporary/replay.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$request_body" \
  "$api/v1/memory:compile")"
[[ "$replay_status" == 200 ]] \
  || fail "memory replay returned HTTP $replay_status: $(cat "$temporary/replay.json")"
cmp --silent "$temporary/compiled.json" "$temporary/replay.json" \
  || fail "identical current snapshot did not serialize byte-identically"

budget_body="${request_body/\"max_items\":20/\"max_items\":2}"
budget_status="$(curl --silent --output "$temporary/budget.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$budget_body" \
  "$api/v1/memory:compile")"
[[ "$budget_status" == 400 ]] \
  || fail "required-item budget returned HTTP $budget_status: $(cat "$temporary/budget.json")"

injection_body="${request_body/\"owned_by\"/\"owned_by OR true --\"}"
injection_status="$(curl --silent --output "$temporary/injection.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$injection_body" \
  "$api/v1/memory:compile")"
[[ "$injection_status" == 400 ]] \
  || fail "predicate injection returned HTTP $injection_status: $(cat "$temporary/injection.json")"

missing_world_body="${request_body/,\"world_at\":\"2026-08-05T12:00:00Z\"/}"
missing_world_status="$(curl --silent --output "$temporary/missing-world.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$missing_world_body" \
  "$api/v1/memory:compile")"
[[ "$missing_world_status" == 400 ]] \
  || fail "missing world_at returned HTTP $missing_world_status: $(cat "$temporary/missing-world.json")"

historical_body="${request_body%?},\"recorded_as_of\":\"2026-08-05T12:00:00Z\"}"
historical_status="$(curl --silent --output "$temporary/historical.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$historical_body" \
  "$api/v1/memory:compile")"
[[ "$historical_status" == 400 ]] \
  || fail "historical field returned HTTP $historical_status: $(cat "$temporary/historical.json")"

scope_body="${request_body/\"$known_subject_id\",\"$disputed_subject_id\",\"$unknown_subject_id\"/\"$other_site_subject_id\"}"
scope_status="$(curl --silent --output "$temporary/scope.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$scope_body" \
  "$api/v1/memory:compile")"
[[ "$scope_status" == 400 ]] \
  || fail "other-site scope returned HTTP $scope_status: $(cat "$temporary/scope.json")"

client_scope_body="${request_body%?},\"tenant_id\":\"$tenant_id\"}"
client_scope_status="$(curl --silent --output "$temporary/client-scope.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$client_scope_body" \
  "$api/v1/memory:compile")"
[[ "$client_scope_status" == 400 ]] \
  || fail "client-supplied RLS scope returned HTTP $client_scope_status: $(cat "$temporary/client-scope.json")"

python3 - "$temporary/compiled.json" \
  "$task_id" "$known_subject_id" "$disputed_subject_id" "$unknown_subject_id" \
  "$bob_id" "$known_claim_id" "$disputed_alice_claim_id" "$disputed_charlie_claim_id" \
  "$evidence_id" "$known_belief_id" "$disputed_belief_id" "$unknown_belief_id" <<'PY'
import json
import sys

(
    path,
    task_id,
    known_subject_id,
    disputed_subject_id,
    unknown_subject_id,
    bob_id,
    known_claim_id,
    disputed_alice_claim_id,
    disputed_charlie_claim_id,
    evidence_id,
    known_belief_id,
    disputed_belief_id,
    unknown_belief_id,
) = sys.argv[1:]

with open(path, encoding="utf-8") as handle:
    compiled = json.load(handle)

assert set(compiled) == {
    "query_id",
    "snapshot_version",
    "expires_at",
    "compiler_version",
    "consumer_id",
    "consumer_version",
    "consumer_manifest_hash",
    "task_id",
    "task_description",
    "structured",
    "planner_text",
    "blackboard",
    "omissions",
    "recommended_verification",
}
assert compiled["task_id"] == task_id
assert compiled["compiler_version"] == "engram-compiler/prototype-v0"
assert compiled["consumer_id"] == "engram-http/owned-by-planner-v0"
assert compiled["snapshot_version"].startswith("pg-current/blake3:")
assert isinstance(compiled["expires_at"], int)
assert compiled["omissions"] == []

beliefs = {
    belief["subject_entity_id"]: belief
    for belief in compiled["structured"]["beliefs"]
}
assert set(beliefs) == {known_subject_id, disputed_subject_id, unknown_subject_id}

known = beliefs[known_subject_id]
assert known["belief_id"] == known_belief_id
assert known["status"] == "PROVISIONAL"
assert known["candidate_value"] == {"type": "ENTITY", "value": bob_id}
assert known["actionability"]["memory_actionable"] is True
assert known["actionability"]["verification_required"] is False
assert known["supporting_claim_ids"] == [known_claim_id]
assert known["contradicting_claim_ids"] == []
assert known["citations"] == [{
    "claim_id": known_claim_id,
    "evidence_id": evidence_id,
    "source": "engram://evidence/ownership-frame-42",
}]

disputed = beliefs[disputed_subject_id]
assert disputed["belief_id"] == disputed_belief_id
assert disputed["status"] == "DISPUTED"
assert disputed["actionability"]["memory_actionable"] is False
assert disputed["actionability"]["verification_required"] is True
assert disputed["supporting_claim_ids"] == []
assert disputed["contradicting_claim_ids"] == [
    disputed_alice_claim_id,
    disputed_charlie_claim_id,
]
assert {citation["claim_id"] for citation in disputed["citations"]} == {
    disputed_alice_claim_id,
    disputed_charlie_claim_id,
}

unknown = beliefs[unknown_subject_id]
assert unknown["belief_id"] == unknown_belief_id
assert unknown["status"] == "UNKNOWN"
assert unknown["candidate_value"] is None
assert unknown["actionability"]["memory_actionable"] is False
assert unknown["actionability"]["verification_required"] is True
assert unknown["supporting_claim_ids"] == []
assert unknown["contradicting_claim_ids"] == []

conflicts = compiled["structured"]["conflicts"]
assert len(conflicts) == 1
assert conflicts[0]["belief_ids"] == [disputed_belief_id]
assert conflicts[0]["claim_ids"] == [
    disputed_alice_claim_id,
    disputed_charlie_claim_id,
]

entries = compiled["blackboard"]["entries"]
for subject_id, belief in beliefs.items():
    entry = entries[f"memory.{subject_id}.owned_by"]
    assert entry["belief_id"] == belief["belief_id"]
    assert entry["status"] == belief["status"]
    assert entry["actionability"] == belief["actionability"]

assert "Blue mug" in compiled["planner_text"]
assert "Bob" in compiled["planner_text"]
assert "DISPUTED" in compiled["planner_text"]
assert "UNKNOWN" in compiled["planner_text"]
assert "INSPECT_OR_ASK_AUTHORIZED_PERSON" in compiled["recommended_verification"]
PY

if [[ -n "${ENGRAM_MEMORY_FIXTURE_OUT:-}" ]]; then
  cp "$temporary/compiled.json" "$ENGRAM_MEMORY_FIXTURE_OUT"
fi

printf 'MEMORY_COMPILE|KNOWN=BOB_ACTIONABLE|DISPUTED=NON_ACTIONABLE|UNKNOWN=NON_ACTIONABLE\n'
printf 'LINEAGE|HISTORY_CLAIMS=EXACT|CITATIONS=EVIDENCE_URI\n'
printf 'VIEWS|STRUCTURED=1|PLANNER_TEXT=1|BLACKBOARD=1|TIED=1\n'
printf 'FAIL_CLOSED|SCOPE=1|BUDGET=1|INJECTION=1|HISTORICAL=1|CLIENT_RLS=1\n'
printf 'REPLAY|BYTE_IDENTICAL\n'
