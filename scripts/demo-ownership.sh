#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
mode="${1:-}"
action_loop=0
product_spine=0
two_robot_pilot=0
process_pilot=0
mvp=0
smoke=0
api_port="${ENGRAM_DEMO_API_PORT:-8081}"
ui_port="${ENGRAM_DEMO_UI_PORT:-4173}"
image="${ENGRAM_DATABASE_TEST_IMAGE:-engram-db:m0-007-test}"
container="engram-ownership-demo-$PPID-$$"
api_pid=""
ui_pid=""
demo_dir=""
container_created=0

tenant_id=01920000-0000-7000-8000-000000000001
site_id=01920000-0000-7000-8000-000000000101
actor_id=01920000-0000-7000-8000-000000000201
event_id=01920000-0000-7000-8000-000000000401
subject_id=01920000-0000-7000-8000-000000000601
alice_id=01920000-0000-7000-8000-000000000602
bob_id=01920000-0000-7000-8000-000000000603
alice_claim_id=01920000-0000-7000-8000-000000000701
bob_claim_id=01920000-0000-7000-8000-000000000702
alice_late_claim_id=01920000-0000-7000-8000-000000000703
correction_event_id=01920000-0000-7000-8000-000000000402
correction_claim_id=01920000-0000-7000-8000-000000000704
corrects_edge_id=01920000-0000-7000-8000-000000000801
supersedes_edge_id=01920000-0000-7000-8000-000000000800
memory_task_id=01920000-0000-7000-8000-000000001001
memory_principal_id=01920000-0000-7000-8000-000000001002
memory_on_behalf_of_id=01920000-0000-7000-8000-000000001003
vlm_source_event_id=019c8f20-0000-7000-8000-000000000020
vlm_evidence_id=019c8f20-0000-7000-8000-000000000030
vlm_model_event_id=019c8f20-0000-7000-8000-000000000050
world_at=2026-08-04T00:00:00.000000789Z
historical_world_at=2026-08-02T00:00:00.000000123Z
memory_inspector_capability=engram-demo-memory-inspector-capability-2026-v1
evidence_inspector_capability=engram-demo-evidence-inspector-capability-2026-v1
assessment_capability=engram-demo-assessment-capability-2026-v1
assessment_policy_version=engram-demo-assessment-draft-v1
assessment_capability_expires_at=2099-12-31T23:59:59Z
assessment_history_cursor_key=engram-demo-assessment-history-cursor-key-2026-v1

usage() {
  printf 'Usage: %s [--smoke|--action-loop|--action-loop-smoke|--mvp|--mvp-smoke|--product-spine-smoke|--two-robot-pilot-smoke|--two-robot-process-pilot-smoke]\n' "$0" >&2
  exit 2
}

fail() {
  printf 'Ownership demo error: %s\n' "$*" >&2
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
  [[ -n "$value" && "$value" != *$'\n'* ]] \
    || fail "$name must name one executable"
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
  if (( status != 0 && status != 130 && status != 143 )); then
    if [[ -n "$demo_dir" ]]; then
      for log in "$demo_dir/api.log" "$demo_dir/inspector.log"; do
        if [[ -s "$log" ]]; then
          printf '\n--- %s ---\n' "$(basename "$log")" >&2
          tail -n 40 "$log" >&2
        fi
      done
    fi
    if (( container_created )); then
      printf '\n--- postgres.log ---\n' >&2
      "${docker_command[@]}" logs --tail 40 "$container" >&2 || true
    fi
  fi
  if (( container_created )) \
      && [[ "$container" == "engram-ownership-demo-$PPID-$$" \
      && "$container" =~ ^engram-ownership-demo-[0-9]+-[0-9]+$ ]]; then
    "${docker_command[@]}" rm --force --volumes "$container" >/dev/null 2>&1 || true
  fi
  if [[ -n "$demo_dir" ]] && ! python3 "$repo_root/scripts/remove_temp_dir.py" \
      --target "$demo_dir" \
      --allowed-parent "$temp_parent" \
      --required-prefix engram-ownership-demo.; then
    (( status == 0 )) && status=1
  fi
  exit "$status"
}

run_entity_cli() {
  "${docker_command[@]}" exec --interactive --workdir /workspace \
    --env ENGRAM_PSQL_BIN=psql "$container" \
    bash ./services/hub/bin/entity-claims \
    "$hub_database_url" "$tenant_id" "$site_id" "$actor_id" household "$@"
}

run_deterministic_json_demo() {
  local package="$1"
  local binary="$2"
  local output_path="$3"
  local first second
  first="$("${cargo_command[@]}" run --locked --quiet -p "$package" --bin "$binary")" \
    || fail "$binary failed"
  second="$("${cargo_command[@]}" run --locked --quiet -p "$package" --bin "$binary")" \
    || fail "$binary failed on deterministic replay"
  [[ -n "$first" && "$first" == "$second" ]] \
    || fail "$binary did not emit one deterministic receipt"
  printf '%s\n' "$first" > "$output_path"
}

probe_http() {
  "${python_command[@]}" - \
    "$api_url" "$overview_url" "$ownership_url" "$decision_url" \
    "$subject_id" "$action_loop" "$memory_inspector_capability" \
    "$correction_claim_id" "$world_at" <<'PY'
import json
import sys
from urllib.request import ProxyHandler, Request, build_opener

(
    api_url,
    overview_url,
    ownership_url,
    decision_url,
    subject_id,
    action_loop,
    capability,
    correction_claim_id,
    world_at,
) = sys.argv[1:]
opener = build_opener(ProxyHandler({}))
with opener.open(Request(f"{api_url}/healthz"), timeout=3) as response:
    if response.status != 200 or json.load(response) != {"status": "ok"}:
        raise SystemExit(1)
if action_loop == "1":
    request = Request(f"{api_url}/v1/ownership/{subject_id}")
else:
    request = Request(
        f"{api_url}/v1/claims/{correction_claim_id}?world_at={world_at}",
        headers={"X-Engram-Memory-Capability": capability},
    )
with opener.open(request, timeout=3) as response:
    if response.status != 200:
        raise SystemExit(1)
with opener.open(Request(overview_url), timeout=3) as response:
    if response.status != 200 or b"Every choice traceable" not in response.read():
        raise SystemExit(1)
with opener.open(Request(ownership_url), timeout=3) as response:
    if response.status != 200:
        raise SystemExit(1)
if action_loop == "1":
    with opener.open(Request(decision_url), timeout=3) as response:
        if response.status != 200:
            raise SystemExit(1)
PY
}

probe_vlm_proposal() {
  "${python_command[@]}" - \
    "$api_url" "$models_url" "$proposals_url" "$event_url" \
    "$memory_inspector_capability" "$vlm_model_event_id" \
    "$vlm_source_event_id" "$vlm_evidence_id" "$vlm_claim_id" <<'PY'
import json
import sys
from urllib.request import ProxyHandler, Request, build_opener

(
    api_url,
    models_url,
    proposals_url,
    event_url,
    capability,
    model_event_id,
    source_event_id,
    evidence_id,
    claim_id,
) = sys.argv[1:]
opener = build_opener(ProxyHandler({}))
request = Request(
    f"{api_url}/v1/model-proposals/{model_event_id}",
    headers={
        "Accept": "application/json",
        "X-Engram-Memory-Capability": capability,
    },
)
with opener.open(request, timeout=3) as response:
    if response.status != 200:
        raise SystemExit(1)
    proposal = json.load(response)
assert proposal["run"]["event_id"] == model_event_id
assert proposal["durable_disposition"] == "PROPOSED"
assert proposal["model"]["model_id"] == "smolvlm-local"
assert len(proposal["output"]["claims"]) == 1
assert proposal["output"]["claims"][0]["status"] == "PROPOSED"
assert proposal["evidence"]["event_id"] == source_event_id
assert proposal["evidence"]["evidence_id"] == evidence_id
assert proposal["evidence"]["reference_ordinal"] == 0
assert proposal["evidence"]["exact_mcap_available"] is True
assert proposal["truth_boundary"]["belief_status"] == "NOT_A_BELIEF"
assert proposal["truth_boundary"]["model_output_kind"] == "PROPOSAL"
assert proposal["truth_boundary"]["direct_belief_materialization_allowed"] is False
assert proposal["receipt_authority"] == "LOCAL_DEVELOPMENT_ONLY"
assert proposal["model"] == {
    "registry_id": "019c8f20-0000-7000-8000-000000000010",
    "model_id": "smolvlm-local",
    "version": "72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567",
    "model_sha256": "9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4",
    "vision_projector_sha256": "d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150",
    "content_sha256": "639bc0add778b4e962c208683ef890347c46340687b2dcae8076aaebdb878e1d",
    "serving_runtime": "llama.cpp-b10567",
    "calibration_domain": "visual-relation-demo",
}
assert proposal["run"]["input_sha256"] == "bae0f351abe07886e863f27200dd5a97fd33b444c17ef228662579462db52adb"
assert proposal["prompt"]["prompt_sha256"] == "7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59"
assert proposal["prompt"]["schema_sha256"] == "5bf166ae90f19b88c42c995280d2c290d3452eef854d4e3e6929196a218edcf5"
assert proposal["output"]["sha256"] == "26d7235e1f1ca4d25decb01538b44d5f808a6a482c0d047ff42fa487fff2050f"
assert proposal["usage"] == {
    "prompt_tokens": "128",
    "completion_tokens": "32",
    "media_units": "1",
    "latency_us": "125000",
    "cost_microusd": "0",
    "cache_status": "MISS",
}
assert proposal["safety_filters"] == {"enabled": True}
assert proposal["policy"] == {
    "epoch": "1",
    "sha256": "96f23dafac69f26591f71c81ebaf80b87bdaec33ef0f0687a411eded645f2c3a",
}
source_request = Request(
    f"{api_url}/v1/events/{source_event_id}",
    headers={
        "Accept": "application/json",
        "X-Engram-Memory-Capability": capability,
    },
)
with opener.open(source_request, timeout=3) as response:
    if response.status != 200:
        raise SystemExit(1)
    source = json.load(response)
assert source["event"]["event_id"] == source_event_id
assert source["event"]["evidence_refs"][0]["evidence_id"] == evidence_id
for url, marker in (
    (f"{models_url}?event_id={model_event_id}", b"MODEL TRACE"),
    (
        f"{proposals_url}?event_id={model_event_id}",
        b"PROPOSED is not BELIEF",
    ),
    (f"{event_url}?event_id={source_event_id}", b"ENGRAM / INSPECTOR"),
):
    with opener.open(Request(url), timeout=3) as response:
        if response.status != 200 or marker not in response.read():
            raise SystemExit(1)
print("vlm_proposal_api=VERIFIED")
print("vlm_proposal_provenance=EXACT_RECORDED_RECEIPTS_VERIFIED")
print(f"vlm_proposal_api_claim_id={claim_id}")
PY
}

run_assessment_store_smoke() {
  local store="$1"
  local execution_id="$2"
  local assessment_id="$3"
  local stale_assessment_id="$4"
  local race_assessment_id_a="$5"
  local race_assessment_id_b="$6"
  "${python_command[@]}" - \
    "$api_url" "$store" "$execution_id" "$assessment_id" \
    "$stale_assessment_id" "$race_assessment_id_a" \
    "$race_assessment_id_b" "$demo_dir/assessments.sqlite" \
    "$assessment_capability" \
    "${docker_command[0]}" "$container" <<'PY'
import copy
import json
import sqlite3
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener
from uuid import UUID

(
    api_url,
    store,
    execution_id,
    assessment_id,
    stale_assessment_id,
    race_assessment_id_a,
    race_assessment_id_b,
    sqlite_path,
    assessment_capability,
    docker_program,
    container_name,
) = sys.argv[1:]
opener = build_opener(ProxyHandler({}))
assessment_headers = {
    "Accept": "application/json",
    "X-Engram-Assessment-Capability": assessment_capability,
}


def request_json(request, expected_status=200):
    try:
        with opener.open(request, timeout=3) as response:
            status, raw = response.status, response.read()
    except HTTPError as response:
        status, raw = response.code, response.read()
    payload = json.loads(raw)
    expected_statuses = (
        expected_status
        if isinstance(expected_status, tuple)
        else (expected_status,)
    )
    if status not in expected_statuses:
        raise RuntimeError(f"{request.full_url} returned HTTP {status}: {payload!r}")
    return status, payload


def get_json(path):
    return request_json(Request(f"{api_url}{path}", headers=assessment_headers))


def post_json(path, body, expected_status=200):
    return request_json(
        Request(
            f"{api_url}{path}",
            data=json.dumps(body, separators=(",", ":")).encode(),
            headers={**assessment_headers, "Content-Type": "application/json"},
            method="POST",
        ),
        expected_status,
    )


def postgres_count():
    query = (
        "SELECT count(*) FROM engram.procedure_run_assessments "
        f"WHERE execution_id = '{execution_id}'"
    )
    return int(
        subprocess.run(
            [
                docker_program,
                "exec",
                container_name,
                "psql",
                "--no-psqlrc",
                "--tuples-only",
                "--no-align",
                "--username",
                "postgres",
                "--dbname",
                "engram",
                "--command",
                query,
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    )


def postgres_access_count():
    query = (
        "SELECT count(*) FROM engram.procedure_assessment_access_receipts "
        f"WHERE execution_id = '{execution_id}'"
    )
    return int(
        subprocess.run(
            [
                docker_program,
                "exec",
                container_name,
                "psql",
                "--no-psqlrc",
                "--tuples-only",
                "--no-align",
                "--username",
                "postgres",
                "--dbname",
                "engram",
                "--command",
                query,
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    )


def sqlite_count():
    if not Path(sqlite_path).is_file():
        return 0
    with sqlite3.connect(f"file:{sqlite_path}?mode=ro", uri=True) as database:
        exists = database.execute(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' "
            "AND name = 'procedure_run_assessments'"
        ).fetchone()
        if exists is None:
            return 0
        return database.execute(
            "SELECT count(*) FROM procedure_run_assessments WHERE execution_id = ?1",
            (UUID(execution_id).bytes,),
        ).fetchone()[0]


def sqlite_access_count():
    if not Path(sqlite_path).is_file():
        return 0
    with sqlite3.connect(f"file:{sqlite_path}?mode=ro", uri=True) as database:
        exists = database.execute(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' "
            "AND name = 'procedure_assessment_access_receipts'"
        ).fetchone()
        if exists is None:
            return 0
        return database.execute(
            "SELECT count(*) FROM procedure_assessment_access_receipts AS access "
            "JOIN procedure_run_assessments AS assessment USING (assessment_id) "
            "WHERE assessment.execution_id = ?1",
            (UUID(execution_id).bytes,),
        ).fetchone()[0]


def workspace(execution, page_cursor=None):
    path = f"/v1/procedure-runs/{execution}/assessment-workspace"
    if page_cursor is not None:
        path = f"{path}?page_cursor={page_cursor}"
    return get_json(path)


def assert_access_record(record, assessment, gate_hash):
    assert record is not None
    assert len(record["receipt_hash"]) == 64
    receipt = record["receipt"]
    assert receipt["schema_version"] == 1
    assert receipt["decision"] == "ALLOWED"
    assert receipt["mechanism"] == "DRAFT_LOCAL_CAPABILITY_V1"
    assert receipt["operation"] == "APPEND"
    assert receipt["execution_id"] == execution_id
    assert receipt["actor_id"] == assessment["actor_id"]
    assert receipt["assessment_gate_hash"] == gate_hash
    assert receipt["authority_evaluated"] is False


postgres_before = postgres_count()
postgres_access_before = postgres_access_count()
sqlite_before = sqlite_count()
sqlite_access_before = sqlite_access_count()
initial_status, initial = workspace(execution_id)
assert initial_status == 200
assert initial["execution_id"] == execution_id
assert initial["snapshot"]["cursor"]["revision"] == 0
assert len(initial["snapshot"]["cursor"]["projection_hash"]) == 64
assert initial["history"]["snapshot_cursor"] == initial["snapshot"]["cursor"]
assert initial["history"]["items"] == []
assert initial["history"]["next_page_cursor"] is None
assert initial["append_gate"]["mechanism"] == "DRAFT_LOCAL_CAPABILITY_V1"
assert initial["append_gate"]["authority_evaluated"] is False
assert len(initial["append_gate"]["gate_hash"]) == 64
revision_zero = initial["snapshot"]["current_projection"]
assert initial["terminal_receipt"]["operator_projection"] == revision_zero
assert revision_zero["revision"] == 0
assert revision_zero["schema_version"] == 1
effect = next(effect for effect in revision_zero["effects"] if effect["evidence_refs"])

command = {
    "assessment_id": assessment_id,
    "execution_id": execution_id,
    "based_on": initial["snapshot"]["cursor"],
    "effect_refinements": [
        {
            "sequence": effect["sequence"],
            "verdict": "ACHIEVED",
            "reason_code": "LATE_EVIDENCE_SUPPORTS_EFFECT",
            "evidence_refs": effect["evidence_refs"],
        }
    ],
    "assessment_gate_hash": initial["append_gate"]["gate_hash"],
}
append_status, appended = post_json("/v1/procedure-runs:assess", command)
assert append_status == 200
assert appended["execution_id"] == execution_id
assert appended["replayed"] is False
assert appended["assessment"]["assessment_id"] == assessment_id
assert appended["assessment"]["revision"] == 1
assert appended["assessment"]["based_on"] == initial["snapshot"]["cursor"]
assert len(appended["assessment"]["command_hash"]) == 64
assert (
    appended["assessment"]["projection_hash"]
    == appended["latest"]["cursor"]["projection_hash"]
)
assert appended["latest"]["cursor"]["revision"] == 1
assert appended["latest"]["latest_assessment"] == appended["assessment"]
assert (
    appended["latest"]["current_projection"]
    == appended["assessment"]["resulting_projection"]
)
assert appended["latest"]["current_projection"]["revision"] == 1
assert (
    appended["latest"]["current_projection"]["termination"]
    == revision_zero["termination"]
)
assert (
    appended["latest"]["current_projection"]["effect_verdict_at_termination"]
    == revision_zero["effect_verdict_at_termination"]
)
assert_access_record(
    appended["access_receipt"],
    appended["assessment"],
    initial["append_gate"]["gate_hash"],
)

replay_status, replayed = post_json("/v1/procedure-runs:assess", command)
expected_replay = copy.deepcopy(appended)
expected_replay["replayed"] = True
assert replay_status == 200
assert replayed == expected_replay

drift = copy.deepcopy(command)
drift["effect_refinements"][0]["verdict"] = "UNKNOWN"
drift["effect_refinements"][0]["reason_code"] = "LATE_EVIDENCE_INCONCLUSIVE"
conflict_status, conflict = post_json(
    "/v1/procedure-runs:assess", drift, expected_status=409
)
assert conflict_status == 409
assert conflict["error"]["code"] == "ENGRAM_IDEMPOTENCY_CONFLICT"
assert conflict["error"]["retryable"] is False
assert conflict["error"]["related_object_ids"] == [assessment_id]

stale = copy.deepcopy(command)
stale["assessment_id"] = stale_assessment_id
stale_status, stale_response = post_json(
    "/v1/procedure-runs:assess", stale, expected_status=409
)
assert stale_status == 409
assert stale_response["error"]["code"] == "ENGRAM_PROJECTION_STALE"
assert stale_response["error"]["retryable"] is False
assert stale_response["error"]["related_object_ids"] == [
    execution_id,
    f"1:{appended['latest']['cursor']['projection_hash']}",
]

latest_status, latest = workspace(execution_id)
assert latest_status == 200
assert latest["snapshot"] == {
    "cursor": appended["latest"]["cursor"],
    "current_projection": appended["latest"]["current_projection"],
}
assert latest["history"]["items"][0]["assessment"] == appended["assessment"]
assert latest["history"]["items"][0]["access_receipt"] == appended["access_receipt"]
assert latest["append_gate"]["gate_hash"] != initial["append_gate"]["gate_hash"]

reconnect_status, reconnected = post_json(
    "/v1/procedure-runs:reconnect",
    {"execution_id": execution_id, "after_cursor": "0"},
)
assert reconnect_status == 200
assert reconnected["state"]["kind"] == "TERMINAL"
immutable_receipt_projection = reconnected["state"]["receipt"]["operator_projection"]
assert immutable_receipt_projection == revision_zero
assert immutable_receipt_projection["revision"] == 0

race_barrier = Barrier(2)


def race_append(race_assessment_id):
    race_command = copy.deepcopy(command)
    race_command["assessment_id"] = race_assessment_id
    race_command["based_on"] = latest["snapshot"]["cursor"]
    race_command["assessment_gate_hash"] = latest["append_gate"]["gate_hash"]
    race_command["effect_refinements"][0]["verdict"] = "UNKNOWN"
    race_command["effect_refinements"][0]["reason_code"] = (
        "LATE_EVIDENCE_INCONCLUSIVE"
    )
    race_barrier.wait()
    return post_json(
        "/v1/procedure-runs:assess", race_command, expected_status=(200, 409)
    )


with ThreadPoolExecutor(max_workers=2) as executor:
    race_results = list(
        executor.map(race_append, [race_assessment_id_a, race_assessment_id_b])
    )
assert sorted(status for status, _ in race_results) == [200, 409]
race_winner = next(payload for status, payload in race_results if status == 200)
race_loser = next(payload for status, payload in race_results if status == 409)
assert race_winner["replayed"] is False
assert race_winner["assessment"]["revision"] == 2
assert race_winner["assessment"]["based_on"] == latest["snapshot"]["cursor"]
assert race_winner["latest"]["cursor"]["revision"] == 2
assert race_winner["latest"]["latest_assessment"] == race_winner["assessment"]
assert_access_record(
    race_winner["access_receipt"],
    race_winner["assessment"],
    latest["append_gate"]["gate_hash"],
)
assert race_loser["error"]["code"] == "ENGRAM_PROJECTION_STALE"
assert race_loser["error"]["related_object_ids"] == [
    execution_id,
    f"2:{race_winner['latest']['cursor']['projection_hash']}",
]

race_latest_status, race_latest = workspace(execution_id)
assert race_latest_status == 200
assert race_latest["snapshot"] == {
    "cursor": race_winner["latest"]["cursor"],
    "current_projection": race_winner["latest"]["current_projection"],
}
assert race_latest["history"]["snapshot_cursor"] == race_latest["snapshot"]["cursor"]
assert [
    item["assessment"]["revision"] for item in race_latest["history"]["items"]
] == [2, 1]
assert race_latest["history"]["next_page_cursor"] is None
expected_access = {
    appended["assessment"]["assessment_id"]: appended["access_receipt"],
    race_winner["assessment"]["assessment_id"]: race_winner["access_receipt"],
}
for item in race_latest["history"]["items"]:
    assert item["access_receipt"] == expected_access[
        item["assessment"]["assessment_id"]
    ]
for evidence in race_latest["evidence_references"]:
    assert evidence["catalog_status"] == "RECEIPT_ONLY"
    assert evidence["origins"]
catalog = {
    evidence["reference"]: evidence for evidence in race_latest["evidence_references"]
}
for reference in effect["evidence_refs"]:
    evidence = catalog[reference]
    assert evidence["reuse_count"] == 2
    assert evidence["latest_reuse_revision"] == 2
    assert {
        "kind": "EFFECT",
        "effect_sequence": effect["sequence"],
    } in evidence["origins"]

projection_status, projection = get_json(
    f"/v1/procedure-runs/{execution_id}/projection"
)
assert projection_status == 200
assert projection == race_winner["latest"]

old_replay_status, old_replay = post_json("/v1/procedure-runs:assess", command)
assert old_replay_status == 200
assert old_replay["replayed"] is True
assert old_replay["assessment"] == appended["assessment"]
assert old_replay["access_receipt"] == appended["access_receipt"]
assert old_replay["latest"] == race_winner["latest"]
after_old_replay_status, after_old_replay = workspace(execution_id)
assert after_old_replay_status == 200
assert after_old_replay["snapshot"] == race_latest["snapshot"]
assert after_old_replay["history"] == race_latest["history"]

postgres_after = postgres_count()
postgres_access_after = postgres_access_count()
sqlite_after = sqlite_count()
sqlite_access_after = sqlite_access_count()
if store == "postgres":
    assert (postgres_before, postgres_access_before) == (0, 0)
    assert (postgres_after, postgres_access_after) == (2, 2)
    assert (sqlite_after, sqlite_access_after) == (
        sqlite_before,
        sqlite_access_before,
    )
elif store == "sqlite":
    assert (sqlite_before, sqlite_access_before) == (0, 0)
    assert (sqlite_after, sqlite_access_after) == (2, 2)
    assert (postgres_after, postgres_access_after) == (
        postgres_before,
        postgres_access_before,
    )
else:
    raise AssertionError(store)

print(f"assessment_{store}_initial=REVISION_0")
print(f"assessment_{store}_append=REVISION_1_WITH_ACCESS_RECEIPT")
print(f"assessment_{store}_replay=EXACT")
print(f"assessment_{store}_content_conflict=REJECTED")
print(f"assessment_{store}_stale_cursor=REJECTED")
print(f"assessment_{store}_latest=REVISION_1")
print(f"assessment_{store}_reconnect_receipt=IMMUTABLE_REVISION_0")
print(f"assessment_{store}_concurrent_same_cursor=ONE_APPEND_ONE_STALE")
print(f"assessment_{store}_race_latest=REVISION_2")
print(f"assessment_{store}_history=NEWEST_FIRST_REVISIONS_2_1")
print(f"assessment_{store}_evidence_catalog=RECEIPT_ONLY")
print(f"assessment_{store}_access_receipts=PERSISTED_AND_HISTORY_LINKED")
print(f"assessment_{store}_old_replay=EXACT_REVISION_1_LATEST_STAYS_REVISION_2")
print(f"assessment_{store}_old_replay_access_receipt=EXACT_ORIGINAL")
print(
    f"assessment_{store}_persistence="
    f"POSTGRES:{postgres_after},SQLITE:{sqlite_after}"
)
PY
}

run_global_assessment_identity_smoke() {
  local execution_id_a="$1"
  local execution_id_b="$2"
  local assessment_id="$3"
  "${python_command[@]}" - \
    "$api_url" "$execution_id_a" "$execution_id_b" "$assessment_id" \
    "$assessment_capability" \
    "${docker_command[0]}" "$container" <<'PY'
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from threading import Barrier
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener

(
    api_url,
    execution_id_a,
    execution_id_b,
    assessment_id,
    assessment_capability,
    docker_program,
    container_name,
) = sys.argv[1:]
assessment_headers = {
    "Accept": "application/json",
    "X-Engram-Assessment-Capability": assessment_capability,
}


def request_json(request, expected_status):
    opener = build_opener(ProxyHandler({}))
    try:
        with opener.open(request, timeout=3) as response:
            status, raw = response.status, response.read()
    except HTTPError as response:
        status, raw = response.code, response.read()
    payload = json.loads(raw)
    if status not in expected_status:
        raise RuntimeError(f"{request.full_url} returned HTTP {status}: {payload!r}")
    return status, payload


def get_workspace(execution_id):
    return request_json(
        Request(
            f"{api_url}/v1/procedure-runs/{execution_id}/assessment-workspace",
            headers=assessment_headers,
        ),
        (200,),
    )[1]


roots = {
    execution_id: get_workspace(execution_id)
    for execution_id in (execution_id_a, execution_id_b)
}
for root in roots.values():
    assert root["snapshot"]["cursor"]["revision"] == 0
    assert root["history"]["items"] == []
    assert root["append_gate"]["mechanism"] == "DRAFT_LOCAL_CAPABILITY_V1"
    assert root["append_gate"]["authority_evaluated"] is False


def command_for(execution_id):
    root = roots[execution_id]
    effect = next(
        effect
        for effect in root["snapshot"]["current_projection"]["effects"]
        if effect["evidence_refs"]
    )
    return {
        "assessment_id": assessment_id,
        "execution_id": execution_id,
        "based_on": root["snapshot"]["cursor"],
        "effect_refinements": [
            {
                "sequence": effect["sequence"],
                "verdict": "ACHIEVED",
                "reason_code": "LATE_EVIDENCE_SUPPORTS_EFFECT",
                "evidence_refs": effect["evidence_refs"],
            }
        ],
        "assessment_gate_hash": root["append_gate"]["gate_hash"],
    }


barrier = Barrier(2)


def append(execution_id):
    body = command_for(execution_id)
    barrier.wait()
    return request_json(
        Request(
            f"{api_url}/v1/procedure-runs:assess",
            data=json.dumps(body, separators=(",", ":")).encode(),
            headers={**assessment_headers, "Content-Type": "application/json"},
            method="POST",
        ),
        (200, 409),
    )


with ThreadPoolExecutor(max_workers=2) as executor:
    results = list(executor.map(append, (execution_id_a, execution_id_b)))
assert sorted(status for status, _ in results) == [200, 409]
winner = next(payload for status, payload in results if status == 200)
loser = next(payload for status, payload in results if status == 409)
assert winner["assessment"]["assessment_id"] == assessment_id
assert winner["assessment"]["revision"] == 1
assert winner["access_receipt"] is not None
assert winner["access_receipt"]["receipt"]["authority_evaluated"] is False
assert loser["error"]["code"] == "ENGRAM_IDEMPOTENCY_CONFLICT"
assert loser["error"]["related_object_ids"] == [assessment_id]

winner_execution = winner["execution_id"]
loser_execution = (
    execution_id_b if winner_execution == execution_id_a else execution_id_a
)
winner_latest = get_workspace(winner_execution)
loser_latest = get_workspace(loser_execution)
assert winner_latest["snapshot"]["cursor"]["revision"] == 1
assert winner_latest["history"]["items"][0]["assessment"]["assessment_id"] == assessment_id
assert winner_latest["history"]["items"][0]["access_receipt"] == winner["access_receipt"]
assert all(
    evidence["catalog_status"] == "RECEIPT_ONLY"
    for evidence in winner_latest["evidence_references"]
)
assert loser_latest["snapshot"]["cursor"]["revision"] == 0
assert loser_latest["history"]["items"] == []

row_counts = subprocess.run(
    [
        docker_program,
        "exec",
        container_name,
        "psql",
        "--no-psqlrc",
        "--tuples-only",
        "--no-align",
        "--username",
        "postgres",
        "--dbname",
        "engram",
        "--command",
        (
            "SELECT "
            "(SELECT count(*) FROM engram.procedure_run_assessments "
            f"WHERE assessment_id = '{assessment_id}')::text || '|' || "
            "(SELECT count(*) FROM engram.procedure_assessment_access_receipts "
            f"WHERE assessment_id = '{assessment_id}')::text"
        ),
    ],
    check=True,
    capture_output=True,
    text=True,
).stdout.strip()
assert row_counts == "1|1"

print("assessment_postgres_global_identity=ONE_APPEND_ONE_IDEMPOTENCY_CONFLICT")
print("assessment_postgres_global_identity_rows=1")
print("assessment_postgres_global_identity_access_receipt_rows=1")
PY
}

case "$mode" in
  "") ;;
  --smoke) smoke=1 ;;
  --action-loop) action_loop=1 ;;
  --action-loop-smoke) action_loop=1; smoke=1 ;;
  --mvp) action_loop=1; product_spine=1; two_robot_pilot=1; process_pilot=1; mvp=1 ;;
  --mvp-smoke) action_loop=1; product_spine=1; two_robot_pilot=1; process_pilot=1; mvp=1; smoke=1 ;;
  --product-spine-smoke) action_loop=1; product_spine=1; smoke=1 ;;
  --two-robot-pilot-smoke) action_loop=1; two_robot_pilot=1; smoke=1 ;;
  --two-robot-process-pilot-smoke) action_loop=1; two_robot_pilot=1; process_pilot=1; smoke=1 ;;
  *) usage ;;
esac
(( $# <= 1 )) || usage

validate_port ENGRAM_DEMO_API_PORT "$api_port"
validate_port ENGRAM_DEMO_UI_PORT "$ui_port"
[[ "$api_port" != "$ui_port" ]] || fail "API and Inspector ports must differ"
[[ -n "$image" && "$image" != *$'\n'* ]] \
  || fail "ENGRAM_DATABASE_TEST_IMAGE must name one image"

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
if [[ -n "${ENGRAM_DEMO_DOCKER:-}" ]]; then
  docker_command=("$(resolve_executable ENGRAM_DEMO_DOCKER "$ENGRAM_DEMO_DOCKER")")
else
  docker_command=("$(resolve_executable docker docker)")
fi
curl_command="$(resolve_executable curl curl)"

"${python_command[@]}" - <<'PY' \
  || fail "ownership demo verification requires unoptimized Python"
import sys

if sys.flags.optimize:
    raise SystemExit("ownership demo verification requires unoptimized Python")
PY

"${python_command[@]}" - "$api_port" "$ui_port" <<'PY' \
  || fail "requested loopback ports are unavailable"
import socket
import sys

sockets = []
try:
    for raw_port in sys.argv[1:]:
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", int(raw_port)))
        sockets.append(listener)
except OSError as error:
    raise SystemExit(f"loopback port preflight failed: {error}")
finally:
    for listener in sockets:
        listener.close()
PY

temp_parent="$(cd "${TMPDIR:-/tmp}" && pwd -P)" \
  || fail "temporary directory is unavailable"
demo_dir="$(mktemp -d "$temp_parent/engram-ownership-demo.XXXXXX")" \
  || fail "could not create demo state"
database="$demo_dir/ledger.sqlite"
evidence_root="$demo_dir/mcap"
mkdir "$evidence_root"
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

cd "$repo_root"
"${cargo_command[@]}" build --locked --quiet -p engram-inspector-api --bin engram-http
"${cargo_command[@]}" build --locked --quiet -p engram-cli \
  --example engram-correction-demo
if (( mvp )); then
  "${cargo_command[@]}" build --locked --quiet -p engram-cli \
    --example engram-vlm-proposal-demo
fi
if (( process_pilot )); then
  "${cargo_command[@]}" build --locked --quiet -p engram-execution \
    --bin engram-process-adapter-fixture
fi

target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
[[ "$target_dir" == /* ]] || target_dir="$repo_root/$target_dir"
api_binary="$target_dir/debug/engram-http"
[[ -x "$api_binary" ]] || fail "built API binary is unavailable: $api_binary"
correction_demo_binary="$target_dir/debug/examples/engram-correction-demo"
[[ -x "$correction_demo_binary" ]] \
  || fail "built correction demo binary is unavailable: $correction_demo_binary"
vlm_proposal_demo_binary="$target_dir/debug/examples/engram-vlm-proposal-demo"
if (( mvp )); then
  [[ -x "$vlm_proposal_demo_binary" ]] \
    || fail "built VLM proposal demo binary is unavailable: $vlm_proposal_demo_binary"
fi
process_adapter_binary="$target_dir/debug/engram-process-adapter-fixture"
if (( process_pilot )); then
  [[ -x "$process_adapter_binary" ]] \
    || fail "built process adapter is unavailable: $process_adapter_binary"
fi

if ! "${docker_command[@]}" image inspect "$image" >/dev/null 2>&1; then
  "${docker_command[@]}" build --quiet --tag "$image" "$repo_root/db/container" \
    >/dev/null
fi

"${docker_command[@]}" run --detach --name "$container" \
  --env POSTGRES_DB=engram \
  --env POSTGRES_PASSWORD=postgres \
  --publish 127.0.0.1::5432 \
  --volume "$repo_root:/workspace:ro" \
  "$image" >/dev/null
container_created=1

postgres_ready=0
for (( attempt = 0; attempt < 600; attempt++ )); do
  if "${docker_command[@]}" exec "$container" psql \
      --no-psqlrc --username postgres --dbname engram \
      --command 'SELECT 1' >/dev/null 2>&1; then
    postgres_ready=1
    break
  fi
  sleep 0.05
done
(( postgres_ready )) || fail "PostgreSQL did not become ready within 30 seconds"

server_version="$("${docker_command[@]}" exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command 'SHOW server_version_num')"
[[ "$server_version" =~ ^18[0-9]{4}$ ]] \
  || fail "the disposable database is not PostgreSQL 18: $server_version"

binding="$("${docker_command[@]}" port "$container" 5432/tcp)"
[[ "$binding" =~ ^127\.0\.0\.1:([1-9][0-9]{0,4})$ ]] \
  || fail "unexpected PostgreSQL loopback binding: $binding"
postgres_port="${BASH_REMATCH[1]}"
validate_port PostgreSQL_port "$postgres_port"
database_url="postgresql://postgres:postgres@127.0.0.1:${postgres_port}/engram"
hub_database_url=postgresql://postgres:postgres@127.0.0.1:5432/engram

"${docker_command[@]}" exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - >/dev/null <<'SQL'
CREATE SCHEMA engram_meta;
CREATE TABLE engram_meta.schema_migrations (
  version integer PRIMARY KEY CHECK (version > 0),
  name text NOT NULL UNIQUE,
  checksum text NOT NULL,
  applied_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  applied_by name NOT NULL DEFAULT session_user,
  server_version integer NOT NULL DEFAULT current_setting('server_version_num')::integer
);
SQL

for migration in "$repo_root"/db/migrations/*.sql; do
  [[ -f "$migration" ]] || fail "no database migrations were found"
  "${docker_command[@]}" exec --interactive "$container" psql \
    --no-psqlrc --username postgres --dbname engram \
    --set ON_ERROR_STOP=1 --single-transaction --file - \
    < "$migration" >/dev/null
done

"${docker_command[@]}" exec --interactive "$container" psql \
  --no-psqlrc --username postgres --dbname engram --set ON_ERROR_STOP=1 \
  --file - \
  < "$repo_root/examples/ownership-transfer/bootstrap.sql" >/dev/null

if (( ! action_loop )); then
correction_json="$(
  ENGRAM_DEMO_DATABASE_URL="$database_url" \
    "$correction_demo_binary" \
    --database-url-env ENGRAM_DEMO_DATABASE_URL \
    --json
)" || fail "the canonical ownership seed and correction failed"

correction_receipt="$(
  printf '%s\n' "$correction_json" \
    | "${python_command[@]}" \
      "$repo_root/scripts/validate_ownership_correction_receipt.py"
)" || fail "unexpected ownership correction receipt"

IFS='|' read -r correction_status observed_correction_event \
  observed_correction_claim observed_target_claim observed_corrects_edge \
  _belief_id historical_recorded_as_of correction_trailing <<<"$correction_receipt"
[[ -z "${correction_trailing:-}" \
    && "$correction_status" == PROJECTED \
    && "$observed_correction_event" == "$correction_event_id" \
    && "$observed_correction_claim" == "$correction_claim_id" \
    && "$observed_target_claim" == "$alice_late_claim_id" \
    && "$observed_corrects_edge" == "$corrects_edge_id" ]] \
  || fail "unexpected ownership correction identity receipt"
[[ "$historical_recorded_as_of" =~ \
  ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{9}Z$ ]] \
  || fail "historical Claim record-time cut is unavailable"
else
subject_receipt="$(run_entity_cli entity-create \
  "$subject_id" object_instance ACTIVE 'Blue mug' HOUSEHOLD)"
alice_receipt="$(run_entity_cli entity-create \
  "$alice_id" person ACTIVE Alice HOUSEHOLD)"
bob_receipt="$(run_entity_cli entity-create \
  "$bob_id" person ACTIVE Bob HOUSEHOLD)"
[[ "$subject_receipt" == "ENTITY|$subject_id|object_instance|ACTIVE|Blue mug|HOUSEHOLD|household" \
    && "$alice_receipt" == "ENTITY|$alice_id|person|ACTIVE|Alice|HOUSEHOLD|household" \
    && "$bob_receipt" == "ENTITY|$bob_id|person|ACTIVE|Bob|HOUSEHOLD|household" ]] \
  || fail "unexpected Entity CLI receipt"

claims_json="$(
  ENGRAM_DEMO_DATABASE_URL="$database_url" \
    "$correction_demo_binary" \
    --database-url-env ENGRAM_DEMO_DATABASE_URL \
    --seed-claims-only \
    --json
)" || fail "the canonical ownership Claim seed failed"
claims_receipt="$("${python_command[@]}" - \
  "$claims_json" "$event_id" "$alice_claim_id" "$bob_claim_id" \
  "$alice_late_claim_id" "$supersedes_edge_id" <<'PY'
import json
import sys
from uuid import UUID

raw, *expected = sys.argv[1:]
try:
    receipt = json.loads(raw)
except json.JSONDecodeError as error:
    raise SystemExit("claims-only demo emitted invalid JSON") from error
fields = (
    "event_id",
    "alice_claim_id",
    "bob_claim_id",
    "late_claim_id",
    "supersedes_edge_id",
)
if not isinstance(receipt, dict) or set(receipt) != {*fields, "status"}:
    raise SystemExit("claims-only demo receipt has an unstable shape")
for field, expected_id in zip(fields, expected, strict=True):
    try:
        identifier = UUID(receipt[field])
    except (TypeError, ValueError) as error:
        raise SystemExit(f"claims-only demo emitted an invalid {field}") from error
    if identifier.version != 7 or str(identifier) != expected_id:
        raise SystemExit(f"claims-only demo emitted an unexpected {field}")
if receipt["status"] != "CANONICAL":
    raise SystemExit("claims-only demo did not seed canonical Claims")
print("|".join([*(receipt[field] for field in fields), receipt["status"]]))
PY
)" || fail "unexpected canonical ownership Claim receipt"
[[ "$claims_receipt" == \
  "$event_id|$alice_claim_id|$bob_claim_id|$alice_late_claim_id|$supersedes_edge_id|CANONICAL" ]] \
  || fail "unexpected canonical ownership Claim identity receipt"

seed_receipt="$("${docker_command[@]}" exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    CASE WHEN late.recorded_at > bob.recorded_at THEN 'LATE' ELSE 'NOT_LATE' END
  FROM engram.claims late, engram.claims bob
  WHERE late.claim_id = '$alice_late_claim_id' AND bob.claim_id = '$bob_claim_id'")"
[[ "$seed_receipt" == LATE ]] \
  || fail "late-arrival seed invariant failed: $seed_receipt"
fi

if (( mvp )); then
vlm_proposal_json="$(
  ENGRAM_DEMO_DATABASE_URL="$database_url" \
  ENGRAM_DEMO_EVIDENCE_ROOT="$evidence_root" \
    "$vlm_proposal_demo_binary" \
    --database-url-env ENGRAM_DEMO_DATABASE_URL \
    --evidence-root-env ENGRAM_DEMO_EVIDENCE_ROOT \
    --json
)" || fail "the recorded SmolVLM proposal ingest failed"
read -r vlm_first_ingest vlm_retry_ingest vlm_disposition \
  vlm_model_id vlm_observed_model_event_id vlm_claim_id \
  vlm_claim_status vlm_edge_id vlm_observed_source_event_id \
  vlm_observed_evidence_id vlm_evidence_ordinal vlm_belief_count \
  vlm_evidence_content_sha256 vlm_evidence_file_bytes \
  vlm_evidence_message_count \
  vlm_trailing < <(
  "${python_command[@]}" - \
    "$vlm_proposal_json" "$vlm_model_event_id" \
    "$vlm_source_event_id" "$vlm_evidence_id" <<'PY'
import json
import sys
from uuid import UUID

raw, expected_model_event, expected_source_event, expected_evidence = sys.argv[1:]
receipt = json.loads(raw)
expected_keys = {
    "belief_count",
    "claim_id",
    "claim_status",
    "disposition",
    "edge_id",
    "evidence_content_sha256",
    "evidence_file_bytes",
    "evidence_id",
    "evidence_message_count",
    "evidence_ordinal",
    "first_ingest",
    "model_event_id",
    "model_id",
    "retry_ingest",
    "source_event_id",
}
if not isinstance(receipt, dict) or set(receipt) != expected_keys:
    raise SystemExit("recorded VLM proposal receipt has an unstable shape")
for field in ("model_event_id", "source_event_id", "evidence_id", "claim_id", "edge_id"):
    identifier = UUID(receipt[field])
    if identifier.version != 7 or str(identifier) != receipt[field]:
        raise SystemExit(f"recorded VLM proposal emitted an invalid {field}")
if receipt["model_event_id"] != expected_model_event:
    raise SystemExit("recorded VLM proposal changed Model Event identity")
if receipt["source_event_id"] != expected_source_event:
    raise SystemExit("recorded VLM proposal changed source Event identity")
if receipt["evidence_id"] != expected_evidence:
    raise SystemExit("recorded VLM proposal changed Evidence identity")
if (
    not isinstance(receipt["evidence_content_sha256"], str)
    or len(receipt["evidence_content_sha256"]) != 64
    or any(character not in "0123456789abcdef" for character in receipt["evidence_content_sha256"])
    or not isinstance(receipt["evidence_file_bytes"], int)
    or receipt["evidence_file_bytes"] <= 0
    or receipt["evidence_message_count"] != 1
):
    raise SystemExit("recorded VLM proposal emitted invalid exact Evidence receipts")
print(
    receipt["first_ingest"],
    receipt["retry_ingest"],
    receipt["disposition"],
    receipt["model_id"],
    receipt["model_event_id"],
    receipt["claim_id"],
    receipt["claim_status"],
    receipt["edge_id"],
    receipt["source_event_id"],
    receipt["evidence_id"],
    receipt["evidence_ordinal"],
    receipt["belief_count"],
    receipt["evidence_content_sha256"],
    receipt["evidence_file_bytes"],
    receipt["evidence_message_count"],
)
PY
)
[[ -z "${vlm_trailing:-}" \
    && "$vlm_first_ingest" == ACCEPTED \
    && "$vlm_retry_ingest" == DUPLICATE \
    && "$vlm_disposition" == PROPOSED \
    && "$vlm_model_id" == smolvlm-local \
    && "$vlm_claim_status" == PROPOSED \
    && "$vlm_observed_model_event_id" == "$vlm_model_event_id" \
    && "$vlm_observed_source_event_id" == "$vlm_source_event_id" \
    && "$vlm_observed_evidence_id" == "$vlm_evidence_id" \
    && "$vlm_evidence_ordinal" == 0 \
    && "$vlm_belief_count" == 0 \
    && "$vlm_evidence_content_sha256" =~ ^[0-9a-f]{64}$ \
    && "$vlm_evidence_file_bytes" =~ ^[1-9][0-9]*$ \
    && "$vlm_evidence_message_count" == 1 ]] \
  || fail "unexpected recorded SmolVLM proposal receipt"
printf 'vlm_proposal=RECORDED_SMOLVLM_FIXTURE\n'
printf 'vlm_proposal_ingest=%s\n' "$vlm_first_ingest"
printf 'vlm_proposal_retry=%s\n' "$vlm_retry_ingest"
printf 'vlm_proposal_disposition=%s\n' "$vlm_disposition"
printf 'vlm_proposal_model_id=%s\n' "$vlm_model_id"
printf 'vlm_proposal_model_event_id=%s\n' "$vlm_model_event_id"
printf 'vlm_proposal_claim_id=%s\n' "$vlm_claim_id"
printf 'vlm_proposal_claim_status=%s\n' "$vlm_claim_status"
printf 'vlm_proposal_edge_id=%s\n' "$vlm_edge_id"
printf 'vlm_proposal_edge=DERIVED_FROM\n'
printf 'vlm_proposal_source_event_id=%s\n' "$vlm_source_event_id"
printf 'vlm_proposal_evidence_id=%s\n' "$vlm_evidence_id"
printf 'vlm_proposal_evidence_ordinal=%s\n' "$vlm_evidence_ordinal"
printf 'vlm_proposal_belief_count=%s\n' "$vlm_belief_count"
printf 'vlm_proposal_evidence_sha256=%s\n' "$vlm_evidence_content_sha256"
printf 'vlm_proposal_evidence_bytes=%s\n' "$vlm_evidence_file_bytes"
printf 'vlm_proposal_evidence_messages=%s\n' "$vlm_evidence_message_count"
printf 'vlm_proposal_evidence=EXACT_MCAP_VERIFIED\n'
fi

api_url="http://127.0.0.1:$api_port"
overview_url="http://127.0.0.1:$ui_port/"
ownership_url="http://127.0.0.1:$ui_port/app/ownership/"
event_url="http://127.0.0.1:$ui_port/app/events/"
models_url="http://127.0.0.1:$ui_port/app/models/"
proposals_url="http://127.0.0.1:$ui_port/app/proposals/"
decision_url="http://127.0.0.1:$ui_port/app/decisions/"
compiler_url="http://127.0.0.1:$ui_port/app/compiler/"
procedure_url="http://127.0.0.1:$ui_port/app/procedures/"
memory_allowed_privacy_classes=PERSONAL
if (( mvp )); then
  memory_allowed_privacy_classes=PERSONAL,SENSITIVE_PERSONAL
fi
api_environment=(
  "ENGRAM_DATABASE_URL=$database_url"
  "ENGRAM_TENANT_ID=$tenant_id"
  "ENGRAM_SITE_ID=$site_id"
  "ENGRAM_ACTOR_ID=$actor_id"
  "ENGRAM_PURPOSE=household"
  "ENGRAM_MEMORY_PRINCIPAL_ID=$memory_principal_id"
  "ENGRAM_MEMORY_ON_BEHALF_OF_ID=$memory_on_behalf_of_id"
  "ENGRAM_MEMORY_ALLOWED_PRIVACY_CLASSES=$memory_allowed_privacy_classes"
  "ENGRAM_LOCAL_MEMORY_CAPABILITY=$memory_inspector_capability"
  "ENGRAM_ASSESSMENT_CAPABILITY_TOKEN=$assessment_capability"
  "ENGRAM_ASSESSMENT_CAPABILITY_POLICY_VERSION=$assessment_policy_version"
  "ENGRAM_ASSESSMENT_CAPABILITY_EXPIRES_AT=$assessment_capability_expires_at"
  "ENGRAM_ASSESSMENT_HISTORY_CURSOR_KEY=$assessment_history_cursor_key"
)
if (( mvp )); then
  api_environment+=(
    "ENGRAM_LOCAL_EVIDENCE_CAPABILITY=$evidence_inspector_capability"
  )
fi
if (( process_pilot )); then
  api_environment+=(
    "ENGRAM_PROCEDURE_ADAPTER_PROGRAM=$process_adapter_binary"
    "ENGRAM_PROCEDURE_ADAPTER_ID=engram-sim/process-fixture"
    "ENGRAM_PROCEDURE_ADAPTER_VERSION=v4"
    "ENGRAM_PROCEDURE_ADAPTER_TIMEOUT_MS=10000"
    "ENGRAM_PROCEDURE_ADAPTER_JOURNAL_PATH=$demo_dir/process-adapter-journal.sqlite"
  )
fi
start_api() {
  local assessment_store="$1"
  local -a assessment_environment=("ENGRAM_ASSESSMENT_STORE=$assessment_store")
  local -a evidence_arguments=(--evidence-root "$evidence_root")
  if (( mvp )); then
    evidence_arguments+=(
      --evidence-catalog "$evidence_root/inspector-catalog.json"
    )
  fi
  if [[ "$assessment_store" == sqlite ]]; then
    assessment_environment+=(
      "ENGRAM_ASSESSMENT_SQLITE_PATH=$demo_dir/assessments.sqlite"
    )
  fi
  env "${api_environment[@]}" "${assessment_environment[@]}" \
      "$api_binary" \
      --listen "127.0.0.1:$api_port" \
      --database "$database" \
      "${evidence_arguments[@]}" \
      >"$demo_dir/api.log" 2>&1 &
  api_pid=$!
  wait_for_listener \
    "the ownership API" "$api_pid" "$demo_dir/api.log" "listening=$api_url"
}

start_api postgres

"${python_command[@]}" - "$ui_port" "$repo_root/ui/inspector" \
  >"$demo_dir/inspector.log" 2>&1 <<'PY' &
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

port, root = sys.argv[1:]
handler = partial(SimpleHTTPRequestHandler, directory=root)
server = ThreadingHTTPServer(("127.0.0.1", int(port)), handler)
print(f"listening=http://127.0.0.1:{port}/app/ownership/", flush=True)
server.serve_forever()
PY
ui_pid=$!

wait_for_listener \
  "the Inspector server" "$ui_pid" "$demo_dir/inspector.log" \
  "listening=$ownership_url"

if (( mvp )); then
  probe_vlm_proposal
fi

if (( action_loop )); then
"${python_command[@]}" - \
  "$api_url" "$overview_url" "$ownership_url" "$event_url" "$decision_url" \
  "$compiler_url" "$procedure_url" \
  "$subject_id" \
  "$alice_id" "$bob_id" "$alice_claim_id" "$bob_claim_id" \
  "$alice_late_claim_id" \
  "$event_id" "$memory_inspector_capability" "$memory_task_id" "$world_at" \
  "$action_loop" "$product_spine" \
  "$two_robot_pilot" "$process_pilot" \
  "$demo_dir/action-receipt.json" \
  "$demo_dir/process-adapter-journal.sqlite" \
  "${docker_command[0]}" "$container" <<'PY'
import json
import sqlite3
import subprocess
import sys
import time
from urllib.error import HTTPError
from urllib.request import ProxyHandler, Request, build_opener
from uuid import UUID

(
    api_url,
    overview_url,
    ownership_url,
    event_url,
    decision_url,
    compiler_url,
    procedure_url,
    subject_id,
    alice_id,
    bob_id,
    alice_claim_id,
    bob_claim_id,
    alice_late_claim_id,
    event_id,
    memory_inspector_capability,
    memory_task_id,
    world_at,
    action_loop,
    product_spine,
    two_robot_pilot,
    process_pilot,
    action_receipt_path,
    process_journal_path,
    docker_program,
    container_name,
) = sys.argv[1:]
opener = build_opener(ProxyHandler({}))


def open_request(request):
    try:
        with opener.open(request, timeout=3) as response:
            return response.status, response.read()
    except HTTPError as response:
        return response.code, response.read()


def request_json(request):
    status, body = open_request(request)
    if status != 200:
        raise RuntimeError(f"{request.full_url} returned HTTP {status}: {body!r}")
    return json.loads(body)


def post_json(path, body, expected_status=200):
    status, raw = open_request(
        Request(
            f"{api_url}{path}",
            data=json.dumps(body, separators=(",", ":")).encode(),
            headers={"Accept": "application/json", "Content-Type": "application/json"},
            method="POST",
        )
    )
    payload = json.loads(raw)
    if status != expected_status:
        raise RuntimeError(f"{path} returned HTTP {status}: {payload!r}")
    return status, payload


last_error = None
for _ in range(120):
    try:
        health = request_json(Request(f"{api_url}/healthz"))
        if health == {"status": "ok"}:
            break
    except Exception as error:
        last_error = error
    time.sleep(0.05)
else:
    raise RuntimeError(f"API did not become healthy: {last_error}")

request_wire = json.dumps(
    {"subject_entity_id": subject_id, "world_at": world_at},
    separators=(",", ":"),
).encode()
post = lambda: request_json(
    Request(
        f"{api_url}/v1/ownership:project",
        data=request_wire,
        headers={"Accept": "application/json", "Content-Type": "application/json"},
        method="POST",
    )
)
projected = post()
current = request_json(
    Request(f"{api_url}/v1/ownership/{subject_id}", headers={"Accept": "application/json"})
)
replay = post()

assert projected["outcome"] == "PROJECTED", projected
assert current["outcome"] == "CURRENT", current
assert replay["outcome"] == "UNCHANGED", replay
assert projected["subject"] == {
    "entity_id": subject_id,
    "display_name": "Blue mug",
    "status": "ACTIVE",
}, projected["subject"]
assert projected["belief"]["selected_owner"] == {
    "entity_id": bob_id,
    "display_name": "Bob",
}, projected["belief"]
assert projected["belief"]["probability"] == 0.9, projected["belief"]
assert [step["selected_owner"]["entity_id"] for step in projected["history"]] == [
    alice_id,
    bob_id,
], projected["history"]
assert projected["history"][0]["supporting_claim_ids"] == [
    alice_claim_id,
    alice_late_claim_id,
]
assert projected["history"][1]["supporting_claim_ids"] == [bob_claim_id]

claims = {claim["claim_id"]: claim for claim in projected["claims"]}
assert set(claims) == {alice_claim_id, bob_claim_id, alice_late_claim_id}, claims
alice = claims[alice_claim_id]
bob = claims[bob_claim_id]
alice_late = claims[alice_late_claim_id]
assert alice["owner"] == {"entity_id": alice_id, "display_name": "Alice"}, alice
assert alice_late["owner"] == {
    "entity_id": alice_id,
    "display_name": "Alice",
}, alice_late
assert bob["owner"] == {"entity_id": bob_id, "display_name": "Bob"}, bob
assert alice_late["recorded_at"] > bob["recorded_at"], (alice_late, bob)
assert alice["source_event_id"] == alice_late["source_event_id"] == event_id
assert bob["source_event_id"] == event_id
assert "SUPERSEDED_AT_LATER_WORLD_TIME" in alice["reason_codes"], alice
assert "VALID_OWNERSHIP_TRANSFER" in bob["reason_codes"], bob

event_detail = request_json(
    Request(
        f"{api_url}/v1/events/{event_id}",
        headers={
            "Accept": "application/json",
            "X-Engram-Memory-Capability": memory_inspector_capability,
        },
    )
)
assert event_detail["contract_version"] == "engram.inspector-event-detail/draft-v1"
assert event_detail["authority_evaluated"] is False
assert event_detail["access_profile"] == "engram.local-memory-inspector-capability/v1"
assert event_detail["rerun_available"] is False
assert event_detail["event"]["event_id"] == event_id
assert event_detail["event"]["event_type"] == "engram.prototype.ownership_transfer"
assert len(event_detail["event"]["content_hash"]) == 64
assert event_detail["event"]["signature"]["algorithm"] == "Ed25519"
assert event_detail["event"]["evidence_refs"] == []
print("event_inspector=SIGNED_SOURCE_EVENT_WITH_CLAIM_LINEAGE")

projected_without_outcome = dict(projected)
projected_without_outcome.pop("outcome")
for candidate in (current, replay):
    candidate_without_outcome = dict(candidate)
    candidate_without_outcome.pop("outcome")
    assert candidate_without_outcome == projected_without_outcome, candidate

overview_status, overview_body = open_request(Request(overview_url))
ownership_status, ownership_body = open_request(Request(ownership_url))
event_status, event_body = open_request(Request(event_url))
assert overview_status == ownership_status == event_status == 200
assert b"Every choice traceable" in overview_body
assert b"Engram" in ownership_body and b"Engram" in event_body

if action_loop == "1":
    decision_ui_status, decision_ui_body = open_request(Request(decision_url))
    assert decision_ui_status == 200
    assert b"Should this robot act on this memory now?" in decision_ui_body
    assert b"Procedure robot" in decision_ui_body

if product_spine == "1":
    compiler_ui_status, compiler_ui_body = open_request(Request(compiler_url))
    procedure_ui_status, procedure_ui_body = open_request(Request(procedure_url))
    assert compiler_ui_status == procedure_ui_status == 200
    assert b"One snapshot" in compiler_ui_body
    assert b"Procedure reuse" in procedure_ui_body

    memory_compile_status, compiled = post_json(
        "/v1/memory:compile",
        {
            "task_id": memory_task_id,
            "entity_hints": [subject_id],
            "predicates": ["owned_by"],
            "world_at": world_at,
            "max_items": 20,
            "max_text_bytes": 65536,
            "formats": [
                "STRUCTURED",
                "PLANNER_TEXT",
                "BEHAVIOR_TREE_BLACKBOARD",
            ],
        },
    )
    memory_replay_status, compiled_replay = post_json(
        "/v1/memory:compile",
        {
            "task_id": memory_task_id,
            "entity_hints": [subject_id],
            "predicates": ["owned_by"],
            "world_at": world_at,
            "max_items": 20,
            "max_text_bytes": 65536,
            "formats": [
                "STRUCTURED",
                "PLANNER_TEXT",
                "BEHAVIOR_TREE_BLACKBOARD",
            ],
        },
    )
    assert compiled_replay == compiled
    assert UUID(compiled["query_id"]).version == 7
    assert compiled["task_id"] == memory_task_id
    assert compiled["compiler_version"] == "engram-compiler/prototype-v0"
    assert compiled["consumer_id"] == "engram-http/owned-by-planner-v0"
    assert compiled["snapshot_version"].startswith("pg-current/blake3:")
    assert compiled["omissions"] == []
    assert compiled["structured"]["conflicts"] == []
    assert compiled["structured"]["unknowns"] == []
    assert len(compiled["structured"]["beliefs"]) == 1
    memory_belief = compiled["structured"]["beliefs"][0]
    assert memory_belief["subject_entity_id"] == subject_id
    assert memory_belief["predicate"] == "owned_by"
    assert memory_belief["candidate_value"] == {
        "type": "ENTITY",
        "value": bob_id,
    }
    assert memory_belief["status"] == "PROVISIONAL"
    assert memory_belief["actionability"]["memory_actionable"] is True
    assert memory_belief["actionability"]["current_authority_still_required"] is True
    assert memory_belief["supporting_claim_ids"] == [bob_claim_id]
    memory_key = f"memory.{subject_id}.owned_by"
    assert compiled["blackboard"]["entries"][memory_key]["belief_id"] == memory_belief["belief_id"]
    assert "Blue mug" in compiled["planner_text"]
    assert "Bob" in compiled["planner_text"]

if two_robot_pilot == "1":
    procedure_ui_status, procedure_ui_body = open_request(Request(procedure_url))
    assert procedure_ui_status == 200
    assert b"LIVE PROCEDURE RUN" in procedure_ui_body

if two_robot_pilot == "1":
    expected_adapter_id = (
        "engram-sim/process-fixture"
        if process_pilot == "1"
        else "engram-sim/in-process"
    )
    expected_capability = (
        "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT"
        if process_pilot == "1"
        else "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT"
    )
    expected_adapter_version = "v4" if process_pilot == "1" else "v0"
    pilot_runs = []
    for robot_id, key in (
        ("robot_a", "two-robot-pilot-a"),
        ("robot_b", "two-robot-pilot-b"),
    ):
        evaluate_status, evaluated = post_json(
            "/v1/action-proposals:evaluate",
            {
                "subject_entity_id": subject_id,
                "intended_recipient_id": bob_id,
                "action": "put_away_personal_item",
                "robot_id": robot_id,
                "repairs": {"inspect": True, "ask_authorized_person": True},
            },
        )
        proposal = evaluated["proposal"]
        decision = evaluated["decision"]
        assert UUID(proposal["proposal_id"]).version == 7
        assert UUID(decision["decision_id"]).version == 7
        assert proposal["action"] == "put_away_personal_item"
        execution_target = proposal["execution_target"]
        assert execution_target["procedure_id"] == "put_away_personal_item"
        assert execution_target["procedure_version"] == "7"
        assert len(execution_target["source_procedure_hash"]) == 64
        assert len(execution_target["binding_hash"]) == 64
        assert execution_target["robot_id"] == robot_id
        assert execution_target["robot_manifest_version"] in {
            "manifest-a3",
            "manifest-b9",
        }
        assert execution_target["adapter_id"] == expected_adapter_id
        assert execution_target["adapter_version"] == expected_adapter_version
        assert decision["final_decision"] == "USE"
        assert decision["stages"]["policy"] == "ALLOW"
        assert decision["stages"]["authority"] == "VALID"
        assert decision["authority_epoch"] == "1"
        assert decision["policy_version"]["version"] == "v1"
        assert decision["belief"]["selected_owner"] == bob_id

        if robot_id == "robot_a":
            cross_embodiment_status, cross_embodiment = post_json(
                "/v1/procedure-runs:execute",
                {
                    "proposal_id": proposal["proposal_id"],
                    "decision_id": decision["decision_id"],
                    "robot_id": "robot_b",
                    "idempotency_key": "two-robot-pilot-a-wrong-target",
                },
                expected_status=400,
            )
            assert cross_embodiment["error"]["code"] == "ENGRAM_INVALID_ARGUMENT"
            assert cross_embodiment["error"]["retryable"] is False

        execute_status, run = post_json(
            "/v1/procedure-runs:execute",
            {
                "proposal_id": proposal["proposal_id"],
                "decision_id": decision["decision_id"],
                "robot_id": robot_id,
                "idempotency_key": key,
            },
        )
        assert run["capability"] == expected_capability
        assert run["replayed"] is False
        assert run["runtime_replayed"] is False
        assert run["idempotency_key"] == key
        assert run["proposal_id"] == proposal["proposal_id"]
        assert run["decision_id"] == decision["decision_id"]
        assert UUID(run["execution_id"]).version == 7
        assert run["procedure_id"] == "put_away_personal_item"
        assert run["procedure_version"] == "7"
        assert len(run["source_procedure_hash"]) == 64
        assert run["robot_id"] == robot_id
        assert run["adapter_id"] == expected_adapter_id
        assert run["adapter_version"] == expected_adapter_version
        assert len(run["binding_hash"]) == 64
        for target_field in (
            "procedure_id",
            "procedure_version",
            "source_procedure_hash",
            "binding_hash",
            "robot_id",
            "robot_manifest_version",
            "adapter_id",
            "adapter_version",
        ):
            assert run[target_field] == execution_target[target_field]
        assert run["status"] == "SUCCEEDED"
        assert run["outcome"]["status"] == "SUCCEEDED"
        assert UUID(run["outcome"]["outcome_id"]).version == 7
        assert run["outcome"]["started_at"] <= run["outcome"]["ended_at"]
        assert [step["sequence"] for step in run["steps"]] == [1, 2, 3, 4]
        assert [step["slot"] for step in run["steps"]] == [
            "inspect_item",
            "grasp",
            "navigate",
            "place",
        ]
        assert run["outcome"]["observed_effects"] == [
            "identity_verified($item)",
            "held($item)",
            "robot_at($destination)",
            "located_in($item,$destination)",
        ]
        if process_pilot == "1":
            expected_evidence_refs = [
                f"fixture://{run['execution_id']}/{robot_id}/inspect_item/1",
                f"fixture://{run['execution_id']}/{robot_id}/grasp/{2 if robot_id == 'robot_b' else 1}",
                f"fixture://{run['execution_id']}/{robot_id}/navigate/1",
                f"fixture://{run['execution_id']}/{robot_id}/place/1",
            ]
            assert run["outcome"]["evidence_refs"] == expected_evidence_refs
        else:
            assert run["outcome"]["evidence_refs"] == []
        pilot_runs.append((evaluate_status, execute_status, proposal, decision, run))

    (
        pilot_a_evaluate_status,
        pilot_a_execute_status,
        pilot_a_proposal,
        pilot_a_decision,
        pilot_a_run,
    ), (
        pilot_b_evaluate_status,
        pilot_b_execute_status,
        pilot_b_proposal,
        pilot_b_decision,
        pilot_b_run,
    ) = pilot_runs
    assert pilot_a_run["source_procedure_hash"] == pilot_b_run["source_procedure_hash"]
    assert pilot_a_run["binding_hash"] != pilot_b_run["binding_hash"]
    assert pilot_a_run["robot_manifest_version"] != pilot_b_run["robot_manifest_version"]
    assert pilot_a_run["adapter_id"] == pilot_b_run["adapter_id"]
    assert pilot_a_run["adapter_version"] == pilot_b_run["adapter_version"]
    if process_pilot == "1":
        with sqlite3.connect(
            f"file:{process_journal_path}?mode=ro", uri=True
        ) as runtime_journal:
            for completed_key in ("two-robot-pilot-a", "two-robot-pilot-b"):
                completed_progress = [
                    json.loads(event_json)
                    for (event_json,) in runtime_journal.execute(
                        """SELECT event_json FROM process_run_progress_events
                           WHERE idempotency_key = ?1 ORDER BY event_sequence""",
                        (completed_key,),
                    )
                ]
                (completed_report_json,) = runtime_journal.execute(
                    """SELECT report_json FROM process_run_reports
                       WHERE idempotency_key = ?1""",
                    (completed_key,),
                ).fetchone()
                assert json.loads(completed_report_json)["events"] == completed_progress
                assert completed_progress
    assert [step["skill_id"] for step in pilot_a_run["steps"]] == [
        "rgb_inspect",
        "parallel_jaw_grasp",
        "differential_drive_nav",
        "parallel_jaw_place",
    ]
    assert [step["skill_id"] for step in pilot_b_run["steps"]] == [
        "depth_inspect",
        "vacuum_pick",
        "omni_nav",
        "vacuum_release",
    ]
    assert all(step["recovery"] is None for step in pilot_a_run["steps"])
    pilot_b_grasp = pilot_b_run["steps"][1]
    assert pilot_b_grasp["status"] == "RECOVERED"
    assert pilot_b_grasp["checkpoint"] == "held($item)"
    assert pilot_b_grasp["recovery"] == {
        "failure_code": "GRASP_FAILED",
        "action": "alternative_grasp",
        "attempt": 1,
        "bounded": True,
    }

    pilot_b_replay_status, pilot_b_replayed = post_json(
        "/v1/procedure-runs:execute",
        {
            "proposal_id": pilot_b_proposal["proposal_id"],
            "decision_id": pilot_b_decision["decision_id"],
            "robot_id": "robot_b",
            "idempotency_key": "two-robot-pilot-b",
        },
    )
    expected_replay = dict(pilot_b_run)
    expected_replay["replayed"] = True
    assert pilot_b_replayed == expected_replay

    pilot_b_alternate_key_status, pilot_b_alternate_key = post_json(
        "/v1/procedure-runs:execute",
        {
            "proposal_id": pilot_b_proposal["proposal_id"],
            "decision_id": pilot_b_decision["decision_id"],
            "robot_id": "robot_b",
            "idempotency_key": "two-robot-pilot-b-alternate",
        },
        expected_status=409,
    )
    alternate_error = pilot_b_alternate_key["error"]
    assert alternate_error["code"] == "ENGRAM_IDEMPOTENCY_CONFLICT"
    assert alternate_error["retryable"] is False
    assert alternate_error["related_object_ids"] == ["two-robot-pilot-b-alternate"]

    if process_pilot == "1":
        recovery_evaluate_status, recovery_evaluated = post_json(
            "/v1/action-proposals:evaluate",
            {
                "subject_entity_id": subject_id,
                "intended_recipient_id": bob_id,
                "action": "put_away_personal_item",
                "robot_id": "robot_a",
                "repairs": {"inspect": True, "ask_authorized_person": True},
            },
        )
        recovery_proposal = recovery_evaluated["proposal"]
        recovery_decision = recovery_evaluated["decision"]
        assert recovery_decision["final_decision"] == "USE"
        recovery_target = recovery_proposal["execution_target"]
        assert recovery_target["robot_id"] == "robot_a"
        assert recovery_target["adapter_id"] == "engram-sim/process-fixture"
        recovery_request = {
            "proposal_id": recovery_proposal["proposal_id"],
            "decision_id": recovery_decision["decision_id"],
            "robot_id": "robot_a",
            "idempotency_key": "process-exit-after-complete",
        }

        recovery_pending_status, recovery_pending = post_json(
            "/v1/procedure-runs:execute",
            recovery_request,
            expected_status=503,
        )
        recovery_error = recovery_pending["error"]
        assert recovery_error["code"] == "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED"
        assert recovery_error["retryable"] is True
        assert len(recovery_error["related_object_ids"]) == 1
        recovery_execution_id = recovery_error["related_object_ids"][0]
        assert UUID(recovery_execution_id).version == 7

        recovery_execute_status, recovery_run = post_json(
            "/v1/procedure-runs:execute",
            recovery_request,
        )
        assert recovery_run["capability"] == expected_capability
        assert recovery_run["replayed"] is False
        assert recovery_run["runtime_replayed"] is True
        assert recovery_run["execution_id"] == recovery_execution_id
        assert recovery_run["proposal_id"] == recovery_proposal["proposal_id"]
        assert recovery_run["decision_id"] == recovery_decision["decision_id"]
        assert recovery_run["idempotency_key"] == "process-exit-after-complete"
        assert recovery_run["status"] == "SUCCEEDED"
        assert recovery_run["outcome"]["status"] == "SUCCEEDED"
        for target_field in (
            "procedure_id",
            "procedure_version",
            "source_procedure_hash",
            "binding_hash",
            "robot_id",
            "robot_manifest_version",
            "adapter_id",
            "adapter_version",
        ):
            assert recovery_run[target_field] == recovery_target[target_field]
        assert recovery_run["outcome"]["evidence_refs"] == [
            f"fixture://{recovery_execution_id}/robot_a/inspect_item/1",
            f"fixture://{recovery_execution_id}/robot_a/grasp/1",
            f"fixture://{recovery_execution_id}/robot_a/navigate/1",
            f"fixture://{recovery_execution_id}/robot_a/place/1",
        ]

        recovery_replay_status, recovery_replayed = post_json(
            "/v1/procedure-runs:execute",
            recovery_request,
        )
        expected_recovery_replay = dict(recovery_run)
        expected_recovery_replay["replayed"] = True
        assert recovery_replayed == expected_recovery_replay
        assert recovery_replayed["runtime_replayed"] is True

        with sqlite3.connect(
            f"file:{process_journal_path}?mode=ro", uri=True
        ) as runtime_journal:
            journal_counts = runtime_journal.execute(
                """SELECT
                    (SELECT count(*) FROM process_run_reservations
                     WHERE idempotency_key = ?1),
                    (SELECT count(*) FROM process_run_reports
                     WHERE idempotency_key = ?1),
                    (SELECT count(*) FROM process_run_reservations),
                    (SELECT count(*) FROM process_run_reports),
                    (SELECT execution_id FROM process_run_reservations
                     WHERE idempotency_key = ?1)""",
                ("process-exit-after-complete",),
            ).fetchone()
        assert journal_counts == (1, 1, 3, 3, recovery_execution_id)

        cancel_evaluate_status, cancel_evaluated = post_json(
            "/v1/action-proposals:evaluate",
            {
                "subject_entity_id": subject_id,
                "intended_recipient_id": bob_id,
                "action": "put_away_personal_item",
                "robot_id": "robot_b",
                "repairs": {"inspect": True, "ask_authorized_person": True},
            },
        )
        cancel_proposal = cancel_evaluated["proposal"]
        cancel_decision = cancel_evaluated["decision"]
        assert UUID(cancel_proposal["proposal_id"]).version == 7
        assert UUID(cancel_decision["decision_id"]).version == 7
        assert cancel_decision["final_decision"] == "USE"
        cancel_target = cancel_proposal["execution_target"]
        assert cancel_target["robot_id"] == "robot_b"
        assert cancel_target["adapter_id"] == "engram-sim/process-fixture"
        assert cancel_target["adapter_version"] == "v4"
        cancel_execute_request = {
            "proposal_id": cancel_proposal["proposal_id"],
            "decision_id": cancel_decision["decision_id"],
            "robot_id": "robot_b",
            "idempotency_key": "process-exit-after-durable-prefix",
        }

        cancel_pending_status, cancel_pending = post_json(
            "/v1/procedure-runs:execute",
            cancel_execute_request,
            expected_status=503,
        )
        cancel_pending_error = cancel_pending["error"]
        assert cancel_pending_error["code"] == "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED"
        assert cancel_pending_error["retryable"] is True
        assert len(cancel_pending_error["related_object_ids"]) == 1
        cancel_execution_id = cancel_pending_error["related_object_ids"][0]
        assert UUID(cancel_execution_id).version == 7

        with sqlite3.connect(
            f"file:{process_journal_path}?mode=ro", uri=True
        ) as runtime_journal:
            durable_prefix_rows = runtime_journal.execute(
                """SELECT event_sequence, event_json
                   FROM process_run_progress_events
                   WHERE idempotency_key = ?1 ORDER BY event_sequence""",
                ("process-exit-after-durable-prefix",),
            ).fetchall()
            (durable_prefix_report_count,) = runtime_journal.execute(
                """SELECT count(*) FROM process_run_reports
                   WHERE idempotency_key = ?1""",
                ("process-exit-after-durable-prefix",),
            ).fetchone()
        assert [sequence for sequence, _ in durable_prefix_rows] == [1, 2, 3, 4]
        assert durable_prefix_report_count == 0
        durable_prefix_events = [
            json.loads(event_json) for _, event_json in durable_prefix_rows
        ]

        progress_status, running_progress = post_json(
            "/v1/procedure-runs:reconnect",
            {"execution_id": cancel_execution_id, "after_cursor": "0"},
        )
        assert running_progress["execution_id"] == cancel_execution_id
        running_state = running_progress["state"]
        assert running_state["kind"] == "RUNNING"
        assert running_state["cursor"] == "1"
        assert "receipt" not in running_state
        assert "outcome" not in running_state
        active_progress = running_state["progress"]
        assert active_progress["source"] == "ROBOT_LOCAL"
        assert active_progress["provisional"] is True
        assert active_progress["version"] == "4"
        progress_items = active_progress["items"]
        assert [item["sequence"] for item in progress_items] == list(
            range(1, len(progress_items) + 1)
        )
        assert [item["kind"] for item in progress_items] == [
            "STEP",
            "STEP",
            "RECOVERY",
            "STEP",
            "CHECKPOINT",
        ]
        progress_steps = [item for item in progress_items if item["kind"] == "STEP"]
        assert [item["slot"] for item in progress_steps] == [
            "inspect_item",
            "grasp",
            "grasp",
        ]
        assert [item["attempt"] for item in progress_steps] == [1, 1, 2]
        assert [item["succeeded"] for item in progress_steps] == [True, False, True]
        assert [
            effect
            for item in progress_steps
            for effect in item["observed_effects"]
        ] == ["identity_verified($item)", "held($item)"]
        assert [
            evidence_ref
            for item in progress_steps
            for evidence_ref in item["evidence_refs"]
        ] == [
            f"fixture://{cancel_execution_id}/robot_b/inspect_item/1",
            f"fixture://{cancel_execution_id}/robot_b/grasp/2",
        ]
        assert progress_items[-1] == {
            "kind": "CHECKPOINT",
            "sequence": 5,
            "after_slot": "grasp",
            "expected_effect": "held($item)",
            "passed": True,
        }

        cancel_request_id = "01989abc-0000-7000-8000-000000000640"
        assert str(UUID(cancel_request_id)) == cancel_request_id
        cancel_request = {
            "execution_id": cancel_execution_id,
            "cancel_request_id": cancel_request_id,
            "reason": "operator_requested",
        }
        cancel_status, cancel_requested = post_json(
            "/v1/procedure-runs:cancel",
            cancel_request,
        )
        assert cancel_requested["execution_id"] == cancel_execution_id
        cancel_state = cancel_requested["state"]
        assert cancel_state["kind"] == "CANCEL_REQUESTED"
        assert cancel_state["cursor"] == "2"
        assert cancel_state["cancel_request_id"] == cancel_request_id
        assert cancel_state["progress"] == active_progress
        assert "receipt" not in cancel_state
        assert "outcome" not in cancel_state
        with sqlite3.connect(
            f"file:{process_journal_path}?mode=ro", uri=True
        ) as runtime_journal:
            pre_stop_journal = runtime_journal.execute(
                """SELECT
                    (SELECT count(*) FROM process_run_progress_events
                     WHERE idempotency_key = ?1),
                    (SELECT count(*) FROM process_run_reports
                     WHERE idempotency_key = ?1),
                    (SELECT count(*) FROM process_run_cancellations
                     WHERE idempotency_key = ?1),
                    (SELECT count(*) FROM process_run_lifecycle_events
                     WHERE idempotency_key = ?1),
                    (SELECT group_concat(kind, ',') FROM (
                        SELECT kind FROM process_run_lifecycle_events
                        WHERE idempotency_key = ?1 ORDER BY sequence
                    ))""",
                ("process-exit-after-durable-prefix",),
            ).fetchone()
        assert pre_stop_journal == (
            4,
            0,
            1,
            2,
            "STARTED,STOP_REQUESTED",
        )
        pre_stop_central = subprocess.run(
            [
                docker_program,
                "exec",
                container_name,
                "psql",
                "--no-psqlrc",
                "--tuples-only",
                "--no-align",
                "--username",
                "postgres",
                "--dbname",
                "engram",
                "--command",
                f"""SELECT
                    (SELECT count(*) FROM engram.procedure_run_cancel_requests
                     WHERE cancel_request_id = '{cancel_request_id}'
                       AND execution_id = '{cancel_execution_id}')::text || '|' ||
                    (SELECT count(*) FROM engram.procedure_run_receipts
                     WHERE execution_id = '{cancel_execution_id}')::text || '|' ||
                    (SELECT count(*) FROM engram.action_outcomes
                     WHERE action_proposal_id = '{cancel_proposal['proposal_id']}'
                       AND decision_id = '{cancel_decision['decision_id']}')::text""",
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        assert pre_stop_central == "1|0|0"

        reconnect_status, reconnected = post_json(
            "/v1/procedure-runs:reconnect",
            {"execution_id": cancel_execution_id, "after_cursor": "2"},
        )
        assert reconnected["execution_id"] == cancel_execution_id
        assert reconnected["state"]["kind"] == "TERMINAL"
        assert reconnected["state"]["cursor"] == "3"
        assert reconnected["state"]["cancel_request_id"] == cancel_request_id
        cancel_run = reconnected["state"]["receipt"]
        assert cancel_run["execution_id"] == cancel_execution_id
        assert cancel_run["proposal_id"] == cancel_proposal["proposal_id"]
        assert cancel_run["decision_id"] == cancel_decision["decision_id"]
        assert cancel_run["idempotency_key"] == "process-exit-after-durable-prefix"
        assert cancel_run["robot_id"] == "robot_b"
        assert cancel_run["status"] == "CANCELLED"
        assert cancel_run["outcome"]["status"] == "CANCELLED"
        for target_field in (
            "procedure_id",
            "procedure_version",
            "source_procedure_hash",
            "binding_hash",
            "robot_id",
            "robot_manifest_version",
            "adapter_id",
            "adapter_version",
        ):
            assert cancel_run[target_field] == cancel_target[target_field]
        assert cancel_run["outcome"]["observed_effects"] == [
            "identity_verified($item)",
            "held($item)",
        ]
        assert cancel_run["outcome"]["evidence_refs"] == [
            f"fixture://{cancel_execution_id}/robot_b/inspect_item/1",
            f"fixture://{cancel_execution_id}/robot_b/grasp/2",
            f"fixture://{cancel_execution_id}/robot_b/safe-stop/{cancel_request_id}"
        ]
        operator_projection = cancel_run["operator_projection"]
        assert operator_projection["schema_version"] == 1
        assert operator_projection["revision"] == 0
        assert operator_projection["termination"] == {
            "kind": "SAFE_STOPPED",
            "cancellation_id": cancel_request_id,
            "evidence_ref": (
                f"fixture://{cancel_execution_id}/robot_b/safe-stop/"
                f"{cancel_request_id}"
            ),
        }
        assert operator_projection["effect_verdict_at_termination"] == "UNKNOWN"
        assert operator_projection["effects"] == [
            {
                "sequence": 1,
                "effect": "identity_verified($item)",
                "expected": True,
                "verdict": "ACHIEVED",
                "reason_code": "EXPECTED_EFFECT_OBSERVED",
                "evidence_refs": [
                    f"fixture://{cancel_execution_id}/robot_b/inspect_item/1"
                ],
            },
            {
                "sequence": 2,
                "effect": "held($item)",
                "expected": True,
                "verdict": "ACHIEVED",
                "reason_code": "EXPECTED_EFFECT_OBSERVED",
                "evidence_refs": [
                    f"fixture://{cancel_execution_id}/robot_b/grasp/2"
                ],
            },
            {
                "sequence": 3,
                "effect": "robot_at($destination)",
                "expected": True,
                "verdict": "UNKNOWN",
                "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                "evidence_refs": [],
            },
            {
                "sequence": 4,
                "effect": "located_in($item,$destination)",
                "expected": True,
                "verdict": "UNKNOWN",
                "reason_code": "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
                "evidence_refs": [],
            },
        ]
        assert operator_projection["compensation"] == {
            "needed": "UNKNOWN",
            "reason_codes": [
                "ACHIEVED_EFFECTS_REMAIN",
                "EFFECTS_UNRESOLVED",
                "NO_COMPENSATION_POLICY_DECISION",
            ],
            "action_authorized": False,
        }
        assert operator_projection["late_evidence"] == {
            "apply_as": "APPEND_AND_REPROJECT",
            "fresh_authorization_required": True,
            "may_change": [
                "EFFECT_VERDICTS",
                "COMPENSATION_NEEDED",
                "CURRENT_ASSURANCE",
            ],
            "cannot_change": [
                "ACTION_OUTCOME_STATUS",
                "EXECUTION_HISTORY",
                "RECORDED_TERMINATION",
            ],
        }
        assert [step["status"] for step in cancel_run["steps"]] == [
            "SUCCEEDED",
            "RECOVERED",
            "CANCELLED",
            "CANCELLED",
        ]
        assert cancel_run["steps"][0]["observed_effects"] == [
            "identity_verified($item)"
        ]
        assert cancel_run["steps"][1]["observed_effects"] == ["held($item)"]
        assert cancel_run["steps"][1]["checkpoint"] == "held($item)"

        with sqlite3.connect(
            f"file:{process_journal_path}?mode=ro", uri=True
        ) as runtime_journal:
            terminal_prefix_rows = runtime_journal.execute(
                """SELECT event_sequence, event_json
                   FROM process_run_progress_events
                   WHERE idempotency_key = ?1 ORDER BY event_sequence""",
                ("process-exit-after-durable-prefix",),
            ).fetchall()
            (terminal_report_json,) = runtime_journal.execute(
                """SELECT report_json FROM process_run_reports
                   WHERE idempotency_key = ?1""",
                ("process-exit-after-durable-prefix",),
            ).fetchone()
        assert terminal_prefix_rows == durable_prefix_rows
        assert json.loads(terminal_report_json)["events"] == durable_prefix_events

        duplicate_cancel_status, duplicate_cancel = post_json(
            "/v1/procedure-runs:cancel",
            cancel_request,
        )
        expected_duplicate_cancel = json.loads(json.dumps(reconnected))
        expected_duplicate_cancel["state"]["receipt"]["replayed"] = True
        assert duplicate_cancel == expected_duplicate_cancel

        reconnect_replay_status, reconnect_replayed = post_json(
            "/v1/procedure-runs:reconnect",
            {"execution_id": cancel_execution_id, "after_cursor": "3"},
        )
        expected_reconnect_replay = json.loads(json.dumps(reconnected))
        expected_reconnect_replay["state"]["receipt"]["replayed"] = True
        assert reconnect_replayed == expected_reconnect_replay

    with open(action_receipt_path, "w", encoding="utf-8") as handle:
        action_receipt = {
            "pilot_a_proposal_id": pilot_a_proposal["proposal_id"],
            "pilot_a_decision_id": pilot_a_decision["decision_id"],
            "pilot_a_execution_id": pilot_a_run["execution_id"],
            "pilot_a_outcome_id": pilot_a_run["outcome"]["outcome_id"],
            "pilot_b_proposal_id": pilot_b_proposal["proposal_id"],
            "pilot_b_decision_id": pilot_b_decision["decision_id"],
            "pilot_b_execution_id": pilot_b_run["execution_id"],
            "pilot_b_outcome_id": pilot_b_run["outcome"]["outcome_id"],
        }
        if process_pilot == "1":
            action_receipt.update(
                {
                    "recovery_proposal_id": recovery_proposal["proposal_id"],
                    "recovery_decision_id": recovery_decision["decision_id"],
                    "recovery_execution_id": recovery_run["execution_id"],
                    "recovery_outcome_id": recovery_run["outcome"]["outcome_id"],
                    "cancel_proposal_id": cancel_proposal["proposal_id"],
                    "cancel_decision_id": cancel_decision["decision_id"],
                    "cancel_execution_id": cancel_execution_id,
                    "cancel_outcome_id": cancel_run["outcome"]["outcome_id"],
                    "cancel_request_id": cancel_request_id,
                }
            )
        json.dump(action_receipt, handle)

elif action_loop == "1":
    bob_evaluate_status, bob_evaluated = post_json(
        "/v1/action-proposals:evaluate",
        {
            "subject_entity_id": subject_id,
            "intended_recipient_id": bob_id,
            "action": "handoff_item",
            "repairs": {"inspect": True, "ask_authorized_person": True},
        },
    )
    bob_proposal = bob_evaluated["proposal"]
    bob_decision = bob_evaluated["decision"]
    assert UUID(bob_proposal["proposal_id"]).version == 7
    assert UUID(bob_decision["decision_id"]).version == 7
    assert bob_decision["final_decision"] == "USE"
    assert bob_decision["stages"]["memory"] == "USE"
    assert bob_decision["belief"]["selected_owner"] == bob_id
    assert bob_decision["belief"]["claim_ids"] == [bob_claim_id]

    bob_commit_status, bob_committed = post_json(
        "/v1/action-outcomes:commit",
        {
            "proposal_id": bob_proposal["proposal_id"],
            "decision_id": bob_decision["decision_id"],
            "started_at": "2026-08-05T10:00:00.000Z",
            "ended_at": "2026-08-05T10:00:01.000Z",
            "status": "SUCCEEDED",
            "observed_effects": [
                {
                    "effect_type": "handoff_completed",
                    "resource_id": subject_id,
                    "observed_value": "recipient=bob",
                }
            ],
        },
    )
    execution = bob_committed["execution"]
    outcome = bob_committed["outcome"]
    assert UUID(execution["execution_id"]).version == 7
    assert UUID(outcome["outcome_id"]).version == 7
    assert execution["proposal_id"] == bob_proposal["proposal_id"]
    assert execution["decision_id"] == bob_decision["decision_id"]
    assert execution["input_snapshot_hash"] == bob_decision["input_snapshot_hash"]
    assert outcome["status"] == "SUCCEEDED"

    alice_evaluate_status, alice_evaluated = post_json(
        "/v1/action-proposals:evaluate",
        {
            "subject_entity_id": subject_id,
            "intended_recipient_id": alice_id,
            "action": "handoff_item",
            "repairs": {"inspect": True, "ask_authorized_person": True},
        },
    )
    alice_proposal = alice_evaluated["proposal"]
    alice_decision = alice_evaluated["decision"]
    assert UUID(alice_proposal["proposal_id"]).version == 7
    assert UUID(alice_decision["decision_id"]).version == 7
    assert alice_decision["final_decision"] == "INSPECT"
    assert alice_decision["stages"]["memory"] == "INSPECT"
    assert "MEMORY_OWNER_MISMATCH" in alice_decision["reason_codes"]

    alice_commit_status, alice_rejected = post_json(
        "/v1/action-outcomes:commit",
        {
            "proposal_id": alice_proposal["proposal_id"],
            "decision_id": alice_decision["decision_id"],
            "started_at": "2026-08-05T10:01:00.000Z",
            "ended_at": "2026-08-05T10:01:01.000Z",
            "status": "SUCCEEDED",
            "observed_effects": [
                {
                    "effect_type": "handoff_completed",
                    "resource_id": subject_id,
                    "observed_value": "recipient=alice",
                }
            ],
        },
        expected_status=409,
    )
    assert alice_rejected["error"]["code"] == "ENGRAM_DECISION_REJECTED"
    assert alice_rejected["error"]["reason_code"] == "DECISION_NOT_EXECUTABLE"

    with open(action_receipt_path, "w", encoding="utf-8") as handle:
        json.dump(
            {
                "bob_proposal_id": bob_proposal["proposal_id"],
                "bob_decision_id": bob_decision["decision_id"],
                "execution_id": execution["execution_id"],
                "outcome_id": outcome["outcome_id"],
                "alice_proposal_id": alice_proposal["proposal_id"],
                "alice_decision_id": alice_decision["decision_id"],
            },
            handle,
        )

if action_loop == "1":
    print("api_health_http_status=200")
    print("ownership_project_http_status=200")
print("ownership_project=PROJECTED")
print("current_owner=Bob")
print("history=Alice->Bob")
print("late_alice=PRESERVED_NOT_SELECTED")
print("ownership_get=CURRENT")
print("ownership_replay=UNCHANGED")
print(f"overview_ui_http_status={overview_status}")
print(f"ownership_ui_http_status={ownership_status}")
print(f"event_ui_http_status={event_status}")
if two_robot_pilot == "1":
    print(f"pilot_a_evaluate_http_status={pilot_a_evaluate_status}")
    print("pilot_a_decision=USE")
    print(f"pilot_a_execute_http_status={pilot_a_execute_status}")
    print("pilot_a_outcome=SUCCEEDED")
    print(f"pilot_b_evaluate_http_status={pilot_b_evaluate_status}")
    print("pilot_b_decision=USE")
    print(f"pilot_b_execute_http_status={pilot_b_execute_status}")
    print("pilot_b_outcome=SUCCEEDED")
    print(f"pilot_b_replay_http_status={pilot_b_replay_status}")
    print("pilot_b_replay=IDEMPOTENT_NO_SECOND_OUTCOME")
    print(f"pilot_b_alternate_key_http_status={pilot_b_alternate_key_status}")
    print("pilot_b_alternate_key=DUPLICATE_REJECTED_NO_SECOND_OUTCOME")
    print(f"pilot_cross_embodiment_http_status={cross_embodiment_status}")
    print("pilot_cross_embodiment=REJECTED_BEFORE_DISPATCH")
    print("pilot_same_source_procedure=true")
    print("pilot_distinct_binding_hashes=true")
    print("pilot_distinct_local_skills=true")
    print("pilot_b_bounded_recovery=GRASP_FAILED->alternative_grasp@1")
    print(f"pilot_capability={expected_capability}")
    print(f"pilot_adapter_id={expected_adapter_id}")
    print(f"procedure_ui_http_status={procedure_ui_status}")
    print(f"decision_ui_http_status={decision_ui_status}")
    if process_pilot == "1":
        print(f"process_exit_after_complete_evaluate_http_status={recovery_evaluate_status}")
        print(f"process_exit_after_complete_first_http_status={recovery_pending_status}")
        print("process_exit_after_complete_first=RETRYABLE_RECONCILIATION_REQUIRED")
        print(f"process_exit_after_complete_retry_http_status={recovery_execute_status}")
        print("process_exit_after_complete_retry=RUNTIME_RECEIPT_REPLAYED_NO_SECOND_SOFTWARE_FIXTURE_DISPATCH")
        print(f"process_exit_after_complete_central_replay_http_status={recovery_replay_status}")
        print("process_exit_after_complete_central_replay=NO_SECOND_OUTCOME_RUNTIME_PROVENANCE_RETAINED")
        print(f"process_safe_stop_evaluate_http_status={cancel_evaluate_status}")
        print(f"process_safe_stop_execute_http_status={cancel_pending_status}")
        print("process_safe_stop_execute=RETRYABLE_RECONCILIATION_REQUIRED")
        print(f"process_safe_stop_cancel_http_status={cancel_status}")
        print("process_safe_stop_cancel=CANCEL_REQUESTED_CURSOR:2_NO_OUTCOME")
        print(f"process_active_progress_http_status={progress_status}")
        print("process_active_progress=RUNNING_CURSOR:1,VERSION:4,ROBOT_LOCAL_PROVISIONAL")
        print("process_cancel_progress=SAME_PREFIX_VERSION:4,NO_RECEIPT,NO_OUTCOME")
        print(f"process_safe_stop_reconnect_http_status={reconnect_status}")
        print("process_safe_stop_reconnect=TERMINAL_CANCELLED_CURSOR:3_WITH_SAFE_STOP_EVIDENCE")
        print("process_partial_cancel_steps=SUCCEEDED,RECOVERED,CANCELLED,CANCELLED")
        print("process_partial_cancel_effects=identity_verified($item),held($item)")
        print("process_partial_cancel_evidence=inspect_item/1,grasp/2,safe-stop")
        print("process_partial_cancel_termination=SAFE_STOPPED")
        print("process_partial_cancel_effect_verdicts=ACHIEVED,ACHIEVED,UNKNOWN,UNKNOWN")
        print("process_partial_cancel_compensation=UNKNOWN_UNAUTHORIZED")
        print("process_late_evidence=APPEND_AND_REPROJECT_FRESH_AUTHORIZATION")
        print("process_durable_prefix=EVENTS:4,SEQUENCE:1,2,3,4,REPORT_BEFORE_RECONNECT:0")
        print("process_completed_reports_from_progress=true")
        print("process_terminal_prefix_matches_progress=true")
        print(f"process_safe_stop_duplicate_cancel_http_status={duplicate_cancel_status}")
        print("process_safe_stop_duplicate_cancel=TERMINAL_IDEMPOTENT_NO_DUPLICATE_ROWS")
        print(f"process_safe_stop_reconnect_replay_http_status={reconnect_replay_status}")
        print("process_safe_stop_reconnect_replay=NO_SECOND_OUTCOME")
        print("process_adapter_journal_checkpoint=DURABLE_PREFIX_AFTER_RECOVERY_BEFORE_SAFE_STOP")
        print("process_adapter_journal=RESERVATION:3,REPORT:3,RECOVERY_KEY_RESERVATION:1,RECOVERY_KEY_REPORT:1")
        print("process_lifecycle_journal=RESERVATION:4,REPORT:4,CANCELLATION:1,LIFECYCLE_EVENT:9,SAFE_STOP_KEY_RESERVATION:1,SAFE_STOP_KEY_REPORT:1")
elif action_loop == "1":
    print(f"bob_evaluate_http_status={bob_evaluate_status}")
    print("bob_decision=USE")
    print(f"bob_commit_http_status={bob_commit_status}")
    print("bob_outcome=SUCCEEDED")
    print(f"alice_evaluate_http_status={alice_evaluate_status}")
    print("alice_decision=INSPECT")
    print(f"alice_commit_http_status={alice_commit_status}")
    print("alice_outcome=NOT_RECORDED")
    print(f"decision_ui_http_status={decision_ui_status}")
if product_spine == "1":
    print(f"dashboard_ui_http_status={overview_status}")
    print(f"compiler_ui_http_status={compiler_ui_status}")
    print(f"procedure_ui_http_status={procedure_ui_status}")
    print(f"memory_compile_http_status={memory_compile_status}")
    print(f"memory_compile_replay_http_status={memory_replay_status}")
    print("memory_compile_current_owner=Bob")
    print("memory_compile_actionable=true")
    print("memory_compile_views=STRUCTURED,PLANNER_TEXT,BEHAVIOR_TREE_BLACKBOARD")
    print("memory_compile_replay=BYTE_IDENTICAL")
PY
else
current_query_json="$demo_dir/current-claim-query.json"
historical_world_query_json="$demo_dir/historical-world-query.json"
historical_query_json="$demo_dir/historical-claim-query.json"
"$curl_command" --fail-with-body --silent --show-error \
  --header "X-Engram-Memory-Capability: $memory_inspector_capability" \
  --get "$api_url/v1/claims/$correction_claim_id" \
  --data-urlencode "world_at=$world_at" \
  --output "$current_query_json"
"$curl_command" --fail-with-body --silent --show-error \
  --header "X-Engram-Memory-Capability: $memory_inspector_capability" \
  --get "$api_url/v1/claims/$alice_claim_id" \
  --data-urlencode "world_at=$historical_world_at" \
  --output "$historical_world_query_json"
"$curl_command" --fail-with-body --silent --show-error \
  --header "X-Engram-Memory-Capability: $memory_inspector_capability" \
  --get "$api_url/v1/claims/$alice_late_claim_id" \
  --data-urlencode "world_at=$historical_world_at" \
  --data-urlencode "recorded_as_of=$historical_recorded_as_of" \
  --output "$historical_query_json"

"${python_command[@]}" - \
  "$current_query_json" "$historical_world_query_json" \
  "$historical_query_json" "$historical_world_at" \
  "$historical_recorded_as_of" "$alice_id" "$bob_id" \
  "$alice_late_claim_id" "$correction_claim_id" "$correction_event_id" \
  "$corrects_edge_id" "$correction_status" "$alice_claim_id" \
  "$overview_url" "$ownership_url" "$event_url" <<'PY'
import json
import sys
from urllib.request import ProxyHandler, Request, build_opener

(
    current_query_path,
    historical_world_query_path,
    historical_query_path,
    historical_world_at,
    historical_recorded_as_of,
    alice_id,
    bob_id,
    target_claim_id,
    new_claim_id,
    correction_event_id,
    corrects_edge_id,
    correction_status,
    alice_claim_id,
    overview_url,
    ownership_url,
    event_url,
) = sys.argv[1:]
opener = build_opener(ProxyHandler({}))


def require(condition, diagnostic):
    if not condition:
        raise RuntimeError(diagnostic)


with open(current_query_path, encoding="utf-8") as handle:
    current = json.load(handle)
with open(historical_world_query_path, encoding="utf-8") as handle:
    historical_world = json.load(handle)
with open(historical_query_path, encoding="utf-8") as handle:
    historical = json.load(handle)

current_claims = {claim["claim_id"]: claim for claim in current["claims"]}
require(new_claim_id in current_claims, "current Inspector omitted the correcting Claim")
correcting = current_claims[new_claim_id]
require(
    correcting["object"] == {"kind": "ENTITY", "entity_id": bob_id},
    "correcting Claim does not select Bob",
)
require(
    {
        "edge_id": corrects_edge_id,
        "edge_type": "CORRECTS",
        "direction": "OUTGOING",
        "related_claim_id": target_claim_id,
    }
    in correcting["edges"],
    "correcting Claim omitted exact outgoing CORRECTS lineage",
)
require(
    any(
        correction["correction_event_id"] == correction_event_id
        and correction["target_claim_id"] == target_claim_id
        and correction["new_claim_id"] == new_claim_id
        and correction["corrects_edge_id"] == corrects_edge_id
        and correction["propagation_state"] == correction_status
        for correction in current["corrections"]
    ),
    "current Inspector omitted the projected correction receipt",
)
require(
    current["belief"]["selected_value"]
    == {"kind": "ENTITY", "entity_id": bob_id},
    "current Inspector did not select Bob",
)

require(
    historical_world["belief"]["selected_value"]
    == {"kind": "ENTITY", "entity_id": alice_id},
    "world-time history did not select Alice",
)

require(
    historical["query"]["world_at"]["rfc3339"] == historical_world_at,
    "Inspector did not retain the explicit world-time cut",
)
require(
    historical["query"]["recorded_as_of"]["rfc3339"]
    == historical_recorded_as_of,
    "Inspector did not retain the explicit record-time cut",
)
historical_claims = {claim["claim_id"]: claim for claim in historical["claims"]}
require(target_claim_id in historical_claims, "historical Inspector omitted Alice Claim")
require(
    historical_claims[target_claim_id]["object"]
    == {"kind": "ENTITY", "entity_id": alice_id},
    "historical Inspector did not return Alice before correction",
)
require(new_claim_id not in historical_claims, "historical cut leaked correcting Claim")
require(historical["corrections"] == [], "historical cut leaked correction receipt")

for name, url in (
    ("overview", overview_url),
    ("ownership", ownership_url),
    ("event", event_url),
):
    with opener.open(Request(url), timeout=3) as response:
        require(response.status == 200, f"{name} Inspector returned {response.status}")

print("ownership_project=PROJECTED")
print("current_query_cli=curl")
print("historical_query_cli=curl")
print("current_owner=Bob")
print("history=Alice->Bob")
print("late_alice=PRESERVED_NOT_SELECTED")
print(f"correction_status={correction_status}")
print("correction_lineage=NEW_CORRECTS_ORIGINAL")
print("original_claim=PRESERVED")
print("historical_query=ALICE_BEFORE_CORRECTION")
print("historical_query_axes=WORLD_AT_AND_RECORDED_AS_OF")
print("overview_ui_http_status=200")
print("ownership_ui_http_status=200")
print("event_ui_http_status=200")
PY

canonical_isolation="$("${docker_command[@]}" exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.beliefs_current
      WHERE belief_contract_version = 0)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history
      WHERE belief_contract_version = 0)::text")"
[[ "$canonical_isolation" == '0|0' ]] \
  || fail "canonical Belief isolation failed: $canonical_isolation"
fi

if (( action_loop )); then
persistence="$("${docker_command[@]}" exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.beliefs_current
      WHERE belief_contract_version = 0)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history
      WHERE belief_contract_version = 0)::text || '|' ||
    (SELECT count(*) FROM engram.belief_current_claims
      WHERE belief_contract_version = 0)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history_claims
      WHERE belief_contract_version = 0)::text || '|' ||
    (SELECT string_agg(claim_id::text, ',' ORDER BY claim_id)
      FROM engram.belief_current_claims
      WHERE belief_contract_version = 0) || '|' ||
    (SELECT string_agg(claim_id::text, ',' ORDER BY claim_id)
      FROM engram.belief_history_claims
      WHERE belief_contract_version = 0)")"
[[ "$persistence" == "1|2|1|3|$bob_claim_id|$alice_claim_id,$bob_claim_id,$alice_late_claim_id" ]] \
  || fail "unexpected persisted Belief/lineage receipt: $persistence"
printf 'persistence=CURRENT:1,HISTORY:2,CURRENT_LINEAGE:1,HISTORY_LINEAGE:3\n'
legacy_isolation="$("${docker_command[@]}" exec "$container" psql \
  --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
  --command "SELECT
    (SELECT count(*) FROM engram.beliefs_current
      WHERE belief_contract_version = 1)::text || '|' ||
    (SELECT count(*) FROM engram.belief_history
      WHERE belief_contract_version = 1)::text || '|' ||
    (SELECT count(*) FROM engram.memory_correction_audit)::text")"
[[ "$legacy_isolation" == '0|0|0' ]] \
  || fail "legacy Belief isolation failed: $legacy_isolation"
fi

if (( two_robot_pilot )); then
  read -r pilot_a_proposal_id pilot_a_decision_id pilot_a_execution_id \
    pilot_a_outcome_id pilot_b_proposal_id pilot_b_decision_id \
    pilot_b_execution_id pilot_b_outcome_id < <(
    "${python_command[@]}" - "$demo_dir/action-receipt.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    receipt = json.load(handle)
print(*(receipt[key] for key in (
    "pilot_a_proposal_id",
    "pilot_a_decision_id",
    "pilot_a_execution_id",
    "pilot_a_outcome_id",
    "pilot_b_proposal_id",
    "pilot_b_decision_id",
    "pilot_b_execution_id",
    "pilot_b_outcome_id",
)))
PY
  )

  recovery_proposal_id=00000000-0000-0000-0000-000000000000
  recovery_decision_id=00000000-0000-0000-0000-000000000000
  recovery_execution_id=00000000-0000-0000-0000-000000000000
  recovery_outcome_id=00000000-0000-0000-0000-000000000000
  cancel_proposal_id=00000000-0000-0000-0000-000000000000
  cancel_decision_id=00000000-0000-0000-0000-000000000000
  cancel_execution_id=00000000-0000-0000-0000-000000000000
  cancel_outcome_id=00000000-0000-0000-0000-000000000000
  cancel_request_id=00000000-0000-0000-0000-000000000000
  if (( process_pilot )); then
    read -r recovery_proposal_id recovery_decision_id recovery_execution_id \
      recovery_outcome_id cancel_proposal_id cancel_decision_id \
      cancel_execution_id cancel_outcome_id cancel_request_id < <(
      "${python_command[@]}" - "$demo_dir/action-receipt.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    receipt = json.load(handle)
print(*(receipt[key] for key in (
    "recovery_proposal_id",
    "recovery_decision_id",
    "recovery_execution_id",
    "recovery_outcome_id",
    "cancel_proposal_id",
    "cancel_decision_id",
    "cancel_execution_id",
    "cancel_outcome_id",
    "cancel_request_id",
)))
PY
    )

    run_assessment_store_smoke \
      postgres "$cancel_execution_id" \
      01920000-0000-7000-8000-00000000a001 \
      01920000-0000-7000-8000-00000000a011 \
      01920000-0000-7000-8000-00000000a021 \
      01920000-0000-7000-8000-00000000a031

    stop_process "$api_pid"
    api_pid=""
    start_api sqlite
    run_assessment_store_smoke \
      sqlite "$cancel_execution_id" \
      01920000-0000-7000-8000-00000000a002 \
      01920000-0000-7000-8000-00000000a012 \
      01920000-0000-7000-8000-00000000a022 \
      01920000-0000-7000-8000-00000000a032

    stop_process "$api_pid"
    api_pid=""
    start_api postgres
    run_global_assessment_identity_smoke \
      "$pilot_a_execution_id" "$pilot_b_execution_id" \
      01920000-0000-7000-8000-00000000a041
  fi

  pilot_persistence="$("${docker_command[@]}" exec "$container" psql \
    --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
    --command "SELECT
      (SELECT count(*) FROM engram.action_proposals)::text || '|' ||
      (SELECT count(*) FROM engram.action_proposal_beliefs)::text || '|' ||
      (SELECT count(*) FROM engram.action_proposal_claims)::text || '|' ||
      (SELECT count(*) FROM engram.authorization_decisions)::text || '|' ||
      (SELECT count(*) FROM engram.action_outcomes)::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_receipts)::text || '|' ||
      (SELECT count(*)
       FROM engram.procedure_run_reservations reservation
       JOIN engram.procedure_run_receipts receipt
         USING (tenant_id, site_id, execution_id)
       JOIN engram.action_outcomes outcome
         ON outcome.tenant_id = receipt.tenant_id
        AND outcome.site_id = receipt.site_id
        AND outcome.action_outcome_id = receipt.action_outcome_id
       WHERE (
         reservation.execution_id = '$pilot_a_execution_id'
         AND reservation.action_proposal_id = '$pilot_a_proposal_id'
         AND reservation.decision_id = '$pilot_a_decision_id'
         AND receipt.action_outcome_id = '$pilot_a_outcome_id'
         AND outcome.status = 'SUCCEEDED'
       ) OR (
         reservation.execution_id = '$pilot_b_execution_id'
         AND reservation.action_proposal_id = '$pilot_b_proposal_id'
         AND reservation.decision_id = '$pilot_b_decision_id'
         AND receipt.action_outcome_id = '$pilot_b_outcome_id'
         AND outcome.status = 'SUCCEEDED'
       ) OR (
         reservation.execution_id = '$recovery_execution_id'
         AND reservation.action_proposal_id = '$recovery_proposal_id'
         AND reservation.decision_id = '$recovery_decision_id'
         AND receipt.action_outcome_id = '$recovery_outcome_id'
         AND outcome.status = 'SUCCEEDED'
       ) OR (
         reservation.execution_id = '$cancel_execution_id'
         AND reservation.action_proposal_id = '$cancel_proposal_id'
         AND reservation.decision_id = '$cancel_decision_id'
         AND receipt.action_outcome_id = '$cancel_outcome_id'
         AND outcome.status = 'CANCELLED'
       ))::text || '|' ||
      (SELECT count(DISTINCT source_procedure_hash)
       FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(DISTINCT target_binding_hash)
       FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(DISTINCT robot_id)
       FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(DISTINCT robot_manifest_version)
       FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(DISTINCT adapter_id)
       FROM engram.procedure_run_reservations)::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_receipts
       WHERE simulation_receipt IS NOT NULL
         AND response_receipt IS NOT NULL)::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_cancel_requests)::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_cancel_requests
       WHERE cancel_request_id = '$cancel_request_id'
         AND execution_id = '$cancel_execution_id'
         AND requested_by = '$actor_id'
         AND reason = 'operator_requested')::text || '|' ||
      (SELECT count(*) FROM engram.action_outcomes
       WHERE action_outcome_id = '$cancel_outcome_id'
         AND status = 'CANCELLED')::text || '|' ||
      (SELECT count(*) FROM engram.procedure_run_receipts
       WHERE execution_id = '$cancel_execution_id'
         AND action_outcome_id = '$cancel_outcome_id'
         AND status = 'CANCELLED')::text")"
  if (( process_pilot )); then
    [[ "$pilot_persistence" == '4|4|4|4|4|4|4|4|1|2|2|2|1|4|1|1|1|1' ]] \
      || fail "unexpected persisted process pilot receipt: $pilot_persistence"
    printf 'pilot_persistence=PROPOSAL:4,BELIEF_LINK:4,CLAIM_LINK:4,DECISION:4,OUTCOME:4,RESERVATION:4,PROCEDURE_RECEIPT:4,TIED_TERMINAL:4,SOURCE_HASH:1,BINDING_HASH:2,ROBOT:2,MANIFEST:2,ADAPTER:1,RUNTIME_RECEIPT:4,CANCEL_REQUEST:1,CANCEL_REQUEST_MATCH:1,CANCELLED_OUTCOME:1,CANCELLED_RECEIPT:1\n'
    process_persistence="$("${python_command[@]}" - \
      "$demo_dir/process-adapter-journal.sqlite" \
      "$cancel_execution_id" <<'PY'
import sqlite3
import sys

path, execution_id = sys.argv[1:]
with sqlite3.connect(f"file:{path}?mode=ro", uri=True) as journal:
    row = journal.execute(
        """SELECT
            (SELECT count(*) FROM process_run_reservations
             WHERE idempotency_key = 'process-exit-after-durable-prefix'),
            (SELECT count(*) FROM process_run_reports
             WHERE idempotency_key = 'process-exit-after-durable-prefix'),
            (SELECT count(*) FROM process_run_cancellations
             WHERE idempotency_key = 'process-exit-after-durable-prefix'),
            (SELECT count(*) FROM process_run_lifecycle_events
             WHERE idempotency_key = 'process-exit-after-durable-prefix'),
            (SELECT group_concat(kind, ',') FROM (
                SELECT kind FROM process_run_lifecycle_events
                WHERE idempotency_key = 'process-exit-after-durable-prefix'
                ORDER BY sequence
            )),
            (SELECT count(*) FROM process_run_reservations),
            (SELECT count(*) FROM process_run_reports),
            (SELECT count(*) FROM process_run_cancellations),
            (SELECT count(*) FROM process_run_lifecycle_events),
            (SELECT execution_id FROM process_run_reservations
             WHERE idempotency_key = 'process-exit-after-durable-prefix'),
            (SELECT count(*) FROM process_run_progress_events
             WHERE idempotency_key = 'process-exit-after-durable-prefix')"""
    ).fetchone()
print("|".join(map(str, row)))
PY
    )"
    [[ "$process_persistence" == \
      "1|1|1|3|STARTED,STOP_REQUESTED,SAFE_STOPPED|4|4|1|9|$cancel_execution_id|4" ]] \
      || fail "unexpected process adapter lifecycle receipt: $process_persistence"
    printf 'process_persistence=SAFE_STOP_RESERVATION:1,SAFE_STOP_REPORT:1,CANCELLATION:1,SAFE_STOP_LIFECYCLE_EVENT:3,RESERVATION:4,REPORT:4,CANCELLATION_TOTAL:1,LIFECYCLE_EVENT_TOTAL:9,DURABLE_PREFIX_EVENT:4\n'
  else
    [[ "$pilot_persistence" == '2|2|2|2|2|2|2|2|1|2|2|2|1|2|0|0|0|0' ]] \
      || fail "unexpected persisted two-robot pilot receipt: $pilot_persistence"
    printf 'pilot_persistence=PROPOSAL:2,BELIEF_LINK:2,CLAIM_LINK:2,DECISION:2,OUTCOME:2,RESERVATION:2,PROCEDURE_RECEIPT:2,TIED_SUCCEEDED:2,SOURCE_HASH:1,BINDING_HASH:2,ROBOT:2,MANIFEST:2,ADAPTER:1,RUNTIME_RECEIPT:2\n'
  fi

elif (( action_loop )); then
  read -r bob_proposal_id bob_decision_id execution_id outcome_id \
    alice_proposal_id alice_decision_id < <(
    "${python_command[@]}" - "$demo_dir/action-receipt.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    receipt = json.load(handle)
print(*(receipt[key] for key in (
    "bob_proposal_id",
    "bob_decision_id",
    "execution_id",
    "outcome_id",
    "alice_proposal_id",
    "alice_decision_id",
)))
PY
  )

  action_persistence="$("${docker_command[@]}" exec "$container" psql \
    --no-psqlrc --tuples-only --no-align --username postgres --dbname engram \
    --command "SELECT
      (SELECT count(*) FROM engram.action_proposals)::text || '|' ||
      (SELECT count(*) FROM engram.action_proposal_beliefs)::text || '|' ||
      (SELECT count(*) FROM engram.action_proposal_claims)::text || '|' ||
      (SELECT count(*) FROM engram.authorization_decisions)::text || '|' ||
      (SELECT count(*) FROM engram.action_outcomes)::text || '|' ||
      (SELECT count(*) FROM engram.action_outcomes
        WHERE action_proposal_id = '$bob_proposal_id'
          AND decision_id = '$bob_decision_id'
          AND status = 'SUCCEEDED')::text || '|' ||
      (SELECT count(*) FROM engram.action_outcomes
        WHERE action_proposal_id = '$alice_proposal_id'
          OR decision_id = '$alice_decision_id')::text")"
  [[ "$action_persistence" == '2|2|2|2|1|1|0' ]] \
    || fail "unexpected persisted action-loop receipt: $action_persistence"
  printf 'action_persistence=PROPOSAL:2,BELIEF_LINK:2,CLAIM_LINK:2,DECISION:2,OUTCOME:1,TIED_SUCCEEDED:1,CONSERVATIVE_OUTCOME:0\n'
fi

if (( product_spine )); then
  run_deterministic_json_demo \
    engram-query engram-query-plan-demo "$demo_dir/query-plan-receipt.json"
  run_deterministic_json_demo \
    engram-compiler engram-memory-compiler-demo \
    "$demo_dir/memory-compiler-receipt.json"
  run_deterministic_json_demo \
    engram-skill engram-skill-demo "$demo_dir/skill-receipt.json"

  "${python_command[@]}" - \
    "$demo_dir/query-plan-receipt.json" \
    "$demo_dir/memory-compiler-receipt.json" \
    "$demo_dir/skill-receipt.json" <<'PY'
import json
import sys

query_path, memory_path, skill_path = sys.argv[1:]
with open(query_path, encoding="utf-8") as handle:
    query = json.load(handle)
with open(memory_path, encoding="utf-8") as handle:
    memory = json.load(handle)
with open(skill_path, encoding="utf-8") as handle:
    skill = json.load(handle)

assert query["authorization_requirement"] == "PREAUTHORIZED_SCOPE"
assert query["scope"]["purpose"] == "household"
assert query["scope"]["consumer"] == "planner-v0"
assert [parameter["name"] for parameter in query["parameters"]][5:] == [
    "entity_hints",
    "predicates",
    "world_at",
    "max_items",
]
assert "owned_by" not in query["sql"]

assert len(memory["structured"]["beliefs"]) == 2
assert "DISPUTED" in memory["planner_text"]
entries = memory["blackboard"]["entries"]
prefix = "memory.01920000-0000-7000-8000-000000000701."
assert entries[f"{prefix}owned_by"]["actionability"]["memory_actionable"] is False
assert entries[f"{prefix}located_in"]["actionability"]["memory_actionable"] is True
assert memory["recommended_verification"] == ["ASK_OWNER"]

assert skill["capability"] == "SKILL_IR_TWO_ROBOT_REUSE"
assert skill["procedure_id"] == "put_away_personal_item"
assert skill["procedure_version"] == "7"
assert skill["same_semantic_procedure"] is True
assert skill["robot_local_payload_transferred"] is False
assert skill["robot_a"]["source_procedure_hash"] == skill["robot_b"]["source_procedure_hash"]
assert skill["robot_a"]["binding_hash"] != skill["robot_b"]["binding_hash"]
encoded_skill = json.dumps(skill, sort_keys=True)
assert "controller_gain" not in encoded_skill
assert "joint_trajectory" not in encoded_skill
assert "actuator_command" not in encoded_skill

print("query_plan_demo=DETERMINISTIC_PASS")
print("memory_compiler_demo=DETERMINISTIC_PASS")
print("skill_demo=DETERMINISTIC_PASS")
print("skill_same_semantic_procedure=true")
print("skill_robot_local_payload_transferred=false")
PY

fi

if (( mvp )); then
  printf 'mvp_story=EVENT->CLAIM->BELIEF->MEMORY->DECISION->EXECUTION->OUTCOME\n'
  printf 'vlm_proposal_story=MODEL_EVENT->PROPOSED_CLAIM->DERIVED_FROM->SOURCE_EVIDENCE\n'
fi

if (( smoke )); then
  if (( mvp )); then
    printf 'mvp=PASS\n'
  fi
  printf 'smoke=PASS\n'
  exit 0
fi

if (( mvp )); then
  printf '\nEngram unified MVP is running.\n'
elif (( action_loop )); then
  printf '\nEngram ownership-to-action localhost demo is running.\n'
else
  printf '\nEngram M2 ownership localhost demo is running.\n'
fi
printf 'tenant_id=%s\n' "$tenant_id"
printf 'site_id=%s\n' "$site_id"
printf 'actor_id=%s\n' "$actor_id"
printf 'source_event_id=%s\n' "$event_id"
printf 'subject_entity_id=%s\n' "$subject_id"
printf 'alice_entity_id=%s\n' "$alice_id"
printf 'bob_entity_id=%s\n' "$bob_id"
printf 'alice_claim_id=%s\n' "$alice_claim_id"
printf 'bob_claim_id=%s\n' "$bob_claim_id"
printf 'late_alice_claim_id=%s\n' "$alice_late_claim_id"
printf 'world_at=%s\n' "$world_at"
if (( action_loop )); then
  printf 'ownership_project_url=%s/v1/ownership:project\n' "$api_url"
  printf 'ownership_current_url=%s/v1/ownership/%s\n' "$api_url" "$subject_id"
else
  printf 'correction_event_id=%s\n' "$correction_event_id"
  printf 'correction_claim_id=%s\n' "$correction_claim_id"
  printf 'corrects_edge_id=%s\n' "$corrects_edge_id"
  printf 'historical_world_at=%s\n' "$historical_world_at"
  printf 'historical_recorded_as_of=%s\n' "$historical_recorded_as_of"
  printf 'correction_inspector_url=%s/v1/claims/%s?world_at=%s\n' \
    "$api_url" "$correction_claim_id" "$world_at"
  printf 'historical_claim_inspector_url=%s/v1/claims/%s?world_at=%s&recorded_as_of=%s\n' \
    "$api_url" "$alice_late_claim_id" "$historical_world_at" \
    "$historical_recorded_as_of"
fi
printf 'inspector_overview_url=%s\n' "$overview_url"
printf 'ownership_inspector_url=%s\n' "$ownership_url"
printf 'event_inspector_url=%s?event_id=%s\n' "$event_url" "$event_id"
printf 'memory_inspector_capability=%s\n' "$memory_inspector_capability"
if (( mvp )); then
  printf 'vlm_proposal_api_url=%s/v1/model-proposals/%s\n' \
    "$api_url" "$vlm_model_event_id"
  printf 'vlm_model_inspector_url=%s?event_id=%s\n' \
    "$models_url" "$vlm_model_event_id"
  printf 'vlm_proposal_inspector_url=%s?event_id=%s\n' \
    "$proposals_url" "$vlm_model_event_id"
  printf 'vlm_source_event_inspector_url=%s?event_id=%s\n' \
    "$event_url" "$vlm_source_event_id"
  printf 'vlm_evidence_reference_url=%s?event_id=%s&evidence_ordinal=%s\n' \
    "$event_url" "$vlm_source_event_id" "$vlm_evidence_ordinal"
  printf 'vlm_evidence_reference_status=UNVERIFIED_EDGE_ROUTE\n'
fi
if (( action_loop && ! two_robot_pilot )); then
  printf 'bob_proposal_id=%s\n' "$bob_proposal_id"
  printf 'bob_decision_id=%s\n' "$bob_decision_id"
  printf 'execution_id=%s\n' "$execution_id"
  printf 'outcome_id=%s\n' "$outcome_id"
  printf 'alice_proposal_id=%s\n' "$alice_proposal_id"
  printf 'alice_decision_id=%s\n' "$alice_decision_id"
fi
if (( action_loop )); then
  printf 'action_evaluate_url=%s/v1/action-proposals:evaluate\n' "$api_url"
  printf 'action_commit_url=%s/v1/action-outcomes:commit\n' "$api_url"
  printf 'decision_inspector_url=%s\n' "$decision_url"
fi
if (( two_robot_pilot )); then
  printf 'procedure_inspector_url=%s\n' "$procedure_url"
  printf 'pilot_a_proposal_id=%s\n' "$pilot_a_proposal_id"
  printf 'pilot_a_decision_id=%s\n' "$pilot_a_decision_id"
  printf 'pilot_a_execution_id=%s\n' "$pilot_a_execution_id"
  printf 'pilot_a_outcome_id=%s\n' "$pilot_a_outcome_id"
  printf 'pilot_b_proposal_id=%s\n' "$pilot_b_proposal_id"
  printf 'pilot_b_decision_id=%s\n' "$pilot_b_decision_id"
  printf 'pilot_b_execution_id=%s\n' "$pilot_b_execution_id"
  printf 'pilot_b_outcome_id=%s\n' "$pilot_b_outcome_id"
fi
printf 'postgres_loopback_port=%s\n' "$postgres_port"
printf 'Press Ctrl-C to stop and remove this demo\x27s container and temporary state.\n'

while true; do
  kill -0 "$api_pid" 2>/dev/null || fail "the ownership API stopped unexpectedly"
  kill -0 "$ui_pid" 2>/dev/null || fail "the Inspector server stopped unexpectedly"
  probe_http >/dev/null 2>&1 || fail "the API or Inspector health probe failed"
  "${docker_command[@]}" exec "$container" psql \
    --no-psqlrc --username postgres --dbname engram \
    --command 'SELECT 1' >/dev/null 2>&1 \
    || fail "the disposable PostgreSQL database stopped unexpectedly"
  sleep 1
done
