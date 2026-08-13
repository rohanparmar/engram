#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

language="${1:-}"
architecture="${2:-local}"
case "$language" in
  rust | python | typescript | cpp) ;;
  *)
    printf 'Usage: %s {rust|python|typescript|cpp} [x86_64|arm64|local]\n' "$0" >&2
    exit 2
    ;;
esac

case "$architecture" in
  x86_64)
    [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "x86_64" ]] || {
      printf 'x86_64 CI job is not running natively on Linux x86_64.\n' >&2
      exit 1
    }
    ;;
  arm64)
    [[ "$(uname -s)" == "Linux" && "$(uname -m)" == "aarch64" ]] || {
      printf 'arm64 CI job is not running natively on Linux aarch64.\n' >&2
      exit 1
    }
    ;;
  local) ;;
  *)
    printf 'Unknown architecture assertion: %s\n' "$architecture" >&2
    exit 2
    ;;
esac

report_parent="$repo_root/.cache/ci/reports"
report_dir="$report_parent/$language-$architecture"
build_dir="$repo_root/.cache/ci/build/$language-$architecture"
mkdir -p "$report_parent"
python3 scripts/remove_temp_dir.py \
  --target "$report_dir" \
  --allowed-parent "$report_parent" \
  --required-prefix "$language-$architecture"
mkdir -p "$report_dir"
mkdir -p "$build_dir"
{
  printf 'kernel=%s\n' "$(uname -s)"
  printf 'machine=%s\n' "$(uname -m)"
  printf 'language=%s\n' "$language"
  printf 'architecture_assertion=%s\n' "$architecture"
} > "$report_dir/platform.txt"

case "$language" in
  rust)
    rust_toolchain="$(python3 -c \
      'import pathlib, tomllib; print(tomllib.loads(pathlib.Path("versions.lock").read_text())["tools"]["rust"])')"
    rust_component="$(python3 -c \
      'import pathlib, tomllib; print(tomllib.loads(pathlib.Path("versions.lock").read_text())["ci"]["coverage"]["rust_component"])')"
    rustup component add "$rust_component" --toolchain "$rust_toolchain"
    rust_host="$(rustc -vV | sed -n 's/^host: //p')"
    rust_llvm_tools="$(rustc --print sysroot)/lib/rustlib/$rust_host/bin"
    [[ -x "$rust_llvm_tools/llvm-profdata" && -x "$rust_llvm_tools/llvm-cov" ]] || {
      printf 'Pinned Rust llvm-tools component is incomplete.\n' >&2
      exit 1
    }
    find "$build_dir" -maxdepth 1 -type f \
      \( -name '*.profraw' -o -name 'coverage.profdata' \) -delete
    export CARGO_INCREMENTAL=0
    export CARGO_TARGET_DIR="$build_dir/target"
    export RUSTFLAGS='-C instrument-coverage -C link-dead-code'
    export LLVM_PROFILE_FILE="$build_dir/rust-%p-%m.profraw"
    cargo test -p engram-golden-conformance --test golden_event_unit \
      --locked --no-run --message-format=json > "$build_dir/build.jsonl"
    rust_test_binary="$(python3 -c '
import json
import pathlib
import sys
artifacts = [json.loads(line) for line in pathlib.Path(sys.argv[1]).read_text().splitlines()]
executables = [
    item["executable"]
    for item in artifacts
    if item.get("reason") == "compiler-artifact"
    and item.get("target", {}).get("name") == "golden_event_unit"
    and item.get("executable")
]
if len(executables) != 1:
    raise SystemExit(f"expected one Rust unit executable, found {len(executables)}")
print(executables[0])
' "$build_dir/build.jsonl")"
    cargo test -p engram-golden-conformance --test golden_event_unit --locked \
      2>&1 | tee "$report_dir/test.log"
    profraw_files=("$build_dir"/rust-*.profraw)
    [[ -e "${profraw_files[0]}" ]] || {
      printf 'Rust tests emitted no raw instrumentation profiles.\n' >&2
      exit 1
    }
    "$rust_llvm_tools/llvm-profdata" merge -sparse "${profraw_files[@]}" \
      -o "$build_dir/coverage.profdata"
    rust_source="$repo_root/tests/conformance/rust/tests/golden_event_unit.rs"
    "$rust_llvm_tools/llvm-cov" report "$rust_test_binary" \
      --instr-profile="$build_dir/coverage.profdata" \
      --sources "$rust_source" > "$report_dir/coverage.txt"
    "$rust_llvm_tools/llvm-cov" export --format=lcov "$rust_test_binary" \
      --instr-profile="$build_dir/coverage.profdata" \
      --sources "$rust_source" > "$report_dir/coverage.lcov"
    ;;
  python)
    export COVERAGE_FILE="$build_dir/.coverage"
    export PYTHONPYCACHEPREFIX="$build_dir/python-bytecode"
    uv run --frozen --group conformance --group ci coverage run \
      --branch --source=tests/conformance/python \
      -m unittest discover -s tests/conformance/python -p 'test_*.py' \
      2>&1 | tee "$report_dir/test.log"
    uv run --frozen --group conformance --group ci coverage xml \
      -o "$report_dir/coverage.xml"
    uv run --frozen --group conformance --group ci coverage report \
      > "$report_dir/coverage.txt"
    ;;
  typescript)
    pnpm install --frozen-lockfile --ignore-scripts
    pnpm --filter @engram/golden-conformance run check 2>&1 \
      | tee "$report_dir/typecheck.log"
    pnpm --filter @engram/golden-conformance run test:coverage 2>&1 \
      | tee "$report_dir/test.log" "$report_dir/coverage.txt"
    ;;
  cpp)
    ENGRAM_CPP_BUILD_DIR="$build_dir/cmake" \
      ENGRAM_CPP_COVERAGE=1 \
      ENGRAM_CPP_COVERAGE_REPORT_DIR="$report_dir" \
      ./scripts/conformance.sh cpp-unit 2>&1 | tee "$report_dir/test.log"
    ;;
esac

python3 scripts/ci_report_manifest.py write \
  --report-dir "$report_dir" \
  --language "$language" \
  --architecture "$architecture"
python3 scripts/ci_report_manifest.py verify \
  --report-dir "$report_dir" \
  --language "$language" \
  --architecture "$architecture"

printf '%s unit-test gate passed on %s.\n' "$language" "$architecture"
