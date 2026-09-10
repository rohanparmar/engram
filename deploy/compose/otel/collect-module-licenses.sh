#!/bin/sh
set -eu

if [ "$#" -ne 7 ] || [ -z "$1" ]; then
  echo "usage: collect-module-licenses.sh OUTPUT_DIRECTORY EXPECTED_MODULE_COUNT EXPECTED_MODULE_SHA256 EXPECTED_FILE_COUNT EXPECTED_BUNDLE_SHA256 EXPECTED_COLLISION_COUNT EXPECTED_COLLISION_SHA256" >&2
  exit 64
fi

destination=$1
expected_module_count=$2
expected_module_sha256=$3
expected_file_count=$4
expected_bundle_sha256=$5
expected_collision_count=$6
expected_collision_sha256=$7
for expected_count in \
  "$expected_module_count" "$expected_file_count" "$expected_collision_count"; do
  case "$expected_count" in
    '' | *[!0-9]*)
      echo "expected closure counts are malformed" >&2
      exit 64
      ;;
  esac
done
for expected_hash in \
  "$expected_module_sha256" "$expected_bundle_sha256" "$expected_collision_sha256"; do
  case "$expected_hash" in
    '' | *[!0-9a-f]*)
      echo "expected closure hashes are malformed" >&2
      exit 64
      ;;
  esac
  [ "${#expected_hash}" -eq 64 ] || {
    echo "expected closure hashes must be lowercase SHA-256 values" >&2
    exit 64
  }
done
module_cache=$(go env GOMODCACHE)

case "$module_cache" in
  /*) ;;
  *)
    echo "Go module cache must be an absolute path" >&2
    exit 1
    ;;
esac

mkdir -p "$destination"
module_count=0
collision_records=
module_records=$(go list -m -f '{{if and (not .Main) .Dir}}{{.Path}}|{{.Version}}|{{.Dir}}{{end}}' all)
module_identity_sha256=$(
  printf '%s\n' "$module_records" |
    awk -F '|' 'NF == 3 && $1 != "" && $2 != "" { print $1 "@" $2 }' |
    LC_ALL=C sort |
    sha256sum |
    awk '{ print $1 }'
)
[ "$module_identity_sha256" = "$expected_module_sha256" ] || {
  echo "dependency module identities differ from the reviewed closure" >&2
  exit 1
}

while IFS='|' read -r module_path module_version module_directory; do
  [ -n "$module_path" ] || continue
  [ -n "$module_version" ] || {
    echo "module $module_path has no version" >&2
    exit 1
  }
  case "$module_directory/" in
    "$module_cache"/*) ;;
    *)
      echo "module $module_path escapes the Go module cache" >&2
      exit 1
      ;;
  esac
  [ -d "$module_directory" ] && [ ! -L "$module_directory" ] || {
    echo "module $module_path has no regular cache directory" >&2
    exit 1
  }

  target="$destination/$module_path@$module_version"
  mkdir -p "$target"

  if [ -n "$(find "$module_directory" -type l \( \
      -iname 'license*' -o -iname 'licence*' -o -iname 'licensing*' -o -iname 'copying*' -o \
      -iname 'notice*' -o -iname 'copyright*' -o -iname 'patents*' \) -print -quit)" ]; then
    echo "module $module_path contains symbolic-link legal evidence" >&2
    exit 1
  fi

  MODULE_ROOT=$module_directory MODULE_TARGET=$target \
    MODULE_ID="$module_path@$module_version" \
    export MODULE_ROOT MODULE_TARGET MODULE_ID
  find "$module_directory" -type f \( \
      -iname 'license*' -o -iname 'licence*' -o -iname 'licensing*' -o -iname 'copying*' -o \
      -iname 'notice*' -o -iname 'copyright*' -o -iname 'patents*' \) \
    ! -iname '*.go' ! -iname '*.html' ! -iname '*.js' ! -iname '*.json' \
    ! -iname '*.py' ! -iname '*.sh' ! -iname '*.tmpl' ! -iname '*.ts' \
    ! -iname '*.tsx' ! -iname '*.jsx' ! -iname '*.yaml' ! -iname '*.yml' \
    -exec sh -eu -c '
      for source do
        relative=${source#"$MODULE_ROOT"/}
        [ "$relative" != "$source" ] || exit 1
        case "$MODULE_ID:$relative" in
          github.com/opencontainers/go-digest@v1.0.0:LICENSE.docs | \
          gonum.org/v1/gonum@v0.17.0:graph/formats/cytoscapejs/testdata/LICENSE | \
          gonum.org/v1/gonum@v0.17.0:graph/formats/rdf/testdata/LICENSE.md | \
          gonum.org/v1/gonum@v0.17.0:graph/formats/sigmajs/testdata/LICENSE.txt)
            continue
            ;;
        esac
        output=$MODULE_TARGET/$relative
        mkdir -p "${output%/*}"
        cp "$source" "$output"
        chmod 0444 "$output"
      done
    ' sh {} +

  module_collisions=$(
    MODULE_ROOT=$module_directory MODULE_ID="$module_path@$module_version" \
      find "$module_directory" -type f \( \
        -iname 'license*' -o -iname 'licence*' -o -iname 'licensing*' -o \
        -iname 'copying*' -o -iname 'notice*' -o -iname 'copyright*' -o \
        -iname 'patents*' \) \( \
        -iname '*.go' -o -iname '*.html' -o -iname '*.js' -o -iname '*.json' \
        -o -iname '*.jsx' -o -iname '*.py' -o -iname '*.sh' -o -iname '*.tmpl' \
        -o -iname '*.ts' -o -iname '*.tsx' -o -iname '*.yaml' -o -iname '*.yml' \) \
      -exec sh -eu -c '
        for source do
          relative=${source#"$MODULE_ROOT"/}
          [ "$relative" != "$source" ] || exit 1
          digest=$(sha256sum "$source" | awk "{ print \$1 }")
          printf "%s  %s/%s\\n" "$digest" "$MODULE_ID" "$relative"
        done
      ' sh {} +
  )
  if [ -n "$module_collisions" ]; then
    collision_records="${collision_records}${module_collisions}
"
  fi

  if [ -z "$(find "$target" -type f -print -quit)" ]; then
    echo "module $module_path has no distributable legal evidence" >&2
    exit 1
  fi
  module_count=$((module_count + 1))
done <<EOF
$module_records
EOF

[ "$module_count" -eq "$expected_module_count" ] || {
  echo "dependency module count differs from the reviewed closure" >&2
  exit 1
}

legal_file_count=$(find "$destination" -type f | wc -l | tr -d ' ')
[ "$legal_file_count" -eq "$expected_file_count" ] || {
  echo "runtime legal-file count differs from the reviewed closure" >&2
  exit 1
}
legal_bundle_sha256=$(
  find "$destination" -type f -exec sha256sum {} \; |
    sed "s#  $destination/#  #" |
    LC_ALL=C sort |
    sha256sum |
    awk '{ print $1 }'
)
[ "$legal_bundle_sha256" = "$expected_bundle_sha256" ] || {
  echo "runtime legal bundle differs from the reviewed closure" >&2
  exit 1
}

collision_records=$(printf '%s' "$collision_records" | LC_ALL=C sort)
if [ -n "$collision_records" ]; then
  collision_count=$(printf '%s\n' "$collision_records" | wc -l | tr -d ' ')
  collision_sha256=$(printf '%s\n' "$collision_records" | sha256sum | awk '{ print $1 }')
else
  collision_count=0
  collision_sha256=$(sha256sum </dev/null | awk '{ print $1 }')
fi
[ "$collision_count" -eq "$expected_collision_count" ] || {
  echo "excluded source-name collision count differs from the reviewed closure" >&2
  exit 1
}
[ "$collision_sha256" = "$expected_collision_sha256" ] || {
  echo "excluded source-name collision set differs from the reviewed closure" >&2
  exit 1
}
