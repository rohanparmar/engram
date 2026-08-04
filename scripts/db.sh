#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
database_url="${ENGRAM_DATABASE_URL:-${DATABASE_URL:-}}"
migrations_dir="$repo_root/db/migrations"
manifest_path=""
psql_bin="${ENGRAM_PSQL_BIN:-psql}"
pg_dump_bin="${ENGRAM_PG_DUMP_BIN:-pg_dump}"
cleanup_path=""

declare -a migration_versions=()
declare -a migration_names=()
declare -a migration_checksums=()
declare -a migration_paths=()

fail() {
  printf 'Database migration error: %s\n' "$*" >&2
  exit 1
}

cleanup_temporary_file() {
  if [[ -n "$cleanup_path" ]]; then
    rm -f -- "$cleanup_path"
  fi
}

require_database_url() {
  [[ -n "$database_url" ]] \
    || fail "ENGRAM_DATABASE_URL or DATABASE_URL must be set explicitly"
}

resolve_migration_paths() {
    [[ -d "$migrations_dir" ]] \
      || fail "migration directory does not exist: $migrations_dir"
    migrations_dir="$(cd -P "$migrations_dir" && pwd -P)"
    manifest_path="$migrations_dir/manifest.sha256"
}

sha256_file() {
  local path="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$path" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$path" | awk '{print $1}'
  else
    openssl dgst -sha256 "$path" | awk '{print $NF}'
  fi
}

validate_manifest() {
  local line pattern checksum name version_number expected_number actual
  local count=0
  local actual_files expected_files

  resolve_migration_paths
  [[ -f "$manifest_path" ]] || fail "missing committed manifest: $manifest_path"
  [[ "$migrations_dir" != *"'"* && "$migrations_dir" != *$'\n'* ]] \
    || fail "migration directory path contains unsupported quoting characters"

  pattern='^([0-9a-f]{64})  ([0-9]{4}_[a-z0-9_]+\.sql)$'
  while IFS= read -r line || [[ -n "$line" ]]; do
    count=$((count + 1))
    if [[ ! "$line" =~ $pattern ]]; then
      fail "malformed manifest line $count"
    fi
    checksum="${BASH_REMATCH[1]}"
    name="${BASH_REMATCH[2]}"
    version_number="${name%%_*}"
    printf -v expected_number '%04d' "$count"
    [[ "$version_number" == "$expected_number" ]] \
      || fail "migration versions must be contiguous from 0001; found $name at line $count"
    [[ -f "$migrations_dir/$name" ]] || fail "manifest entry is missing file: $name"
    actual="$(sha256_file "$migrations_dir/$name")"
    [[ "$actual" == "$checksum" ]] \
      || fail "checksum mismatch before database access for $name"
    migration_versions+=("$count")
    migration_names+=("$name")
    migration_checksums+=("$checksum")
    migration_paths+=("$migrations_dir/$name")
  done < "$manifest_path"

  [[ "$count" -gt 0 ]] || fail "migration manifest is empty"

  actual_files="$(
    find "$migrations_dir" -maxdepth 1 -type f -name '*.sql' -exec basename {} \; \
      | LC_ALL=C sort
  )"
  expected_files="$(printf '%s\n' "${migration_names[@]}" | LC_ALL=C sort)"
  [[ "$actual_files" == "$expected_files" ]] \
    || fail "manifest and migration directory contain different SQL file sets"
  "$repo_root/scripts/check-migration-sources.sh" "$migrations_dir" >/dev/null
  "$repo_root/scripts/check-migration-history.sh" >/dev/null
}

append_expected_migrations_sql() {
  local output="$1"
  local index
  {
    printf 'CREATE TEMP TABLE engram_expected_migrations ('
    printf 'version integer PRIMARY KEY, name text NOT NULL, checksum text NOT NULL);\n'
    for index in "${!migration_versions[@]}"; do
      printf "INSERT INTO pg_temp.engram_expected_migrations VALUES (%s, '%s', '%s');\n" \
        "${migration_versions[$index]}" \
        "${migration_names[$index]}" \
        "${migration_checksums[$index]}"
    done
  } >> "$output"
}

run_up() {
  local runner_sql index
  require_database_url
  validate_manifest
  runner_sql="$(mktemp "${TMPDIR:-/tmp}/engram-db-up.sql.XXXXXX")"
  cleanup_path="$runner_sql"
  trap cleanup_temporary_file EXIT

  {
    printf '\\set ON_ERROR_STOP on\n'
    # Literal dollar-quote tags are generated SQL, not shell expansions.
    # shellcheck disable=SC2016
    printf '%s\n' \
      'DO $bootstrap_privilege$' \
      'BEGIN' \
      '    IF NOT EXISTS (' \
      '        SELECT 1 FROM pg_roles' \
      '        WHERE rolname = session_user AND rolsuper' \
      '    ) THEN' \
      "        RAISE EXCEPTION 'db-up requires a PostgreSQL superuser bootstrap session';" \
      '    END IF;' \
      'END' \
      '$bootstrap_privilege$;'
    printf "SELECT pg_advisory_lock(1162757709, 7);\n"
    printf 'BEGIN;\n'
    printf 'CREATE SCHEMA IF NOT EXISTS engram_meta;\n'
    printf '%s\n' \
      'CREATE TABLE IF NOT EXISTS engram_meta.schema_migrations (' \
      '  version integer PRIMARY KEY CHECK (version > 0),' \
      "  name text NOT NULL UNIQUE CHECK (name ~ '^[0-9]{4}_[a-z0-9_]+[.]sql$')," \
      "  checksum text NOT NULL CHECK (checksum ~ '^[0-9a-f]{64}$')," \
      '  applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),' \
      '  applied_by name NOT NULL DEFAULT session_user,' \
      "  server_version integer NOT NULL DEFAULT current_setting('server_version_num')::integer" \
      ');'
    printf 'REVOKE ALL ON SCHEMA engram_meta FROM PUBLIC;\n'
    printf 'REVOKE ALL ON TABLE engram_meta.schema_migrations FROM PUBLIC;\n'
    printf 'COMMIT;\n'
  } > "$runner_sql"

  append_expected_migrations_sql "$runner_sql"

  {
    # Literal dollar-quote tags are generated SQL, not shell expansions.
    # shellcheck disable=SC2016
    printf '%s\n' \
      'DO $history_validation$' \
      'BEGIN' \
      '    IF EXISTS (' \
      '        SELECT 1' \
      '        FROM engram_meta.schema_migrations AS history' \
      '        LEFT JOIN pg_temp.engram_expected_migrations AS expected USING (version)' \
      '        WHERE expected.version IS NULL' \
      '           OR history.name <> expected.name' \
      '           OR history.checksum <> expected.checksum' \
      '    ) THEN' \
      "        RAISE EXCEPTION 'migration history contains an unexpected version, name, or checksum';" \
      '    END IF;' \
      '    IF EXISTS (' \
      '        SELECT 1' \
      '        FROM pg_temp.engram_expected_migrations AS expected' \
      '        WHERE expected.version <= COALESCE((' \
      '            SELECT max(version) FROM engram_meta.schema_migrations' \
      '        ), 0)' \
      '          AND NOT EXISTS (' \
      '              SELECT 1 FROM engram_meta.schema_migrations AS history' \
      '              WHERE history.version = expected.version' \
      '          )' \
      '    ) THEN' \
      "        RAISE EXCEPTION 'migration history is not a contiguous prefix';" \
      '    END IF;' \
      'END' \
      '$history_validation$;'

    for index in "${!migration_versions[@]}"; do
      printf 'SELECT NOT EXISTS (SELECT 1 FROM engram_meta.schema_migrations WHERE version = %s) AS engram_migration_pending \\gset\n' \
        "${migration_versions[$index]}"
      printf '\\if :engram_migration_pending\n'
      printf '\\echo Applying %s\n' "${migration_names[$index]}"
      printf 'BEGIN;\n'
      printf "\\i '%s'\n" "${migration_paths[$index]}"
      printf "INSERT INTO engram_meta.schema_migrations (version, name, checksum) VALUES (%s, '%s', '%s');\n" \
        "${migration_versions[$index]}" \
        "${migration_names[$index]}" \
        "${migration_checksums[$index]}"
      printf 'COMMIT;\n'
      printf '\\endif\n'
    done

    # Literal dollar-quote tags are generated SQL, not shell expansions.
    # shellcheck disable=SC2016
    printf '%s\n' \
      'DO $final_history_validation$' \
      'BEGIN' \
      '    IF (SELECT count(*) FROM engram_meta.schema_migrations)' \
      '       <> (SELECT count(*) FROM pg_temp.engram_expected_migrations) THEN' \
      "        RAISE EXCEPTION 'database is not at the complete committed migration set';" \
      '    END IF;' \
      'END' \
      '$final_history_validation$;'
    printf 'SELECT pg_advisory_unlock(1162757709, 7);\n'
  } >> "$runner_sql"

  "$psql_bin" "$database_url" -X --set ON_ERROR_STOP=1 --file "$runner_sql"
}

run_status() {
  require_database_url
  validate_manifest
  "$psql_bin" "$database_url" -X --set ON_ERROR_STOP=1 --command \
    'TABLE engram_meta.schema_migrations ORDER BY version;'
}

run_health() {
  local health_sql
  require_database_url
  validate_manifest
  health_sql="$(mktemp "${TMPDIR:-/tmp}/engram-db-health.sql.XXXXXX")"
  cleanup_path="$health_sql"
  trap cleanup_temporary_file EXIT
  printf '\\set ON_ERROR_STOP on\n' > "$health_sql"
  append_expected_migrations_sql "$health_sql"
  printf "\\i '%s'\n" "$repo_root/db/health.sql" >> "$health_sql"
  "$psql_bin" "$database_url" -X --set ON_ERROR_STOP=1 --file "$health_sql"
}

dump_schema() {
  printf '%s\n' \
    '-- Engram reference schema reconstructed from Engram_Product_Spec_v1.0.md.' \
    '-- Generated from the committed migrations; protocol prose remains authoritative.'
  "$pg_dump_bin" "$database_url" \
    --schema-only \
    --no-security-labels \
    --no-tablespaces \
    --restrict-key=456cf34595a0c6d0102cd40c1c82953b2a1a6d00543afe59bce32313ceb121c8
}

run_snapshot() {
  local mode="${1:-print}"
  local snapshot="$repo_root/db/schema.sql"
  local generated
  require_database_url
  case "$mode" in
    print)
      dump_schema
      ;;
    --write)
      generated="$(mktemp "${TMPDIR:-/tmp}/engram-schema.sql.XXXXXX")"
      cleanup_path="$generated"
      trap cleanup_temporary_file EXIT
      dump_schema > "$generated"
      mv "$generated" "$snapshot"
      cleanup_path=""
      ;;
    --check)
      [[ -f "$snapshot" ]] || fail "missing reference snapshot: $snapshot"
      generated="$(mktemp "${TMPDIR:-/tmp}/engram-schema.sql.XXXXXX")"
      cleanup_path="$generated"
      trap cleanup_temporary_file EXIT
      dump_schema > "$generated"
      if ! cmp -s "$snapshot" "$generated"; then
        diff -u "$snapshot" "$generated" || true
        fail "live schema differs from db/schema.sql"
      fi
      ;;
    *)
      fail "unknown snapshot mode: $mode"
      ;;
  esac
}

usage() {
  printf '%s\n' \
    'Usage: scripts/db.sh <verify-source|up|status|health|snapshot [--check|--write]>' \
    '' \
    'Connection: explicitly set ENGRAM_DATABASE_URL (DATABASE_URL fallback).'
}

case "${1:-}" in
  verify-source)
    validate_manifest
    printf 'Migration manifest, source policy, and append-only history checks passed.\n'
    ;;
  up)
    run_up
    ;;
  status)
    run_status
    ;;
  health)
    run_health
    ;;
  snapshot)
    run_snapshot "${2:-print}"
    ;;
  *)
    usage >&2
    exit 2
    ;;
esac
