#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

failure=0

fail() {
  printf 'repository metadata failure: %s\n' "$1" >&2
  failure=1
}

require_file() {
  if [ ! -s "$1" ]; then
    fail "missing or empty $1"
  fi
}

require_text() {
  path="$1"
  expected="$2"
  if ! grep -Fq -- "$expected" "$path"; then
    fail "$path is missing required text: $expected"
  fi
}

policy_files=(
  LICENSE
  NOTICE
  CONTRIBUTING.md
  GOVERNANCE.md
  CODE_OF_CONDUCT.md
  DCO.md
  SECURITY.md
)

issue_templates=(
  .github/ISSUE_TEMPLATE/bug.yml
  .github/ISSUE_TEMPLATE/protocol-rfc.yml
  .github/ISSUE_TEMPLATE/validator-plugin.yml
  .github/ISSUE_TEMPLATE/robot-adapter.yml
  .github/ISSUE_TEMPLATE/model-plugin.yml
  .github/ISSUE_TEMPLATE/benchmark.yml
  .github/ISSUE_TEMPLATE/documentation.yml
)

for path in "${policy_files[@]}"; do
  require_file "$path"
  require_text README.md "($path)"
done

require_file .github/pull_request_template.md
require_file .github/ISSUE_TEMPLATE/config.yml
require_file docs/rfcs/README.md
require_file docs/rfcs/0000-template.md
require_file tests/dco_signoff.sh

for path in "${issue_templates[@]}"; do
  require_file "$path"
  require_text "$path" 'name:'
  require_text "$path" 'description:'
  require_text "$path" 'body:'
done

for heading in '## Tests' '## Compatibility impact' '## Safety and security impact' '## Provenance impact'; do
  require_text .github/pull_request_template.md "$heading"
done
require_text .github/pull_request_template.md 'Every commit is signed off'
require_text .github/pull_request_template.md 'no third-party model weights are bundled'

require_text CONTRIBUTING.md 'git commit -s'
require_text CONTRIBUTING.md 'Do not bundle third-party model weights'
require_text CONTRIBUTING.md 'Compatibility, safety, and provenance review'
require_text DCO.md "Developer's Certificate of Origin 1.1"
require_text DCO.md 'Signed-off-by:'

for heading in '## Maintainer lifecycle' '## RFC process' '## Vulnerability process' '## Release process'; do
  require_text GOVERNANCE.md "$heading"
done
require_text GOVERNANCE.md '[@rohanparmar]'
require_text SECURITY.md '/security/advisories/new'
require_text SECURITY.md 'Do not commit secrets, private evidence, production data, signing keys, or'
require_text .github/ISSUE_TEMPLATE/config.yml '/security/advisories/new'
require_text docs/rfcs/0000-template.md '## Compatibility'
require_text docs/rfcs/0000-template.md '## Security, privacy, and safety'

if [ "$failure" -ne 0 ]; then
  printf 'Repository metadata test failed.\n' >&2
  exit 1
fi

printf 'Repository metadata test passed.\n'
