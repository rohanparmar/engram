#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

requested_base="${DCO_BASE_REF:-origin/main}"
if git rev-parse --verify --quiet "${requested_base}^{commit}" >/dev/null; then
  base_ref="$requested_base"
elif git rev-parse --verify --quiet 'main^{commit}' >/dev/null; then
  base_ref=main
elif git rev-parse --verify --quiet 'HEAD^{commit}' >/dev/null; then
  base_ref=HEAD
else
  printf 'DCO sign-off test requires a Git commit.\n' >&2
  exit 1
fi

base_commit="$(git merge-base HEAD "$base_ref")"
failure=0
checked=0

while IFS= read -r commit; do
  [ -n "$commit" ] || continue
  checked=$((checked + 1))
  author="$(git show -s --format='%an <%ae>' "$commit")"
  committer="$(git show -s --format='%cn <%ce>' "$commit")"
  message="$(git show -s --format='%B' "$commit")"

  if printf '%s\n' "$message" | grep -Fxiq "Signed-off-by: $author"; then
    continue
  fi
  if printf '%s\n' "$message" | grep -Fxiq "Signed-off-by: $committer"; then
    continue
  fi

  printf 'DCO sign-off missing or does not match author/committer: %s\n' "$commit" >&2
  failure=1
done < <(git rev-list --reverse --no-merges "${base_commit}..HEAD")

if [ "$failure" -ne 0 ]; then
  printf 'DCO sign-off test failed. Add your own sign-off with git commit -s.\n' >&2
  exit 1
fi

printf 'DCO sign-off test passed for %s contribution commit(s) against %s.\n' \
  "$checked" "$base_ref"
