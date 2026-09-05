#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  homewalk_import_keys_and_receipts_survive_reconnect_without_false_completion \
  homewalk_import_http_denies_model_before_polling_body \
  homewalk_import_resume_binds_sources_to_one_producer
