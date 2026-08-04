#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if find crates -type f -name '*.rs' -print -quit | grep -q .; then
  cargo fmt --all
fi

if find python -type f -name '*.py' -print -quit | grep -q .; then
  uv run ruff format python
fi

if find ui sdk -type f \( -name '*.ts' -o -name '*.tsx' \) -print -quit | grep -q .; then
  pnpm exec prettier --write ui sdk
fi

if find adapters -type f \( -name '*.cc' -o -name '*.cpp' -o -name '*.h' -o -name '*.hpp' \) -print -quit | grep -q .; then
  find adapters -type f \( -name '*.cc' -o -name '*.cpp' -o -name '*.h' -o -name '*.hpp' \) -print0 \
    | xargs -0 clang-format -i
fi

# Generator-owned bytes may contain upstream formatting that must remain exact.
# The proto hash/idempotence gates own whitespace and drift below gen/.
git diff HEAD --check -- . ':(exclude)gen/**'
printf 'Formatting checks completed.\n'
