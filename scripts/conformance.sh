#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

mode="${1:-check}"
fixture_dir="$repo_root/tests/fixtures"
mkdir -p "$repo_root/.cache"
canonical_repo_cache="$(
  python3 -c 'import pathlib, sys; print(pathlib.Path(sys.argv[1]).resolve())' \
    "$repo_root/.cache"
)"
requested_cache="${ENGRAM_CONFORMANCE_CACHE_DIR:-$canonical_repo_cache/conformance}"
cache_root="$(
  python3 -c 'import pathlib, sys; print(pathlib.Path(sys.argv[1]).resolve())' \
    "$requested_cache"
)"
cpp_dependency_root="$cache_root/cpp-deps"

case "$cache_root" in
  "$canonical_repo_cache"/*) ;;
  *)
    printf 'ENGRAM_CONFORMANCE_CACHE_DIR must resolve beneath %s/.\n' \
      "$canonical_repo_cache" >&2
    exit 1
    ;;
esac

# Keep every Python bytecode side effect inside the already-contained
# conformance cache. In particular, importing committed generated bindings must
# not create gen/python/**/__pycache__, which would make proto hygiene depend on
# test ordering.
export PYTHONPYCACHEPREFIX="$cache_root/python-bytecode"

verify_fixture_generation() {
  generated_dir="$(mktemp -d "${TMPDIR:-/tmp}/engram-golden-fixtures.XXXXXX")"
  trap 'rm -rf "$generated_dir"' EXIT

  uv run --frozen --group conformance python \
    tests/conformance/python/golden_event.py generate --output-dir "$generated_dir"

  generated_names="$(find "$generated_dir" -maxdepth 1 -type f -exec basename {} \; | sort)"
  committed_names="$(
    find "$fixture_dir" -maxdepth 1 -type f \
      \( -name 'golden_event*' -o -name 'manifest.sha256' \) \
      -exec basename {} \; | sort
  )"
  if [ "$generated_names" != "$committed_names" ]; then
    printf 'Golden fixture file set drifted.\n' >&2
    diff -u <(printf '%s\n' "$committed_names") <(printf '%s\n' "$generated_names") || true
    exit 1
  fi

  while IFS= read -r filename; do
    [ -n "$filename" ] || continue
    cmp "$fixture_dir/$filename" "$generated_dir/$filename"
  done <<< "$generated_names"

  (
    cd "$fixture_dir"
    shasum -a 256 -c manifest.sha256
  )
  trap - EXIT
  rm -rf "$generated_dir"
  printf 'Golden fixture regeneration and SHA-256 manifest checks passed.\n'
}

prepare_cpp_dependencies() {
  python3 tests/conformance/fetch_cpp_dependencies_selftest.py
  ./tests/conformance_shell_selftest.sh
  if [ "${ENGRAM_CONFORMANCE_OFFLINE:-0}" = "1" ]; then
    python3 tests/conformance/fetch_cpp_dependencies.py \
      --lock tests/conformance/cpp/dependencies.lock.json \
      --cache "$cpp_dependency_root" --offline
  else
    python3 tests/conformance/fetch_cpp_dependencies.py \
      --lock tests/conformance/cpp/dependencies.lock.json \
      --cache "$cpp_dependency_root"
  fi
}

static_checks() {
  python3 -m py_compile \
    tests/conformance/fetch_cpp_dependencies.py \
    tests/conformance/fetch_cpp_dependencies_selftest.py \
    tests/conformance/python/golden_event.py
  python3 tests/conformance/fetch_cpp_dependencies_selftest.py
  ./tests/conformance_shell_selftest.sh
  cargo fmt --all --check
  cargo check --workspace --locked
  cargo clippy --workspace --all-targets --locked -- -D warnings
  pnpm install --frozen-lockfile --ignore-scripts
  pnpm --filter @engram/golden-conformance run check
  printf 'Golden conformance static checks passed.\n'
}

run_suite() {
  mkdir -p "$cache_root/python" "$cache_root/rust" \
    "$cache_root/typescript" "$cache_root/cpp"

  verify_fixture_generation
  prepare_cpp_dependencies

  uv run --frozen --group conformance python \
    tests/conformance/python/golden_event.py runtime \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/python"

  cargo run --quiet --locked -p engram-golden-conformance -- \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/rust"

  pnpm install --frozen-lockfile --ignore-scripts
  pnpm --filter @engram/golden-conformance run check
  pnpm --filter @engram/golden-conformance run runtime \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/typescript"

  cmake -S . -B "$cache_root/cpp-build" \
    -DENGRAM_BUILD_GOLDEN_CONFORMANCE=ON \
    -DENGRAM_CPP_DEPENDENCY_ROOT="$cpp_dependency_root/sources" \
    -DCMAKE_BUILD_TYPE=Release
  cmake --build "$cache_root/cpp-build" --target engram_golden_conformance \
    --parallel "${ENGRAM_CONFORMANCE_BUILD_JOBS:-4}"
  "$cache_root/cpp-build/tests/conformance/cpp/engram_golden_conformance" \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/cpp"

  outputs='constructed.pb
canonical-content.pb
semantic.txt
hash.txt
signature.txt
negative-cases.txt
unknown-forwarded.pb'
  for output in $outputs; do
    for runtime in rust typescript cpp; do
      cmp "$cache_root/python/$output" "$cache_root/$runtime/$output"
    done
  done

  for runtime in python rust typescript cpp; do
    cmp "$fixture_dir/golden_event.pb" "$cache_root/$runtime/constructed.pb"
    cmp "$fixture_dir/golden_event.content.pb" "$cache_root/$runtime/canonical-content.pb"
    cmp "$fixture_dir/golden_event.semantic.txt" "$cache_root/$runtime/semantic.txt"
    cmp "$fixture_dir/golden_event_unknown_top_level.pb" \
      "$cache_root/$runtime/unknown-forwarded.pb"
    grep -Fxq 'forwarding_strategy=immutable-original-bytes' \
      "$cache_root/$runtime/unknown-behavior.txt"
  done
  grep -Fxq 'typed_reencode_preserved=false' "$cache_root/rust/unknown-behavior.txt"

  printf 'Cross-language golden event conformance passed for Python, Rust, TypeScript, and C++.\n'
}

case "$mode" in
  fixtures-check)
    verify_fixture_generation
    ;;
  fixtures-generate)
    uv run --frozen --group conformance python \
      tests/conformance/python/golden_event.py generate --output-dir "$fixture_dir"
    ;;
  lint)
    static_checks
    ;;
  check)
    run_suite
    ;;
  *)
    printf 'Usage: %s {fixtures-check|fixtures-generate|lint|check}\n' "$0" >&2
    exit 2
    ;;
esac
