#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
./scripts/mise.sh exec -- cargo test --locked -p engram-validators --test homewalk_demo
./scripts/mise.sh exec -- bash tests/site-ledger/postgres.sh \
  review_cases::retained_reviews_require_current_controller_and_exact_source_owners \
  homewalk_ingest_assertions_require_exact_bridge_or_model_source \
  homewalk_import_reopens_exact_evidence_before_retaining_verification
printf 'E-05 implemented regression checks passed; native/measurement/teaching/identity projection acceptance remains pending.\n'
