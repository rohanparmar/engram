#!/bin/sh
set -eu

: "${POSTGRES_SEEDS:?POSTGRES_SEEDS is required}"
: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${POSTGRES_PWD:?POSTGRES_PWD is required}"

db_port="${DB_PORT:-5432}"
common_args="--plugin postgres12 --endpoint $POSTGRES_SEEDS --port $db_port --user $POSTGRES_USER --password $POSTGRES_PWD"

nc -z -w 10 "$POSTGRES_SEEDS" "$db_port"

# Creation and the zero-version bootstrap are expected to report an error on a
# retained volume. Quiet mode makes only those two idempotent; update-schema
# remains failure-closed and proves the databases reached this image's schema.
# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal --quiet create-database
# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal --quiet setup-schema --version 0.0
# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal update-schema \
  --schema-dir /etc/temporal/schema/postgresql/v12/temporal/versioned

# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal_visibility --quiet create-database
# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal_visibility --quiet setup-schema --version 0.0
# shellcheck disable=SC2086
temporal-sql-tool $common_args --database temporal_visibility update-schema \
  --schema-dir /etc/temporal/schema/postgresql/v12/visibility/versioned

printf '%s\n' 'Temporal PostgreSQL schemas are current.'
