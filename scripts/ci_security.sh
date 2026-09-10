#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

mode="${1:-policy}"
report_dir="$repo_root/.cache/ci/security"
mkdir -p "$report_dir"

run_secrets() {
  secret_arguments=(
    --output ".cache/ci/security/secrets.json"
  )
  if [[ -n "${ENGRAM_CI_BASE_REF:-}" ]]; then
    secret_arguments+=(--base-ref "$ENGRAM_CI_BASE_REF")
  fi
  python3 scripts/check_secrets.py "${secret_arguments[@]}"
}

run_licenses() {
  pnpm install --frozen-lockfile --ignore-scripts
  uv run --frozen --all-groups python scripts/check_dependency_licenses.py \
    --output .cache/ci/security/licenses.json
  python3 scripts/verify_go_module_provenance.py \
    --manifest config/go-module-provenance/nats.json
  python3 scripts/verify_go_module_provenance.py \
    --manifest config/go-module-provenance/otel-minimal.json
}

case "$mode" in
  secrets)
    run_secrets
    ;;
  licenses)
    run_licenses
    ;;
  policy)
    run_secrets
    run_licenses
    ;;
  dependencies)
    ./scripts/osv-scanner.sh scan source \
      --recursive \
      --format json \
      --output-file "$report_dir/osv.json" \
      "$repo_root"
    ;;
  *)
    printf 'Usage: %s {secrets|licenses|policy|dependencies}\n' "$0" >&2
    exit 2
    ;;
esac

printf 'CI security %s gate passed.\n' "$mode"
