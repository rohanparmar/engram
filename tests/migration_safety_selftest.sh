#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$repo_root/.cache"
fixture_root="$(mktemp -d "$repo_root/.cache/migration-safety.XXXXXX")"
trap 'python3 "$repo_root/scripts/remove_temp_dir.py" --target "$fixture_root" --allowed-parent "$repo_root/.cache" --required-prefix migration-safety.' EXIT

grep -Fq -- '--host 127.0.0.1' "$repo_root/tests/database_migrations.sh" || {
  printf 'Database readiness probe is not bound to the final TCP server.\n' >&2
  exit 1
}
grep -Fq -- '--port 5432' "$repo_root/tests/database_migrations.sh" || {
  printf 'Database readiness probe does not pin the PostgreSQL TCP port.\n' >&2
  exit 1
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

source_fixture="$fixture_root/source"
mkdir -p "$source_fixture"
printf 'SELECT 1;\nCOMMIT;\n' > "$source_fixture/0001_unsafe_transaction.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Top-level transaction control unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SELECT 1;\n\\set ON_ERROR_STOP off\n' > "$source_fixture/0001_unsafe_meta.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'psql metacommand unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SELECT 1;\nEND WORK;\n' > "$source_fixture/0001_unsafe_end.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'END WORK unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'START\n/* split transaction phrase */\nTRANSACTION;\n' \
  > "$source_fixture/0001_unsafe_split_start.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split START TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'PREPARE\n-- split transaction phrase\nTRANSACTION ''engram'';\n' \
  > "$source_fixture/0001_unsafe_split_prepare.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split PREPARE TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'RELEASE\nSAVEPOINT engram;\n' \
  > "$source_fixture/0001_unsafe_split_release.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split RELEASE SAVEPOINT unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SET\n/* transaction semantics stay runner-owned */\nTRANSACTION READ ONLY;\n' \
  > "$source_fixture/0001_unsafe_split_set_transaction.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split SET TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SET LOCAL\n/* optional scope keyword */\nTRANSACTION READ WRITE;\n' \
  > "$source_fixture/0001_unsafe_split_set_local_transaction.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split SET LOCAL TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SET SESSION\n-- optional scope keyword\nTRANSACTION DEFERRABLE;\n' \
  > "$source_fixture/0001_unsafe_split_set_session_transaction.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split SET SESSION TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SET SESSION\n-- split transaction characteristics\nCHARACTERISTICS AS\nTRANSACTION ISOLATION LEVEL SERIALIZABLE;\n' \
  > "$source_fixture/0001_unsafe_split_session_characteristics.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Split SET SESSION CHARACTERISTICS AS TRANSACTION unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf '\357\273\277COMMIT;\n' > "$source_fixture/0001_unsafe_bom.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'UTF-8 BOM transaction-control bypass unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf '%s\n' '-- leading comment' 'SELECT 1;' \
  > "$source_fixture/0001_unsafe_bom_after_comment.sql"
printf '\357\273\277COMMIT;\n' \
  >> "$source_fixture/0001_unsafe_bom_after_comment.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Mid-file UTF-8 BOM transaction-control bypass unexpectedly passed source policy.\n' >&2
  exit 1
fi
printf 'SELECT 1;\n  \\set ON_ERROR_STOP off\n' \
  > "$source_fixture/0001_unsafe_indented_meta.sql"
if "$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null 2>&1; then
  printf 'Indented psql metacommand unexpectedly passed source policy.\n' >&2
  exit 1
fi
rm \
  "$source_fixture/0001_unsafe_transaction.sql" \
  "$source_fixture/0001_unsafe_meta.sql" \
  "$source_fixture/0001_unsafe_end.sql" \
  "$source_fixture/0001_unsafe_split_start.sql" \
  "$source_fixture/0001_unsafe_split_prepare.sql" \
  "$source_fixture/0001_unsafe_split_release.sql" \
  "$source_fixture/0001_unsafe_split_set_transaction.sql" \
  "$source_fixture/0001_unsafe_split_set_local_transaction.sql" \
  "$source_fixture/0001_unsafe_split_set_session_transaction.sql" \
  "$source_fixture/0001_unsafe_split_session_characteristics.sql" \
  "$source_fixture/0001_unsafe_bom.sql" \
  "$source_fixture/0001_unsafe_bom_after_comment.sql" \
  "$source_fixture/0001_unsafe_indented_meta.sql"
# Literal dollar-quote markers are fixture data, not shell expansions.
# shellcheck disable=SC2016
printf '%s\n' \
  'SET LOCAL ROLE engram_owner;' \
  'SET LOCAL search_path = engram, public, pg_catalog;' \
  'DO $body$' \
  'BEGIN' \
  '  PERFORM 1;' \
  'END' \
  '$body$;' \
  "SELECT 'a multiline" \
  "COMMIT and START TRANSACTION literal';" \
  'CREATE TEMP TABLE safe_identifier (' \
  '  "END' \
  '  WORK" text' \
  ');' \
  'SELECT CASE WHEN true THEN 1 ELSE 0 END;' \
  '/* outer comment' \
  '   /* nested COMMIT; comment */' \
  '   START TRANSACTION;' \
  '*/' \
  "SELECT E'escaped quote: \\' COMMIT';" \
  > "$source_fixture/0001_safe_multiline_lexical_states.sql"
"$repo_root/scripts/check-migration-sources.sh" "$source_fixture" >/dev/null

forbidden_psql="$fixture_root/forbidden-psql"
forbidden_marker="$fixture_root/forbidden-psql-called"
# The variable reference belongs to the generated wrapper.
# shellcheck disable=SC2016
printf '%s\n' \
  '#!/usr/bin/env bash' \
  'set -euo pipefail' \
  ': > "$ENGRAM_DB_TEST_FORBIDDEN_MARKER"' \
  'exit 97' > "$forbidden_psql"
chmod +x "$forbidden_psql"
missing_connection_log="$fixture_root/missing-connection.log"
if env -u ENGRAM_DATABASE_URL -u DATABASE_URL \
    ENGRAM_PSQL_BIN="$forbidden_psql" \
    ENGRAM_DB_TEST_FORBIDDEN_MARKER="$forbidden_marker" \
    "$repo_root/scripts/db.sh" up > "$missing_connection_log" 2>&1; then
  printf 'db-up without an explicit connection unexpectedly succeeded.\n' >&2
  exit 1
fi
grep -Fq 'ENGRAM_DATABASE_URL or DATABASE_URL must be set explicitly' \
  "$missing_connection_log" || {
    printf 'db-up without a connection failed without the expected diagnostic.\n' >&2
    exit 1
  }
[[ ! -e "$forbidden_marker" ]] || {
  printf 'db-up contacted PostgreSQL without an explicit connection.\n' >&2
  exit 1
}

manifest_override_fixture="$fixture_root/manifest-override"
mkdir -p "$manifest_override_fixture"
printf 'COMMIT;\n' > "$manifest_override_fixture/0001_override.sql"
printf '%s  0001_override.sql\n' \
  "$(sha256_file "$manifest_override_fixture/0001_override.sql")" \
  > "$manifest_override_fixture/manifest.sha256"
manifest_override_log="$fixture_root/manifest-override.log"
if ! ENGRAM_DB_MIGRATIONS_DIR="$manifest_override_fixture" \
    ENGRAM_DB_MIGRATION_MANIFEST="$manifest_override_fixture/manifest.sha256" \
    bash -x "$repo_root/scripts/db.sh" verify-source \
      > /dev/null 2> "$manifest_override_log"; then
  printf 'Canonical verification failed while hostile path overrides were present.\n' >&2
  exit 1
fi
if grep -Fq "$manifest_override_fixture" "$manifest_override_log"; then
  printf 'Operational db.sh consulted an environment-controlled migration path.\n' >&2
  exit 1
fi
grep -Fq "$repo_root/db/migrations/manifest.sha256" "$manifest_override_log" || {
  printf 'Operational db.sh did not verify the canonical migration manifest.\n' >&2
  exit 1
}

canonical_symlink="$fixture_root/canonical-migrations-link"
ln -s "$repo_root/db/migrations" "$canonical_symlink"
for canonical_form in "$repo_root/db/migrations/" "$canonical_symlink"; do
  canonical_history_log="$fixture_root/canonical-history-$(basename "$canonical_form").log"
  ENGRAM_DB_MIGRATIONS_DIR="$canonical_form" \
    ENGRAM_MIGRATION_BASE_REF=HEAD \
    bash -x "$repo_root/scripts/db.sh" verify-source \
      > /dev/null 2> "$canonical_history_log"
  grep -Fq "$repo_root/scripts/check-migration-history.sh" \
    "$canonical_history_log" || {
      printf 'Canonical migration path form skipped append-only history checks: %s\n' \
        "$canonical_form" >&2
      exit 1
    }
  if grep -Fq "$repo_root/scripts/check-migration-history.sh HEAD" \
      "$canonical_history_log"; then
    printf 'db.sh forwarded an environment-controlled history base: %s\n' \
      "$canonical_form" >&2
    exit 1
  fi
done

history_fixture="$fixture_root/history"
mkdir -p "$history_fixture/scripts" "$history_fixture/db/migrations"
cp "$repo_root/scripts/check-migration-sources.sh" "$history_fixture/scripts/"
cp "$repo_root/scripts/check_migration_sources.py" "$history_fixture/scripts/"
cp "$repo_root/scripts/check-migration-history.sh" "$history_fixture/scripts/"
printf 'SELECT 1;\n' > "$history_fixture/db/migrations/0001_initial.sql"
initial_hash="$(sha256_file "$history_fixture/db/migrations/0001_initial.sql")"
printf '%s  0001_initial.sql\n' "$initial_hash" \
  > "$history_fixture/db/migrations/manifest.sha256"
git -C "$history_fixture" init --quiet
git -C "$history_fixture" config user.name 'Engram test'
git -C "$history_fixture" config user.email 'test@example.invalid'
git -C "$history_fixture" add scripts db
git -C "$history_fixture" commit --quiet -m 'initial migration history'
base_commit="$(git -C "$history_fixture" rev-parse HEAD)"

printf 'SELECT 2;\n' > "$history_fixture/db/migrations/0002_append.sql"
append_hash="$(sha256_file "$history_fixture/db/migrations/0002_append.sql")"
printf '%s  0002_append.sql\n' "$append_hash" \
  >> "$history_fixture/db/migrations/manifest.sha256"
"$history_fixture/scripts/check-migration-history.sh" "$base_commit" >/dev/null
git -C "$history_fixture" add db
git -C "$history_fixture" commit --quiet -m 'append second migration'
append_base_commit="$(git -C "$history_fixture" rev-parse HEAD)"

unrelated_commit="$(
  printf 'unrelated base\n' \
    | git -C "$history_fixture" commit-tree "${base_commit}^{tree}"
)"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$unrelated_commit" >/dev/null 2>&1; then
  printf 'Non-ancestor migration base unexpectedly passed.\n' >&2
  exit 1
fi

printf 'SELECT 99;\n' > "$history_fixture/db/migrations/0001_initial.sql"
rewrite_hash="$(sha256_file "$history_fixture/db/migrations/0001_initial.sql")"
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Coordinated historical migration rewrite unexpectedly passed.\n' >&2
  exit 1
fi

printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Unreviewed historical migration repair tuple unexpectedly passed.\n' >&2
  exit 1
fi
fixture_reviewed_repairs_sha256="$(
  sha256_file "$history_fixture/db/migrations/repairs.sha256"
)"
python3 - \
  "$history_fixture/scripts/check-migration-history.sh" \
  "$fixture_reviewed_repairs_sha256" <<'PY'
import re
import sys
from pathlib import Path

checker = Path(sys.argv[1])
reviewed_checksum = sys.argv[2]
source = checker.read_text(encoding="utf-8")
updated, count = re.subn(
    r'^reviewed_repairs_sha256="[0-9a-f]{64}"$',
    f'reviewed_repairs_sha256="{reviewed_checksum}"',
    source,
    count=1,
    flags=re.MULTILINE,
)
if count != 1:
    raise SystemExit("fixture checker does not expose one fixed repair-set checksum")
checker.write_text(updated, encoding="utf-8")
PY
"$history_fixture/scripts/check-migration-history.sh" "$base_commit" >/dev/null
"$history_fixture/scripts/check-migration-history.sh" \
  "$append_base_commit" >/dev/null

mv "$history_fixture/db/migrations/repairs.sha256" \
  "$history_fixture/db/migrations/repairs.sha256.saved"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Historical migration rewrite without its receipt unexpectedly passed.\n' >&2
  exit 1
fi
mv "$history_fixture/db/migrations/repairs.sha256.saved" \
  "$history_fixture/db/migrations/repairs.sha256"

printf 'malformed receipt\n' > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Malformed historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi

printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$unrelated_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Wrong-base historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi

bogus_hash="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
for wrong_pair in \
  "$bogus_hash $rewrite_hash" \
  "$initial_hash $append_hash"; do
  read -r wrong_old wrong_new <<< "$wrong_pair"
  printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
    "$base_commit" "$wrong_old" "$wrong_new" \
    > "$history_fixture/db/migrations/repairs.sha256"
  if "$history_fixture/scripts/check-migration-history.sh" \
      "$base_commit" >/dev/null 2>&1; then
    printf 'Wrong-checksum historical migration repair receipt unexpectedly passed.\n' >&2
    exit 1
  fi
done

printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$initial_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'No-op historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi

printf '%s  %s  %s  0002_append.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Wrong-name historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi

printf '%s  %s  %s  0001_initial.sql  unsupported_reason\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Unsupported historical migration repair reason unexpectedly passed.\n' >&2
  exit 1
fi

printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  >> "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Duplicate historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi

printf 'SELECT 3;\n' > "$history_fixture/db/migrations/0002_append.sql"
orphan_new_hash="$(sha256_file \
  "$history_fixture/db/migrations/0002_append.sql")"
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$orphan_new_hash"
} > "$history_fixture/db/migrations/manifest.sha256"
{
  printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
    "$base_commit" "$initial_hash" "$rewrite_hash"
  printf '%s  %s  %s  0002_append.sql  postgresql18_parser_repair\n' \
    "$append_base_commit" "$append_hash" "$orphan_new_hash"
} > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$base_commit" >/dev/null 2>&1; then
  printf 'Unused historical migration repair receipt unexpectedly passed.\n' >&2
  exit 1
fi
printf 'SELECT 2;\n' > "$history_fixture/db/migrations/0002_append.sql"
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"

printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$rewrite_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
git -C "$history_fixture" add db
git -C "$history_fixture" commit --quiet -m 'accept exact parser repair'
accepted_repair_commit="$(git -C "$history_fixture" rev-parse HEAD)"
"$history_fixture/scripts/check-migration-history.sh" \
  "$accepted_repair_commit" >/dev/null

cp "$history_fixture/db/migrations/repairs.sha256" \
  "$history_fixture/db/migrations/repairs.sha256.saved"
printf '%s  %s  %s  0001_initial.sql  postgresql18_parser_repair\n' \
  "$base_commit" "$initial_hash" "$append_hash" \
  > "$history_fixture/db/migrations/repairs.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Previously accepted repair receipt mutation unexpectedly passed.\n' >&2
  exit 1
fi
mv "$history_fixture/db/migrations/repairs.sha256.saved" \
  "$history_fixture/db/migrations/repairs.sha256"

mv "$history_fixture/db/migrations/repairs.sha256" \
  "$history_fixture/db/migrations/repairs.sha256.saved"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Previously accepted repair receipt deletion unexpectedly passed.\n' >&2
  exit 1
fi
mv "$history_fixture/db/migrations/repairs.sha256.saved" \
  "$history_fixture/db/migrations/repairs.sha256"

mv "$history_fixture/db/migrations/0001_initial.sql" \
  "$history_fixture/db/migrations/0001_renamed.sql"
{
  printf '%s  0001_renamed.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Historical migration rename unexpectedly passed.\n' >&2
  exit 1
fi
mv "$history_fixture/db/migrations/0001_renamed.sql" \
  "$history_fixture/db/migrations/0001_initial.sql"
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"

mv "$history_fixture/db/migrations/0001_initial.sql" \
  "$history_fixture/db/migrations/0001_initial.sql.saved"
tail -n +2 "$history_fixture/db/migrations/manifest.sha256" \
  > "$history_fixture/db/migrations/manifest.sha256.deleted"
mv "$history_fixture/db/migrations/manifest.sha256.deleted" \
  "$history_fixture/db/migrations/manifest.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Historical migration deletion unexpectedly passed.\n' >&2
  exit 1
fi
mv "$history_fixture/db/migrations/0001_initial.sql.saved" \
  "$history_fixture/db/migrations/0001_initial.sql"
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"

{
  printf '%s  0002_append.sql\n' "$append_hash"
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
} > "$history_fixture/db/migrations/manifest.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Historical migration reorder unexpectedly passed.\n' >&2
  exit 1
fi
{
  printf '%s  0001_initial.sql\n' "$rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"

printf 'SELECT 100;\n' > "$history_fixture/db/migrations/0001_initial.sql"
second_rewrite_hash="$(sha256_file "$history_fixture/db/migrations/0001_initial.sql")"
{
  printf '%s  0001_initial.sql\n' "$second_rewrite_hash"
  printf '%s  0002_append.sql\n' "$append_hash"
} > "$history_fixture/db/migrations/manifest.sha256"
if "$history_fixture/scripts/check-migration-history.sh" \
    "$accepted_repair_commit" >/dev/null 2>&1; then
  printf 'Second rewrite of a repaired migration unexpectedly passed.\n' >&2
  exit 1
fi

printf 'Migration source and append-only history self-tests passed.\n'
