#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

failure=0

fail() {
  printf 'license policy failure: %s\n' "$1" >&2
  failure=1
}

for path in LICENSE NOTICE DCO.md; do
  if [ ! -s "$path" ]; then
    fail "missing or empty $path"
  fi
done

for section in 1 2 3 4 5 6 7 8 9; do
  if ! grep -Eq "^[[:space:]]+${section}\. " LICENSE; then
    fail "LICENSE is missing Apache-2.0 section $section"
  fi
done

grep -Fq 'Apache License' LICENSE || fail 'LICENSE is not identified as Apache License'
grep -Fq 'Version 2.0, January 2004' LICENSE || fail 'LICENSE is not Apache-2.0'
grep -Fq 'END OF TERMS AND CONDITIONS' LICENSE || fail 'LICENSE text is incomplete'
grep -Fq 'Apache License, Version 2.0' NOTICE || fail 'NOTICE does not identify Apache-2.0'
grep -Fq 'No third-party model weights are distributed' NOTICE \
  || fail 'NOTICE does not declare the bundled-weight policy'
grep -Fq 'license = "Apache-2.0"' Cargo.toml || fail 'Cargo workspace license is not Apache-2.0'
grep -Fq 'license = "Apache-2.0"' pyproject.toml || fail 'Python workspace license is not Apache-2.0'
grep -Fq '"license": "Apache-2.0"' package.json || fail 'JavaScript workspace license is not Apache-2.0'

while IFS= read -r path; do
  lower_path="$(printf '%s' "$path" | tr '[:upper:]' '[:lower:]')"
  case "$lower_path" in
    *.safetensors|*.gguf|*.ckpt|*.pt|*.pth|*pytorch_model*.bin|*.onnx|*.tflite|*.h5|*.hdf5)
      fail "bundled model-weight artifact is prohibited: $path"
      ;;
  esac
done < <(git ls-files --cached --others --exclude-standard)

if [ "$failure" -ne 0 ]; then
  printf 'License scanner smoke test failed.\n' >&2
  exit 1
fi

printf 'License scanner smoke test passed.\n'
