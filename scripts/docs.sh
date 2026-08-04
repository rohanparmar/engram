#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

site_dir="${ENGRAM_DOCS_SITE_DIR:-$repo_root/.cache/docs/site}"

build_docs() {
  uv run --frozen --group docs mkdocs build \
    --strict \
    --clean \
    --site-dir "$site_dir"
}

check_links() {
  uv run --frozen --group docs python scripts/check_docs_links.py README.md docs
  uv run --frozen --group docs python tests/docs_reference_selftest.py
  uv run --frozen --group docs python tests/docs_link_selftest.py
  build_docs
}

case "${1:-build}" in
  build)
    build_docs
    ;;
  check)
    check_links
    test -f "$site_dir/index.html"
    test -f "$site_dir/reference/protocol/index.html"
    test -f "$site_dir/reference/api/index.html"
    ;;
  links)
    check_links
    ;;
  serve)
    docs_port="${ENGRAM_DOCS_PORT:-8000}"
    case "$docs_port" in
      ''|*[!0-9]*)
        printf 'ENGRAM_DOCS_PORT must be numeric.\n' >&2
        exit 2
        ;;
    esac
    uv run --frozen --group docs mkdocs serve \
      --strict \
      --clean \
      --dev-addr "127.0.0.1:$docs_port"
    ;;
  *)
    printf 'Usage: %s {build|check|links|serve}\n' "$0" >&2
    exit 2
    ;;
esac
