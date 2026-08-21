#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
compose_file="$repo_root/deploy/compose/docker-compose.yml"
project="${ENGRAM_DEV_PROJECT:-engram-dev}"
wait_timeout="${ENGRAM_DEV_WAIT_TIMEOUT:-300}"
git_common_dir=""
git_dir=""
container_git_dir=""
expected_head=""
reset_container_ids=""

fail() {
  printf 'Local Compose error: %s\n' "$*" >&2
  exit 1
}

validate_project() {
  [[ "$project" =~ ^engram-dev(-[a-z0-9][a-z0-9-]{0,30})?$ ]] \
    || fail "ENGRAM_DEV_PROJECT must be engram-dev or an engram-dev-* test namespace"
  [[ "$project" != *-- && "$project" != *--* ]] \
    || fail "ENGRAM_DEV_PROJECT must not contain empty name segments"
}

validate_scalar() {
  local name="$1"
  local value="$2"
  [[ "$value" =~ ^[A-Za-z0-9_-]+$ ]] \
    || fail "$name accepts only ASCII letters, digits, underscore, and hyphen"
}

validate_ports() {
  local name value
  local -a names=(
    ENGRAM_POSTGRES_PORT
    ENGRAM_NATS_PORT
    ENGRAM_NATS_MONITOR_PORT
    ENGRAM_MINIO_PORT
    ENGRAM_TEMPORAL_PORT
    ENGRAM_OTEL_GRPC_PORT
    ENGRAM_OTEL_HTTP_PORT
    ENGRAM_OTEL_HEALTH_PORT
    ENGRAM_GRAFANA_PORT
    ENGRAM_HUB_PORT
    ENGRAM_MODEL_GATEWAY_PORT
    ENGRAM_INSPECTOR_PORT
  )
  local -a defaults=(5432 4222 8222 9000 7233 4317 4318 13133 3001 8081 8082 3000)
  local seen_ports=" "
  local index

  for index in "${!names[@]}"; do
    name="${names[$index]}"
    value="${!name-}"
    [[ -n "$value" ]] || value="${defaults[$index]}"
    [[ "$value" =~ ^[1-9][0-9]{0,4}$ ]] \
      || fail "$name must be a canonical integer from 1 through 65535"
    (( 10#$value <= 65535 )) \
      || fail "$name must be a canonical integer from 1 through 65535"
    [[ "$seen_ports" != *" $value "* ]] \
      || fail "$name duplicates host port $value"
    seen_ports+="$value "
    printf -v "$name" '%s' "$value"
    export "${name?}"
  done
}

validate_local_images() {
  local index name value
  local -a names=(
    ENGRAM_DATABASE_IMAGE
    ENGRAM_DATABASE_MIGRATOR_IMAGE
    ENGRAM_GRAFANA_IMAGE
    ENGRAM_NATS_IMAGE
    ENGRAM_OTEL_IMAGE
    ENGRAM_TEMPORAL_ADMIN_IMAGE
    ENGRAM_TEMPORAL_SERVER_IMAGE
  )
  local -a defaults=(
    engram-db:m0-008-local
    engram-db-migrator:m0-008-local
    engram-grafana:m0-011-local
    engram-nats:m0-011-local
    engram-otel-collector:m0-011-local
    engram-temporal-admin-tools:m0-011-local
    engram-temporal-server:m0-011-local
  )

  for index in "${!names[@]}"; do
    name="${names[$index]}"
    value="${!name-}"
    [[ -n "$value" ]] || value="${defaults[$index]}"
    [[ "$value" =~ ^[a-z0-9][a-z0-9._-]*:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$ ]] \
      || fail "$name must be an unqualified tagged local Docker image reference"
    printf -v "$name" '%s' "$value"
    export "${name?}"
  done
}

validate_local_docker_daemon() {
  local context endpoint
  if [[ -n "${DOCKER_HOST:-}" && "${DOCKER_HOST:-}" != unix:///* ]]; then
    fail "DOCKER_HOST must identify an absolute local Unix socket"
  fi
  context="$(docker context show 2>/dev/null)" \
    || fail "cannot resolve the active Docker context"
  [[ -n "$context" && "$context" != *$'\n'* ]] \
    || fail "the active Docker context name is malformed"
  endpoint="$(
    docker context inspect "$context" \
      --format '{{.Endpoints.docker.Host}}' 2>/dev/null
  )" || fail "cannot inspect the active Docker context"
  [[ "$endpoint" == unix:///* ]] \
    || fail "the local stack refuses non-local Docker endpoint $endpoint"
}

preflight() {
  local minio_password minio_user postgres_password
  command -v docker >/dev/null 2>&1 || fail "Docker with the Compose plugin is required"
  [[ -z "${COMPOSE_ENV_FILES:-}" ]] \
    || fail "COMPOSE_ENV_FILES is unsupported; export reviewed ENGRAM_* overrides instead"
  export COMPOSE_DISABLE_ENV_FILE=1

  validate_project
  validate_ports
  postgres_password="${ENGRAM_POSTGRES_PASSWORD:-engram-local-postgres}"
  minio_user="${ENGRAM_MINIO_ROOT_USER:-engram-local-minio}"
  minio_password="${ENGRAM_MINIO_ROOT_PASSWORD:-engram-local-minio-password}"
  validate_scalar ENGRAM_POSTGRES_PASSWORD "$postgres_password"
  validate_scalar ENGRAM_MINIO_ROOT_USER "$minio_user"
  validate_scalar ENGRAM_MINIO_ROOT_PASSWORD "$minio_password"
  export ENGRAM_POSTGRES_PASSWORD="$postgres_password"
  export ENGRAM_MINIO_ROOT_USER="$minio_user"
  export ENGRAM_MINIO_ROOT_PASSWORD="$minio_password"
  validate_local_images
  [[ "$wait_timeout" =~ ^[0-9]+$ \
      && "$wait_timeout" -ge 30 \
      && "$wait_timeout" -le 1800 ]] \
    || fail "ENGRAM_DEV_WAIT_TIMEOUT must be an integer from 30 through 1800"

  validate_local_docker_daemon
  docker info >/dev/null 2>&1 || fail "the Docker daemon is not reachable"
  docker compose version >/dev/null 2>&1 || fail "the Docker Compose plugin is required"
  [[ -f "$compose_file" ]] || fail "missing canonical Compose file: $compose_file"

  git_common_dir="$(
    git -C "$repo_root" rev-parse --path-format=absolute --git-common-dir 2>/dev/null
  )" || fail "the local stack requires a Git checkout for migration-history proof"
  git_dir="$(
    git -C "$repo_root" rev-parse --path-format=absolute --git-dir 2>/dev/null
  )" || fail "the local stack requires a Git worktree directory"
  expected_head="$(
    git -C "$repo_root" rev-parse --verify HEAD 2>/dev/null
  )" || fail "the local stack requires a resolvable Git HEAD"
  [[ -d "$git_common_dir" && ! -L "$git_common_dir" ]] \
    || fail "resolved Git common directory is not a physical directory"
  [[ -d "$git_dir" && ! -L "$git_dir" ]] \
    || fail "resolved Git worktree directory is not a physical directory"
  [[ "$git_common_dir" != *$'\n'* && "$git_common_dir" != *":"* ]] \
    || fail "resolved Git common directory contains an unsupported character"
  [[ "$git_dir" != *$'\n'* && "$git_dir" != *":"* ]] \
    || fail "resolved Git worktree directory contains an unsupported character"
  case "$git_dir" in
    "$git_common_dir")
      container_git_dir=/git-common
      ;;
    "$git_common_dir"/*)
      container_git_dir="/git-common/${git_dir#"$git_common_dir"/}"
      ;;
    *)
      fail "resolved Git worktree directory is outside the common directory"
      ;;
  esac
  [[ "$expected_head" =~ ^[0-9a-f]{40}$ ]] \
    || fail "resolved Git HEAD is not a full SHA-1 object ID"
  export ENGRAM_GIT_COMMON_DIR="$git_common_dir"
  export ENGRAM_CONTAINER_GIT_DIR="$container_git_dir"
  export ENGRAM_EXPECTED_HEAD="$expected_head"
  export ENGRAM_DEV_PROJECT="$project"
}

compose() {
  docker compose \
    --env-file /dev/null \
    --project-name "$project" \
    --file "$compose_file" \
    "$@"
}

verify_configured_volumes() {
  local actual
  actual="$(compose config --volumes | LC_ALL=C sort)"
  [[ "$actual" == $'database_data\nminio_data\nnats_data' ]] \
    || fail "refusing reset: canonical named-volume set changed"
}

verify_configured_networks() {
  local actual
  actual="$(compose config --networks | LC_ALL=C sort)"
  [[ "$actual" == $'engram-local\nengram-nats-loopback\nengram-observability-loopback' ]] \
    || fail "refusing reset: canonical network set changed"
}

is_expected_service() {
  case "$1" in
    database|database-migrate|engram-hub|engram-inspector|engram-model-gateway|grafana|\
      engram-temporal-worker|minio|minio-volume-init|nats|nats-volume-init|otel-collector|\
      prometheus|temporal|\
      temporal-admin|temporal-schema)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_expected_volume_name() {
  case "$1" in
    "${project}_database_data"|"${project}_minio_data"|"${project}_nats_data")
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

verify_existing_volume() {
  local attachment_id labels name volume_key
  name="$1"
  volume_key="$2"
  if ! docker volume inspect "$name" >/dev/null 2>&1; then
    return 0
  fi
  labels="$(
    docker volume inspect --format \
      '{{.Driver}}|{{index .Labels "io.engram.stack"}}|{{index .Labels "io.engram.data-scope"}}|{{index .Labels "com.docker.compose.project"}}|{{index .Labels "com.docker.compose.volume"}}' \
      "$name"
  )" || fail "cannot inspect ownership labels for volume $name"
  [[ "$labels" == "local|local-compose|local-development-only|$project|$volume_key" ]] \
    || fail "refusing reset: volume $name has mismatched ownership labels"
  while IFS= read -r attachment_id; do
    [[ -z "$attachment_id" ]] && continue
    [[ "$reset_container_ids" == *" $attachment_id "* ]] \
      || fail "refusing reset: foreign container $attachment_id attaches volume $name"
  done < <(
    docker ps --all --no-trunc \
      --filter "volume=$name" \
      --format '{{.ID}}'
  )
}

verify_reset_ownership() {
  local config_label details endpoint_id id labels mount_name name network_name
  local network_key project_label seen_services service stack_label
  seen_services=" "
  reset_container_ids=" "

  while IFS= read -r id; do
    [[ -z "$id" ]] && continue
    [[ "$reset_container_ids" != *" $id "* ]] \
      || fail "refusing reset: duplicate same-project container ID $id"
    reset_container_ids+="$id "
  done < <(
    docker ps --all --no-trunc \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.ID}}'
  )

  while IFS= read -r name; do
    [[ -z "$name" ]] && continue
    is_expected_volume_name "$name" \
      || fail "refusing reset: unexpected same-project volume $name"
  done < <(
    docker volume ls \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.Name}}'
  )
  verify_existing_volume "${project}_database_data" database_data
  verify_existing_volume "${project}_minio_data" minio_data
  verify_existing_volume "${project}_nats_data" nats_data

  while IFS= read -r name; do
    [[ -z "$name" ]] && continue
    case "$name" in
      "${project}_engram-local"|"${project}_engram-nats-loopback"|\
        "${project}_engram-observability-loopback") ;;
      *) fail "refusing reset: unexpected same-project network $name" ;;
    esac
  done < <(
    docker network ls \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.Name}}'
  )
  for network_key in \
    engram-local \
    engram-nats-loopback \
    engram-observability-loopback; do
    network_name="${project}_${network_key}"
    if docker network inspect "$network_name" >/dev/null 2>&1; then
      labels="$(
        docker network inspect --format \
          '{{.Driver}}|{{index .Labels "io.engram.stack"}}|{{index .Labels "io.engram.data-scope"}}|{{index .Labels "com.docker.compose.project"}}|{{index .Labels "com.docker.compose.network"}}' \
          "$network_name"
      )" || fail "cannot inspect ownership labels for network $network_name"
      [[ "$labels" == "bridge|local-compose|local-development-only|$project|$network_key" ]] \
        || fail "refusing reset: network $network_name has mismatched ownership labels"
      while IFS= read -r endpoint_id; do
        [[ -z "$endpoint_id" ]] && continue
        [[ "$reset_container_ids" == *" $endpoint_id "* ]] \
          || fail "refusing reset: foreign container $endpoint_id attaches project network"
      done < <(
        docker network inspect --format \
          '{{range $id, $container := .Containers}}{{println $id}}{{end}}' \
          "$network_name"
      )
    fi
  done

  while IFS= read -r id; do
    [[ -z "$id" ]] && continue
    details="$(
      docker inspect --format \
        '{{index .Config.Labels "com.docker.compose.service"}}|{{index .Config.Labels "com.docker.compose.project.config_files"}}|{{index .Config.Labels "com.docker.compose.project"}}|{{index .Config.Labels "io.engram.stack"}}' \
        "$id"
    )" || fail "cannot inspect same-project container $id"
    IFS='|' read -r service config_label project_label stack_label <<< "$details"
    is_expected_service "$service" \
      || fail "refusing reset: unexpected same-project service $service"
    [[ "$config_label" == "$compose_file" ]] \
      || fail "refusing reset: $service was not created from the canonical Compose file"
    [[ "$project_label" == "$project" && "$stack_label" == local-compose ]] \
      || fail "refusing reset: $service has mismatched project or stack labels"
    [[ "$seen_services" != *" $service "* ]] \
      || fail "refusing reset: multiple containers claim service $service"
    seen_services+="$service "

    while IFS= read -r mount_name; do
      [[ -z "$mount_name" ]] && continue
      is_expected_volume_name "$mount_name" \
        || fail "refusing reset: $service attaches unexpected volume $mount_name"
    done < <(
      docker inspect --format \
        '{{range .Mounts}}{{if eq .Type "volume"}}{{println .Name}}{{end}}{{end}}' \
        "$id"
    )
  done < <(
    docker ps --all --no-trunc \
      --filter "label=com.docker.compose.project=$project" \
      --format '{{.ID}}'
  )
}

container_state() {
  local service="$1"
  local container
  container="$(compose ps --all --quiet "$service")"
  [[ -n "$container" ]] || fail "$service has no Compose container"
  [[ "$(printf '%s\n' "$container" | wc -l | tr -d ' ')" == 1 ]] \
    || fail "$service unexpectedly has multiple Compose containers"
  docker inspect \
    --format '{{.State.Status}}|{{if .State.Health}}{{.State.Health.Status}}{{else}}none{{end}}|{{.State.ExitCode}}' \
    "$container"
}

verify_healthy_service() {
  local service="$1"
  local state
  state="$(container_state "$service")"
  [[ "$state" == 'running|healthy|0' ]] \
    || fail "$service is not running and healthy (state: $state)"
}

verify_completed_service() {
  local service="$1"
  local state
  state="$(container_state "$service")"
  [[ "$state" == 'exited|none|0' ]] \
    || fail "$service did not complete successfully (state: $state)"
}

health() {
  local migration_logs nats_health placeholder_health placeholder_receipt prometheus_target
  local placeholder_version release_version service task version_receipt
  local -a healthy_services=(
    database
    nats
    minio
    temporal
    temporal-admin
    otel-collector
    prometheus
    grafana
    engram-hub
    engram-model-gateway
    engram-inspector
    engram-temporal-worker
  )
  local -a completed_services=(database-migrate minio-volume-init nats-volume-init temporal-schema)

  for service in "${healthy_services[@]}"; do
    verify_healthy_service "$service"
  done
  for service in "${completed_services[@]}"; do
    verify_completed_service "$service"
  done

  migration_logs="$(compose logs --no-color database-migrate)"
  [[ "$migration_logs" == *"Migration source HEAD: $expected_head"* ]] \
    || fail "database migration did not prove host/container HEAD parity"

  compose run --rm --no-deps database-migrate \
    /workspace/scripts/db.sh health >/dev/null \
    || fail "canonical database health contract failed"
  nats_health="$(
    compose exec --no-TTY nats \
      wget -q -O - 'http://127.0.0.1:8222/healthz?js-enabled-only=true'
  )" || fail "NATS JetStream health endpoint failed"
  [[ "$nats_health" == *'"status":"ok"'* ]] \
    || fail "NATS JetStream health receipt was malformed"
  compose exec --no-TTY minio \
    wget --spider -q 'http://127.0.0.1:9000/minio/health/live' \
    || fail "MinIO health endpoint failed"
  compose exec --no-TTY temporal-admin \
    temporal operator cluster health --address temporal:7233 >/dev/null \
    || fail "Temporal cluster health failed"
  compose exec --no-TTY otel-collector \
    /engram/bin/busybox wget --spider -q 'http://127.0.0.1:13133/' \
    || fail "OpenTelemetry Collector health endpoint failed"
  prometheus_target="$(
    compose exec --no-TTY prometheus \
      /bin/promtool query instant \
      http://127.0.0.1:9090 \
      'up{job="engram-otel-collector"}'
  )" || fail "Prometheus query endpoint failed"
  [[ "$prometheus_target" == *'otel-collector:8889'* && "$prometheus_target" == *'=> 1'* ]] \
    || fail "Prometheus has not scraped the OpenTelemetry Collector"
  compose exec --no-TTY grafana \
    wget --spider -q 'http://127.0.0.1:3000/api/health' \
    || fail "Grafana health endpoint failed"

  version_receipt="$("$repo_root/scripts/version.sh" version --json)" \
    || fail "Engram version metadata is invalid"
  release_version="$(
    python3 -c 'import json, sys; print(json.load(sys.stdin)["release_version"])' \
      <<< "$version_receipt"
  )" || fail "Engram version receipt has no release_version"

  for service in \
    engram-hub:M1-006 \
    engram-model-gateway:M4-002 \
    engram-inspector:M2-009 \
    engram-temporal-worker:M9-003; do
    task="${service#*:}"
    service="${service%%:*}"
    placeholder_receipt="$(
      compose exec --no-TTY "$service" \
        wget -q -O - 'http://127.0.0.1:8080/'
    )" || fail "$service placeholder endpoint failed"
    [[ "$placeholder_receipt" == \
      "{\"service\":\"$service\",\"implemented\":false,\"status\":\"NOT_IMPLEMENTED\",\"task\":\"$task\"}" ]] \
      || fail "$service is not exposing its honest placeholder receipt"
    placeholder_health="$(
      compose exec --no-TTY "$service" \
        wget -q -O - 'http://127.0.0.1:8080/healthz'
    )" || fail "$service health endpoint failed"
    [[ "$placeholder_health" == \
      "{\"service\":\"$service\",\"healthy\":true,\"implemented\":false,\"status\":\"NOT_IMPLEMENTED\",\"task\":\"$task\",\"version\":\"$release_version\"}" ]] \
      || fail "$service health endpoint has stale version metadata"
    placeholder_version="$(
      compose exec --no-TTY "$service" \
        wget -q -O - 'http://127.0.0.1:8080/version'
    )" || fail "$service version endpoint failed"
    [[ "$placeholder_version" == \
      "{\"service\":\"$service\",\"implemented\":false,\"release_version\":\"$release_version\"}" ]] \
      || fail "$service version endpoint has stale release metadata"
  done

  printf '%s\n' 'Engram local Compose stack is healthy.'
}

up() {
  compose config --quiet
  compose up \
    --build \
    --detach \
    --wait \
    --wait-timeout "$wait_timeout"
  health
}

down() {
  compose down --remove-orphans
}

restart() {
  down
  up
}

reset() {
  verify_configured_volumes
  verify_configured_networks
  verify_reset_ownership
  printf 'Deleting only Compose project %s and its three named data volumes.\n' "$project"
  compose down --volumes --remove-orphans
  printf 'Local development data for %s was deleted.\n' "$project"
}

usage() {
  printf '%s\n' \
    'Usage: scripts/dev.sh <up|down|restart|reset|health|status|logs|config>' \
    '' \
    'up       Build, start, wait, and run functional health checks.' \
    'down     Remove containers and networks, preserving named data volumes.' \
    'restart  Recreate the stack while preserving named data volumes.' \
    'reset    Remove only this validated engram-dev project and its named volumes.' \
    'health   Check container states and every functional local endpoint.' \
    'status   Show all long-running and one-shot Compose services.' \
    'logs     Follow the last 200 log lines from the local stack.' \
    'config   Render the fully resolved canonical Compose model.'
}

command="${1:-}"
[[ "$#" -le 1 ]] || fail "commands do not accept passthrough arguments"

case "$command" in
  up|down|restart|reset|health|status|logs|config)
    preflight
    ;;
  -h|--help|help|'')
    usage
    exit 0
    ;;
  *)
    fail "unknown command: $command"
    ;;
esac

case "$command" in
  up) up ;;
  down) down ;;
  restart) restart ;;
  reset) reset ;;
  health) health ;;
  status) compose ps --all ;;
  logs) compose logs --follow --tail 200 ;;
  config) compose config ;;
esac
