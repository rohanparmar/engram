#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$repo_root"
[[ "${ENGRAM_COMPOSE_INTEGRATION:-0}" == 1 ]] || {
  printf '%s\n' \
    'Compose lifecycle test is destructive only to a unique engram-dev test project.' \
    'Run it with ENGRAM_COMPOSE_INTEGRATION=1.' >&2
  exit 1
}

command -v docker >/dev/null 2>&1 || {
  printf '%s\n' 'Compose lifecycle test requires Docker.' >&2
  exit 1
}
command -v python3 >/dev/null 2>&1 || {
  printf '%s\n' 'Compose lifecycle test requires Python 3 for a random run nonce.' >&2
  exit 1
}

run_id="$(python3 -c 'import secrets; print(secrets.token_hex(12))')"
[[ "$run_id" =~ ^[0-9a-f]{24}$ ]] || {
  printf '%s\n' 'Compose lifecycle test could not generate a safe run nonce.' >&2
  exit 1
}
project="engram-dev-m0009-$run_id"
outside_volume="engram-m0-009-outside-$run_id"
collision_volume="${project}_database_data"
temporal_namespace="engram-compose-lifecycle-$run_id"
compose_file="$repo_root/deploy/compose/docker-compose.yml"
local_docker_validated=0
outside_volume_created=0
collision_volume_created=0
export ENGRAM_DEV_PROJECT="$project"
export ENGRAM_DEV_WAIT_TIMEOUT=600
export ENGRAM_GIT_COMMON_DIR
ENGRAM_GIT_COMMON_DIR="$(
  git -C "$repo_root" rev-parse --path-format=absolute --git-common-dir
)"
host_git_dir="$(
  git -C "$repo_root" rev-parse --path-format=absolute --git-dir
)"
case "$host_git_dir" in
  "$ENGRAM_GIT_COMMON_DIR")
    export ENGRAM_CONTAINER_GIT_DIR=/git-common
    ;;
  "$ENGRAM_GIT_COMMON_DIR"/*)
    export ENGRAM_CONTAINER_GIT_DIR="/git-common/${host_git_dir#"$ENGRAM_GIT_COMMON_DIR"/}"
    ;;
  *)
    printf '%s\n' 'Compose lifecycle test Git directory is outside its common directory.' >&2
    exit 1
    ;;
esac
export ENGRAM_EXPECTED_HEAD
ENGRAM_EXPECTED_HEAD="$(git -C "$repo_root" rev-parse --verify HEAD)"

selected_ports=()
while IFS= read -r selected_port; do
  selected_ports+=("$selected_port")
done < <(
  python3 - <<'PY'
import socket

sockets = []
try:
    for _ in range(12):
        current = socket.socket()
        current.bind(("127.0.0.1", 0))
        sockets.append(current)
    for current in sockets:
        print(current.getsockname()[1])
finally:
    for current in sockets:
        current.close()
PY
)

export ENGRAM_POSTGRES_PORT="${selected_ports[0]}"
export ENGRAM_NATS_PORT="${selected_ports[1]}"
export ENGRAM_NATS_MONITOR_PORT="${selected_ports[2]}"
export ENGRAM_MINIO_PORT="${selected_ports[3]}"
export ENGRAM_TEMPORAL_PORT="${selected_ports[4]}"
export ENGRAM_OTEL_GRPC_PORT="${selected_ports[5]}"
export ENGRAM_OTEL_HTTP_PORT="${selected_ports[6]}"
export ENGRAM_OTEL_HEALTH_PORT="${selected_ports[7]}"
export ENGRAM_GRAFANA_PORT="${selected_ports[8]}"
export ENGRAM_HUB_PORT="${selected_ports[9]}"
export ENGRAM_MODEL_GATEWAY_PORT="${selected_ports[10]}"
export ENGRAM_INSPECTOR_PORT="${selected_ports[11]}"

compose() {
  docker compose \
    --env-file /dev/null \
    --project-name "$project" \
    --file "$compose_file" \
    "$@"
}

fail() {
  printf 'Compose lifecycle test failed: %s\n' "$*" >&2
  if [[ "$local_docker_validated" == 1 ]]; then
    compose ps --all >&2 || true
    compose logs --tail 100 >&2 || true
  fi
  exit 1
}

remove_owned_test_volume() {
  local labels name purpose
  name="$1"
  purpose="$2"
  if ! docker volume inspect "$name" >/dev/null 2>&1; then
    return 0
  fi
  labels="$(
    docker volume inspect --format \
      '{{index .Labels "io.engram.test-run"}}|{{index .Labels "io.engram.test-purpose"}}' \
      "$name"
  )" || return 1
  [[ "$labels" == "$run_id|$purpose" ]] || return 1
  docker volume rm "$name" >/dev/null
}

cleanup() {
  local status=$?
  trap - EXIT
  set +e
  if [[ "$local_docker_validated" != 1 ]]; then
    exit "$status"
  fi

  if [[ "$collision_volume_created" == 1 ]]; then
    if remove_owned_test_volume "$collision_volume" collision; then
      collision_volume_created=0
    else
      printf 'Compose lifecycle cleanup retained unverified collision volume %s.\n' \
        "$collision_volume" >&2
    fi
  fi

  if ! "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
    printf 'Compose lifecycle cleanup retained project %s because guarded reset refused it.\n' \
      "$project" >&2
  fi

  if [[ "$outside_volume_created" == 1 ]]; then
    if remove_owned_test_volume "$outside_volume" outside-control; then
      outside_volume_created=0
    else
      printf 'Compose lifecycle cleanup retained unverified outside volume %s.\n' \
        "$outside_volume" >&2
    fi
  fi
  exit "$status"
}
trap cleanup EXIT

assert_project_namespace_empty() {
  local actual
  actual="$(
    docker ps --all \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.ID}}'
  )"
  [[ -z "$actual" ]] \
    || fail "project namespace retains containers: $project"
  actual="$(
    docker volume ls \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.Name}}'
  )"
  [[ -z "$actual" ]] \
    || fail "project namespace retains volumes: $project"
  actual="$(
    docker network ls \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.Name}}'
  )"
  [[ -z "$actual" ]] \
    || fail "project namespace retains networks: $project"
}

assert_run_namespace_absent() {
  local name
  assert_project_namespace_empty

  for name in \
    "${project}_database_data" \
    "${project}_minio_data" \
    "${project}_nats_data" \
    "$outside_volume"; do
    if docker volume inspect "$name" >/dev/null 2>&1; then
      fail "random test volume name already exists: $name"
    fi
  done
  for name in \
    "${project}_engram-local" \
    "${project}_engram-nats-loopback" \
    "${project}_engram-observability-loopback"; do
    if docker network inspect "$name" >/dev/null 2>&1; then
      fail "random test network name already exists: $name"
    fi
  done
}

expect_volume_absent() {
  local volume="$1"
  if docker volume inspect "$volume" >/dev/null 2>&1; then
    fail "reset retained project volume $volume"
  fi
}

assert_service_volume() {
  local actual container destination expected_name labels service
  service="$1"
  expected_name="$2"
  destination="$3"
  container="$(compose ps --all --quiet "$service" | tr -d '\r')"
  [[ "$container" =~ ^[0-9a-f]{64}$ ]] \
    || fail "$service did not resolve to one full container ID: $container"
  actual="$(
    docker inspect "$container" | python3 -c '
import json
import sys

document = json.load(sys.stdin)
if len(document) != 1:
    raise SystemExit("expected exactly one inspected container")
mounts = sorted(
    "{}|{}".format(item.get("Name", ""), item.get("Destination", ""))
    for item in document[0].get("Mounts", [])
    if item.get("Type") == "volume"
)
print("\n".join(mounts))
'
  )" || fail "$service mount inspection did not produce valid Docker JSON"
  [[ "$actual" == "$expected_name|$destination" ]] \
    || fail "$service volume mounts differ from $expected_name|$destination: $actual"
  labels="$(
    docker volume inspect --format \
      '{{.Driver}}|{{index .Labels "io.engram.stack"}}|{{index .Labels "io.engram.data-scope"}}|{{index .Labels "com.docker.compose.project"}}|{{index .Labels "com.docker.compose.volume"}}' \
      "$expected_name" | tr -d '\r'
  )"
  [[ "$labels" == "local|local-compose|local-development-only|$project|${expected_name#"${project}"_}" ]] \
    || fail "$expected_name has incorrect ownership labels: $labels"
}

assert_project_volumes() {
  local actual expected
  actual="$(
    docker volume ls \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.Name}}' | tr -d '\r' | LC_ALL=C sort
  )"
  expected="$(
    printf '%s\n' \
      "${project}_database_data" \
      "${project}_minio_data" \
      "${project}_nats_data" | LC_ALL=C sort
  )"
  [[ "$actual" == "$expected" ]] \
    || fail "project volume inventory contains missing, foreign, or anonymous data: $actual"
  assert_service_volume database "${project}_database_data" /var/lib/postgresql
  assert_service_volume nats "${project}_nats_data" /data
  assert_service_volume nats-volume-init "${project}_nats_data" /data
  assert_service_volume minio "${project}_minio_data" /data
  assert_service_volume minio-volume-init "${project}_minio_data" /data
}

assert_git_head_parity() {
  local container_head
  container_head="$(
    compose run --rm --no-deps --entrypoint git database-migrate \
      -C /workspace rev-parse --verify HEAD | tr -d '\r'
  )"
  [[ "$container_head" == "$ENGRAM_EXPECTED_HEAD" ]] \
    || fail "container HEAD $container_head != host HEAD $ENGRAM_EXPECTED_HEAD"

  if compose run --rm --no-deps \
      --env ENGRAM_EXPECTED_HEAD=0000000000000000000000000000000000000000 \
      database-migrate >/dev/null 2>&1; then
    fail "migration runner accepted a host/container HEAD mismatch"
  fi
}

canonical_database_health() {
  compose run --rm --no-deps database-migrate \
    /workspace/scripts/db.sh health >/dev/null
}

assert_database_health_tamper_detection() {
  local canonical_checksum tamper_detected
  canonical_checksum="$(
    awk '$2 ~ /^0003_/ {print $1}' "$repo_root/db/migrations/manifest.sha256"
  )"
  [[ "$canonical_checksum" =~ ^[0-9a-f]{64}$ ]] \
    || fail "could not resolve canonical migration checksum for tamper control"

  compose exec --no-TTY database \
    psql --no-psqlrc --username postgres --dbname engram \
      --set ON_ERROR_STOP=1 \
      --command \
      "ALTER TABLE engram_meta.schema_migrations DISABLE TRIGGER reject_schema_migration_history_mutation; UPDATE engram_meta.schema_migrations SET checksum = repeat('f', 64) WHERE version = 3; ALTER TABLE engram_meta.schema_migrations ENABLE TRIGGER reject_schema_migration_history_mutation;" \
    >/dev/null

  tamper_detected=0
  if ! canonical_database_health >/dev/null 2>&1; then
    tamper_detected=1
  fi

  compose exec --no-TTY database \
    psql --no-psqlrc --username postgres --dbname engram \
      --set ON_ERROR_STOP=1 \
      --command \
      "ALTER TABLE engram_meta.schema_migrations DISABLE TRIGGER reject_schema_migration_history_mutation; UPDATE engram_meta.schema_migrations SET checksum = '$canonical_checksum' WHERE version = 3; ALTER TABLE engram_meta.schema_migrations ENABLE TRIGGER reject_schema_migration_history_mutation;" \
    >/dev/null

  [[ "$tamper_detected" == 1 ]] \
    || fail "canonical database health accepted a tampered migration receipt"
  canonical_database_health \
    || fail "canonical database health did not recover after restoring the receipt"
}

temporal_namespace_exists() {
  compose exec --no-TTY temporal-admin \
    temporal operator namespace describe \
      --address temporal:7233 \
      --namespace "$temporal_namespace" >/dev/null 2>&1
}

validate_private_transport_receipt() {
  python3 -c '
import json
import re
import sys

documents = []
for line in sys.stdin:
    try:
        candidate = json.loads(line)
    except json.JSONDecodeError:
        continue
    if candidate.get("kind") == "engram.private_transport_receipt":
        documents.append(candidate)
if len(documents) != 1:
    raise SystemExit(f"expected one private transport receipt, found {len(documents)}")

receipt = documents[0]
grpc = receipt.get("grpc", {})
nats = receipt.get("nats", {})
spans = receipt.get("spans", [])
expected_names = [
    "hello.request",
    "hello.grpc.client",
    "hello.grpc.server",
    "hello.nats.publish",
    "hello.nats.consume",
]
if receipt.get("schema_version") != 1:
    raise SystemExit("private transport receipt schema drifted")
if grpc != {
    "injected_fields": ["traceparent"],
    "method": "/engram.telemetry.internal.Hello/Relay",
    "observed_fields": ["traceparent", "user-agent"],
    "socket": "ipv4-loopback-ephemeral",
    "transport": "loopback-http2",
}:
    raise SystemExit(f"gRPC socket/carrier receipt drifted: {grpc!r}")
if nats != {
    "observed_fields": ["traceparent"],
    "published_fields": ["traceparent"],
    "socket": "loopback-tcp",
    "subject": "engram.hello",
    "transport": "loopback-broker",
}:
    raise SystemExit(f"NATS broker/carrier receipt drifted: {nats!r}")
if [span.get("name") for span in spans] != expected_names:
    raise SystemExit("private transport span sequence drifted")
trace_ids = {span.get("trace_id") for span in spans}
span_ids = [span.get("span_id") for span in spans]
if len(trace_ids) != 1 or not all(re.fullmatch(r"[0-9a-f]{32}", value or "") for value in trace_ids):
    raise SystemExit("private transport did not retain one valid trace ID")
if len(set(span_ids)) != len(expected_names) or not all(
    re.fullmatch(r"[0-9a-f]{16}", value or "") for value in span_ids
):
    raise SystemExit("private transport span IDs are invalid or repeated")
if spans[0].get("parent_span_id") is not None:
    raise SystemExit("private transport root inherited an ambient parent")
for parent, child in zip(spans[:-1], spans[1:], strict=True):
    if child.get("parent_span_id") != parent.get("span_id"):
        raise SystemExit("private transport parent chain is discontinuous")
'
}

assert_telemetry_path() {
  local adapter_query collector_logs datasource_receipt grafana_query hello_output prometheus_query
  local collector_sentinel telemetry_key telemetry_sentinel
  telemetry_key="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
  telemetry_sentinel="site-HOSTILE-OTLP-$run_id"
  collector_sentinel="HOSTILE-OTLP-$run_id"

  hello_output="$(
    ENGRAM_TELEMETRY_PSEUDONYM_KEY_HEX="$telemetry_key" \
    ENGRAM_HELLO_SITE_ID="$telemetry_sentinel" \
    ENGRAM_NATS_URL="nats://127.0.0.1:$ENGRAM_NATS_PORT" \
    ENGRAM_OTEL_HTTP_BASE_URL="http://127.0.0.1:$ENGRAM_OTEL_HTTP_PORT" \
    PYTHONPATH="$repo_root/python" \
      "$repo_root/scripts/mise.sh" exec -- \
        uv run --frozen python services/hello-telemetry/main.py
  )" || fail "private hello OTLP emitter failed"
  [[ "$hello_output" == *'"event":"hello.started"'* \
      && "$hello_output" == *'"event":"hello.completed"'* ]] \
    || fail "private hello did not emit both fixed-schema log events"
  [[ "$hello_output" != *"$telemetry_sentinel"* \
      && "$hello_output" != *"$telemetry_key"* ]] \
    || fail "private hello output exposed raw identity or its runtime key"
  printf '%s\n' "$hello_output" | validate_private_transport_receipt \
    || fail "private hello lacked a valid real gRPC/NATS transport receipt"

  collector_logs=""
  for _ in {1..50}; do
    collector_logs="$(compose logs --no-color otel-collector)"
    if [[ "$collector_logs" == *'"spans": 5'* \
        && "$collector_logs" == *'"metrics": 2, "data points": 10'* \
        && "$collector_logs" == *'"log records": 2'* ]]; then
      break
    fi
    sleep 0.2
  done
  [[ "$collector_logs" == *'"spans": 5'* \
      && "$collector_logs" == *'"metrics": 2, "data points": 10'* \
      && "$collector_logs" == *'"log records": 2'* ]] \
    || fail "collector did not flush the reviewed hello batch before the hostile fixture"

  "$repo_root/scripts/mise.sh" exec -- \
    uv run --frozen python tests/collector_hostile_fixture.py \
      --endpoint "http://127.0.0.1:$ENGRAM_OTEL_HTTP_PORT" \
      --sentinel "$collector_sentinel" \
    || fail "collector rejected the hostile all-signal redaction fixture"

  for _ in {1..50}; do
    collector_logs="$(compose logs --no-color otel-collector)"
    if [[ "$collector_logs" == *'"spans": 1'* \
        && "$collector_logs" == *'"metrics": 4, "data points": 4'* \
        && "$collector_logs" == *'"log records": 1'* ]]; then
      break
    fi
    sleep 0.2
  done

  prometheus_query=""
  for _ in {1..30}; do
    prometheus_query="$(
      compose exec --no-TTY prometheus \
        /bin/promtool query instant \
        http://127.0.0.1:9090 \
        'engram_hello_requests_total{engram_result=""}'
    )" || true
    if [[ "$prometheus_query" == *'engram_operation='* \
        && "$prometheus_query" == *'=> '* ]]; then
      break
    fi
    sleep 1
  done
  [[ "$prometheus_query" == *'engram_operation='* \
      && "$prometheus_query" == *'=> '* ]] \
    || fail "Prometheus never scraped the hostile fixture counter"
  [[ "$prometheus_query" != *"$telemetry_sentinel"* \
      && "$prometheus_query" != *"$collector_sentinel"* \
      && "$prometheus_query" != *'otel_scope_'* \
      && "$prometheus_query" != *"$telemetry_key"* ]] \
    || fail "Prometheus exposed hostile scope/content data or the runtime key"

  adapter_query=""
  for _ in {1..30}; do
    adapter_query="$(
      compose exec --no-TTY prometheus \
        /bin/promtool query instant \
        http://127.0.0.1:9090 \
        'engram_adapter_records_total{engram_result=""}'
    )" || true
    if [[ "$adapter_query" == *'engram_operation='* \
        && "$adapter_query" == *'=> '* ]]; then
      break
    fi
    sleep 1
  done
  [[ "$adapter_query" == *'engram_operation='* \
      && "$adapter_query" == *'=> '* ]] \
    || fail "Prometheus never scraped the reviewed adapter counter"
  [[ "$adapter_query" != *"$telemetry_sentinel"* \
      && "$adapter_query" != *"$collector_sentinel"* \
      && "$adapter_query" != *'otel_scope_'* \
      && "$adapter_query" != *"$telemetry_key"* ]] \
    || fail "adapter metric exposed hostile scope/content data or the runtime key"

  datasource_receipt="$(
    python3 -c \
      'import sys, urllib.request; print(urllib.request.urlopen(sys.argv[1], timeout=10).read().decode())' \
      "http://127.0.0.1:$ENGRAM_GRAFANA_PORT/api/datasources/uid/engram-local-metrics"
  )" || fail "Grafana did not expose its provisioned metrics datasource"
  [[ "$datasource_receipt" == *'"access":"proxy"'* \
      && "$datasource_receipt" == *'"url":"http://prometheus:9090"'* ]] \
    || fail "Grafana datasource is not the immutable internal Prometheus endpoint"

  grafana_query="$(
    python3 -c \
      'import sys, urllib.request; print(urllib.request.urlopen(sys.argv[1], timeout=10).read().decode())' \
      "http://127.0.0.1:$ENGRAM_GRAFANA_PORT/api/datasources/proxy/uid/engram-local-metrics/api/v1/query?query=sum%28engram_hello_requests_total%29"
  )" || fail "Grafana could not query the provisioned Prometheus datasource"
  [[ "$grafana_query" == *'"status":"success"'* \
      && "$grafana_query" == *'"result"'* ]] \
    || fail "Grafana returned a malformed hello-metric query receipt"
  [[ "$grafana_query" != *"$telemetry_sentinel"* \
      && "$grafana_query" != *"$collector_sentinel"* \
      && "$grafana_query" != *"$telemetry_key"* ]] \
    || fail "Grafana exposed raw identity or the runtime key"

  collector_logs="$(compose logs --no-color otel-collector)"
  [[ "$collector_logs" == *'Traces'* \
      && "$collector_logs" == *'Logs'* \
      && "$collector_logs" == *'Metrics'* \
      && "$collector_logs" == *'"metrics": 4, "data points": 4'* \
      && "$collector_logs" == *'"log records": 1'* \
      && "$collector_logs" == *'"spans": 1'* ]] \
    || fail "collector debug exporter lacked the isolated hostile signal receipts"
  [[ "$collector_logs" != *"$telemetry_sentinel"* \
      && "$collector_logs" != *"$collector_sentinel"* \
      && "$collector_logs" != *"$telemetry_key"* ]] \
    || fail "collector logs exposed a hostile OTLP surface, raw identity, or runtime key"
}

if ! "$repo_root/scripts/dev.sh" config >/dev/null; then
  printf '%s\n' \
    'Compose lifecycle test refused the active Docker endpoint or configuration.' >&2
  exit 1
fi
local_docker_validated=1
assert_run_namespace_absent

# Exercise the task graph's literal clean-machine command surface before using
# the convenience wrapper. The explicit project name makes the test parallel-safe.
compose config --quiet
compose up --build --detach --wait --wait-timeout 600
"$repo_root/scripts/dev.sh" health
assert_telemetry_path
assert_git_head_parity
assert_project_volumes
assert_database_health_tamper_detection
compose exec --no-TTY temporal-admin \
  temporal operator namespace create \
    --address temporal:7233 \
    --namespace "$temporal_namespace" \
    --retention 24h >/dev/null
temporal_namespace_exists \
  || fail "Temporal namespace was not durably created"

compose exec --no-TTY database \
  psql --no-psqlrc --username postgres --dbname engram \
    --set ON_ERROR_STOP=1 \
    --command 'CREATE TABLE public.compose_restart_probe (value text PRIMARY KEY);' \
    --command "INSERT INTO public.compose_restart_probe VALUES ('survives-restart');" \
    >/dev/null
compose exec --no-TTY nats sh -eu -c ': > /data/compose-restart-probe'
compose exec --no-TTY minio sh -eu -c ': > /data/compose-restart-probe'

"$repo_root/scripts/dev.sh" restart
"$repo_root/scripts/dev.sh" health
assert_project_volumes
temporal_namespace_exists \
  || fail "Temporal namespace did not survive retained-volume restart"

database_probe="$(
  compose exec --no-TTY database \
    psql --no-psqlrc --username postgres --dbname engram \
      --tuples-only --no-align \
      --command 'SELECT value FROM public.compose_restart_probe;'
)"
[[ "$database_probe" == survives-restart ]] \
  || fail "PostgreSQL named-volume data did not survive restart"
compose exec --no-TTY nats test -f /data/compose-restart-probe \
  || fail "NATS named-volume data did not survive restart"
compose exec --no-TTY minio test -f /data/compose-restart-probe \
  || fail "MinIO named-volume data did not survive restart"

compose stop nats >/dev/null
if "$repo_root/scripts/dev.sh" health >/dev/null 2>&1; then
  fail "health command accepted a stopped NATS service"
fi
compose start nats >/dev/null
compose up --detach --wait --wait-timeout 120 >/dev/null
"$repo_root/scripts/dev.sh" health
assert_project_volumes

outside_volume_created=1
docker volume create \
  --label "io.engram.test-run=$run_id" \
  --label io.engram.test-purpose=outside-control \
  "$outside_volume" >/dev/null
docker run --rm \
  --volume "$outside_volume:/outside" \
  docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 \
  sh -eu -c ': > /outside/must-survive-reset'

"$repo_root/scripts/dev.sh" reset
for volume in database_data minio_data nats_data; do
  expect_volume_absent "${project}_${volume}"
done
docker volume inspect "$outside_volume" >/dev/null \
  || fail "reset deleted a volume outside its Compose project"
docker run --rm \
  --volume "$outside_volume:/outside:ro" \
  docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84 \
  test -f /outside/must-survive-reset \
  || fail "reset modified data outside its Compose project"

collision_volume_created=1
docker volume create \
  --label "io.engram.test-run=$run_id" \
  --label io.engram.test-purpose=collision \
  "$collision_volume" >/dev/null
if "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
  fail "reset accepted a non-Compose exact-name project volume collision"
fi
docker volume inspect "$collision_volume" >/dev/null \
  || fail "reset mutated the non-Compose collision before refusing it"
remove_owned_test_volume "$collision_volume" collision \
  || fail "test could not verify and remove its own collision volume"
collision_volume_created=0

"$repo_root/scripts/dev.sh" up
"$repo_root/scripts/dev.sh" health
assert_project_volumes
if temporal_namespace_exists; then
  fail "Temporal namespace survived project-scoped data reset"
fi

database_reset="$(
  compose exec --no-TTY database \
    psql --no-psqlrc --username postgres --dbname engram \
      --tuples-only --no-align \
      --command "SELECT to_regclass('public.compose_restart_probe') IS NULL;"
)"
[[ "$database_reset" == t ]] || fail "PostgreSQL development data survived reset"
if compose exec --no-TTY nats test -e /data/compose-restart-probe; then
  fail "NATS development data survived reset"
fi
if compose exec --no-TTY minio test -e /data/compose-restart-probe; then
  fail "MinIO development data survived reset"
fi

"$repo_root/scripts/dev.sh" reset
for volume in database_data minio_data nats_data; do
  expect_volume_absent "${project}_${volume}"
done
assert_project_namespace_empty
docker volume inspect "$outside_volume" >/dev/null \
  || fail "final reset deleted the foreign control volume"

printf '%s\n' \
  'Compose clean-start, health, retained-volume restart, failure detection,' \
  'project-scoped reset, foreign-volume preservation, and clean reset passed.'
