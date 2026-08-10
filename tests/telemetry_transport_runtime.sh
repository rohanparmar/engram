#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

nats_image='docker.io/library/nats:2.14.4-alpine@sha256:f2123f533c2b0cada0a5c5ec434fb2b8cfe1cf220215ef9d7517e1372917ad66'
container_name="engram-m0009-raw-nats-$$"

cleanup() {
  docker rm --force "$container_name" >/dev/null 2>&1 || true
}
trap cleanup EXIT INT TERM

docker image inspect "$nats_image" >/dev/null 2>&1 || docker pull "$nats_image" >/dev/null
docker run --detach \
  --name "$container_name" \
  --label io.engram.test=telemetry-raw-nats-boundary \
  --publish '127.0.0.1::4222/tcp' \
  "$nats_image" >/dev/null

binding="$(docker port "$container_name" 4222/tcp)"
case "$binding" in
  127.0.0.1:[0-9]*) ;;
  *)
    printf 'NATS runtime proof received an unsafe host binding\n' >&2
    exit 1
    ;;
esac
nats_port="${binding##*:}"

export PYTHONPATH="$repo_root/python${PYTHONPATH:+:$PYTHONPATH}"
uv run --frozen python tests/telemetry_transport_runtime.py "$nats_port"
