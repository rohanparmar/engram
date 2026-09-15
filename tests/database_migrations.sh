#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if (( $# > 1 )) || { (( $# == 1 )) && [[ "$1" != "--update-snapshot" ]]; }; then
  printf 'Usage: tests/database_migrations.sh [--update-snapshot]\n' >&2
  exit 2
fi
update_snapshot=false
if [[ "${1:-}" == "--update-snapshot" ]]; then
  update_snapshot=true
fi

command -v docker >/dev/null 2>&1 || {
  printf 'Database integration tests require Docker.\n' >&2
  exit 1
}

fixture_root=""
container=""
cleanup() {
  if [[ -n "$container" ]]; then
    docker rm --force --volumes "$container" >/dev/null 2>&1 || true
  fi
  if [[ -n "$fixture_root" ]]; then
    python3 "$repo_root/scripts/remove_temp_dir.py" \
      --target "$fixture_root" \
      --allowed-parent "$repo_root/.cache" \
      --required-prefix database-migrations.
  fi
}
trap cleanup EXIT

mkdir -p "$repo_root/.cache"
fixture_root="$(mktemp -d "$repo_root/.cache/database-migrations.XXXXXX")"
# Native Linux bind mounts preserve the host directory traversal boundary. The
# database image deliberately defaults to the non-root postgres user, so expose
# only this disposable fixture root for traversal; its generated file modes
# remain explicit below.
chmod 0711 "$fixture_root"
container="engram-m0-007-db-$PPID-$$"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
psql_wrapper="$fixture_root/psql"
pg_dump_wrapper="$fixture_root/pg_dump"
forbidden_wrapper="$fixture_root/forbidden-psql"

fail() {
  printf 'Database integration test failed: %s\n' "$*" >&2
  exit 1
}

manifest_metadata() {
  local manifest="$1"
  local pattern line name expected_version next_version next_prefix
  local count=0
  local first_name=""
  local last_name=""

  [[ -f "$manifest" ]] || {
    printf 'Manifest metadata error: missing manifest: %s\n' "$manifest" >&2
    return 1
  }

  pattern='^([0-9a-f]{64})  ([0-9]{4}_[a-z0-9_]+\.sql)$'
  while IFS= read -r line || [[ -n "$line" ]]; do
    count=$((count + 1))
    if [[ ! "$line" =~ $pattern ]]; then
      printf 'Manifest metadata error: malformed line %s in %s\n' \
        "$count" "$manifest" >&2
      return 1
    fi
    name="${BASH_REMATCH[2]}"
    printf -v expected_version '%04d' "$count"
    if [[ "${name%%_*}" != "$expected_version" ]]; then
      printf 'Manifest metadata error: expected %s at line %s, found %s\n' \
        "$expected_version" "$count" "$name" >&2
      return 1
    fi
    if [[ "$count" -eq 1 ]]; then
      first_name="$name"
    fi
    last_name="$name"
  done < "$manifest"

  if [[ "$count" -eq 0 ]]; then
    printf 'Manifest metadata error: empty manifest: %s\n' "$manifest" >&2
    return 1
  fi
  if [[ "$count" -ge 9999 ]]; then
    printf 'Manifest metadata error: no four-digit migration sequence remains after %s\n' \
      "$last_name" >&2
    return 1
  fi

  next_version=$((count + 1))
  printf -v next_prefix '%04d' "$next_version"
  printf '%s\t%s\t%s\t%s\t%s\n' \
    "$count" "$first_name" "$last_name" "$next_version" "$next_prefix"
}

canonical_manifest="$repo_root/db/migrations/manifest.sha256"
repair_ledger="$repo_root/db/migrations/repairs.sha256"
if ! canonical_metadata="$(manifest_metadata "$canonical_manifest")"; then
  fail "cannot derive canonical migration metadata"
fi
IFS=$'\t' read -r \
  canonical_migration_count \
  canonical_first_migration \
  canonical_last_migration \
  canonical_next_version \
  canonical_next_prefix <<< "$canonical_metadata"

repair_old_checksum() {
  local migration_name="$1"
  local checksum
  checksum="$(
    awk -v migration_name="$migration_name" \
      '$4 == migration_name { print $2 }' "$repair_ledger"
  )"
  [[ "$checksum" =~ ^[0-9a-f]{64}$ ]] \
    || fail "repair ledger does not contain one old checksum for $migration_name"
  printf '%s\n' "$checksum"
}

manifest_checksum() {
  local migration_name="$1"
  local checksum
  checksum="$(
    awk -v migration_name="$migration_name" \
      '$2 == migration_name { print $1 }' "$canonical_manifest"
  )"
  [[ "$checksum" =~ ^[0-9a-f]{64}$ ]] \
    || fail "canonical manifest does not contain one checksum for $migration_name"
  printf '%s\n' "$checksum"
}

old_0015_checksum="$(repair_old_checksum 0015_belief_projection.sql)"
old_0017_checksum="$(repair_old_checksum 0017_identity_resolution_workflow.sql)"
repaired_0015_checksum="$(manifest_checksum 0015_belief_projection.sql)"
repaired_0017_checksum="$(manifest_checksum 0017_identity_resolution_workflow.sql)"

verify_manifest_metadata_derivation() {
  local extended_manifest="$fixture_root/extended-manifest.sha256"
  local gapped_manifest="$fixture_root/gapped-manifest.sha256"
  local extended_name="${canonical_next_prefix}_metadata_probe.sql"
  local extended_metadata extended_count extended_first extended_last
  local extended_next_version extended_next_prefix
  local expected_extended_next_version expected_extended_next_prefix
  local gapped_version gapped_prefix

  cp "$canonical_manifest" "$extended_manifest"
  printf '%064d  %s\n' 0 "$extended_name" >> "$extended_manifest"
  if ! extended_metadata="$(manifest_metadata "$extended_manifest")"; then
    fail "manifest-derived fixture sequence rejected a contiguous forward entry"
  fi
  IFS=$'\t' read -r \
    extended_count \
    extended_first \
    extended_last \
    extended_next_version \
    extended_next_prefix <<< "$extended_metadata"
  expected_extended_next_version=$((canonical_next_version + 1))
  printf -v expected_extended_next_prefix '%04d' \
    "$expected_extended_next_version"
  [[ "$extended_count" -eq $((canonical_migration_count + 1)) ]] \
    || fail "manifest-derived migration count did not advance for a forward entry"
  [[ "$extended_first" == "$canonical_first_migration" ]] \
    || fail "manifest-derived first migration changed after a forward entry"
  [[ "$extended_last" == "$extended_name" ]] \
    || fail "manifest-derived last migration did not follow the manifest"
  [[ "$extended_next_version" -eq "$expected_extended_next_version" ]] \
    || fail "manifest-derived next migration version did not advance"
  [[ "$extended_next_prefix" == "$expected_extended_next_prefix" ]] \
    || fail "manifest-derived next migration prefix did not advance"

  cp "$canonical_manifest" "$gapped_manifest"
  gapped_version=$((canonical_next_version + 1))
  printf -v gapped_prefix '%04d' "$gapped_version"
  printf '%064d  %s_metadata_gap.sql\n' 0 "$gapped_prefix" >> "$gapped_manifest"
  if manifest_metadata "$gapped_manifest" >/dev/null 2>&1; then
    fail "manifest metadata accepted a non-contiguous forward fixture"
  fi
}

verify_manifest_metadata_derivation

assert_container_default_user_can_read_fixture() {
  local fixture_sql="$1"
  if ! docker exec "$container" sh -eu -c '
    [ "$(id -un)" = postgres ]
    [ "$(id -u)" -ne 0 ]
    [ -r "$1" ]
  ' sh "$fixture_sql"; then
    fail "database container default postgres user cannot read copied migration fixture"
  fi
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

database_url() {
  printf 'postgresql://postgres:postgres@127.0.0.1:5432/%s' "$1"
}

create_database() {
  docker exec "$container" createdb --username postgres "$1"
}

admin_query() {
  local database="$1"
  local query="$2"
  docker exec "$container" psql \
    --no-psqlrc \
    --username postgres \
    --dbname "$database" \
    --set ON_ERROR_STOP=1 \
    --tuples-only \
    --no-align \
    --command "$query"
}

admin_file() {
  local database="$1"
  local path="$2"
  docker exec --interactive "$container" psql \
    --no-psqlrc \
    --quiet \
    --username postgres \
    --dbname "$database" \
    --set ON_ERROR_STOP=1 < "$path"
}

run_database_command() {
  local database="$1"
  shift
  ENGRAM_DATABASE_URL="$(database_url "$database")" \
    ENGRAM_PSQL_BIN="$psql_wrapper" \
    ENGRAM_PG_DUMP_BIN="$pg_dump_wrapper" \
    ENGRAM_DB_TEST_CONTAINER="$container" \
    "$repo_root/scripts/db.sh" "$@"
}

run_database_url() {
  local connection_url="$1"
  shift
  ENGRAM_DATABASE_URL="$connection_url" \
    ENGRAM_PSQL_BIN="$psql_wrapper" \
    ENGRAM_PG_DUMP_BIN="$pg_dump_wrapper" \
    ENGRAM_DB_TEST_CONTAINER="$container" \
    "$repo_root/scripts/db.sh" "$@"
}

run_fixture_command() {
  local database="$1"
  local migrations="$2"
  local fixture_repo
  shift 2
  fixture_repo="$(prepare_fixture_repo "$migrations")"
  ENGRAM_DATABASE_URL="$(database_url "$database")" \
    ENGRAM_PSQL_BIN="$psql_wrapper" \
    ENGRAM_PG_DUMP_BIN="$pg_dump_wrapper" \
    ENGRAM_DB_TEST_CONTAINER="$container" \
    "$fixture_repo/scripts/db.sh" "$@"
}

expect_failure() {
  local label="$1"
  local expected="$2"
  shift 2
  local log="$fixture_root/${label}.log"
  if "$@" > "$log" 2>&1; then
    fail "$label unexpectedly succeeded"
  fi
  if ! grep -Fq "$expected" "$log"; then
    printf '%s\n' "--- $label captured diagnostic ---" >&2
    sed -n '1,120p' "$log" >&2
    fail "$label failed without expected diagnostic: $expected"
  fi
  printf 'Verified expected failure: %s\n' "$label"
}

copy_migrations() {
  local destination="$1"
  mkdir -p "$destination"
  cp "$repo_root"/db/migrations/*.sql "$destination/"
  cp "$repo_root/db/migrations/manifest.sha256" "$destination/"
}

copy_migration_prefix() {
  local destination="$1"
  local count="$2"
  local checksum name
  mkdir -p "$destination"
  head -n "$count" "$canonical_manifest" \
    > "$destination/manifest.sha256"
  while read -r checksum name; do
    cp "$repo_root/db/migrations/$name" "$destination/$name"
  done < "$destination/manifest.sha256"
}

rebuild_manifest() {
  local migrations="$1"
  local temporary="$migrations/manifest.sha256.new"
  local path
  : > "$temporary"
  while IFS= read -r path; do
    printf '%s  %s\n' "$(sha256_file "$path")" "$(basename "$path")" \
      >> "$temporary"
  done < <(find "$migrations" -maxdepth 1 -type f -name '*.sql' | LC_ALL=C sort)
  mv "$temporary" "$migrations/manifest.sha256"
}

run_forbidden_fixture() {
  local database="$1"
  local migrations="$2"
  local marker="$3"
  local fixture_repo
  fixture_repo="$(prepare_fixture_repo "$migrations")"
  ENGRAM_DATABASE_URL="$(database_url "$database")" \
    ENGRAM_PSQL_BIN="$forbidden_wrapper" \
    ENGRAM_DB_TEST_FORBIDDEN_MARKER="$marker" \
    "$fixture_repo/scripts/db.sh" up
}

prepare_fixture_repo() {
  local migrations="$1"
  local fixture_repo
  fixture_repo="$(mktemp -d "$fixture_root/test-only-runner.XXXXXX")"
  chmod 0711 "$fixture_repo"
  install -d -m 0755 \
    "$fixture_repo/scripts" \
    "$fixture_repo/db" \
    "$fixture_repo/db/migrations"
  cp \
    "$repo_root/scripts/db.sh" \
    "$repo_root/scripts/check-migration-history.sh" \
    "$repo_root/scripts/check-migration-sources.sh" \
    "$repo_root/scripts/check_migration_sources.py" \
    "$fixture_repo/scripts/"
  git -C "$fixture_repo" init --quiet
  git -C "$fixture_repo" config user.name 'Engram database test'
  git -C "$fixture_repo" config user.email 'database-test@example.invalid'
  git -C "$fixture_repo" add scripts
  git -C "$fixture_repo" commit --quiet -m 'test-only migration runner base'
  git -C "$fixture_repo" update-ref refs/remotes/origin/main HEAD
  install -m 0644 "$migrations"/*.sql "$fixture_repo/db/migrations/"
  install -m 0644 \
    "$migrations/manifest.sha256" \
    "$fixture_repo/db/migrations/manifest.sha256"
  assert_container_default_user_can_read_fixture \
    "$fixture_repo/db/migrations/$canonical_first_migration"
  printf '%s\n' "$fixture_repo"
}

dump_reference_schema() {
  local database="$1"
  local destination="$2"
  {
    printf '%s\n' \
      '-- Engram reference schema reconstructed from Engram_Product_Spec_v1.0.md.' \
      '-- Generated from the committed migrations; protocol prose remains authoritative.'
    ENGRAM_DB_TEST_CONTAINER="$container" "$pg_dump_wrapper" \
      "$(database_url "$database")" \
      --schema-only \
      --no-security-labels \
      --no-tablespaces \
      --restrict-key=456cf34595a0c6d0102cd40c1c82953b2a1a6d00543afe59bce32313ceb121c8
  } > "$destination"
}

# Wrapper variables must expand when the generated wrapper runs.
# shellcheck disable=SC2016
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'set -euo pipefail' \
  'input_file=' \
  'declare -a arguments=()' \
  'while (($#)); do' \
  '  case "$1" in' \
  '    --file)' \
  '      input_file="$2"' \
  '      shift 2' \
  '      ;;' \
  '    --file=*)' \
  '      input_file="${1#--file=}"' \
  '      shift' \
  '      ;;' \
  '    *)' \
  '      arguments+=("$1")' \
  '      shift' \
  '      ;;' \
  '  esac' \
  'done' \
  'if [[ -n "$input_file" ]]; then' \
  '  docker exec --interactive "$ENGRAM_DB_TEST_CONTAINER" psql "${arguments[@]}" < "$input_file"' \
  'else' \
  '  docker exec --interactive "$ENGRAM_DB_TEST_CONTAINER" psql "${arguments[@]}"' \
  'fi' > "$psql_wrapper"

# shellcheck disable=SC2016
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'set -euo pipefail' \
  'docker exec --interactive "$ENGRAM_DB_TEST_CONTAINER" pg_dump "$@"' \
  > "$pg_dump_wrapper"

# shellcheck disable=SC2016
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'set -euo pipefail' \
  ': > "$ENGRAM_DB_TEST_FORBIDDEN_MARKER"' \
  'exit 97' > "$forbidden_wrapper"
chmod +x "$psql_wrapper" "$pg_dump_wrapper" "$forbidden_wrapper"

docker build \
  --pull=false \
  --tag "$image" \
  --file "$repo_root/db/container/Dockerfile" \
  "$repo_root/db/container"

docker run \
  --detach \
  --name "$container" \
  --env POSTGRES_DB=postgres \
  --env POSTGRES_PASSWORD=postgres \
  --volume "$repo_root:$repo_root:ro" \
  "$image" >/dev/null

ready=0
for _attempt in $(seq 1 60); do
  # The official image starts a temporary Unix-socket-only server while it
  # initializes the data directory, then stops it before launching the final
  # TCP-listening server. A socket-only readiness probe can therefore succeed
  # during that handoff and race the first createdb call.
  if docker exec "$container" pg_isready \
      --host 127.0.0.1 \
      --port 5432 \
      --username postgres \
      --dbname postgres \
      >/dev/null 2>&1; then
    ready=1
    break
  fi
  sleep 1
done
[[ "$ready" -eq 1 ]] || fail "PostgreSQL did not become ready"

image_architecture="$(docker image inspect --format '{{.Os}}/{{.Architecture}}' "$image")"
case "$image_architecture" in
  linux/amd64|linux/arm64) ;;
  *) fail "unsupported local database image architecture: $image_architecture" ;;
esac
license_label="$(
  docker image inspect \
    --format '{{index .Config.Labels "org.opencontainers.image.licenses"}}' \
    "$image"
)"
[[ "$license_label" == 'NOASSERTION' ]] \
  || fail "unexpected OCI license aggregate: $license_label"

direct_packages="$fixture_root/database-direct-packages.manifest"
installed_packages="$fixture_root/database-installed-packages.manifest"
docker exec "$container" \
  cat /usr/share/doc/engram/database-direct-packages.manifest > "$direct_packages"
docker exec "$container" \
  cat /usr/share/doc/engram/database-installed-packages.manifest > "$installed_packages"

direct_package_count="$(
  python3 - "$repo_root/versions.lock" <<'PY'
import pathlib
import sys
import tomllib

with pathlib.Path(sys.argv[1]).open("rb") as handle:
    versions = tomllib.load(handle)
print(len(versions["database"]["packages"]) + len(versions["database"]["security_packages"]))
PY
)"
[[ "$(grep -Ec '^Package: (postgresql-18-(postgis-3|postgis-3-scripts|pgvector)|bsdutils|libblkid1|liblastlog2-2|libmount1|libsmartcols1|libuuid1|login|mount|util-linux)$' "$direct_packages")" -eq "$direct_package_count" ]] \
  || fail "direct package manifest does not name all locked packages"
[[ "$(grep -Ec '^SHA256: [0-9a-f]{64}$' "$direct_packages")" -eq "$direct_package_count" ]] \
  || fail "direct package manifest does not contain every SHA-256 digest"
[[ "$(grep -Ec '^Filename: .+[.]deb$' "$direct_packages")" -eq "$direct_package_count" ]] \
  || fail "direct package manifest does not contain every Debian filename"
[[ "$(grep -Ec '^Architecture: (amd64|arm64|all)$' "$direct_packages")" -eq "$direct_package_count" ]] \
  || fail "direct package manifest contains an unexpected architecture"
[[ "$(grep -Ec '^Size: [0-9]+$' "$direct_packages")" -eq "$direct_package_count" ]] \
  || fail "direct package manifest does not contain every package size"
grep -Fq 'Version: 3.6.4+dfsg-2.pgdg13+1' "$direct_packages" \
  || fail "PostGIS direct package version is not locked"
grep -Fq 'Version: 0.8.6-1.pgdg13+1' "$direct_packages" \
  || fail "pgvector direct package version is not locked"
awk -F '\t' '$1 ~ /^postgresql-18-postgis-3(:|$)/ && $2 == "3.6.4+dfsg-2.pgdg13+1" { found = 1 } END { exit !found }' \
  "$installed_packages" || fail "installed PostGIS package version is not locked"
awk -F '\t' '$1 ~ /^postgresql-18-postgis-3-scripts(:|$)/ && $2 == "3.6.4+dfsg-2.pgdg13+1" { found = 1 } END { exit !found }' \
  "$installed_packages" || fail "installed PostGIS scripts version is not locked"
awk -F '\t' '$1 ~ /^postgresql-18-pgvector(:|$)/ && $2 == "0.8.6-1.pgdg13+1" { found = 1 } END { exit !found }' \
  "$installed_packages" || fail "installed pgvector package version is not locked"
awk -F '\t' '
  BEGIN {
    expected["bsdutils"] = "1:2.41.5-0+deb13u1"
    expected["libblkid1"] = "2.41.5-0+deb13u1"
    expected["liblastlog2-2"] = "2.41.5-0+deb13u1"
    expected["libmount1"] = "2.41.5-0+deb13u1"
    expected["libsmartcols1"] = "2.41.5-0+deb13u1"
    expected["libuuid1"] = "2.41.5-0+deb13u1"
    expected["login"] = "1:4.16.0-2+really2.41.5-0+deb13u1"
    expected["mount"] = "2.41.5-0+deb13u1"
    expected["util-linux"] = "2.41.5-0+deb13u1"
  }
  {
    package = $1
    sub(/:.*/, "", package)
    if (package in expected && $2 == expected[package]) {
      found[package] = 1
    }
  }
  END {
    for (package in expected) {
      if (!found[package]) {
        exit 1
      }
    }
  }
' "$installed_packages" || fail "installed util-linux security package set is not locked"
printf 'Local database image validated on %s.\n' "$image_architecture"

tamper_db=engram_tamper_preapply
create_database "$tamper_db"

tampered_migrations="$fixture_root/tampered-migrations"
copy_migrations "$tampered_migrations"
printf '\n-- checksum tamper fixture\n' >> "$tampered_migrations/0001_database_foundation.sql"
marker="$fixture_root/tamper-contacted-db"
expect_failure \
  preapply-checksum-tamper \
  'checksum mismatch before database access' \
  run_forbidden_fixture "$tamper_db" "$tampered_migrations" "$marker"
[[ ! -e "$marker" ]] || fail "checksum tamper contacted the database"
[[ "$(admin_query "$tamper_db" "SELECT to_regclass('engram_meta.schema_migrations') IS NULL")" == 't' ]] \
  || fail "checksum tamper mutated a fresh database"

malformed_migrations="$fixture_root/malformed-migrations"
copy_migrations "$malformed_migrations"
printf 'not a manifest\n' > "$malformed_migrations/manifest.sha256"
marker="$fixture_root/malformed-contacted-db"
expect_failure \
  malformed-manifest \
  'malformed manifest line 1' \
  run_forbidden_fixture "$tamper_db" "$malformed_migrations" "$marker"
[[ ! -e "$marker" ]] || fail "malformed manifest contacted the database"

unlisted_migrations="$fixture_root/unlisted-migrations"
copy_migrations "$unlisted_migrations"
unlisted_migration_name="${canonical_next_prefix}_unlisted.sql"
printf 'SELECT 1;\n' > "$unlisted_migrations/$unlisted_migration_name"
marker="$fixture_root/unlisted-contacted-db"
expect_failure \
  unlisted-migration \
  'manifest and migration directory contain different SQL file sets' \
  run_forbidden_fixture "$tamper_db" "$unlisted_migrations" "$marker"
[[ ! -e "$marker" ]] || fail "unlisted migration contacted the database"

unsafe_migrations="$fixture_root/unsafe-migrations"
copy_migrations "$unsafe_migrations"
printf '\nCOMMIT;\n' >> "$unsafe_migrations/$canonical_last_migration"
rebuild_manifest "$unsafe_migrations"
marker="$fixture_root/unsafe-contacted-db"
expect_failure \
  unsafe-migration-source \
  'migration-owned transaction control is forbidden' \
  run_forbidden_fixture "$tamper_db" "$unsafe_migrations" "$marker"
[[ ! -e "$marker" ]] || fail "unsafe migration source contacted the database"

nonadmin_db=engram_nonadmin_preflight
create_database "$nonadmin_db"
admin_query postgres \
  "CREATE ROLE engram_nonadmin LOGIN PASSWORD 'nonadmin' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS" \
  >/dev/null
expect_failure \
  nonadmin-bootstrap-preflight \
  'db-up requires a PostgreSQL superuser bootstrap session' \
  run_database_url \
    "postgresql://engram_nonadmin:nonadmin@127.0.0.1:5432/$nonadmin_db" up
[[ "$(admin_query "$nonadmin_db" "SELECT to_regclass('engram_meta.schema_migrations') IS NULL")" == 't' ]] \
  || fail "nonadmin bootstrap preflight mutated the database"
docker exec "$container" dropdb --username postgres "$nonadmin_db"
admin_query postgres "DROP ROLE engram_nonadmin" >/dev/null

login_collision_db=engram_login_collision
create_database "$login_collision_db"
admin_query postgres \
  "CREATE ROLE engram_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS" \
  >/dev/null
expect_failure \
  login-role-collision \
  'a pre-existing Engram role has unsafe attributes' \
  run_database_command "$login_collision_db" up
docker exec "$container" dropdb --username postgres "$login_collision_db"
admin_query postgres "DROP ROLE engram_app" >/dev/null

role_collision_db=engram_role_collision
create_database "$role_collision_db"
admin_query postgres \
  "CREATE ROLE engram_role_escalator NOLOGIN; CREATE ROLE engram_app NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS; GRANT engram_role_escalator TO engram_app" \
  >/dev/null
expect_failure \
  outbound-role-membership \
  'an Engram capability role already participates in role membership' \
  run_database_command "$role_collision_db" up
docker exec "$container" dropdb --username postgres "$role_collision_db"
admin_query postgres \
  "REVOKE engram_role_escalator FROM engram_app; DROP ROLE engram_app; DROP ROLE engram_role_escalator" \
  >/dev/null

inbound_role_collision_db=engram_inbound_role_collision
create_database "$inbound_role_collision_db"
admin_query postgres \
  "CREATE ROLE engram_service_probe NOLOGIN; CREATE ROLE engram_app NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS; GRANT engram_app TO engram_service_probe" \
  >/dev/null
expect_failure \
  inbound-role-membership \
  'an Engram capability role already participates in role membership' \
  run_database_command "$inbound_role_collision_db" up
docker exec "$container" dropdb --username postgres "$inbound_role_collision_db"
admin_query postgres \
  "REVOKE engram_app FROM engram_service_probe; DROP ROLE engram_service_probe; DROP ROLE engram_app" \
  >/dev/null

cross_bootstrap_one=engram_cross_bootstrap_one
cross_bootstrap_two=engram_cross_bootstrap_two
create_database "$cross_bootstrap_one"
create_database "$cross_bootstrap_two"
run_database_command "$cross_bootstrap_one" up \
  > "$fixture_root/cross-bootstrap-one.log" 2>&1 &
cross_first_pid=$!
run_database_command "$cross_bootstrap_two" up \
  > "$fixture_root/cross-bootstrap-two.log" 2>&1 &
cross_second_pid=$!
cross_first_status=0
cross_second_status=0
wait "$cross_first_pid" || cross_first_status=$?
wait "$cross_second_pid" || cross_second_status=$?
if [[ "$cross_first_status" -ne 0 ]]; then
  sed 's/^/cross-database bootstrap one: /' \
    "$fixture_root/cross-bootstrap-one.log" >&2
  fail "first cross-database bootstrap failed with status $cross_first_status"
fi
if [[ "$cross_second_status" -ne 0 ]]; then
  sed 's/^/cross-database bootstrap two: /' \
    "$fixture_root/cross-bootstrap-two.log" >&2
  fail "second cross-database bootstrap failed with status $cross_second_status"
fi
[[ "$(admin_query "$cross_bootstrap_one" 'SELECT count(*) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "first cross-database bootstrap did not apply all migrations"
[[ "$(admin_query "$cross_bootstrap_two" 'SELECT count(*) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "second cross-database bootstrap did not apply all migrations"

populated_0007_db=engram_populated_0007_upgrade
populated_0007_migrations="$fixture_root/populated-0007-migrations"
mkdir -p "$populated_0007_migrations"
cp "$repo_root"/db/migrations/000[1-7]_*.sql "$populated_0007_migrations/"
head -n 7 "$canonical_manifest" \
  > "$populated_0007_migrations/manifest.sha256"
create_database "$populated_0007_db"
run_fixture_command \
  "$populated_0007_db" \
  "$populated_0007_migrations" \
  up >/dev/null
admin_query "$populated_0007_db" "
  INSERT INTO engram.tenants (tenant_id, display_name)
  VALUES ('01900000-0000-7000-8000-00000000d001', 'Legacy tenant');
  INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope)
  VALUES (
    '01900000-0000-7000-8000-00000000d101',
    '01900000-0000-7000-8000-00000000d001',
    'Legacy site',
    ARRAY['migration-test']
  );
  INSERT INTO engram.actors (
    actor_id, tenant_id, site_id, actor_type, purpose_scope
  ) VALUES (
    '01900000-0000-7000-8000-00000000d201',
    '01900000-0000-7000-8000-00000000d001',
    '01900000-0000-7000-8000-00000000d101',
    'ROBOT',
    ARRAY['migration-test']
  );
  INSERT INTO engram.events (
    event_id, tenant_id, site_id, source_actor_id, observed_at, recorded_at,
    clock_uncertainty_ms, hlc_physical_ms, hlc_logical, hlc_node_id,
    hlc_source_clock_uncertainty_ms, event_type, schema_version, payload,
    content_hash, privacy_class, retention_class, purpose_scope
  ) VALUES (
    '01900000-0000-7000-8000-00000000d401',
    '01900000-0000-7000-8000-00000000d001',
    '01900000-0000-7000-8000-00000000d101',
    '01900000-0000-7000-8000-00000000d201',
    '2026-08-10T00:00:00Z',
    '2026-08-10T00:00:01Z',
    0, 1786320000000, 0, decode('01', 'hex'), 0,
    'engram.test.legacy', '1', decode('01', 'hex'),
    decode(repeat('11', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
    ARRAY['migration-test']
  );
" >/dev/null
legacy_event_before="$(
  admin_query "$populated_0007_db" \
    "SELECT to_jsonb(event)::text FROM engram.events AS event"
)"
run_database_command "$populated_0007_db" up >/dev/null
legacy_event_after="$(
  admin_query "$populated_0007_db" \
    "SELECT to_jsonb(event)::text FROM engram.events AS event"
)"
[[ "$legacy_event_after" == "$legacy_event_before" ]] \
  || fail "0007 to 0008 upgrade rewrote a legacy event"
[[ "$(admin_query "$populated_0007_db" "
  SELECT
    (SELECT count(*) FROM engram.event_admission_records)
    + (SELECT count(*) FROM engram.event_projection_outbox)
    + (SELECT count(*) FROM engram.event_quarantine)
    + (SELECT count(*) FROM engram.site_event_local_policy)
")" == '0' ]] \
  || fail "0007 to 0008 upgrade fabricated lossless admission evidence"

prefix_0014_db=engram_prefix_0014_upgrade
prefix_0014_migrations="$fixture_root/prefix-0014-migrations"
copy_migration_prefix "$prefix_0014_migrations" 14
create_database "$prefix_0014_db"
run_fixture_command \
  "$prefix_0014_db" \
  "$prefix_0014_migrations" \
  up >/dev/null
[[ "$(admin_query "$prefix_0014_db" 'SELECT max(version) FROM engram_meta.schema_migrations')" == '14' ]] \
  || fail "exact 0014 fixture did not stop at migration 0014"
run_database_command "$prefix_0014_db" up >/dev/null
[[ "$(admin_query "$prefix_0014_db" 'SELECT max(version) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "exact 0014 prefix did not upgrade through the canonical manifest"
[[ "$(admin_query "$prefix_0014_db" "SELECT checksum FROM engram_meta.schema_migrations WHERE version = 15")" == "$repaired_0015_checksum" ]] \
  || fail "0014 upgrade did not record the repaired 0015 checksum"
[[ "$(admin_query "$prefix_0014_db" "SELECT checksum FROM engram_meta.schema_migrations WHERE version = 17")" == "$repaired_0017_checksum" ]] \
  || fail "0014 upgrade did not record the repaired 0017 checksum"
[[ "$(admin_query "$prefix_0014_db" "SELECT count(*) FROM pg_catalog.pg_constraint AS candidate_constraint WHERE candidate_constraint.conrelid = 'engram.entity_merges'::regclass AND candidate_constraint.contype = 'c' AND candidate_constraint.conname <> 'entity_merges_decision_shape_check' AND (pg_catalog.pg_get_constraintdef(candidate_constraint.oid) LIKE '%merge_threshold%' OR pg_catalog.pg_get_constraintdef(candidate_constraint.oid) LIKE '%automatic_merge_tolerance%')")" == '0' ]] \
  || fail "repaired 0017 did not remove every superseded automatic-merge check"
run_database_command "$prefix_0014_db" health >/dev/null

old_0015_db=engram_old_0015_receipt
old_0015_migrations="$fixture_root/old-0015-prefix-migrations"
copy_migration_prefix "$old_0015_migrations" 14
create_database "$old_0015_db"
run_fixture_command \
  "$old_0015_db" \
  "$old_0015_migrations" \
  up >/dev/null
admin_query "$old_0015_db" \
  "INSERT INTO engram_meta.schema_migrations (version, name, checksum) VALUES (15, '0015_belief_projection.sql', '$old_0015_checksum')" \
  >/dev/null
old_0015_history_before="$(
  admin_query "$old_0015_db" \
    'SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history'
)"
expect_failure \
  old-0015-receipt \
  'migration history contains an unexpected version, name, or checksum' \
  run_database_command "$old_0015_db" up
old_0015_history_after="$(
  admin_query "$old_0015_db" \
    'SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history'
)"
[[ "$old_0015_history_after" == "$old_0015_history_before" ]] \
  || fail "old 0015 receipt rejection changed migration history"
[[ "$(admin_query "$old_0015_db" "SELECT to_regclass('engram.belief_projection_outbox') IS NULL")" == 't' ]] \
  || fail "old 0015 receipt rejection applied the repaired 0015 schema"

old_0017_db=engram_old_0017_receipt
old_0017_migrations="$fixture_root/old-0017-prefix-migrations"
copy_migration_prefix "$old_0017_migrations" 16
create_database "$old_0017_db"
run_fixture_command \
  "$old_0017_db" \
  "$old_0017_migrations" \
  up >/dev/null
admin_query "$old_0017_db" \
  "INSERT INTO engram_meta.schema_migrations (version, name, checksum) VALUES (17, '0017_identity_resolution_workflow.sql', '$old_0017_checksum')" \
  >/dev/null
old_0017_history_before="$(
  admin_query "$old_0017_db" \
    'SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history'
)"
expect_failure \
  old-0017-receipt \
  'migration history contains an unexpected version, name, or checksum' \
  run_database_command "$old_0017_db" up
old_0017_history_after="$(
  admin_query "$old_0017_db" \
    'SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history'
)"
[[ "$old_0017_history_after" == "$old_0017_history_before" ]] \
  || fail "old 0017 receipt rejection changed migration history"
[[ "$(admin_query "$old_0017_db" "SELECT to_regclass('engram.identity_resolution_outcomes') IS NULL")" == 't' ]] \
  || fail "old 0017 receipt rejection applied the repaired 0017 schema"

fresh_db=engram_fresh
create_database "$fresh_db"
run_database_command "$fresh_db" up
history_before="$(
  admin_query "$fresh_db" \
    "SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history"
)"
run_database_command "$fresh_db" up
history_after="$(
  admin_query "$fresh_db" \
    "SELECT jsonb_agg(to_jsonb(history) ORDER BY version) FROM engram_meta.schema_migrations AS history"
)"
[[ "$history_before" == "$history_after" ]] \
  || fail "migration rerun changed schema history"
run_database_command "$fresh_db" health
if [[ "$update_snapshot" == "true" ]]; then
  run_database_command "$fresh_db" snapshot --write
fi
run_database_command "$fresh_db" snapshot --check

snapshot_db=engram_snapshot
create_database "$snapshot_db"
admin_file "$snapshot_db" "$repo_root/db/schema.sql"
snapshot_dump="$fixture_root/snapshot-schema.sql"
dump_reference_schema "$snapshot_db" "$snapshot_dump"
if ! cmp -s "$repo_root/db/schema.sql" "$snapshot_dump"; then
  diff -u "$repo_root/db/schema.sql" "$snapshot_dump" >&2 || true
  fail "database restored from db/schema.sql does not reproduce the snapshot"
fi

migrated_catalog="$fixture_root/migrated-catalog.json"
snapshot_catalog="$fixture_root/snapshot-catalog.json"
admin_file "$fresh_db" "$repo_root/tests/database_catalog_fingerprint.sql" \
  > "$migrated_catalog"
admin_file "$snapshot_db" "$repo_root/tests/database_catalog_fingerprint.sql" \
  > "$snapshot_catalog"
if ! cmp -s "$migrated_catalog" "$snapshot_catalog"; then
  diff -u "$migrated_catalog" "$snapshot_catalog" >&2 || true
  fail "migration and reference-schema security catalogs differ"
fi

admin_file "$fresh_db" "$repo_root/tests/database_security.sql"

probe_0015_replay_claim_manifest() {
  local claims_json="$1"
  admin_query "$fresh_db" "
    BEGIN;
    SET LOCAL ROLE engram_app;
    SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
    SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
    SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
    SET LOCAL engram.purpose = 'maintenance';

    INSERT INTO engram.belief_history (
      belief_history_id, belief_id, tenant_id, site_id,
      snapshot, projection_version, purpose_scope, belief_contract_version,
      subject_entity_id, predicate, privacy_class, projection_profile,
      stable_belief_key_bytes, stable_belief_key_sha256,
      alternative_values, probability, status,
      canonical_v1_bytes, canonical_v1_sha256,
      projection_input_v1_bytes, projection_input_sha256,
      projection_output_sha256, projection_revision,
      projection_artifact_name, projection_artifact_sha256,
      adjudicator_version, adjudicator_artifact_name,
      adjudicator_artifact_sha256,
      valid_time, valid_from_seconds, valid_from_nanos,
      evaluated_at_seconds, evaluated_at_nanos,
      computed_at, computed_at_seconds, computed_at_nanos,
      expected_supporting_claim_count,
      expected_contradicting_claim_count,
      expected_unresolved_claim_count,
      expected_claim_edge_count,
      expected_validator_snapshot_count,
      lineage_manifest_sha256,
      replay_input_claim_count,
      replay_input_edge_count,
      replay_input_validator_count
    ) VALUES (
      '01900000-0000-7000-8000-00000000b502',
      '01900000-0000-7000-8000-00000000b501',
      '01900000-0000-7000-8000-000000000001',
      '01900000-0000-7000-8000-000000000101',
      jsonb_build_object(
        'replay_input_manifest',
        jsonb_build_object(
          'counts', jsonb_build_object('claims', 1),
          'claims', '$claims_json'::jsonb
        )
      ),
      'projection-v1', ARRAY['maintenance'], 1,
      '01900000-0000-7000-8000-000000000301',
      'owned_by', 'SITE_INTERNAL', 'OWNED_BY_V1',
      decode('01', 'hex'), digest(decode('01', 'hex'), 'sha256'),
      '[]'::jsonb, 0.0, 'UNKNOWN',
      decode('02', 'hex'), digest(decode('02', 'hex'), 'sha256'),
      decode('03', 'hex'), digest(decode('03', 'hex'), 'sha256'),
      digest(decode('02', 'hex'), 'sha256'), 1,
      'projection-test', decode(repeat('11', 32), 'hex'),
      'adjudicator-v1', 'adjudicator-test',
      decode(repeat('22', 32), 'hex'),
      tstzrange('2026-08-04T00:00:00Z', NULL, '[)'),
      1785801600, 0,
      1785801600, 0,
      '2026-08-04T00:00:00Z', 1785801600, 0,
      0, 0, 0, 0, 0,
      decode(repeat('33', 32), 'hex'),
      1, 0, 0
    );

    SET CONSTRAINTS ALL IMMEDIATE;
  "
}

expect_failure \
  replay-claim-manifest-non-array \
  'Belief history replay Claim manifest does not match declared count' \
  probe_0015_replay_claim_manifest '{}'
expect_failure \
  replay-claim-manifest-array-length-mismatch \
  'Belief history replay Claim manifest does not match declared count' \
  probe_0015_replay_claim_manifest '[]'
expect_failure \
  replay-claim-manifest-valid-array \
  'Belief history replay Claim membership does not match declared count' \
  probe_0015_replay_claim_manifest '[{}]'

override_migrations="$fixture_root/operational-override"
mkdir -p "$override_migrations"
printf 'CREATE TABLE public.environment_override_probe (id integer);\n' \
  > "$override_migrations/0001_override.sql"
printf '%s  0001_override.sql\n' \
  "$(sha256_file "$override_migrations/0001_override.sql")" \
  > "$override_migrations/manifest.sha256"
override_db=engram_operational_override
create_database "$override_db"
ENGRAM_DB_MIGRATIONS_DIR="$override_migrations" \
  ENGRAM_DB_MIGRATION_MANIFEST="$override_migrations/manifest.sha256" \
  run_database_command "$override_db" up >/dev/null
[[ "$(admin_query "$override_db" "SELECT to_regclass('public.environment_override_probe') IS NULL")" == 't' ]] \
  || fail "operational db-up executed an environment-controlled migration path"
[[ "$(admin_query "$override_db" 'SELECT count(*) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "operational db-up did not apply the canonical migration set"

unexpected_db=engram_unexpected_history
create_database "$unexpected_db"
run_database_command "$unexpected_db" up >/dev/null
unexpected_migration_name="${canonical_next_prefix}_unexpected.sql"
admin_query "$unexpected_db" \
  "INSERT INTO engram_meta.schema_migrations (version, name, checksum) VALUES ($canonical_next_version, '$unexpected_migration_name', repeat('a', 64))" \
  >/dev/null
expect_failure \
  unexpected-history \
  'migration history contains an unexpected version, name, or checksum' \
  run_database_command "$unexpected_db" up

gap_db=engram_gap_history
create_database "$gap_db"
run_database_command "$gap_db" up >/dev/null
admin_query "$gap_db" \
  "ALTER TABLE engram_meta.schema_migrations DISABLE TRIGGER reject_schema_migration_history_mutation; DELETE FROM engram_meta.schema_migrations WHERE version = 2; ALTER TABLE engram_meta.schema_migrations ENABLE TRIGGER reject_schema_migration_history_mutation" >/dev/null
[[ "$(admin_query "$gap_db" "SELECT tgenabled = 'O' FROM pg_trigger WHERE tgrelid = 'engram_meta.schema_migrations'::regclass AND tgname = 'reject_schema_migration_history_mutation'")" == 't' ]] \
  || fail "gap-history fixture left the immutable-history trigger disabled"
expect_failure \
  gap-history \
  'migration history is not a contiguous prefix' \
  run_database_command "$gap_db" up

checksum_db=engram_checksum_history
create_database "$checksum_db"
run_database_command "$checksum_db" up >/dev/null
admin_query "$checksum_db" \
  "ALTER TABLE engram_meta.schema_migrations DISABLE TRIGGER reject_schema_migration_history_mutation; UPDATE engram_meta.schema_migrations SET checksum = repeat('b', 64) WHERE version = 2; ALTER TABLE engram_meta.schema_migrations ENABLE TRIGGER reject_schema_migration_history_mutation" \
  >/dev/null
[[ "$(admin_query "$checksum_db" "SELECT tgenabled = 'O' FROM pg_trigger WHERE tgrelid = 'engram_meta.schema_migrations'::regclass AND tgname = 'reject_schema_migration_history_mutation'")" == 't' ]] \
  || fail "checksum-history fixture left the immutable-history trigger disabled"
expect_failure \
  checksum-history \
  'migration history contains an unexpected version, name, or checksum' \
  run_database_command "$checksum_db" up

concurrent_db=engram_concurrent
create_database "$concurrent_db"
run_database_command "$concurrent_db" up \
  > "$fixture_root/concurrent-one.log" 2>&1 &
first_pid=$!
run_database_command "$concurrent_db" up \
  > "$fixture_root/concurrent-two.log" 2>&1 &
second_pid=$!
first_status=0
second_status=0
wait "$first_pid" || first_status=$?
wait "$second_pid" || second_status=$?
if [[ "$first_status" -ne 0 ]]; then
  sed 's/^/concurrent migrator one: /' "$fixture_root/concurrent-one.log" >&2
  fail "first concurrent migrator failed with status $first_status"
fi
if [[ "$second_status" -ne 0 ]]; then
  sed 's/^/concurrent migrator two: /' "$fixture_root/concurrent-two.log" >&2
  fail "second concurrent migrator failed with status $second_status"
fi
[[ "$(admin_query "$concurrent_db" 'SELECT count(*) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "concurrent migrators did not produce exactly $canonical_migration_count history rows"

failure_migrations="$fixture_root/failure-migrations"
copy_migrations "$failure_migrations"
failure_migration_name="${canonical_next_prefix}_failed_migration_atomicity.sql"
printf '%s\n' \
  'CREATE TABLE engram.failed_migration_atomicity_probe (id integer PRIMARY KEY);' \
  'SELECT 1 / 0;' \
  > "$failure_migrations/$failure_migration_name"
rebuild_manifest "$failure_migrations"
failure_db=engram_failed_migration
create_database "$failure_db"
expect_failure \
  failed-migration-atomicity \
  'division by zero' \
  run_fixture_command "$failure_db" "$failure_migrations" up
[[ "$(admin_query "$failure_db" "SELECT to_regclass('engram.failed_migration_atomicity_probe') IS NULL")" == 't' ]] \
  || fail "failed migration left its schema mutation behind"
[[ "$(admin_query "$failure_db" 'SELECT count(*) FROM engram_meta.schema_migrations')" == "$canonical_migration_count" ]] \
  || fail "failed migration recorded a history receipt"

printf '%s\n' \
  'Database migration integration tests passed:' \
  '- manifest-derived receipt counts and hostile forward-fixture numbering' \
  '- pre-database manifest and source-policy failures' \
  '- non-superuser bootstrap rejection before database mutation' \
  '- operational migration path ignores hostile environment overrides' \
  '- pre-existing LOGIN role collision rejection without in-place normalization' \
  '- pre-existing inbound and outbound capability-role membership rejection' \
  '- concurrent first bootstrap in separate databases with cluster-global roles' \
  '- populated 0007 to 0008 upgrade without fabricated admission evidence' \
  '- exact 0014 upgrade, repaired 0015/0017 receipts, and 0017 legacy-check discovery' \
  '- repaired 0015 replay Claim-manifest type, length, and valid-array behavior' \
  '- old 0015 and 0017 receipt rejection before repaired schema mutation' \
  '- fresh apply and no-op rerun' \
  '- extension health and reference snapshot equality' \
  '- migration/snapshot catalog equality in separate databases in one cluster' \
  '- RLS, role, ACL, append-only, and invariant adversarial checks' \
  '- unexpected, gap, and checksum-corrupted history rejection' \
  '- same-database migrator serialization and failed-migration atomicity' \
  "- native local image evidence: $image_architecture (not a published multiarch release)"
