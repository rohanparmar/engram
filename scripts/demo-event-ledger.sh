#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
mode="${1:-}"
api_port="${ENGRAM_DEMO_API_PORT:-8081}"
ui_port="${ENGRAM_DEMO_UI_PORT:-4173}"
api_pid=""
ui_pid=""
demo_dir=""

usage() {
  printf 'Usage: %s [--smoke]\n' "$0" >&2
  exit 2
}

fail() {
  printf 'Event-ledger demo error: %s\n' "$*" >&2
  exit 1
}

validate_port() {
  local name="$1"
  local value="$2"
  [[ "$value" =~ ^[1-9][0-9]{0,4}$ ]] \
    || fail "$name must be a canonical integer from 1 through 65535"
  (( 10#$value <= 65535 )) \
    || fail "$name must be a canonical integer from 1 through 65535"
}

resolve_executable() {
  local name="$1"
  local value="$2"
  local resolved
  [[ "$value" != *$'\n'* ]] || fail "$name must name one executable"
  if [[ "$value" == */* ]]; then
    [[ -f "$value" && -x "$value" ]] || fail "$name is not executable: $value"
    if [[ "$value" == /* ]]; then
      resolved="$value"
    else
      resolved="$(cd "$(dirname "$value")" && pwd -P)/$(basename "$value")"
    fi
  else
    resolved="$(command -v "$value" 2>/dev/null)" \
      || fail "$name is not available: $value"
  fi
  printf '%s\n' "$resolved"
}

stop_process() {
  local pid="$1"
  [[ "$pid" =~ ^[1-9][0-9]*$ ]] || return 0
  if kill -0 "$pid" 2>/dev/null; then
    kill "$pid" 2>/dev/null || true
  fi
  wait "$pid" 2>/dev/null || true
}

wait_for_listener() {
  local name="$1"
  local pid="$2"
  local log="$3"
  local receipt="$4"
  local attempt
  for (( attempt = 0; attempt < 600; attempt++ )); do
    kill -0 "$pid" 2>/dev/null || fail "$name stopped before binding to loopback"
    grep -Fqx "$receipt" "$log" 2>/dev/null && return 0
    sleep 0.05
  done
  fail "$name did not bind to loopback within 30 seconds"
}

cleanup() {
  local status=$?
  local log
  trap - EXIT INT TERM
  stop_process "$ui_pid"
  stop_process "$api_pid"
  if (( status != 0 && status != 130 && status != 143 )) && [[ -n "$demo_dir" ]]; then
    for log in "$demo_dir/api.log" "$demo_dir/inspector.log"; do
      if [[ -s "$log" ]]; then
        printf '\n--- %s ---\n' "$(basename "$log")" >&2
        tail -n 40 "$log" >&2
      fi
    done
  fi
  if [[ -n "$demo_dir" && -d "$demo_dir" && ! -L "$demo_dir" \
      && "$(dirname "$demo_dir")" == "$temp_parent" \
      && "$(basename "$demo_dir")" == engram-event-ledger-demo.* ]]; then
    rm -rf -- "$demo_dir"
  fi
  exit "$status"
}

case "$mode" in
  ""|--smoke) ;;
  *) usage ;;
esac
(( $# <= 1 )) || usage

validate_port ENGRAM_DEMO_API_PORT "$api_port"
validate_port ENGRAM_DEMO_UI_PORT "$ui_port"
[[ "$api_port" != "$ui_port" ]] || fail "API and Inspector ports must differ"

if [[ -n "${ENGRAM_DEMO_CARGO:-}" ]]; then
  cargo_command=("$(resolve_executable ENGRAM_DEMO_CARGO "$ENGRAM_DEMO_CARGO")")
else
  cargo_command=("$repo_root/scripts/mise.sh" exec -- cargo)
fi
if [[ -n "${ENGRAM_DEMO_PYTHON:-}" ]]; then
  python_command=("$(resolve_executable ENGRAM_DEMO_PYTHON "$ENGRAM_DEMO_PYTHON")")
else
  python_command=("$repo_root/scripts/mise.sh" exec -- python3)
fi

temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)" \
  || fail "temporary directory is unavailable"
demo_dir="$(mktemp -d "$temp_parent/engram-event-ledger-demo.XXXXXX")" \
  || fail "could not create demo state"
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

cd "$repo_root"
"${cargo_command[@]}" build --locked --quiet -p engram-inspector-api --bin engram-http

target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
[[ "$target_dir" == /* ]] || target_dir="$repo_root/$target_dir"
api_binary="$target_dir/debug/engram-http"
[[ -x "$api_binary" ]] || fail "built API binary is unavailable: $api_binary"

api_url="http://127.0.0.1:$api_port"
inspector_url="http://127.0.0.1:$ui_port/app/events/"
database="$demo_dir/ledger.sqlite"
evidence_root="$repo_root/adapters/mcap/fixtures"

"$api_binary" \
  --listen "127.0.0.1:$api_port" \
  --database "$database" \
  --evidence-root "$evidence_root" \
  >"$demo_dir/api.log" 2>&1 &
api_pid=$!

wait_for_listener \
  "the event API" \
  "$api_pid" \
  "$demo_dir/api.log" \
  "listening=$api_url"

"${python_command[@]}" - "$ui_port" "$repo_root/ui/inspector" \
  >"$demo_dir/inspector.log" 2>&1 <<'PY' &
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

port, root = sys.argv[1:]
handler = partial(SimpleHTTPRequestHandler, directory=root)
server = ThreadingHTTPServer(("127.0.0.1", int(port)), handler)
print(f"listening=http://127.0.0.1:{port}/app/events/", flush=True)
server.serve_forever()
PY
ui_pid=$!

wait_for_listener \
  "the Inspector server" \
  "$ui_pid" \
  "$demo_dir/inspector.log" \
  "listening=$inspector_url"

"${python_command[@]}" - \
  "$api_url" \
  "$inspector_url" \
  "$repo_root/tests/fixtures/golden_event.pb" <<'PY'
import json
import sys
import time
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

api_url, inspector_url, event_path = sys.argv[1:]
robot_id = "01989abc-0000-7000-8000-000000000005"
boot_id = "01989abc-0000-7000-8000-000000000006"
source_sequence = "9007199254740993"
log_time_ns = "1700000000000000101"
file_sha256 = "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187"
opener = build_opener(ProxyHandler({}))


def open_request(request):
    with opener.open(request, timeout=3) as response:
        return response.status, response.read()


def get_json(url_or_request):
    request = (
        url_or_request
        if isinstance(url_or_request, Request)
        else Request(url_or_request, headers={"Accept": "application/json"})
    )
    status, body = open_request(request)
    if status != 200:
        raise RuntimeError(f"{request.full_url} returned HTTP {status}")
    return json.loads(body)


last_error = None
for _ in range(240):
    try:
        if get_json(f"{api_url}/healthz") == {"status": "ok"}:
            break
    except Exception as error:  # Startup can race the local listener.
        last_error = error
    time.sleep(0.25)
else:
    raise RuntimeError(f"API did not become healthy: {last_error}")

for _ in range(240):
    try:
        ui_status, ui_body = open_request(Request(inspector_url))
        if ui_status == 200 and b"Engram" in ui_body:
            break
    except Exception as error:  # Startup can race the local listener.
        last_error = error
    time.sleep(0.25)
else:
    raise RuntimeError(f"Inspector did not become healthy: {last_error}")

event_wire = Path(event_path).read_bytes()


def append_event():
    return get_json(
        Request(
            f"{api_url}/v1/events:append",
            data=event_wire,
            headers={
                "Accept": "application/json",
                "Content-Type": "application/x-protobuf",
            },
            method="POST",
        )
    )


first = append_event()
second = append_event()
assert first == {"admission_scope": "LOCAL_DEVELOPMENT_ONLY", "status": "ACCEPTED"}, first
assert second == {"admission_scope": "LOCAL_DEVELOPMENT_ONLY", "status": "DUPLICATE"}, second

events_query = urlencode({"robot_id": robot_id, "boot_id": boot_id})
timeline = get_json(f"{api_url}/v1/events?{events_query}")
sequences = [event["source_sequence"] for event in timeline["events"]]
assert sequences == [source_sequence], sequences
assert sequences == sorted(sequences, key=int), sequences
assert timeline["events"][0]["robot_id"] == robot_id
assert timeline["events"][0]["robot_boot_id"] == boot_id
assert timeline["events"][0]["admission_scope"] == "LOCAL_DEVELOPMENT_ONLY"
assert timeline["next_after_sequence"] == source_sequence

evidence_query = urlencode(
    {
        "file": "synthetic-two-channel.mcap",
        "log_time_ns": log_time_ns,
    }
)
evidence = get_json(f"{api_url}/v1/evidence/lookup?{evidence_query}")
assert evidence["file"] == {
    "relative_path": "synthetic-two-channel.mcap",
    "file_bytes": "857",
    "byte_integrity_sha256": file_sha256,
}, evidence["file"]
assert [message["sequence"] for message in evidence["messages"]] == ["10", "11"]
assert all(message["log_time_ns"] == log_time_ns for message in evidence["messages"])

print("health=ok")
print(f"append_first={first['status']}")
print(f"append_replay={second['status']}")
print(f"timeline_sequences={','.join(sequences)}")
print(f"evidence_messages={len(evidence['messages'])}")
print(f"evidence_sha256={evidence['file']['byte_integrity_sha256']}")
print(f"ui_http_status={ui_status}")
PY

printf '\nEngram M1 localhost demo is running.\n'
printf 'robot_id=%s\n' '01989abc-0000-7000-8000-000000000005'
printf 'boot_id=%s\n' '01989abc-0000-7000-8000-000000000006'
printf 'api_url=%s\n' "$api_url"
printf 'inspector_url=%s\n' "$inspector_url"

if [[ "$mode" == --smoke ]]; then
  printf 'smoke=PASS\n'
  exit 0
fi

printf 'Press Ctrl-C to stop and remove this demo\x27s temporary state.\n'
while true; do
  kill -0 "$api_pid" 2>/dev/null || fail "the event API stopped unexpectedly"
  kill -0 "$ui_pid" 2>/dev/null || fail "the Inspector server stopped unexpectedly"
  sleep 1
done
