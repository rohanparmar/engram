#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
fixture="$repo_root/tests/fixtures/compose/docker"
temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
scratch="$(mktemp -d "$temp_parent/engram-reset-scope.XXXXXX")"
fake_bin="$scratch/bin"
log="$scratch/docker.log"

cleanup() {
  python3 "$repo_root/scripts/remove_temp_dir.py" \
    --target "$scratch" \
    --allowed-parent "$temp_parent" \
    --required-prefix engram-reset-scope.
}
trap cleanup EXIT

fail() {
  printf 'Reset-scope test failed: %s\n' "$*" >&2
  exit 1
}

mkdir -p "$fake_bin"
ln -s "$fixture" "$fake_bin/docker"
: > "$log"

PATH="$fake_bin:$PATH" \
ENGRAM_FAKE_DOCKER_LOG="$log" \
ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
ENGRAM_FAKE_DOCKER_ASSERT_CANONICAL_ENV=1 \
ENGRAM_DEV_PROJECT=engram-dev-reset-scope \
COMPOSE_FILE=/tmp/foreign-compose.yml \
COMPOSE_PROJECT_NAME=foreign-project \
  "$repo_root/scripts/dev.sh" reset >/dev/null

grep -Fq \
  "compose --env-file /dev/null --project-name engram-dev-reset-scope --file $repo_root/deploy/compose/docker-compose.yml config --volumes" \
  "$log" \
  || fail "reset did not inventory the canonical Compose volume set"
grep -Fq \
  "compose --env-file /dev/null --project-name engram-dev-reset-scope --file $repo_root/deploy/compose/docker-compose.yml config --networks" \
  "$log" \
  || fail "reset did not inventory the canonical Compose network set"
grep -Fq \
  "compose --env-file /dev/null --project-name engram-dev-reset-scope --file $repo_root/deploy/compose/docker-compose.yml down --volumes --remove-orphans" \
  "$log" \
  || fail "reset did not target the exact validated Compose project"
if grep -Eq '(^| )volume (rm|prune)( |$)' "$log"; then
  fail "reset invoked a broad Docker volume deletion command"
fi

expect_ownership_refusal() {
  local mode="$1"
  : > "$log"
  if PATH="$fake_bin:$PATH" \
      ENGRAM_FAKE_DOCKER_LOG="$log" \
      ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
      ENGRAM_FAKE_DOCKER_MODE="$mode" \
      ENGRAM_DEV_PROJECT=engram-dev-reset-scope \
      "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
    fail "reset accepted unsafe ownership state: $mode"
  fi
  if grep -Fq ' down ' "$log"; then
    fail "reset mutated the project before rejecting ownership state: $mode"
  fi
}

for mode in \
  unexpected-volume \
  bad-volume-label \
  foreign-volume-attachment \
  unexpected-network \
  bad-network-label \
  foreign-network-attachment \
  unexpected-container \
  unexpected-mount; do
  expect_ownership_refusal "$mode"
done

: > "$log"
if PATH="$fake_bin:$PATH" \
    ENGRAM_FAKE_DOCKER_LOG="$log" \
    ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
    ENGRAM_FAKE_DOCKER_ENDPOINT=tcp://builder.example:2376 \
    ENGRAM_DEV_PROJECT=engram-dev-reset-scope \
    "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
  fail "reset accepted a remote Docker context endpoint"
fi
if grep -Fq ' down ' "$log"; then
  fail "reset mutated the project before rejecting the remote Docker endpoint"
fi

: > "$log"
if PATH="$fake_bin:$PATH" \
    ENGRAM_FAKE_DOCKER_LOG="$log" \
    ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
    DOCKER_HOST=ssh://builder.example \
    ENGRAM_DEV_PROJECT=engram-dev-reset-scope \
    "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
  fail "reset accepted a remote DOCKER_HOST override"
fi
if grep -Fq ' down ' "$log"; then
  fail "reset mutated the project before rejecting remote DOCKER_HOST"
fi

expect_input_refusal() {
  local expected="$1"
  shift
  : > "$log"
  if env \
      PATH="$fake_bin:$PATH" \
      ENGRAM_FAKE_DOCKER_LOG="$log" \
      ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
      ENGRAM_DEV_PROJECT=engram-dev-reset-scope \
      "$@" \
      "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
    fail "reset accepted unsafe port configuration: $expected"
  fi
  if grep -Fq ' down ' "$log"; then
    fail "reset mutated the project before rejecting port configuration: $expected"
  fi
}

expect_input_refusal 'leading-zero PostgreSQL port' ENGRAM_POSTGRES_PORT=05432
expect_input_refusal 'out-of-range PostgreSQL port' ENGRAM_POSTGRES_PORT=65536
expect_input_refusal \
  'duplicate canonical host ports' \
  ENGRAM_POSTGRES_PORT=5432 \
  ENGRAM_NATS_PORT=5432
expect_input_refusal \
  'alternate Compose environment file' \
  COMPOSE_ENV_FILES="$scratch/hostile.env"
expect_input_refusal \
  'malformed local image reference' \
  'ENGRAM_DATABASE_IMAGE=registry.example/engram db:latest'
expect_input_refusal \
  'remote NATS image reference' \
  ENGRAM_NATS_IMAGE=registry.example/evil:latest

for unsafe in \
  production \
  engram \
  engram-dev--foreign \
  'engram-dev-../foreign' \
  'engram-dev-foreign_project'; do
  if PATH="$fake_bin:$PATH" \
      ENGRAM_FAKE_DOCKER_LOG="$log" \
      ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
      ENGRAM_DEV_PROJECT="$unsafe" \
      "$repo_root/scripts/dev.sh" reset >/dev/null 2>&1; then
    fail "unsafe project namespace was accepted: $unsafe"
  fi
done

if PATH="$fake_bin:$PATH" \
    ENGRAM_FAKE_DOCKER_LOG="$log" \
    ENGRAM_FAKE_CANONICAL_COMPOSE="$repo_root/deploy/compose/docker-compose.yml" \
    ENGRAM_DEV_PROJECT=engram-dev-safe \
    "$repo_root/scripts/dev.sh" reset unexpected >/dev/null 2>&1; then
  fail "reset accepted passthrough arguments"
fi

printf '%s\n' \
  'Reset scope, ownership, attachment, endpoint, input, and project-name negatives passed.'
