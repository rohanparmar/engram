set shell := ["bash", "-euo", "pipefail", "-c"]

# List available Engram developer recipes.
default:
    @just --list

# Run the zero-Docker <60s interactive tabletop demo & Time-Travel Studio.
demo *args:
    PYTHONPATH="sdk/python/engram_ai:sdk/python:python${PYTHONPATH:+:$PYTHONPATH}" ./engram demo {{ args }}

# Manage the full multi-service Fleet Hub Compose stack (up, down, ps, logs, config).
dev action="up":
    if [ "{{ action }}" = "up" ]; then \
      docker compose -f deploy/compose/docker-compose.yml up --build -d; \
    elif [ "{{ action }}" = "down" ]; then \
      docker compose -f deploy/compose/docker-compose.yml down --remove-orphans; \
    else \
      docker compose -f deploy/compose/docker-compose.yml {{ action }}; \
    fi

# Build core Rust binaries (engram CLI, hub, projection-engine, inspector-api, edge daemon).
build:
    cargo build -p engram-cli -p engram-hub -p engram-projection-engine -p engram-inspector-api -p engram-edge

# Compile the PyO3 _engram_native extension, stage into engram_ai, and verify rust-pyo3 kernel_kind.
build-py:
    #!/usr/bin/env bash
    set -euo pipefail
    py="${ENGRAM_PYTHON:-}"
    if [ -z "$py" ] && command -v pyenv >/dev/null 2>&1 && pyenv prefix 3.11.10 >/dev/null 2>&1; then
      py="$(pyenv prefix 3.11.10)/bin/python3"
    elif [ -z "$py" ]; then
      py="$(command -v python3)"
    fi
    PYO3_PYTHON="$py" cargo build --release -p engram-py --features extension-module
    ext_suffix="$("$py" -c 'import sysconfig; print(sysconfig.get_config_var("EXT_SUFFIX") or ".so")')"
    if [ -f target/release/lib_engram_native.dylib ]; then
      src_lib="target/release/lib_engram_native.dylib"
    elif [ -f target/release/lib_engram_native.so ]; then
      src_lib="target/release/lib_engram_native.so"
    else
      echo "error: compiled _engram_native library not found under target/release" >&2
      exit 1
    fi
    rm -f sdk/python/engram_ai/engram_ai/_engram_native*.so sdk/python/engram_ai/_engram_native*.so
    cp "$src_lib" "sdk/python/engram_ai/engram_ai/_engram_native${ext_suffix}"
    PYTHONPATH="sdk/python/engram_ai:sdk/python" "$py" -c 'import engram_ai; c = engram_ai.local(backend="rust"); assert c.kernel_kind == "rust-pyo3", f"expected rust-pyo3, got {c.kernel_kind}"; c.close(); print(f"build-py verified: kernel_kind={c.kernel_kind}")'

# Run full workspace Rust tests and Python SDK/Guardrail tests (builds PyO3 extension first).
test: build-py test-rust test-py

# Run full Cargo workspace tests.
test-rust:
    cargo test --workspace

# Run the engram_ai Python SDK, L0-L3 guardrails, ROS 2, and LeRobot test suite.
test-py:
    #!/usr/bin/env bash
    set -euo pipefail
    py="${ENGRAM_PYTHON:-}"
    if [ -z "$py" ] && command -v pyenv >/dev/null 2>&1 && pyenv prefix 3.11.10 >/dev/null 2>&1; then
      py="$(pyenv prefix 3.11.10)/bin/python3"
    elif [ -z "$py" ]; then
      py="$(command -v python3)"
    fi
    PYTHONPATH="sdk/python/engram_ai:sdk/python:python${PYTHONPATH:+:$PYTHONPATH}" "$py" -m pytest tests/python

# Format Rust source across the workspace.
fmt:
    cargo fmt --all

# Lint Studio JS syntax, Python SDK compilation/ruff, and Rust workspace clippy.
lint:
    node --check ui/inspector/studio.js
    python3 -m compileall -q sdk/python/engram_ai adapters/ros2/engram_ros_bridge.py tests/python
    if command -v ruff >/dev/null 2>&1; then ruff check sdk/python/engram_ai adapters/ros2/engram_ros_bridge.py tests/python; fi
    cargo clippy --workspace --all-targets -- -D warnings

# Serve the Single-Page Time-Travel Belief & Evidence Studio on loopback.
inspector port="4173":
    python3 scripts/inspector_ui.py {{ port }}

# Run end-to-end Studio JS, Compose config, and Python SDK verification.
verify:
    node --check ui/inspector/studio.js
    docker compose -f deploy/compose/docker-compose.yml config --quiet
    just test-py

# Remove explicit build/test cache directories only (never touches user *.sqlite or *.engram files).
clean:
    rm -rf target crates/engram-py/build .cache/ci .pytest_cache .mypy_cache .ruff_cache .engram-demo

# --- CI & Toolchain Compatibility Targets (.github/workflows/*.yml) ---

doctor:
    ./scripts/doctor.sh

bootstrap:
    ./scripts/bootstrap.sh

version:
    ./engram version --json

ci-format-check:
    ./scripts/mise.sh exec -- python3 scripts/ci_format.py

ci-contracts:
    ./scripts/mise.sh exec -- ./scripts/ci_contracts.sh

proto-check:
    if [ ! -d gen/cpp ]; then ENGRAM_PROTO_ALLOW_DIRTY=1 ./scripts/mise.sh exec -- ./scripts/proto.sh generate; fi
    ENGRAM_PROTO_ALLOW_DIRTY=1 ./scripts/mise.sh exec -- ./scripts/proto.sh check

db-verify:
    ./scripts/mise.sh exec -- ./scripts/db.sh verify-source

db-test:
    ./scripts/mise.sh exec -- ./tests/database_migrations.sh

conformance-lint:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh lint

conformance:
    ./scripts/mise.sh exec -- ./scripts/conformance.sh check

docs:
    ./scripts/mise.sh exec -- ./scripts/docs.sh build

docs-check:
    ./scripts/mise.sh exec -- ./scripts/docs.sh check

docs-serve:
    ./scripts/mise.sh exec -- ./scripts/docs.sh serve
