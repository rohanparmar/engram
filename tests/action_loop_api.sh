#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
http_bin="${ENGRAM_HTTP_BIN:-$repo_root/target/debug/engram-http}"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-action-loop-$PPID-$$"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
temporary="$(mktemp -d "$temp_parent/engram-action-loop.XXXXXX")"
server_pid=

fail() {
  printf 'Action loop API test failed: %s\n' "$*" >&2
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
    --required-prefix engram-action-loop.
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
disputed_subject_id=01920000-0000-7000-8000-000000000604
disputed_alice_claim_id=01920000-0000-7000-8000-000000000704
disputed_bob_claim_id=01920000-0000-7000-8000-000000000705

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<SQL
INSERT INTO engram.tenants (tenant_id, display_name)
VALUES ('$tenant_id', 'Action-loop tenant');
INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
VALUES ('$site_id', '$tenant_id', 'Action-loop site', ARRAY['household']);
INSERT INTO engram.actors (
  actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
) VALUES (
  '$actor_id', '$tenant_id', '$site_id', 'ROBOT', 'Action-loop robot', ARRAY['household']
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

projection_body="{\"subject_entity_id\":\"$subject_id\",\"world_at\":\"2026-08-04T00:00:00.000000789Z\"}"
projection_status="$(curl --silent --output "$temporary/projected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$projection_body" \
  "$api/v1/ownership:project")"
[[ "$projection_status" == 200 ]] \
  || fail "projection returned HTTP $projection_status: $(cat "$temporary/projected.json")"

override_body="{\"subject_entity_id\":\"$subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"enter_medication_storage\",\"repairs\":{\"inspect\":true,\"ask_authorized_person\":true},\"policy\":{\"verdict\":\"ALLOW\"},\"authority\":{\"status\":\"VALID\"}}"
override_status="$(curl --silent --output "$temporary/override-rejected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$override_body" \
  "$api/v1/action-proposals:evaluate")"
[[ "$override_status" == 400 ]] \
  || fail "client policy/authority fields returned HTTP $override_status: $(cat "$temporary/override-rejected.json")"

evaluate_body="{\"subject_entity_id\":\"$subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"handoff_item\",\"repairs\":{\"inspect\":true,\"ask_authorized_person\":true}}"
evaluate_status="$(curl --silent --output "$temporary/evaluated.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$evaluate_body" \
  "$api/v1/action-proposals:evaluate")"
[[ "$evaluate_status" == 200 ]] \
  || fail "Bob evaluation returned HTTP $evaluate_status: $(cat "$temporary/evaluated.json")"

python3 - "$temporary/projected.json" "$temporary/evaluated.json" \
  "$subject_id" "$bob_id" "$bob_claim_id" <<'PY'
import json
import re
import sys
from datetime import datetime
from uuid import UUID

projected_path, evaluated_path, subject_id, bob_id, bob_claim_id = sys.argv[1:]
with open(projected_path, encoding="utf-8") as handle:
    projected = json.load(handle)
with open(evaluated_path, encoding="utf-8") as handle:
    evaluated = json.load(handle)

assert projected["belief"]["selected_owner"]["entity_id"] == bob_id
assert set(evaluated) == {"proposal", "decision"}
proposal = evaluated["proposal"]
decision = evaluated["decision"]
assert set(proposal) == {
    "proposal_id", "subject_entity_id", "intended_recipient_id", "action", "created_at"
}
assert proposal["subject_entity_id"] == subject_id
assert proposal["intended_recipient_id"] == bob_id
assert proposal["action"] == "handoff_item"
assert UUID(proposal["proposal_id"]).version == 7
datetime.fromisoformat(proposal["created_at"].replace("Z", "+00:00"))

assert set(decision) == {
    "decision_id", "final_decision", "reason_codes", "expires_at", "stages",
    "input_snapshot_hash", "policy_version", "authority_epoch", "belief"
}
assert UUID(decision["decision_id"]).version == 7
assert decision["final_decision"] == "USE"
assert decision["reason_codes"] == ["MEMORY_PROVISIONAL_OWNER_MATCH"]
assert decision["stages"] == {
    "safety": "CLEAR",
    "policy": "ALLOW",
    "authority": "NOT_REQUIRED",
    "memory": "USE",
    "planner": "ACCEPTED",
}
datetime.fromisoformat(decision["expires_at"].replace("Z", "+00:00"))
assert re.fullmatch(r"[0-9a-f]{64}", decision["input_snapshot_hash"])
assert set(decision["policy_version"]) == {"name", "version", "content_hash"}
assert re.fullmatch(r"[0-9a-f]{64}", decision["policy_version"]["content_hash"])
assert decision["authority_epoch"] == "0"
assert decision["belief"] == {
    "belief_id": projected["belief"]["belief_id"],
    "belief_history_id": decision["belief"]["belief_history_id"],
    "claim_ids": [bob_claim_id],
    "selected_owner": bob_id,
    "status": "PROVISIONAL",
    "projection_version": "engram-state/ownership-projector-v0",
    "adjudicator_version": "engram-state/owned-by-starter-v0",
}
assert UUID(decision["belief"]["belief_history_id"]).version == 7
PY

persistence="$(docker exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.action_proposals)::text || '|' ||
    (SELECT count(*) FROM engram.action_proposal_beliefs)::text || '|' ||
    (SELECT count(*) FROM engram.action_proposal_claims)::text || '|' ||
    (SELECT count(*) FROM engram.authorization_decisions)::text || '|' ||
    (SELECT count(*) FROM engram.action_outcomes)::text")"
[[ "$persistence" == '1|1|1|1|0' ]] \
  || fail "evaluation persistence counts were unexpected: $persistence"

read -r bob_proposal_id bob_decision_id bob_input_hash < <(
  python3 - "$temporary/evaluated.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    evaluated = json.load(handle)
print(
    evaluated["proposal"]["proposal_id"],
    evaluated["decision"]["decision_id"],
    evaluated["decision"]["input_snapshot_hash"],
)
PY
)
commit_body="{\"proposal_id\":\"$bob_proposal_id\",\"decision_id\":\"$bob_decision_id\",\"started_at\":\"2026-08-05T10:00:00.000Z\",\"ended_at\":\"2026-08-05T10:00:01.000Z\",\"status\":\"SUCCEEDED\",\"observed_effects\":[{\"effect_type\":\"handoff_completed\",\"resource_id\":\"$subject_id\",\"observed_value\":\"recipient=bob\"}]}"
commit_status="$(curl --silent --output "$temporary/committed.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$commit_body" \
  "$api/v1/action-outcomes:commit")"
[[ "$commit_status" == 200 ]] \
  || fail "Bob outcome commit returned HTTP $commit_status: $(cat "$temporary/committed.json"); server: $(cat "$temporary/server.err")"

python3 - "$temporary/committed.json" \
  "$bob_proposal_id" "$bob_decision_id" "$bob_input_hash" "$subject_id" <<'PY'
import json
import sys
from datetime import datetime
from uuid import UUID

path, proposal_id, decision_id, input_hash, subject_id = sys.argv[1:]
with open(path, encoding="utf-8") as handle:
    committed = json.load(handle)

assert set(committed) == {"execution", "outcome"}
execution = committed["execution"]
outcome = committed["outcome"]
assert set(execution) == {
    "execution_id", "proposal_id", "decision_id", "committed_at", "input_snapshot_hash"
}
assert UUID(execution["execution_id"]).version == 7
assert execution["proposal_id"] == proposal_id
assert execution["decision_id"] == decision_id
assert execution["input_snapshot_hash"] == input_hash
datetime.fromisoformat(execution["committed_at"].replace("Z", "+00:00"))

assert set(outcome) == {
    "outcome_id", "status", "started_at", "ended_at", "observed_effects"
}
assert UUID(outcome["outcome_id"]).version == 7
assert outcome["status"] == "SUCCEEDED"
assert outcome["started_at"] == "2026-08-05T10:00:00.000Z"
assert outcome["ended_at"] == "2026-08-05T10:00:01.000Z"
assert outcome["observed_effects"] == [{
    "effect_type": "handoff_completed",
    "resource_id": subject_id,
    "observed_value": "recipient=bob",
}]
PY

committed_persistence="$(docker exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.action_outcomes)::text || '|' ||
    (SELECT count(*) FROM engram.action_outcomes
      WHERE action_proposal_id = '$bob_proposal_id'
        AND decision_id = '$bob_decision_id'
        AND status = 'SUCCEEDED')::text")"
[[ "$committed_persistence" == '1|1' ]] \
  || fail "outcome persistence/linkage was unexpected: $committed_persistence"

alice_evaluate_body="{\"subject_entity_id\":\"$subject_id\",\"intended_recipient_id\":\"$alice_id\",\"action\":\"handoff_item\",\"repairs\":{\"inspect\":true,\"ask_authorized_person\":true}}"
alice_evaluate_status="$(curl --silent --output "$temporary/alice-evaluated.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$alice_evaluate_body" \
  "$api/v1/action-proposals:evaluate")"
[[ "$alice_evaluate_status" == 200 ]] \
  || fail "Alice mismatch evaluation returned HTTP $alice_evaluate_status: $(cat "$temporary/alice-evaluated.json")"

read -r alice_proposal_id alice_decision_id < <(
  python3 - "$temporary/alice-evaluated.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    evaluated = json.load(handle)
assert evaluated["decision"]["final_decision"] == "INSPECT"
assert evaluated["decision"]["stages"]["memory"] == "INSPECT"
assert "MEMORY_OWNER_MISMATCH" in evaluated["decision"]["reason_codes"]
print(evaluated["proposal"]["proposal_id"], evaluated["decision"]["decision_id"])
PY
)
alice_commit_body="{\"proposal_id\":\"$alice_proposal_id\",\"decision_id\":\"$alice_decision_id\",\"started_at\":\"2026-08-05T10:01:00.000Z\",\"ended_at\":\"2026-08-05T10:01:01.000Z\",\"status\":\"SUCCEEDED\",\"observed_effects\":[{\"effect_type\":\"handoff_completed\",\"resource_id\":\"$subject_id\",\"observed_value\":\"recipient=alice\"}]}"
alice_commit_status="$(curl --silent --output "$temporary/alice-rejected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$alice_commit_body" \
  "$api/v1/action-outcomes:commit")"
[[ "$alice_commit_status" == 409 ]] \
  || fail "Alice non-USE commit returned HTTP $alice_commit_status: $(cat "$temporary/alice-rejected.json")"

protected_evaluate_body="{\"subject_entity_id\":\"$subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"enter_medication_storage\",\"repairs\":{\"inspect\":true,\"ask_authorized_person\":true}}"
protected_evaluate_status="$(curl --silent --output "$temporary/protected-evaluated.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$protected_evaluate_body" \
  "$api/v1/action-proposals:evaluate")"
[[ "$protected_evaluate_status" == 200 ]] \
  || fail "protected policy evaluation returned HTTP $protected_evaluate_status: $(cat "$temporary/protected-evaluated.json")"

stale_evaluate_status="$(curl --silent --output "$temporary/stale-evaluated.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$evaluate_body" \
  "$api/v1/action-proposals:evaluate")"
[[ "$stale_evaluate_status" == 200 ]] \
  || fail "pre-reprojection Bob evaluation returned HTTP $stale_evaluate_status: $(cat "$temporary/stale-evaluated.json")"
read -r stale_proposal_id stale_decision_id stale_history_id < <(
  python3 - "$temporary/stale-evaluated.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    evaluated = json.load(handle)
assert evaluated["decision"]["final_decision"] == "USE"
print(
    evaluated["proposal"]["proposal_id"],
    evaluated["decision"]["decision_id"],
    evaluated["decision"]["belief"]["belief_history_id"],
)
PY
)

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

reproject_status="$(curl --silent --output "$temporary/reprojected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$projection_body" \
  "$api/v1/ownership:project")"
[[ "$reproject_status" == 200 ]] \
  || fail "changed ownership reprojection returned HTTP $reproject_status: $(cat "$temporary/reprojected.json")"

stale_commit_body="{\"proposal_id\":\"$stale_proposal_id\",\"decision_id\":\"$stale_decision_id\",\"started_at\":\"2026-08-05T10:02:00.000Z\",\"ended_at\":\"2026-08-05T10:02:01.000Z\",\"status\":\"SUCCEEDED\",\"observed_effects\":[{\"effect_type\":\"handoff_completed\",\"resource_id\":\"$subject_id\",\"observed_value\":\"recipient=bob\"}]}"
stale_commit_status="$(curl --silent --output "$temporary/stale-rejected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$stale_commit_body" \
  "$api/v1/action-outcomes:commit")"
[[ "$stale_commit_status" == 409 ]] \
  || fail "stale belief commit returned HTTP $stale_commit_status: $(cat "$temporary/stale-rejected.json")"

python3 - \
  "$temporary/alice-rejected.json" \
  "$temporary/protected-evaluated.json" \
  "$temporary/reprojected.json" \
  "$temporary/stale-rejected.json" \
  "$alice_proposal_id" "$alice_decision_id" "$stale_history_id" \
  "$bob_id" "$bob_claim_id" "$bob_corroborating_claim_id" <<'PY'
import json
import sys

(
    alice_rejected_path,
    protected_path,
    reprojected_path,
    stale_rejected_path,
    alice_proposal_id,
    alice_decision_id,
    stale_history_id,
    bob_id,
    bob_claim_id,
    corroborating_claim_id,
) = sys.argv[1:]

with open(alice_rejected_path, encoding="utf-8") as handle:
    alice_rejected = json.load(handle)
with open(protected_path, encoding="utf-8") as handle:
    protected = json.load(handle)
with open(reprojected_path, encoding="utf-8") as handle:
    reprojected = json.load(handle)
with open(stale_rejected_path, encoding="utf-8") as handle:
    stale_rejected = json.load(handle)

assert alice_rejected["error"]["code"] == "ENGRAM_DECISION_REJECTED"
assert alice_rejected["error"]["reason_code"] == "DECISION_NOT_EXECUTABLE"
assert alice_rejected["error"]["related_object_ids"] == [
    alice_proposal_id,
    alice_decision_id,
]

decision = protected["decision"]
assert decision["final_decision"] == "DENY"
assert decision["reason_codes"] == ["POLICY_DENIED"]
assert decision["stages"] == {
    "safety": "CLEAR",
    "policy": "DENY",
    "authority": "NOT_EVALUATED",
    "memory": "NOT_EVALUATED",
    "planner": "NOT_EVALUATED",
}

assert reprojected["outcome"] == "PROJECTED"
assert reprojected["belief"]["selected_owner"] == {
    "entity_id": bob_id,
    "display_name": "Bob",
}
assert reprojected["belief"]["probability"] == 0.95
assert reprojected["history"][-1]["supporting_claim_ids"] == [
    bob_claim_id,
    corroborating_claim_id,
]
assert stale_rejected["error"]["code"] == "ENGRAM_DECISION_REJECTED"
assert stale_rejected["error"]["reason_code"] == "BELIEF_SNAPSHOT_CHANGED"
assert stale_history_id not in stale_rejected["error"]["related_object_ids"]
PY

docker exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<SQL
INSERT INTO engram.entities (
  entity_id, tenant_id, site_id, entity_type, display_name, status,
  privacy_scope, purpose_scope
) VALUES (
  '$disputed_subject_id', '$tenant_id', '$site_id', 'object_instance',
  'Disputed book', 'ACTIVE', ARRAY['HOUSEHOLD'], ARRAY['household']
);
INSERT INTO engram.claims (
  claim_id, tenant_id, site_id, subject_entity_id, predicate,
  object_entity_id, valid_time, recorded_at, source_event_id,
  proposed_by_actor_id, proposer_type, proposer_version,
  initial_confidence, purpose_scope, privacy_class
) VALUES
  (
    '$disputed_alice_claim_id', '$tenant_id', '$site_id', '$disputed_subject_id', 'owned_by',
    '$alice_id', tstzrange('2026-08-01T00:00:00Z', NULL, '[)'),
    '2026-08-04T08:00:00Z', '$event_id', '$actor_id',
    'ROBOT', 'prototype-1', 0.8, ARRAY['household'], 'PERSONAL'
  ),
  (
    '$disputed_bob_claim_id', '$tenant_id', '$site_id', '$disputed_subject_id', 'owned_by',
    '$bob_id', tstzrange('2026-08-02T00:00:00Z', NULL, '[)'),
    '2026-08-04T09:00:00Z', '$event_id', '$actor_id',
    'ROBOT', 'prototype-1', 0.8, ARRAY['household'], 'PERSONAL'
  );
SQL

disputed_projection_body="{\"subject_entity_id\":\"$disputed_subject_id\",\"world_at\":\"2026-08-04T00:00:00.000Z\"}"
disputed_projection_status="$(curl --silent --output "$temporary/disputed-projected.json" --write-out '%{http_code}' \
  --header 'Content-Type: application/json' --data "$disputed_projection_body" \
  "$api/v1/ownership:project")"
[[ "$disputed_projection_status" == 200 ]] \
  || fail "disputed ownership projection returned HTTP $disputed_projection_status: $(cat "$temporary/disputed-projected.json")"

disputed_inspect_body="{\"subject_entity_id\":\"$disputed_subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"handoff_item\",\"repairs\":{\"inspect\":true,\"ask_authorized_person\":true}}"
disputed_ask_body="{\"subject_entity_id\":\"$disputed_subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"handoff_item\",\"repairs\":{\"inspect\":false,\"ask_authorized_person\":true}}"
disputed_abstain_body="{\"subject_entity_id\":\"$disputed_subject_id\",\"intended_recipient_id\":\"$bob_id\",\"action\":\"handoff_item\",\"repairs\":{\"inspect\":false,\"ask_authorized_person\":false}}"

for scenario in inspect ask abstain; do
  case "$scenario" in
    inspect) body="$disputed_inspect_body" ;;
    ask) body="$disputed_ask_body" ;;
    abstain) body="$disputed_abstain_body" ;;
  esac
  status="$(curl --silent --output "$temporary/disputed-${scenario}.json" --write-out '%{http_code}' \
    --header 'Content-Type: application/json' --data "$body" \
    "$api/v1/action-proposals:evaluate")"
  [[ "$status" == 200 ]] \
    || fail "disputed $scenario evaluation returned HTTP $status: $(cat "$temporary/disputed-${scenario}.json")"
done

python3 - \
  "$temporary/disputed-projected.json" \
  "$temporary/disputed-inspect.json" \
  "$temporary/disputed-ask.json" \
  "$temporary/disputed-abstain.json" \
  "$disputed_alice_claim_id" "$disputed_bob_claim_id" <<'PY'
import json
import sys

projected_path, inspect_path, ask_path, abstain_path, alice_claim_id, bob_claim_id = sys.argv[1:]
with open(projected_path, encoding="utf-8") as handle:
    projected = json.load(handle)
assert projected["belief"]["status"] == "DISPUTED"
assert projected["belief"]["selected_owner"] is None

for path, expected in [
    (inspect_path, "INSPECT"),
    (ask_path, "ASK"),
    (abstain_path, "ABSTAIN"),
]:
    with open(path, encoding="utf-8") as handle:
        evaluated = json.load(handle)
    decision = evaluated["decision"]
    assert decision["final_decision"] == expected
    assert decision["stages"]["memory"] == expected
    assert decision["belief"]["status"] == "DISPUTED"
    assert decision["belief"]["selected_owner"] is None
    assert decision["belief"]["claim_ids"] == [alice_claim_id, bob_claim_id]
    assert "MEMORY_DISPUTED" in decision["reason_codes"]
PY

final_persistence="$(docker exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.action_proposals)::text || '|' ||
    (SELECT count(*) FROM engram.action_proposal_beliefs)::text || '|' ||
    (SELECT count(*) FROM engram.action_proposal_claims)::text || '|' ||
    (SELECT count(*) FROM engram.authorization_decisions)::text || '|' ||
    (SELECT count(*) FROM engram.action_outcomes)::text || '|' ||
    (SELECT count(*) FROM engram.authorization_decisions
      WHERE final_decision = 'DENY'
        AND policy_result = 'DENY'
        AND authority_result = 'ERROR'
        AND memtrust_result = 'ERROR')::text")"
[[ "$final_persistence" == '7|7|10|7|1|1' ]] \
  || fail "final action-loop persistence counts were unexpected: $final_persistence"

printf 'PROJECTED|ALICE_TO_BOB\n'
printf 'CLIENT_POLICY_AUTHORITY|REJECTED\n'
printf 'EVALUATED|BOB|USE\n'
printf 'COMMITTED|BOB|SUCCEEDED\n'
printf 'MISMATCH|ALICE|INSPECT|COMMIT_REJECTED\n'
printf 'POLICY|PROTECTED|DENY|LOWER_STAGES_NOT_EVALUATED\n'
printf 'REPROJECTED|BOB_LINEAGE_CHANGED|STALE_COMMIT_REJECTED\n'
printf 'DISPUTED|INSPECT|ASK|ABSTAIN\n'
printf 'PERSISTENCE|PROPOSAL=7|BELIEF_LINK=7|CLAIM_LINK=10|DECISION=7|OUTCOME=1\n'
