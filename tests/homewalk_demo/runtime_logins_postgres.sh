#!/usr/bin/env bash
set -euo pipefail
acceptance_tests=(
  public_runtime_logins_provision_reconnect_and_reconcile_without_bootstrapping_memory
  public_runtime_logins_roll_back_both_roles_before_commit_and_reconcile_lost_output
  public_runtime_logins_refuse_unsafe_inputs_non_superuser_and_role_collisions
  public_runtime_logins_refuse_current_role_grant_acl_setting_and_foreign_database_drift
  public_runtime_logins_refuse_replaced_membership_identity
  public_runtime_logins_never_report_success_when_loaded_hba_accepts_wrong_passwords
)
if (( $# == 0 )); then
  for acceptance_test in "${acceptance_tests[@]}"; do
    bash "${BASH_SOURCE[0]}" "$acceptance_test"
  done
  printf 'Runtime login acceptance cases passed: %s\n' "${#acceptance_tests[@]}"
  exit 0
fi
(( $# == 1 )) || { printf 'One runtime-login selector is required\n' >&2; exit 2; }
selected=false
for acceptance_test in "${acceptance_tests[@]}"; do
  if [[ "$1" == "$acceptance_test" ]]; then selected=true; fi
done
[[ "$selected" == true ]] || { printf 'Unknown runtime-login selector\n' >&2; exit 2; }
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-runtime-logins-$PPID-$$"
cleanup() {
  status=$?
  trap - EXIT
  docker logs "$container" 2>&1 || true
  docker rm --force --volumes "$container" || true
  exit "$status"
}
docker image inspect "$image" >/dev/null
container_options=(--env POSTGRES_HOST_AUTH_METHOD=scram-sha-256)
server_options=(postgres)
if [[ "$1" == public_runtime_logins_never_report_success_when_loaded_hba_accepts_wrong_passwords ]]; then
  # Intentionally invalid authentication, isolated to this disposable test.
  container_options=(--env POSTGRES_HOST_AUTH_METHOD=trust)
fi
if [[ "$1" == public_runtime_logins_roll_back_both_roles_before_commit_and_reconcile_lost_output ]]; then
  server_options+=(-c log_statement=all -c log_duration=on
    -c log_min_duration_statement=0 -c log_min_duration_sample=0
    -c log_transaction_sample_rate=1 -c log_parameter_max_length=-1
    -c log_parameter_max_length_on_error=-1)
fi
docker run --detach --name "$container" --env POSTGRES_DB=engram \
  --mount "type=bind,src=$repo_root/db,dst=$repo_root/db,readonly" \
  --env POSTGRES_PASSWORD=postgres --publish 127.0.0.1::5432 \
  "${container_options[@]}" "$image" "${server_options[@]}"
trap cleanup EXIT
ready=false
for ((attempt=0; attempt<600; attempt+=1)); do
  if docker exec "$container" psql --no-psqlrc --host=127.0.0.1 -U postgres -d engram -c 'SELECT 1' >/dev/null 2>&1; then
    ready=true
    break
  fi
  sleep 0.1
done
[[ "$ready" == true ]] || { printf 'runtime login PostgreSQL readiness failed\n' >&2; exit 1; }
export ENGRAM_RUNTIME_LOGINS_CONTAINER="$container"
export ENGRAM_PSQL_BIN="$repo_root/tests/homewalk_demo/runtime_logins_psql.sh"
# The wrapper executes the canonical psql boundary inside this owned container.
export ENGRAM_DATABASE_URL="postgresql://postgres:postgres@127.0.0.1:5432/engram"
bash "$repo_root/scripts/db.sh" up
bash "$repo_root/scripts/db.sh" health
# No runtime LOGIN or role membership is created by this harness. The public
# operator must provision both; its actual TCP credentials are then exercised.
port="$(docker inspect --format '{{(index (index .NetworkSettings.Ports "5432/tcp") 0).HostPort}}' "$container")"
[[ "$port" =~ ^[0-9]+$ ]]
cd "$repo_root"
ENGRAM_RUNTIME_LOGINS_ADMIN_URL="postgresql://postgres:postgres@127.0.0.1:$port/engram" \
  ./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_runtime_logins \
    "$1" \
    -- --ignored --exact --nocapture --test-threads=1
