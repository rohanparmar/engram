#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

if find crates tests/conformance/rust -type f -name '*.rs' -print -quit | grep -q .; then
  cargo fmt --all
fi

if find python services/hello-telemetry -type f -name '*.py' -print -quit | grep -q .; then
  uv run --frozen --group ci ruff format \
    python services/hello-telemetry tests/collector_hostile_fixture.py \
    tests/telemetry_contracts.py
fi

if find ui sdk -type f \( -name '*.ts' -o -name '*.tsx' \) -print -quit | grep -q .; then
  pnpm exec prettier --write ui sdk '!ui/swarm/dist/**'
fi

if find adapters -type f \( -name '*.cc' -o -name '*.cpp' -o -name '*.h' -o -name '*.hpp' \) -print -quit | grep -q .; then
  find adapters -type f \( -name '*.cc' -o -name '*.cpp' -o -name '*.h' -o -name '*.hpp' \) -print0 \
    | xargs -0 clang-format -i
fi

python3 scripts/ci_format.py --write

git diff HEAD --check
printf 'Formatting checks completed.\n'
