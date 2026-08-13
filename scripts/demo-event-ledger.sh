#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
mode="${1:-}"
api_port="${ENGRAM_DEMO_API_PORT:-8081}"
ui_port="${ENGRAM_DEMO_UI_PORT:-4173}"
evidence_capability="event-ledger-demo-evidence-capability-0123456789"
timeline_capability="event-ledger-demo-timeline-capability-0123456789"
timeline_cursor_secret="event-ledger-demo-cursor-secret-0123456789"
timeline_tenant_id="01989abc-0000-7000-8000-000000000002"
timeline_site_id="01989abc-0000-7000-8000-000000000003"
timeline_principal_id="01989abc-0000-7000-8000-000000000004"
timeline_purpose="local-inspection"
api_pid=""
ui_pid=""
api_generation=0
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
    for log in "$demo_dir"/api-*.log "$demo_dir/inspector.log"; do
      if [[ -s "$log" ]]; then
        printf '\n--- %s ---\n' "$(basename "$log")" >&2
        tail -n 40 "$log" >&2
      fi
    done
  fi
  if [[ -n "$demo_dir" ]] && ! python3 "$repo_root/scripts/remove_temp_dir.py" \
      --target "$demo_dir" \
      --allowed-parent "$temp_parent" \
      --required-prefix engram-event-ledger-demo.; then
    (( status == 0 )) && status=1
  fi
  exit "$status"
}

start_api() {
  local api_log
  api_generation=$((api_generation + 1))
  api_log="$demo_dir/api-$api_generation.log"
  env -i \
  ENGRAM_LOCAL_EVIDENCE_CAPABILITY="$evidence_capability" \
  ENGRAM_LOCAL_TIMELINE_CAPABILITY="$timeline_capability" \
  ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET="$timeline_cursor_secret" \
  ENGRAM_LOCAL_TIMELINE_TENANT_ID="$timeline_tenant_id" \
  ENGRAM_LOCAL_TIMELINE_SITE_ID="$timeline_site_id" \
  ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID="$timeline_principal_id" \
  ENGRAM_LOCAL_TIMELINE_PURPOSE="$timeline_purpose" \
    "$api_binary" \
      --listen "127.0.0.1:$api_port" \
      --database "$database" \
      --evidence-root "$evidence_root" \
      --evidence-catalog "$evidence_catalog" \
      >"$api_log" 2>&1 &
  api_pid=$!
  wait_for_listener "the event API" "$api_pid" "$api_log" "listening=$api_url"
}

run_ingest() {
  local receipt="$1"
  "$cli_binary" ingest \
    --db "$database" \
    --scope "$local_scope" \
    --jsonl "$demo_session" \
    --json \
    >"$receipt"
}

verify_demo() {
  local phase="$1"
  local ingest_receipt="$2"
  "${python_command[@]}" - \
    "$api_url" \
    "$inspector_url" \
    "$phase" \
    "$ingest_receipt" \
    "$timeline_capability" \
    "$evidence_capability" <<'PY'
import json
import sys
import time
from pathlib import Path
from urllib.parse import urlencode
from urllib.request import ProxyHandler, Request, build_opener

if sys.flags.optimize != 0:
    raise RuntimeError("demo verification requires unoptimized Python")

(
    api_url,
    inspector_url,
    phase,
    ingest_receipt_path,
    timeline_capability,
    evidence_capability,
) = sys.argv[1:]
robot_id = "01989abc-0000-7000-8000-000000000005"
boot_id = "01989abc-0000-7000-8000-000000000006"
event_id = "01989abc-0000-7000-8000-000000000001"
evidence_id = "01989abc-0000-7000-8000-000000000009"
source_sequence = "9007199254740993"
file_sha256 = "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187"
opener = build_opener(ProxyHandler({}))


def open_request(request):
    with opener.open(request, timeout=3) as response:
        return response.status, response.read()


def get_json(url, capability_header=None, capability=None):
    headers = {"Accept": "application/json"}
    if capability_header is not None:
        headers[capability_header] = capability
    status, body = open_request(Request(url, headers=headers))
    if status != 200:
        raise RuntimeError(f"{url} returned HTTP {status}")
    return json.loads(body)


def require(condition, diagnostic):
    if not condition:
        raise RuntimeError(f"demo verification failed: {diagnostic}")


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

ingest = json.loads(Path(ingest_receipt_path).read_text())
expected_status = "ACCEPTED" if phase == "before_restart" else "DUPLICATE"
require(ingest["status"] == "OK", f"unexpected ingest status: {ingest}")
require(
    ingest["accepted"] == ("1" if phase == "before_restart" else "0"),
    f"unexpected accepted count: {ingest}",
)
require(
    ingest["duplicate"] == ("0" if phase == "before_restart" else "1"),
    f"unexpected duplicate count: {ingest}",
)
require(ingest["rejected"] == "0", f"unexpected rejected count: {ingest}")
require(ingest["quarantined"] == "0", f"unexpected quarantine count: {ingest}")
require(ingest["retryable_error"] == "0", f"unexpected retryable count: {ingest}")
require(
    ingest["highest_durable_source_sequence"] == source_sequence,
    f"unexpected durable sequence: {ingest}",
)
require(len(ingest["results"]) == 1, f"unexpected ingest results: {ingest}")
require(
    ingest["results"][0]["event_id"] == event_id,
    f"unexpected ingested event: {ingest}",
)
require(
    ingest["results"][0]["status"] == expected_status,
    f"unexpected event disposition: {ingest}",
)
require(
    ingest["results"][0]["admission_scope"] == "LOCAL_DEVELOPMENT_ONLY",
    f"unexpected admission scope: {ingest}",
)

events_query = urlencode({"robot_id": robot_id, "boot_id": boot_id})
timeline = get_json(
    f"{api_url}/v1/events?{events_query}",
    "X-Engram-Timeline-Capability",
    timeline_capability,
)
require(
    timeline["authorization_profile"] == "engram.local-event-timeline-capability/v1",
    f"unexpected timeline authorization profile: {timeline}",
)
require(timeline["authority_evaluated"] is False, f"unexpected authority: {timeline}")
require(
    timeline["profile"] == "engram.event-replay/draft-m1-008-v1",
    f"unexpected replay profile: {timeline}",
)
require(timeline["mode"] == "observed", f"unexpected replay mode: {timeline}")
require(timeline["ambiguities"] == [], f"unexpected replay ambiguity: {timeline}")
require(
    timeline["causal_time_conflicts"] == [],
    f"unexpected causal/time conflict: {timeline}",
)
require(timeline["next_page_cursor"] is None, f"unexpected next page: {timeline}")
require(len(timeline["events"]) == 1, f"unexpected timeline events: {timeline}")
event = timeline["events"][0]
require(event["event_id"] == event_id, f"unexpected event identity: {event}")
require(event["robot_id"] == robot_id, f"unexpected robot identity: {event}")
require(event["robot_boot_id"] == boot_id, f"unexpected boot identity: {event}")
require(event["source_sequence"] == source_sequence, f"unexpected sequence: {event}")
require(
    event["admission_scope"] == "LOCAL_DEVELOPMENT_ONLY",
    f"unexpected event admission scope: {event}",
)
require(event["causal_parent_ids"] == [], f"unexpected causal parents: {event}")
require(len(event["evidence_refs"]) == 1, f"unexpected evidence refs: {event}")

evidence = get_json(
    f"{api_url}/v1/events/{event_id}/evidence/0",
    "X-Engram-Evidence-Capability",
    evidence_capability,
)
require(evidence["event_id"] == event_id, f"unexpected evidence event: {evidence}")
require(evidence["reference_ordinal"] == "0", f"unexpected reference: {evidence}")
require(evidence["evidence_id"] == evidence_id, f"unexpected evidence ID: {evidence}")
require(evidence["content_sha256"] == file_sha256, f"unexpected evidence hash: {evidence}")
require(evidence["file_bytes"] == "857", f"unexpected evidence size: {evidence}")
require(
    evidence["privacy_class"] == "SENSITIVE_PERSONAL",
    f"unexpected evidence privacy: {evidence}",
)
require(evidence["topic"] == "/camera/front/raw", f"unexpected evidence topic: {evidence}")
require(
    evidence["selector_profile"] == "mcap-log-time-channel-order-half-open-v0",
    f"unexpected evidence selector profile: {evidence}",
)
require(
    evidence["selection"]["start_time_ns"] == "1700000000000000101",
    f"unexpected evidence selection: {evidence}",
)
require(
    [message["message_ordinal"] for message in evidence["messages"]] == ["0", "2"],
    f"unexpected evidence messages: {evidence}",
)

print(f"verification_phase={phase}")
if phase == "after_restart":
    print(f"ingest_first=ACCEPTED")
    print(f"ingest_replay={expected_status}")
    print(f"timeline_events={len(timeline['events'])}")
    print(f"timeline_sequences={source_sequence}")
    print(f"evidence_messages={len(evidence['messages'])}")
    print(f"evidence_sha256={evidence['content_sha256']}")
    print(f"ui_http_status={ui_status}")
PY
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
"${cargo_command[@]}" build --locked --quiet -p engram-cli -p engram-inspector-api

target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
[[ "$target_dir" == /* ]] || target_dir="$repo_root/$target_dir"
cli_binary="$target_dir/debug/engram"
api_binary="$target_dir/debug/engram-http"
[[ -x "$cli_binary" ]] || fail "built CLI binary is unavailable: $cli_binary"
[[ -x "$api_binary" ]] || fail "built API binary is unavailable: $api_binary"

api_url="http://127.0.0.1:$api_port"
inspector_url="http://127.0.0.1:$ui_port/app/events/"
database="$demo_dir/ledger.sqlite"
evidence_root="$repo_root/adapters/mcap/fixtures"
evidence_catalog="$repo_root/examples/event-ledger/evidence-catalog.json"
demo_session="$repo_root/examples/event-ledger/demo-session.jsonl"
local_scope="$repo_root/examples/event-ledger/local-scope.json"
first_ingest="$demo_dir/ingest-first.json"
replay_ingest="$demo_dir/ingest-replay.json"

run_ingest "$first_ingest"
start_api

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

verify_demo before_restart "$first_ingest"
stop_process "$api_pid"
api_pid=""
run_ingest "$replay_ingest"
start_api
verify_demo after_restart "$replay_ingest"
printf 'restart=ok\n'

printf '\nEngram M1 localhost demo is running.\n'
printf 'authority=LOCAL DEVELOPMENT ONLY\n'
printf 'robot_id=%s\n' '01989abc-0000-7000-8000-000000000005'
printf 'boot_id=%s\n' '01989abc-0000-7000-8000-000000000006'
printf 'api_url=%s\n' "$api_url"
printf 'inspector_url=%s\n' "$inspector_url"
printf 'timeline_capability=%s\n' "$timeline_capability"
printf 'evidence_capability=%s\n' "$evidence_capability"

if [[ "$mode" == --smoke ]]; then
  printf 'smoke=PASS\n'
  exit 0
fi

printf 'Enter the two public demo capabilities in the Inspector; they are never placed in URLs or browser storage.\n'
printf 'Press Ctrl-C to stop and remove this demo\x27s temporary state.\n'
while true; do
  kill -0 "$api_pid" 2>/dev/null || fail "the event API stopped unexpectedly"
  kill -0 "$ui_pid" 2>/dev/null || fail "the Inspector server stopped unexpectedly"
  sleep 1
done
