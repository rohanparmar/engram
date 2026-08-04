#!/usr/bin/env bash
set -euo pipefail

missing=0
present=0

check_tool() {
  tool_name="$1"
  purpose="$2"
  install_hint="$3"

  if tool_path="$(command -v "$tool_name" 2>/dev/null)"; then
    version="$({ "$tool_name" --version || true; } 2>&1 | head -n 1)"
    printf '[ok]      %-12s %-34s %s\n' "$tool_name" "$purpose" "${version:-$tool_path}"
    present=$((present + 1))
  else
    printf '[missing] %-12s %-34s %s\n' "$tool_name" "$purpose" "$install_hint"
    missing=$((missing + 1))
  fi
}

printf 'Engram local development doctor\n\n'
check_tool git "source control" "Install Git with your operating-system package manager."
check_tool just "root command runner" "macOS: brew install just"
check_tool cargo "Rust workspace" "macOS: brew install rustup && rustup-init"
check_tool rustc "Rust compiler" "macOS: brew install rustup && rustup-init"
check_tool python3 "Python workspace" "Install Python 3.12 or newer."
check_tool uv "Python package manager" "See https://docs.astral.sh/uv/getting-started/installation/"
check_tool node "Inspector and TypeScript SDK" "Install Node.js 20 or newer."
check_tool pnpm "JavaScript workspace" "Run corepack enable, then corepack prepare pnpm@11.20.0 --activate."
check_tool cmake "C++ workspace" "macOS: brew install cmake"
check_tool colcon "ROS workspace discovery" "Install colcon-common-extensions in an isolated Python tool environment."
check_tool shellcheck "shell quality gate" "macOS: brew install shellcheck"

printf '\nDetected: %s; missing: %s.\n' "$present" "$missing"

if [ "$missing" -gt 0 ]; then
  printf 'Install the missing tools above, then rerun: just doctor\n'
  if [ "${ENGRAM_DOCTOR_STRICT:-0}" = "1" ]; then
    exit 1
  fi
else
  printf 'The local foundation toolchain is available.\n'
fi
