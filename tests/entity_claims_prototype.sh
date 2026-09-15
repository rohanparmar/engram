#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
entity_claims_cli="$repo_root/services/hub/bin/entity-claims"
append_cli="$repo_root/services/hub/bin/append-events"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-m2-entity-claims-$PPID-$$"

fail() {
  printf 'Entity/claims prototype test failed: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  docker rm --force --volumes "$container" >/dev/null 2>&1 || true
}
trap cleanup EXIT

command -v docker >/dev/null 2>&1 || fail "Docker is required"
[[ -x "$entity_claims_cli" ]] || fail "missing executable entity/claims CLI: $entity_claims_cli"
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

server_version_num="$(docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram \
  --tuples-only --no-align --command 'SHOW server_version_num')"
[[ "$server_version_num" == 180004 ]] \
  || fail "expected PostgreSQL 18.4, got server version $server_version_num"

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

tenant_id=01920000-0000-7000-8000-000000000001
site_id=01920000-0000-7000-8000-000000000101
actor_id=01920000-0000-7000-8000-000000000201
event_id=01920000-0000-7000-8000-000000000401
transfer_event_id=01920000-0000-7000-8000-000000000402
object_id=01920000-0000-7000-8000-000000000601
alice_id=01920000-0000-7000-8000-000000000602
bob_id=01920000-0000-7000-8000-000000000603
claim_id=01920000-0000-7000-8000-000000000701
transfer_claim_id=01920000-0000-7000-8000-000000000702
same_owner_claim_id=01920000-0000-7000-8000-000000000703
dangling_claim_id=01920000-0000-7000-8000-000000000704
wrong_predicate_claim_id=01920000-0000-7000-8000-000000000705
wrong_predicate_transfer_id=01920000-0000-7000-8000-000000000706
cross_subject_claim_id=01920000-0000-7000-8000-000000000707
cross_subject_transfer_id=01920000-0000-7000-8000-000000000708
non_later_claim_id=01920000-0000-7000-8000-000000000709
missing_claim_id=01920000-0000-7000-8000-000000000799
database_url=postgresql://postgres:postgres@127.0.0.1:5432/engram

docker exec "$container" psql \
  --no-psqlrc \
  --username postgres \
  --dbname engram \
  --set ON_ERROR_STOP=1 \
  --command "
    INSERT INTO engram.tenants (tenant_id, display_name)
    VALUES ('$tenant_id', 'Prototype tenant');
    INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
    VALUES ('$site_id', '$tenant_id', 'Prototype site', ARRAY['household']);
    INSERT INTO engram.actors (
      actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
    ) VALUES (
      '$actor_id', '$tenant_id', '$site_id', 'ROBOT', 'Prototype robot',
      ARRAY['household']
    );
  " >/dev/null

event_batch="[
  {
    \"event_id\": \"$event_id\",
    \"source_actor_id\": \"$actor_id\",
    \"robot_id\": \"$actor_id\",
    \"robot_boot_id\": \"01920000-0000-7000-8000-000000000501\",
    \"source_sequence\": 1,
    \"observed_at\": \"2026-08-05T09:00:00Z\",
    \"clock_uncertainty_ms\": 0,
    \"hlc_physical_ms\": 1785920400000,
    \"hlc_logical\": 0,
    \"hlc_node_id_hex\": \"726f626f742d61\",
    \"hlc_source_clock_uncertainty_ms\": 0,
    \"event_type\": \"engram.prototype.ownership_observation\",
    \"schema_version\": \"1\",
    \"payload_hex\": \"0a0178\",
    \"content_hash_hex\": \"3333333333333333333333333333333333333333333333333333333333333333\",
    \"privacy_class\": \"PERSONAL\",
    \"retention_class\": \"AUDIT_REQUIRED\",
    \"purpose_scope\": [\"household\"]
  },
  {
    \"event_id\": \"$transfer_event_id\",
    \"source_actor_id\": \"$actor_id\",
    \"robot_id\": \"$actor_id\",
    \"robot_boot_id\": \"01920000-0000-7000-8000-000000000501\",
    \"source_sequence\": 2,
    \"observed_at\": \"2026-08-05T09:05:00Z\",
    \"clock_uncertainty_ms\": 0,
    \"hlc_physical_ms\": 1785920700000,
    \"hlc_logical\": 0,
    \"hlc_node_id_hex\": \"726f626f742d61\",
    \"hlc_source_clock_uncertainty_ms\": 0,
    \"event_type\": \"engram.prototype.ownership_transfer\",
    \"schema_version\": \"1\",
    \"payload_hex\": \"0a0179\",
    \"content_hash_hex\": \"4444444444444444444444444444444444444444444444444444444444444444\",
    \"privacy_class\": \"PERSONAL\",
    \"retention_class\": \"AUDIT_REQUIRED\",
    \"purpose_scope\": [\"household\"]
  }
]"

printf '%s' "$event_batch" | docker exec --interactive "$container" env \
  ENGRAM_PSQL_BIN=psql \
  /workspace/services/hub/bin/append-events \
  "$database_url" "$tenant_id" "$site_id" "$actor_id" household \
  >/dev/null

entity_claims() {
  docker exec "$container" env ENGRAM_PSQL_BIN=psql \
    /workspace/services/hub/bin/entity-claims \
    "$database_url" "$tenant_id" "$site_id" "$actor_id" household "$@"
}

object_created="$(entity_claims entity-create \
  "$object_id" object_instance UNRESOLVED 'Blue mug candidate' HOUSEHOLD)"
[[ "$object_created" == \
  "ENTITY|$object_id|object_instance|UNRESOLVED|Blue mug candidate|HOUSEHOLD|household" ]] \
  || fail "unresolved object output was unexpected: $object_created"

entity_claims entity-create \
  "$alice_id" person ACTIVE Alice HOUSEHOLD >/dev/null
entity_claims entity-create \
  "$bob_id" person ACTIVE Bob HOUSEHOLD >/dev/null

expected_entities=$'ENTITY|'"$object_id"$'|object_instance|UNRESOLVED|Blue mug candidate|HOUSEHOLD|household\nENTITY|'"$alice_id"$'|person|ACTIVE|Alice|HOUSEHOLD|household\nENTITY|'"$bob_id"$'|person|ACTIVE|Bob|HOUSEHOLD|household'
entities="$(entity_claims entity-list)"
[[ "$entities" == "$expected_entities" ]] \
  || fail "entity list was unexpected: $entities"

object_retrieved="$(entity_claims entity-get "$object_id")"
[[ "$object_retrieved" == "$object_created" ]] \
  || fail "entity get did not preserve unresolved identity: $object_retrieved"

wrong_purpose="$(docker exec "$container" env ENGRAM_PSQL_BIN=psql \
  /workspace/services/hub/bin/entity-claims \
  "$database_url" "$tenant_id" "$site_id" "$actor_id" maintenance entity-list)"
[[ -z "$wrong_purpose" ]] \
  || fail "entity list escaped its purpose scope: $wrong_purpose"

ownership="$(entity_claims ownership-append \
  "$claim_id" "$object_id" "$alice_id" \
  2026-08-01T00:00:00Z 2026-09-01T00:00:00Z \
  "$event_id" ROBOT prototype-1 0.9 PERSONAL)"

IFS='|' read -r kind returned_claim subject predicate object valid_from valid_to \
  recorded_at source_event proposer proposer_type proposer_version confidence \
  purpose privacy status <<< "$ownership"
[[ "$kind" == OWNERSHIP ]] || fail "claim kind was not OWNERSHIP: $ownership"
[[ "$returned_claim" == "$claim_id" ]] || fail "claim ID was not preserved: $ownership"
[[ "$subject" == "$object_id" ]] || fail "claim subject was not preserved: $ownership"
[[ "$predicate" == owned_by ]] || fail "ownership predicate was not typed: $ownership"
[[ "$object" == "$alice_id" ]] || fail "ownership object was not an entity reference: $ownership"
[[ "$valid_from" == 2026-08-01T00:00:00.000000Z ]] \
  || fail "world-valid start was unexpected: $ownership"
[[ "$valid_to" == 2026-09-01T00:00:00.000000Z ]] \
  || fail "world-valid end was unexpected: $ownership"
[[ "$recorded_at" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{6}Z$ ]] \
  || fail "record time was missing or unstable: $ownership"
[[ "$recorded_at" != "$valid_from" ]] \
  || fail "recorded time collapsed into world-valid time: $ownership"
[[ "$source_event" == "$event_id" ]] || fail "source event lineage was missing: $ownership"
[[ "$proposer" == "$actor_id" ]] || fail "proposing actor lineage was missing: $ownership"
[[ "$proposer_type" == ROBOT && "$proposer_version" == prototype-1 ]] \
  || fail "proposer provenance was missing: $ownership"
[[ "$confidence" == 0.9 && "$purpose" == household \
  && "$privacy" == PERSONAL && "$status" == PROPOSED ]] \
  || fail "claim scope/privacy/status was unexpected: $ownership"

listed_ownership="$(entity_claims ownership-list)"
[[ "$listed_ownership" == "$ownership" ]] \
  || fail "claim list did not return exact lineage: $listed_ownership"

set +e
update_error="$(docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --command "UPDATE engram.claims SET status = 'DISPUTED' WHERE claim_id = '$claim_id'" \
  2>&1)"
update_status=$?
delete_error="$(docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --command "DELETE FROM engram.claims WHERE claim_id = '$claim_id'" \
  2>&1)"
delete_status=$?
set -e

[[ "$update_status" -ne 0 && "$update_error" == *'engram.claims is append-only; UPDATE is forbidden'* ]] \
  || fail "claim UPDATE did not hit the append-only guard: $update_error"
[[ "$delete_status" -ne 0 && "$delete_error" == *'engram.claims is append-only; DELETE is forbidden'* ]] \
  || fail "claim DELETE did not hit the append-only guard: $delete_error"

surviving="$(entity_claims ownership-list)"
[[ "$surviving" == "$ownership" ]] \
  || fail "claim changed after rejected mutation: $surviving"

artifact_counts() {
  local candidate_claim_id="$1"
  docker exec "$container" psql \
    --no-psqlrc --username postgres --dbname engram \
    --tuples-only --no-align \
    --command "
      SELECT
        (SELECT count(*) FROM engram.claims
          WHERE claim_id = '$candidate_claim_id')::text
        || '|'
        || (SELECT count(*) FROM engram.claim_edges
          WHERE from_claim_id = '$candidate_claim_id')::text;
    " | tr -d '[:space:]'
}

expect_transfer_rejected() {
  local label="$1"
  local expected_error="$2"
  local candidate_claim_id="$3"
  shift 3

  set +e
  local rejection
  rejection="$(entity_claims ownership-transfer "$candidate_claim_id" "$@" 2>&1)"
  local rejection_status=$?
  set -e

  [[ "$rejection_status" -ne 0 && "$rejection" == *"$expected_error"* ]] \
    || fail "$label transfer was not rejected as expected: $rejection"
  [[ "$(artifact_counts "$candidate_claim_id")" == '0|0' ]] \
    || fail "$label transfer left a partial claim or edge"
}

expect_transfer_rejected non-later 'must begin later in world time' \
  "$non_later_claim_id" "$object_id" "$bob_id" \
  2026-08-01T00:00:00Z - "$transfer_event_id" "$claim_id" \
  HUMAN prototype-1 0.95 PERSONAL

transfer="$(entity_claims ownership-transfer \
  "$transfer_claim_id" "$object_id" "$bob_id" \
  2026-08-10T00:00:00Z - "$transfer_event_id" "$claim_id" \
  HUMAN prototype-1 0.95 PERSONAL)"

IFS='|' read -r transfer_kind returned_transfer_claim transfer_subject \
  transfer_owner transfer_valid_from transfer_valid_to transfer_recorded_at \
  transfer_source_event transfer_proposer transfer_proposer_type \
  transfer_proposer_version transfer_confidence transfer_purpose \
  transfer_privacy transfer_status transfer_edge_kind superseded_claim \
  <<< "$transfer"
[[ "$transfer_kind" == OWNERSHIP_TRANSFER ]] \
  || fail "transfer kind was unexpected: $transfer"
[[ "$returned_transfer_claim" == "$transfer_claim_id" \
  && "$transfer_subject" == "$object_id" && "$transfer_owner" == "$bob_id" ]] \
  || fail "transfer claim identity was unexpected: $transfer"
[[ "$transfer_valid_from" == 2026-08-10T00:00:00.000000Z \
  && -z "$transfer_valid_to" ]] \
  || fail "transfer world-valid interval was unexpected: $transfer"
[[ "$transfer_recorded_at" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{6}Z$ ]] \
  || fail "transfer record time was missing: $transfer"
[[ "$transfer_source_event" == "$transfer_event_id" \
  && "$transfer_proposer" == "$actor_id" \
  && "$transfer_proposer_type" == HUMAN \
  && "$transfer_proposer_version" == prototype-1 ]] \
  || fail "transfer provenance was unexpected: $transfer"
[[ "$transfer_confidence" == 0.95 && "$transfer_purpose" == household \
  && "$transfer_privacy" == PERSONAL && "$transfer_status" == PROPOSED ]] \
  || fail "transfer scope/privacy/status was unexpected: $transfer"
[[ "$transfer_edge_kind" == SUPERSEDES && "$superseded_claim" == "$claim_id" ]] \
  || fail "transfer edge direction was unexpected: $transfer"

lineage="$(entity_claims ownership-lineage "$object_id")"
expected_lineage=$'OWNERSHIP_LINEAGE_CLAIM|'"$claim_id|$object_id|$alice_id|2026-08-01T00:00:00.000000Z|2026-09-01T00:00:00.000000Z|$event_id"$'\nOWNERSHIP_LINEAGE_CLAIM|'"$transfer_claim_id|$object_id|$bob_id|2026-08-10T00:00:00.000000Z||$transfer_event_id"$'\nOWNERSHIP_LINEAGE_EDGE|'"$transfer_claim_id|SUPERSEDES|$claim_id|$transfer_event_id|household"
[[ "$lineage" == "$expected_lineage" ]] \
  || fail "ownership lineage was unexpected: $lineage"

set +e
replay_error="$(entity_claims ownership-transfer \
  "$transfer_claim_id" "$object_id" "$bob_id" \
  2026-08-10T00:00:00Z - "$transfer_event_id" "$claim_id" \
  HUMAN prototype-1 0.95 PERSONAL 2>&1)"
replay_status=$?
set -e
[[ "$replay_status" -ne 0 && "$replay_error" == *'claim ID already exists'* ]] \
  || fail "identical transfer replay was not rejected clearly: $replay_error"

subject_counts="$(docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram \
  --tuples-only --no-align \
  --command "
    SELECT
      (SELECT count(*) FROM engram.claims
        WHERE subject_entity_id = '$object_id' AND predicate = 'owned_by')::text
      || '|'
      || (SELECT count(*) FROM engram.claim_edges
        WHERE from_claim_id = '$transfer_claim_id'
          AND to_claim_id = '$claim_id'
          AND edge_kind = 'SUPERSEDES')::text;
  " | tr -d '[:space:]')"
[[ "$subject_counts" == '2|1' ]] \
  || fail "transfer replay changed immutable lineage counts: $subject_counts"

expect_transfer_rejected self-owner 'must change owner' \
  "$same_owner_claim_id" "$object_id" "$alice_id" \
  2026-08-20T00:00:00Z - "$transfer_event_id" "$claim_id" \
  HUMAN prototype-1 0.95 PERSONAL

expect_transfer_rejected dangling 'not found in the current scope' \
  "$dangling_claim_id" "$object_id" "$bob_id" \
  2026-08-20T00:00:00Z - "$transfer_event_id" "$missing_claim_id" \
  HUMAN prototype-1 0.95 PERSONAL

docker exec "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --command "
    INSERT INTO engram.claims (
      claim_id, tenant_id, site_id, subject_entity_id, predicate,
      object_entity_id, valid_time, source_event_id, proposed_by_actor_id,
      proposer_type, proposer_version, initial_confidence, purpose_scope,
      privacy_class
    ) VALUES
      (
        '$wrong_predicate_claim_id', '$tenant_id', '$site_id', '$object_id',
        'assigned_to', '$alice_id',
        tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), '$event_id', '$actor_id',
        'ROBOT', 'fixture-1', 0.5, ARRAY['household'], 'PERSONAL'
      ),
      (
        '$cross_subject_claim_id', '$tenant_id', '$site_id', '$alice_id',
        'owned_by', '$bob_id',
        tstzrange('2026-08-01T00:00:00Z', NULL, '[)'), '$event_id', '$actor_id',
        'ROBOT', 'fixture-1', 0.5, ARRAY['household'], 'PERSONAL'
      );
  " >/dev/null

expect_transfer_rejected wrong-predicate 'must use predicate owned_by' \
  "$wrong_predicate_transfer_id" "$object_id" "$bob_id" \
  2026-08-20T00:00:00Z - "$transfer_event_id" "$wrong_predicate_claim_id" \
  HUMAN prototype-1 0.95 PERSONAL

expect_transfer_rejected cross-subject 'must have the same subject' \
  "$cross_subject_transfer_id" "$object_id" "$bob_id" \
  2026-08-20T00:00:00Z - "$transfer_event_id" "$cross_subject_claim_id" \
  HUMAN prototype-1 0.95 PERSONAL

printf '%s\n' "$entities"
printf '%s\n' "$ownership"
printf '%s\n' "$transfer"
printf '%s\n' "$lineage"
printf 'IMMUTABLE|UPDATE|REJECTED\n'
printf 'IMMUTABLE|DELETE|REJECTED\n'
printf 'Entity/claims prototype: Alice-to-Bob has 2 immutable ownership claims and 1 directed SUPERSEDES edge.\n'
