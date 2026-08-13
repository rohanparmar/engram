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
  generated_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
  generated_dir="$(mktemp -d "$generated_parent/engram-golden-fixtures.XXXXXX")"
  trap 'python3 "$repo_root/scripts/remove_temp_dir.py" --target "$generated_dir" --allowed-parent "$generated_parent" --required-prefix engram-golden-fixtures.' EXIT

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
  python3 scripts/remove_temp_dir.py \
    --target "$generated_dir" \
    --allowed-parent "$generated_parent" \
    --required-prefix engram-golden-fixtures.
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
    tests/conformance/python/golden_event.py \
    tests/conformance/python/test_golden_event_unit.py \
    python/engram/crypto.py \
    python/engram/tests/test_crypto.py
  python3 tests/conformance/fetch_cpp_dependencies_selftest.py
  ./tests/conformance_shell_selftest.sh
  cargo fmt --all --check
  cargo check --workspace --locked
  cargo clippy --workspace --all-targets --locked -- -D warnings
  pnpm install --frozen-lockfile --ignore-scripts
  pnpm --filter @engram/golden-conformance run check
  printf 'Golden conformance static checks passed.\n'
}

run_cpp_unit() {
  prepare_cpp_dependencies
  cpp_build_dir="${ENGRAM_CPP_BUILD_DIR:-$cache_root/cpp-build}"
  coverage_enabled="${ENGRAM_CPP_COVERAGE:-0}"
  coverage_report_dir="${ENGRAM_CPP_COVERAGE_REPORT_DIR:-}"
  if [[ "$coverage_enabled" == "1" ]]; then
    if [[ -z "$coverage_report_dir" ]]; then
      printf 'ENGRAM_CPP_COVERAGE_REPORT_DIR is required for coverage.\n' >&2
      exit 1
    fi
    mkdir -p "$coverage_report_dir" "$cpp_build_dir"
    find "$cpp_build_dir" -type f \
      \( -name '*.gcda' -o -name 'cpp-*.profraw' -o -name 'coverage.profdata' \) \
      -delete
  fi
  cmake -S . -B "$cpp_build_dir" \
    -DENGRAM_BUILD_GOLDEN_CONFORMANCE=ON \
    -DENGRAM_ENABLE_UNIT_COVERAGE="$coverage_enabled" \
    -DENGRAM_CPP_DEPENDENCY_ROOT="$cpp_dependency_root/sources" \
    -DCMAKE_BUILD_TYPE=Debug
  cmake --build "$cpp_build_dir" --target engram_golden_event_unit \
    --parallel "${ENGRAM_CONFORMANCE_BUILD_JOBS:-4}"
  if [[ "$coverage_enabled" == "1" ]]; then
    LLVM_PROFILE_FILE="$cpp_build_dir/cpp-%p.profraw" \
      ctest --test-dir "$cpp_build_dir" --output-on-failure \
        -R '^engram_golden_event_unit$'
    cpp_binary="$cpp_build_dir/tests/conformance/cpp/engram_golden_event_unit"
    cpp_source="$repo_root/tests/conformance/cpp/golden_event_unit.cpp"
    profraw_files=("$cpp_build_dir"/cpp-*.profraw)
    if [[ -e "${profraw_files[0]}" ]]; then
      if [[ "$(uname -s)" == "Darwin" ]]; then
        llvm_profdata=(xcrun llvm-profdata)
        llvm_cov=(xcrun llvm-cov)
      else
        llvm_profdata=(llvm-profdata)
        llvm_cov=(llvm-cov)
      fi
      "${llvm_profdata[@]}" merge -sparse "${profraw_files[@]}" \
        -o "$cpp_build_dir/coverage.profdata"
      "${llvm_cov[@]}" report "$cpp_binary" \
        --instr-profile="$cpp_build_dir/coverage.profdata" \
        --sources "$cpp_source" | tee "$coverage_report_dir/coverage.txt"
      "${llvm_cov[@]}" export --format=lcov "$cpp_binary" \
        --instr-profile="$cpp_build_dir/coverage.profdata" \
        --sources "$cpp_source" > "$coverage_report_dir/coverage.data"
    else
      object_dir="$cpp_build_dir/tests/conformance/cpp/CMakeFiles/engram_golden_event_unit.dir"
      object_file="$object_dir/golden_event_unit.cpp.o"
      if [[ ! -f "$object_file" ]]; then
        printf 'C++ coverage object is missing: %s.\n' "$object_file" >&2
        exit 1
      fi
      (
        cd "$coverage_report_dir"
        gcov -b -c -o "$object_file" "$cpp_source"
      ) | tee "$coverage_report_dir/coverage.txt"
      gcov_file="$(find "$coverage_report_dir" -maxdepth 1 -type f \
        -name '*golden_event_unit.cpp.gcov' -print -quit)"
      if [[ -z "$gcov_file" ]]; then
        printf 'C++ coverage did not produce golden_event_unit.cpp.gcov.\n' >&2
        exit 1
      fi
      mv "$gcov_file" "$coverage_report_dir/coverage.data"
      find "$coverage_report_dir" -maxdepth 1 -type f -name '*.gcov' -delete
    fi
  else
    ctest --test-dir "$cpp_build_dir" --output-on-failure \
      -R '^engram_golden_event_unit$'
  fi
}

run_suite() {
  mkdir -p "$cache_root/python" "$cache_root/rust" \
    "$cache_root/typescript" "$cache_root/cpp"

  verify_fixture_generation
  prepare_cpp_dependencies

  uv run --frozen --group conformance python -m unittest discover \
    -s tests/conformance/python -p 'test_*.py'
  PYTHONPATH=python:gen/python uv run --frozen --group conformance \
    python -m unittest discover -s python/engram/tests -p 'test_crypto.py'
  cargo test --workspace --locked --all-targets
  pnpm install --frozen-lockfile --ignore-scripts
  pnpm --filter @engram/golden-conformance run test

  uv run --frozen --group conformance python \
    tests/conformance/python/golden_event.py runtime \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/python"

  cargo run --quiet --locked -p engram-golden-conformance -- \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/rust"

  pnpm --filter @engram/golden-conformance run check
  pnpm --filter @engram/golden-conformance run runtime \
    --fixture-dir "$fixture_dir" --output-dir "$cache_root/typescript"

  cmake -S . -B "$cache_root/cpp-build" \
    -DENGRAM_BUILD_GOLDEN_CONFORMANCE=ON \
    -DENGRAM_CPP_DEPENDENCY_ROOT="$cpp_dependency_root/sources" \
    -DCMAKE_BUILD_TYPE=Release
  cmake --build "$cache_root/cpp-build" \
    --target engram_golden_conformance engram_golden_event_unit \
    --parallel "${ENGRAM_CONFORMANCE_BUILD_JOBS:-4}"
  ctest --test-dir "$cache_root/cpp-build" --output-on-failure \
    -R '^engram_golden_event_unit$'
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
  cpp-unit)
    run_cpp_unit
    ;;
  check)
    run_suite
    ;;
  *)
    printf 'Usage: %s {fixtures-check|fixtures-generate|lint|cpp-unit|check}\n' "$0" >&2
    exit 2
    ;;
esac
