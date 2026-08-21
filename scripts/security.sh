#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
cd "$repo_root"

mode="${1:-policy}"
if [ "$#" -gt 0 ]; then
  shift
fi

tool_cache="${ENGRAM_SECURITY_TOOL_CACHE_DIR:-$repo_root/.cache/engram-tools/security}"
report_dir="${ENGRAM_SECURITY_REPORT_DIR:-$repo_root/.cache/ci/security}"
container_report_dir=""
container_inventory_ready=0
mkdir -p "$tool_cache" "$report_dir"

usage() {
  cat >&2 <<'EOF'
Usage: scripts/security.sh MODE

Modes:
  policy              Secret, resolved-license, and Rust source/license policy
  dependencies        Networked OSV audit of committed dependency locks
  dependency-fixture  Prove a known-vulnerable disposable lock is rejected
  grafana-provenance  Validate Grafana source evidence and release admission
  container           Build/pull, scan, and SBOM every unique Compose image
  all                 Run policy, dependencies, fixture, and container gates
  tool-version TOOL   Verify and print the locked cargo-deny or Trivy version
EOF
}

read_lock() {
  python3 - "$repo_root/versions.lock" "$1" <<'PY'
import pathlib
import sys
import tomllib

with pathlib.Path(sys.argv[1]).open("rb") as handle:
    value = tomllib.load(handle)
for component in sys.argv[2].split("."):
    value = value[component]
if isinstance(value, bool):
    print("true" if value else "false")
else:
    print(value)
PY
}

platform_key() {
  case "$(uname -s)-$(uname -m)" in
    Darwin-x86_64)
      printf 'darwin_amd64\n'
      ;;
    Darwin-arm64)
      printf 'darwin_arm64\n'
      ;;
    Linux-x86_64)
      printf 'linux_amd64\n'
      ;;
    Linux-aarch64 | Linux-arm64)
      printf 'linux_arm64\n'
      ;;
    *)
      printf 'Unsupported security-tool platform: %s/%s.\n' \
        "$(uname -s)" "$(uname -m)" >&2
      return 1
      ;;
  esac
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

file_bytes() {
  if stat -f '%z' "$1" >/dev/null 2>&1; then
    stat -f '%z' "$1"
  else
    stat -c '%s' "$1"
  fi
}

tool_lock_prefix() {
  case "$1" in
    cargo-deny)
      printf 'security.cargo_deny\n'
      ;;
    trivy)
      printf 'security.trivy\n'
      ;;
    *)
      printf 'Unknown security tool: %s.\n' "$1" >&2
      return 1
      ;;
  esac
}

tool_release_url() {
  case "$1" in
    cargo-deny)
      printf 'https://github.com/EmbarkStudios/cargo-deny/releases/download/%s/%s\n' \
        "$2" "$3"
      ;;
    trivy)
      printf 'https://github.com/aquasecurity/trivy/releases/download/v%s/%s\n' \
        "$2" "$3"
      ;;
  esac
}

verify_archive() {
  local archive="$1"
  local expected_bytes="$2"
  local expected_sha="$3"
  local actual_bytes
  local actual_sha

  actual_bytes="$(file_bytes "$archive")"
  if [ "$actual_bytes" != "$expected_bytes" ]; then
    printf 'Security-tool archive size mismatch for %s: expected %s, got %s.\n' \
      "$archive" "$expected_bytes" "$actual_bytes" >&2
    return 1
  fi
  actual_sha="$(sha256_file "$archive")"
  if [ "$actual_sha" != "$expected_sha" ]; then
    printf 'Security-tool archive checksum mismatch for %s: expected %s, got %s.\n' \
      "$archive" "$expected_sha" "$actual_sha" >&2
    return 1
  fi
}

prepare_archive() {
  local tool="$1"
  local prefix="$2"
  local platform="$3"
  local version="$4"
  local asset="$5"
  local archive="$6"
  local expected_bytes="$7"
  local expected_sha="$8"
  local download_url
  local temporary

  if [ ! -f "$archive" ]; then
    if [ "${ENGRAM_SECURITY_NO_DOWNLOAD:-0}" = "1" ]; then
      printf 'Locked %s archive is not cached; run the gate online once.\n' "$tool" >&2
      return 1
    fi
    mkdir -p "$(dirname "$archive")"
    temporary="$(mktemp "$archive.download.XXXXXX")"
    download_url="$(tool_release_url "$tool" "$version" "$asset")"
    if ! curl --fail --location --proto '=https' --tlsv1.2 \
      --connect-timeout 20 --max-time 300 --retry 2 --retry-all-errors \
      --output "$temporary" "$download_url"; then
      rm -f "$temporary"
      return 1
    fi
    if ! verify_archive "$temporary" "$expected_bytes" "$expected_sha"; then
      rm -f "$temporary"
      return 1
    fi
    mv "$temporary" "$archive"
  fi

  verify_archive "$archive" "$expected_bytes" "$expected_sha"
  printf 'Verified %s %s archive for %s from %s.\n' \
    "$tool" "$version" "$platform" "$(read_lock "$prefix.source")" >&2
}

run_tool() {
  local tool="$1"
  shift
  local prefix
  local platform
  local version
  local asset
  local member
  local expected_bytes
  local expected_sha
  local archive_dir
  local archive
  local executable
  local command_status

  prefix="$(tool_lock_prefix "$tool")"
  platform="$(platform_key)"
  version="$(read_lock "$prefix.version")"
  asset="$(read_lock "$prefix.assets.$platform.name")"
  member="$(read_lock "$prefix.assets.$platform.member")"
  expected_bytes="$(read_lock "$prefix.assets.$platform.bytes")"
  expected_sha="$(read_lock "$prefix.assets.$platform.sha256")"

  case "$asset" in
    */* | *..*)
      printf 'Unsafe security-tool asset name in versions.lock: %s.\n' "$asset" >&2
      return 1
      ;;
  esac
  case "$member" in
    /* | .. | ../* | */../* | */..)
      printf 'Unsafe security-tool archive member in versions.lock: %s.\n' "$member" >&2
      return 1
      ;;
  esac

  archive_dir="$tool_cache/$tool/v$version"
  archive="$archive_dir/$asset"
  prepare_archive \
    "$tool" "$prefix" "$platform" "$version" "$asset" "$archive" \
    "$expected_bytes" "$expected_sha"

  executable="$(mktemp "$archive_dir/$tool.run.XXXXXX")"
  if ! tar -xOzf "$archive" "$member" > "$executable"; then
    rm -f "$executable"
    printf 'Could not extract locked %s member %s.\n' "$tool" "$member" >&2
    return 1
  fi
  chmod 0700 "$executable"
  if "$executable" "$@"; then
    command_status=0
  else
    command_status=$?
  fi
  rm -f "$executable"
  return "$command_status"
}

run_cargo_policy() {
  local expected
  local actual
  expected="$(read_lock security.cargo_deny.version)"
  actual="$(run_tool cargo-deny --version)"
  case "$actual" in
    *" $expected") ;;
    *)
      printf 'Locked cargo-deny version mismatch: expected %s, got %s.\n' \
        "$expected" "$actual" >&2
      return 1
      ;;
  esac
  run_tool cargo-deny --locked check licenses bans sources
  run_tool cargo-deny --locked --manifest-path services/hub/fuzz/Cargo.toml \
    check licenses bans sources
}

run_policy() {
  ./scripts/ci_security.sh policy
  run_cargo_policy
  PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=scripts python3 tests/grafana_provenance_selftest.py
  python3 scripts/verify_grafana_provenance.py
}

run_dependencies() {
  ./scripts/ci_security.sh dependencies
}

run_dependency_fixture() {
  local fixture_root
  local fixture_parent
  local fixture_report
  local scanner_status

  fixture_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)"
  fixture_root="$(mktemp -d "$fixture_parent/engram-vulnerable-dependency.XXXXXX")"
  cp tests/fixtures/security/vulnerable-requirements.txt.fixture \
    "$fixture_root/requirements.txt"
  fixture_report="$fixture_root/osv.json"

  if ./scripts/osv-scanner.sh scan source \
    --lockfile "$fixture_root/requirements.txt" \
    --format json \
    --output-file "$fixture_report"; then
    scanner_status=0
  else
    scanner_status=$?
  fi
  if [ "$scanner_status" -eq 0 ]; then
    printf 'OSV accepted the intentionally vulnerable dependency fixture.\n' >&2
    python3 scripts/remove_temp_dir.py \
      --target "$fixture_root" \
      --allowed-parent "$fixture_parent" \
      --required-prefix engram-vulnerable-dependency.
    return 1
  fi
  if ! python3 scripts/verify_vulnerability_fixture.py \
    --report "$fixture_report" \
    --package urllib3 \
    --version 1.24.1; then
    python3 scripts/remove_temp_dir.py \
      --target "$fixture_root" \
      --allowed-parent "$fixture_parent" \
      --required-prefix engram-vulnerable-dependency.
    return 1
  fi
  python3 scripts/remove_temp_dir.py \
    --target "$fixture_root" \
    --allowed-parent "$fixture_parent" \
    --required-prefix engram-vulnerable-dependency.
  printf 'Dependency-vulnerability negative fixture passed.\n'
}

run_grafana_provenance() {
  python3 scripts/verify_grafana_provenance.py --require-release-ready
}

container_platform() {
  case "$(uname -m)" in
    x86_64 | amd64)
      printf 'linux/amd64\n'
      ;;
    arm64 | aarch64)
      printf 'linux/arm64\n'
      ;;
    *)
      printf 'Unsupported container scan architecture: %s.\n' "$(uname -m)" >&2
      return 1
      ;;
  esac
}

build_security_image() {
  local image="$1"
  local dockerfile="$2"
  local context="$3"
  local platform="$4"
  local image_id_file="$5"

  docker build --load --pull --platform "$platform" \
    --file "$dockerfile" \
    --iidfile "$image_id_file" \
    --tag "$image" \
    "$context"
}

reject_security_environment_overrides() {
  if env | awk -F= '
    /^(TRIVY_|BUILDX_|BUILDKIT_)/ || $1 == "DOCKER_BUILDKIT" { found = 1 }
    END { exit(found ? 0 : 1) }
  '; then
    printf 'Container security acceptance rejects TRIVY, Buildx, and BuildKit environment overrides.\n' >&2
    return 1
  fi
}

reject_compose_environment_overrides() {
  if env | awk -F= '
    /^COMPOSE_/ || /^ENGRAM_[A-Z0-9_]*IMAGE[A-Z0-9_]*=/ ||
      $1 == "ENGRAM_DEV_PROJECT" { found = 1 }
    END { exit(found ? 0 : 1) }
  '; then
    printf 'Container security acceptance rejects ambient Compose image, env-file, project, profile, and source overrides.\n' >&2
    return 1
  fi
}

scan_security_image() {
  local slug="$1"
  local image_reference="$2"
  local image_id="$3"
  local image_source="$4"
  local dockerfile="$5"
  local profile="$6"
  local trivy_cache="$7"
  local database_mode="$8"
  local image_inspect="$9"
  local -a verifier_args
  local scan_status=0

  set --
  if [ "$profile" = "database" ] || [ "$profile" = "migrator" ]; then
    set -- "$@" --skip-files usr/local/bin/gosu
  fi
  if [ "$database_mode" = "reuse" ]; then
    set -- "$@" --skip-db-update
  fi

  if [ "$dockerfile" != "-" ]; then
    if ! python3 scripts/verify_container_runtime.py --image "$image_id" --profile "$profile"; then
      scan_status=1
    fi
  fi
  if ! run_tool trivy image \
    --config /dev/null \
    --cache-dir "$trivy_cache" \
    --image-src docker \
    --scanners vuln \
    --list-all-pkgs \
    --severity HIGH,CRITICAL \
    --exit-code 0 \
    --ignorefile .trivyignore \
    "$@" \
    --skip-version-check \
    --format json \
    --output "$container_report_dir/$slug-vulnerability-inventory.json" \
    "$image_id"; then
    scan_status=1
  else
    container_inventory_ready=1
  fi
  set --
  if [ "$profile" = "database" ] || [ "$profile" = "migrator" ]; then
    set -- "$@" --skip-files usr/local/bin/gosu
  fi
  if ! run_tool trivy image \
    --config /dev/null \
    --cache-dir "$trivy_cache" \
    --image-src docker \
    --scanners vuln \
    --list-all-pkgs \
    --severity HIGH,CRITICAL \
    --ignore-unfixed \
    --exit-code 0 \
    --ignorefile .trivyignore \
    "$@" \
    --skip-db-update \
    --skip-version-check \
    --format json \
    --output "$container_report_dir/$slug-actionable-vulnerabilities.json" \
    "$image_id"; then
    scan_status=1
  fi
  if [ "$slug" = "grafana" ]; then
    if ! run_tool trivy image \
      --config /dev/null \
      --cache-dir "$trivy_cache" \
      --image-src docker \
      --scanners vuln \
      --list-all-pkgs \
      --severity HIGH,CRITICAL \
      --ignore-unfixed \
      --vex config/grafana-tempo.openvex.json \
      --show-suppressed \
      --exit-code 0 \
      --ignorefile .trivyignore \
      --skip-db-update \
      --skip-version-check \
      --format json \
      --output "$container_report_dir/$slug-vex-adjudicated-vulnerabilities.json" \
      "$image_id"; then
      scan_status=1
    fi
  fi
  set --
  if ! run_tool trivy image \
    --config /dev/null \
    --cache-dir "$trivy_cache" \
    --image-src docker \
    --scanners secret \
    --severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL \
    --secret-config config/trivy-secret.yaml \
    --exit-code 0 \
    --skip-db-update \
    --skip-version-check \
    --format json \
    --output "$container_report_dir/$slug-secret-findings.json" \
    "$image_id"; then
    scan_status=1
  fi
  if [ "$dockerfile" != "-" ]; then
    if ! run_tool trivy config \
      --config /dev/null \
      --cache-dir "$trivy_cache" \
      --severity HIGH,CRITICAL \
      --exit-code 0 \
      --skip-version-check \
      --format json \
      --output "$container_report_dir/$slug-misconfigurations.json" \
      "$dockerfile"; then
      scan_status=1
    fi
  fi
  if ! run_tool trivy image \
    --config /dev/null \
    --cache-dir "$trivy_cache" \
    --image-src docker \
    --skip-db-update \
    --skip-version-check \
    --format cyclonedx \
    --output "$container_report_dir/$slug-image.cdx.json" \
    "$image_id"; then
    scan_status=1
  fi
  verifier_args=(
    --inventory "$container_report_dir/$slug-vulnerability-inventory.json"
    --actionable-vulnerabilities "$container_report_dir/$slug-actionable-vulnerabilities.json"
    --secrets "$container_report_dir/$slug-secret-findings.json"
    --sbom "$container_report_dir/$slug-image.cdx.json"
    --image-inspect "$image_inspect"
    --image-source "$image_source"
    --image-id "$slug"
    --expected-image-reference "$image_reference"
    --policy config/container-vulnerability-policy.json
  )
  if [ "$dockerfile" != "-" ]; then
    verifier_args+=(
      --misconfigurations "$container_report_dir/$slug-misconfigurations.json"
      --expected-dockerfile "$dockerfile"
    )
  fi
  if [ "$slug" = "grafana" ]; then
    verifier_args+=(
      --vex-document config/grafana-tempo.openvex.json
      --vex-adjudicated-vulnerabilities "$container_report_dir/$slug-vex-adjudicated-vulnerabilities.json"
    )
  fi
  if [ "$scan_status" -eq 0 ]; then
    if ! python3 scripts/verify_container_scan_reports.py "${verifier_args[@]}"; then
      scan_status=1
    fi
  else
    printf '%s could not produce every required container security receipt.\n' \
      "$slug" >&2
  fi
  if [ "$scan_status" -ne 0 ]; then
    return "$scan_status"
  fi
  if [ "$dockerfile" != "-" ]; then
    printf '%s repository image runtime, inventory, actionable vulnerability, all-severity secret, configuration, and SBOM gate passed.\n' \
      "$slug"
  else
    printf '%s external image inventory, actionable vulnerability, all-severity secret, and SBOM gate passed.\n' \
      "$slug"
  fi
}

pull_external_security_image() {
  local reference="$1"
  local platform="$2"

  docker pull --platform "$platform" "$reference"
}

validate_local_docker_daemon() {
  local context
  local endpoint

  if [[ -n "${DOCKER_HOST:-}" && "${DOCKER_HOST:-}" != unix:///* ]]; then
    printf 'Container security gate requires an absolute local Unix-socket DOCKER_HOST.\n' >&2
    return 1
  fi
  context="$(docker context show 2>/dev/null)" || {
    printf 'Container security gate cannot resolve the active Docker context.\n' >&2
    return 1
  }
  if [[ -z "$context" || "$context" == *$'\n'* ]]; then
    printf 'Container security gate found a malformed Docker context name.\n' >&2
    return 1
  fi
  endpoint="$(
    docker context inspect "$context" \
      --format '{{.Endpoints.docker.Host}}' 2>/dev/null
  )" || {
    printf 'Container security gate cannot inspect the active Docker context.\n' >&2
    return 1
  }
  if [[ "$endpoint" != unix:///* ]]; then
    printf 'Container security gate refuses non-local Docker endpoint %s.\n' \
      "$endpoint" >&2
    return 1
  fi
  docker info >/dev/null 2>&1 || {
    printf 'Container security gate cannot reach the local Docker daemon.\n' >&2
    return 1
  }
}

run_container() {
  local expected
  local actual
  local platform
  local trivy_cache
  local inventory
  local slug
  local image_source
  local compose_reference
  local dockerfile
  local build_context
  local runtime_profile
  local image
  local image_id
  local image_id_file
  local image_inspect
  local inspect_target
  local inspected_image_id
  local database_mode
  local -a failed_slugs=()

  command -v docker >/dev/null 2>&1 || {
    printf 'Docker is required for the container security gate.\n' >&2
    return 1
  }
  if [[ -n "${ENGRAM_SECURITY_IMAGE:-}${ENGRAM_SECURITY_DATABASE_IMAGE:-}" \
      || -n "${ENGRAM_SECURITY_MIGRATOR_IMAGE:-}${ENGRAM_SECURITY_OTEL_IMAGE:-}" ]]; then
    printf 'Container security acceptance rejects prebuilt image overrides.\n' >&2
    return 1
  fi
  reject_compose_environment_overrides
  reject_security_environment_overrides
  validate_local_docker_daemon
  python3 tests/temporal_archive_guard.py

  expected="$(read_lock security.trivy.version)"
  actual="$(run_tool trivy --version)"
  case "$actual" in
    *"Version: $expected"*) ;;
    *)
      printf 'Locked Trivy version mismatch: expected %s, got %s.\n' \
        "$expected" "$actual" >&2
      return 1
      ;;
  esac

  platform="$(container_platform)"
  inventory="$(python3 scripts/verify_container_image_inventory.py --emit-tsv)"
  trivy_cache="${ENGRAM_TRIVY_CACHE_DIR:-$repo_root/.cache/trivy}"
  mkdir -p "$trivy_cache"
  container_report_dir="$(mktemp -d "$report_dir/container-run.XXXXXX")"
  database_mode=refresh
  while IFS=$'\t' read -r \
    slug image_source compose_reference dockerfile build_context runtime_profile; do
    [ -n "$slug" ] || continue
    case "$image_source" in
      repository-build)
        image="engram-security-$slug:local"
        image_id_file="$container_report_dir/$slug-image-id.txt"
        if ! build_security_image \
          "$image" "$dockerfile" "$build_context" "$platform" "$image_id_file"; then
          failed_slugs+=("$slug")
          continue
        fi
        image_id="$(<"$image_id_file")"
        if [[ ! "$image_id" =~ ^sha256:[0-9a-f]{64}$ ]]; then
          printf '%s build did not emit one immutable image ID.\n' "$slug" >&2
          failed_slugs+=("$slug")
          continue
        fi
        inspect_target="$image_id"
        ;;
      external)
        image="$compose_reference"
        if ! pull_external_security_image "$image" "$platform"; then
          failed_slugs+=("$slug")
          continue
        fi
        image_id=""
        inspect_target="$image"
        ;;
      *)
        printf 'Unsupported image source for %s: %s.\n' "$slug" "$image_source" >&2
        failed_slugs+=("$slug")
        continue
        ;;
    esac
    image_inspect="$container_report_dir/$slug-image-inspect.json"
    if ! docker image inspect \
      --format '[{"Id":{{json .Id}},"RepoTags":{{json .RepoTags}},"RepoDigests":{{json .RepoDigests}},"RootFS":{{json .RootFS}}}]' \
      "$inspect_target" > "$image_inspect"; then
      failed_slugs+=("$slug")
      continue
    fi
    if ! inspected_image_id="$(
        python3 scripts/verify_container_image_inventory.py --emit-inspect-image-id \
        < "$image_inspect"
      )"; then
      failed_slugs+=("$slug")
      continue
    fi
    if [ -n "$image_id" ] && [ "$inspected_image_id" != "$image_id" ]; then
      printf '%s build and inspect image IDs disagree.\n' "$slug" >&2
      failed_slugs+=("$slug")
      continue
    fi
    image_id="$inspected_image_id"
    if [ "$image_source" = "external" ]; then
      if ! python3 scripts/verify_container_image_inventory.py --verify-inspect "$image" \
        < "$image_inspect" >/dev/null; then
        failed_slugs+=("$slug")
        continue
      fi
    fi
    container_inventory_ready=0
    if ! scan_security_image \
      "$slug" "$image" "$image_id" "$image_source" "$dockerfile" "$runtime_profile" \
      "$trivy_cache" "$database_mode" "$image_inspect"; then
      failed_slugs+=("$slug")
    fi
    if [ "$container_inventory_ready" -eq 1 ] \
      && [ -s "$container_report_dir/$slug-vulnerability-inventory.json" ]; then
      database_mode=reuse
    fi
  done <<< "$inventory"
  if [ "${#failed_slugs[@]}" -ne 0 ]; then
    printf 'Container security gates failed after complete inventory traversal: %s. Reports: %s\n' \
      "${failed_slugs[*]}" "$container_report_dir" >&2
    return 1
  fi
  printf 'All explicit Compose image security gates passed. Reports: %s\n' \
    "$container_report_dir"
}

case "$mode" in
  policy)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_policy
    ;;
  dependencies)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_dependencies
    ;;
  dependency-fixture)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_dependency_fixture
    ;;
  grafana-provenance)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_grafana_provenance
    ;;
  container)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_container
    ;;
  all)
    [ "$#" -eq 0 ] || { usage; exit 2; }
    run_policy
    run_dependencies
    run_dependency_fixture
    run_container
    ;;
  tool-version)
    [ "$#" -eq 1 ] || { usage; exit 2; }
    run_tool "$1" --version
    ;;
  *)
    usage
    exit 2
    ;;
esac
