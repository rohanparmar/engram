import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

import {
  boot,
  createLatestRequestGate,
  loadLatestSyncEventErrors,
  loadLatestSyncIndex,
  loadSyncEventErrors,
  loadSyncIndex,
  renderSyncIndex,
  renderSyncEventErrors,
  validateSyncIndex,
  validateSyncEventErrors,
} from "../app/sync/app.js";

const CAPABILITY = "local-memory-inspector-capability-0123456789";
const ROBOT_ID = "01989abc-0000-7000-8000-000000000005";
const BOOT_ID = "01989abc-0000-7000-8000-000000000006";
const SECOND_BOOT_ID = "01989abc-0000-7000-8000-000000000009";
const ERROR_CONTRACT = "engram.inspector-sync-event-errors/draft-v1";

function exactTime(seconds) {
  const rfc3339 = new Date(seconds * 1000)
    .toISOString()
    .replace(/\.\d{3}Z$/, ".000000000Z");
  return {
    seconds: String(seconds),
    nanos: 0,
    rfc3339,
  };
}

function eventTime(seconds) {
  return exactTime(seconds);
}

function fixture() {
  return {
    contract_version: "engram.inspector-sync-index/draft-v2",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    observation_profile: "PERSISTED_HUB_RUNTIME_OBSERVATIONS",
    receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
    connectivity_status_available: true,
    edge_runtime_status_available: true,
    controls_available: false,
    robots: [
      {
        robot_id: ROBOT_ID,
        connectivity_status: "UNKNOWN",
        edge_event_backlog_status: "NOT_REPORTED",
        edge_evidence_backlog_status: "NOT_REPORTED",
        edge_disk_status: "NOT_REPORTED",
        degraded_mode_status: "NOT_REPORTED",
        policy_version_status: "NOT_REPORTED",
        model_version_status: "NOT_REPORTED",
        artifact_update_hint_status: "NOT_REPORTED",
        controls_available: false,
        runtime_observation: null,
        active_manifest: {
          active_manifest_version: "2",
          activation_generation: "18446744073709551615",
          registered_at: exactTime(1_700_000_000),
          integrity_verified: false,
        },
        boots: [
          {
            robot_boot_id: BOOT_ID,
            active_session_id: "01989abc-0000-7000-8000-000000000007",
            active_session_epoch: "18446744073709551615",
            session_count: "2",
            selected_protocol_version: "engram.sync.v1",
            active_session_opened_at: exactTime(1_700_000_000),
            head_updated_at: exactTime(1_700_000_001),
            cursor_receipt_id: "01989abc-0000-7000-8000-000000000008",
            resolved_through_source_sequence: "0",
            durable_watermark: "9",
            durable_beyond_contiguous_prefix: true,
            event_batch_operation_count: "3",
            event_results: {
              accepted: "1",
              duplicate: "1",
              rejected: "1",
              quarantined: "1",
            },
            event_result_reason_detail_status: "NOT_INCLUDED",
            latest_result_persisted_at: exactTime(1_700_000_002),
            evidence: {
              ticket_count: "3",
              upload_observation_count: "2",
              durability_receipt_count: "1",
              tickets_without_upload_observation_count: "1",
              uploads_without_durability_receipt_count: "1",
              latest_ticket_issued_at: exactTime(1_700_000_003),
              latest_upload_verified_at: exactTime(1_700_000_004),
              latest_durability_persisted_at: exactTime(1_700_000_005),
            },
          },
        ],
      },
    ],
  };
}

function runtimeHeartbeatFixture() {
  const observationId = "01989abc-0000-7000-8000-000000000010";
  const sessionId = "01989abc-0000-7000-8000-000000000007";
  const observed = exactTime(1_700_000_010);
  const recorded = exactTime(1_700_000_000);
  const heartbeat = {
    observation_id: observationId,
    producer_revision: "9",
    observed_at: observed,
    recorded_at: recorded,
    robot_boot_id: BOOT_ID,
    session_id: sessionId,
    session_epoch: String(2n ** 64n - 1n),
    transport: {
      profile: "WORKLOAD_MTLS",
      authentication: "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
    },
    provenance: "EDGE_HEARTBEAT_RUNTIME_SNAPSHOT",
    event_queue: { item_count: "0", byte_count: "0", status: "REPORTED" },
    evidence_queue: { item_count: "2", byte_count: "4096", status: "REPORTED" },
    disk: { free_bytes: "0", status: "REPORTED" },
    degraded: {
      mode: "VERIFY_ONLY",
      generation: "4",
      reasons: [
        {
          code: "POLICY_STALE",
          minimum_mode: "NORMAL",
          guidance: "refresh policy",
          recovery_condition: "policy is current",
        },
        {
          code: "AUTHORITY_MISSING",
          minimum_mode: "VERIFY_ONLY",
          guidance: "do not dispatch",
          recovery_condition: "authority is present",
        },
      ],
      envelope: {
        durable_capture: "NO_ADDITIONAL_RESTRICTION",
        memory_reads: "REFUSE_MEMORY_DEPENDENT",
        verification: "REQUIRED",
        protected_actions: "ABSTAIN_OR_DENY",
      },
    },
    artifacts: [
      {
        artifact_name: "controller",
        version: "1.2.3",
        content_hash: "0".repeat(64),
        status: "DECLARED_ASSERTION",
        source: "DECLARED_ASSERTION",
      },
    ],
  };
  return {
    ...fixture(),
    robots: [
      {
        ...fixture().robots[0],
        connectivity_status: "ONLINE",
        edge_event_backlog_status: "REPORTED",
        edge_evidence_backlog_status: "REPORTED",
        edge_disk_status: "REPORTED",
        degraded_mode_status: "VERIFY_ONLY",
        runtime_observation: {
          lifecycle: {
            observation_id: observationId,
            producer_revision: "9",
            kind: "HEARTBEAT",
            observed_at: observed,
            recorded_at: recorded,
            robot_boot_id: BOOT_ID,
            session_id: sessionId,
            session_epoch: String(2n ** 64n - 1n),
            transport: {
              profile: "WORKLOAD_MTLS",
              authentication: "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
            },
            provenance: "PERSISTED_CANONICAL_HEARTBEAT",
          },
          heartbeat,
        },
      },
    ],
  };
}

function runtimeGoodbyeFixture() {
  const value = runtimeHeartbeatFixture();
  const runtime = value.robots[0].runtime_observation;
  runtime.lifecycle = {
    ...runtime.lifecycle,
    observation_id: "01989abc-0000-7000-8000-000000000011",
    producer_revision: "10",
    kind: "GOODBYE",
    observed_at: exactTime(1_700_000_020),
    recorded_at: exactTime(1_700_000_005),
    provenance: "PERSISTED_CANONICAL_GOODBYE",
  };
  value.robots[0].connectivity_status = "OFFLINE";
  return value;
}

function errorFixture(overrides = {}) {
  return {
    contract_version: ERROR_CONTRACT,
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
    observation_profile: "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY",
    window_profile: "LATEST_64_PERSISTED_ERROR_RESULTS",
    scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
    newest_first: true,
    robot_id: ROBOT_ID,
    robot_boot_id: BOOT_ID,
    diagnosis: "CAUSES_FOUND",
    included_error_count: "3",
    more_errors_available: false,
    causes: [
      {
        result_status: "REJECTED",
        reason_code: "SCOPE_MISMATCH",
        recent_occurrence_count: "2",
        latest_result_persisted_at: eventTime(1_700_000_010),
      },
      {
        result_status: "QUARANTINED",
        reason_code: "UNKNOWN_SCHEMA",
        recent_occurrence_count: "1",
        latest_result_persisted_at: eventTime(1_700_000_009),
      },
    ],
    ...overrides,
  };
}

test("event-error drill-down uses the exact boot route and in-memory capability only", async () => {
  const requests = [];
  const value = await loadSyncEventErrors(
    "http://127.0.0.1:8081/",
    CAPABILITY,
    ROBOT_ID,
    BOOT_ID,
    async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return errorFixture();
        },
      };
    },
  );

  assert.equal(value.robot_id, ROBOT_ID);
  assert.deepEqual(requests, [
    {
      url: `http://127.0.0.1:8081/v1/sync/${ROBOT_ID}/boots/${BOOT_ID}/event-errors`,
      options: {
        method: "GET",
        headers: {
          Accept: "application/json",
          "X-Engram-Memory-Capability": CAPABILITY,
        },
      },
    },
  ]);
});

test("unauthorized Event error reads fail closed without exposing a response body", async () => {
  await assert.rejects(
    loadSyncEventErrors(
      "http://127.0.0.1:8081",
      CAPABILITY,
      ROBOT_ID,
      BOOT_ID,
      async () => ({
        ok: false,
        status: 403,
        async json() {
          throw new Error("secret response body must not be read");
        },
      }),
    ),
    /HTTP 403/,
  );
});

test("sync Inspector uses only the in-memory capability and the bounded route", async () => {
  const requests = [];
  const envelope = await loadSyncIndex(
    "http://127.0.0.1:8081/",
    CAPABILITY,
    async (url, options) => {
      requests.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return fixture();
        },
      };
    },
  );

  assert.equal(
    envelope.robots[0].boots[0].active_session_epoch,
    String(2n ** 64n - 1n),
  );
  assert.deepEqual(requests, [
    {
      url: "http://127.0.0.1:8081/v2/sync",
      options: {
        method: "GET",
        headers: {
          Accept: "application/json",
          "X-Engram-Memory-Capability": CAPABILITY,
        },
      },
    },
  ]);
});

test("sync Inspector renders Hub facts and explicit source gaps without liveness claims", () => {
  const html = renderSyncIndex(fixture());
  assert.match(html, /LOCAL DEVELOPMENT ONLY/);
  assert.match(html, /Connectivity unknown/);
  assert.match(html, /not a heartbeat/i);
  assert.match(html, /18446744073709551615/);
  assert.match(html, /Hub-local contiguous sequence/);
  assert.match(html, /Tickets without upload observation/);
  assert.match(html, /Detailed Event error reasons.+NOT INCLUDED/s);
  assert.match(html, /Retry unavailable/);
  assert.match(html, /Pause unavailable/);
  assert.doesNotMatch(html, /robot online|last seen/i);
});

test("sync Inspector validates and renders a persisted heartbeat without losing zero facts", () => {
  const value = runtimeHeartbeatFixture();
  assert.doesNotThrow(() => validateSyncIndex(value));
  const html = renderSyncIndex(value);
  assert.match(html, /CONNECTIVITY ONLINE/);
  assert.match(html, /Source observed 2023-11-14T22:13:30\.000000000Z/);
  assert.match(html, /Hub recorded 2023-11-14T22:13:20\.000000000Z/);
  assert.match(html, /WORKLOAD_MTLS · HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED/);
  assert.match(html, /Unresolved items.*0/s);
  assert.match(html, /Free bytes.*0/s);
  assert.match(html, /POLICY_STALE/);
  assert.match(html, /controller · 1\.2\.3/);
  assert.match(html, /SHA-256 0{64}/);
  assert.match(html, /aria-labelledby="sync-robot-/);
  assert.doesNotMatch(html, /Connectivity unknown/);
});

test("sync Inspector validates an explicit Goodbye and keeps prior heartbeat provenance distinct", () => {
  const value = runtimeGoodbyeFixture();
  assert.doesNotThrow(() => validateSyncIndex(value));
  const runtime = value.robots[0].runtime_observation;
  assert.notEqual(
    runtime.lifecycle.observation_id,
    runtime.heartbeat.observation_id,
  );
  const html = renderSyncIndex(value);
  assert.match(html, /CONNECTIVITY OFFLINE/);
  assert.match(html, /GOODBYE/);
  assert.match(html, /Heartbeat runtime facts/);
  assert.match(html, /PERSISTED_CANONICAL_GOODBYE/);
});

test("sync runtime validation rejects hostile, noncanonical, and contradictory source facts", () => {
  const newline = runtimeHeartbeatFixture();
  newline.robots[0].runtime_observation.heartbeat.degraded.reasons[0].guidance =
    "safe\nunsafe";
  assert.throws(
    () => validateSyncIndex(newline),
    /bounded ASCII runtime text/i,
  );

  const duplicateArtifact = runtimeHeartbeatFixture();
  duplicateArtifact.robots[0].runtime_observation.heartbeat.artifacts.push({
    ...duplicateArtifact.robots[0].runtime_observation.heartbeat.artifacts[0],
    version: "1.2.4",
  });
  assert.throws(
    () => validateSyncIndex(duplicateArtifact),
    /unique artifact names/i,
  );

  const badTransport = runtimeHeartbeatFixture();
  badTransport.robots[0].runtime_observation.heartbeat.transport.authentication =
    "LOCAL_DEVELOPMENT_ONLY";
  assert.throws(
    () => validateSyncIndex(badTransport),
    /transport and authentication/i,
  );

  const badNanos = runtimeGoodbyeFixture();
  badNanos.robots[0].runtime_observation.heartbeat.recorded_at = {
    seconds: "1700000005",
    nanos: 9,
    rfc3339: "2023-11-14T22:13:25.000000009Z",
  };
  assert.throws(
    () => validateSyncIndex(badNanos),
    /Goodbye lifecycle cannot precede|persisted heartbeat/i,
  );
});

test("sync runtime text accepts only printable ASCII and rejects boundary values", () => {
  for (const value of [" ", "~", " ~"]) {
    const valid = runtimeHeartbeatFixture();
    valid.robots[0].runtime_observation.heartbeat.degraded.reasons[0].guidance =
      value;
    assert.doesNotThrow(() => validateSyncIndex(valid));
  }
  for (const value of ["\t", "\x1f", "\x7f", "é", "", "a".repeat(1025)]) {
    const invalid = runtimeHeartbeatFixture();
    invalid.robots[0].runtime_observation.heartbeat.degraded.reasons[0].guidance =
      value;
    assert.throws(
      () => validateSyncIndex(invalid),
      /bounded ASCII runtime text/i,
      `expected ${JSON.stringify(value)} to be rejected`,
    );
  }
});

test("sync Inspector requires explicitly unattested Hub-recorded workload provenance", () => {
  const legacy = runtimeHeartbeatFixture();
  legacy.robots[0].runtime_observation.heartbeat.transport.authentication =
    "WORKLOAD_MTLS_AUTHENTICATED";
  assert.throws(
    () => validateSyncIndex(legacy),
    /supported authentication profile/i,
  );

  const mismatched = runtimeHeartbeatFixture();
  mismatched.robots[0].runtime_observation.heartbeat.transport = {
    profile: "LOCAL_DEVELOPMENT_ONLY",
    authentication: "HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED",
  };
  assert.throws(
    () => validateSyncIndex(mismatched),
    /transport and authentication profiles disagree/i,
  );
});

test("sync Inspector rejects zero lifecycle revisions and session epochs", () => {
  for (const mutate of [
    (value) => {
      value.robots[0].boots[0].active_session_epoch = "0";
      value.robots[0].runtime_observation.lifecycle.session_epoch = "0";
      value.robots[0].runtime_observation.heartbeat.session_epoch = "0";
    },
    (value) => {
      value.robots[0].runtime_observation.lifecycle.producer_revision = "0";
    },
    (value) => {
      value.robots[0].runtime_observation.heartbeat.producer_revision = "0";
    },
  ]) {
    const invalid = runtimeHeartbeatFixture();
    mutate(invalid);
    assert.throws(() => validateSyncIndex(invalid), /positive uint64/i);
  }
});

test("sync Inspector rejects every partial queue observation from a hostile response", () => {
  for (const [status, itemCount, byteCount] of [
    ["UNKNOWN", "1", null],
    ["UNKNOWN", null, "1"],
    ["NOT_REPORTED", "1", null],
    ["NOT_REPORTED", null, "1"],
    ["REPORTED", "1", null],
    ["REPORTED", null, "1"],
  ]) {
    const invalid = runtimeHeartbeatFixture();
    invalid.robots[0].runtime_observation.heartbeat.event_queue = {
      item_count: itemCount,
      byte_count: byteCount,
      status,
    };
    invalid.robots[0].edge_event_backlog_status = status;
    assert.throws(
      () => validateSyncIndex(invalid),
      /both queue values or neither/i,
    );
  }
});

test("sync Inspector keeps disk status paired with its single value", () => {
  for (const [status, freeBytes] of [
    ["UNKNOWN", "1"],
    ["NOT_REPORTED", "1"],
    ["REPORTED", null],
  ]) {
    const invalid = runtimeHeartbeatFixture();
    invalid.robots[0].runtime_observation.heartbeat.disk = {
      free_bytes: freeBytes,
      status,
    };
    invalid.robots[0].edge_disk_status = status;
    assert.throws(
      () => validateSyncIndex(invalid),
      /reported zero from unavailable/i,
    );
  }
});

test("Event failure explanation is lazy, exact-boot named, and only offered for failures", () => {
  const html = renderSyncIndex(fixture());
  assert.match(html, /Explain Event failures/);
  assert.match(
    html,
    new RegExp(
      `aria-label="Explain Event failures for robot ${ROBOT_ID} boot ${BOOT_ID}"`,
    ),
  );
  assert.match(
    html,
    new RegExp(
      `data-sync-event-errors-robot="${ROBOT_ID}" data-sync-event-errors-boot="${BOOT_ID}"`,
    ),
  );
  assert.match(html, /Detailed Event error reasons.+NOT INCLUDED/s);

  const empty = fixture();
  empty.robots[0].boots[0].event_results.rejected = "0";
  empty.robots[0].boots[0].event_results.quarantined = "0";
  assert.doesNotMatch(renderSyncIndex(empty), /Explain Event failures/);
});

test("Event failure explanation renders bounded groups, exact timestamps, and a red-first limitation", () => {
  const html = renderSyncEventErrors(
    errorFixture({
      more_errors_available: true,
      included_error_count: "64",
      causes: [
        {
          result_status: "REJECTED",
          reason_code: "SCOPE_MISMATCH",
          recent_occurrence_count: "63",
          latest_result_persisted_at: eventTime(1_700_000_010),
        },
        {
          result_status: "QUARANTINED",
          reason_code: "UNKNOWN_SCHEMA",
          recent_occurrence_count: "1",
          latest_result_persisted_at: eventTime(1_700_000_009),
        },
      ],
    }),
  );
  assert.match(html, /EVENT FAILURE CAUSES/);
  assert.match(html, /REJECTED · SCOPE_MISMATCH/);
  assert.match(html, /QUARANTINED · UNKNOWN_SCHEMA/);
  assert.match(html, /Latest persisted 2023-11-14T22:13:30\.000000000Z/);
  assert.match(html, /LATEST 64 ONLY/);
  assert.match(html, /older persisted error results are omitted/);
  assert.match(html, /does not establish liveness, Authority, or safe retry/);
  assert.doesNotMatch(html, /secret|digest|path|private message/i);
});

test("Event failure explanation renders an honest empty result", () => {
  const html = renderSyncEventErrors(
    errorFixture({
      causes: [],
      diagnosis: "NO_REJECTED_OR_QUARANTINED_RESULTS",
      included_error_count: "0",
    }),
  );
  assert.match(html, /No rejected or quarantined Event results are visible/);
  assert.match(html, /LATEST 64 PERSISTED ERROR RESULTS/);
  assert.match(html, /does not claim complete history/);
});

test("Event failure response validation fails closed on authority, identity, order, reason, and exact-value violations", () => {
  const mutations = [
    (value) => {
      value.authority_evaluated = true;
    },
    (value) => {
      value.robot_id = "01989abc-0000-7000-8000-000000000009";
    },
    (value) => {
      value.causes.reverse();
    },
    (value) => {
      value.causes[0].reason_code = "SECRET_DIGEST";
    },
    (value) => {
      value.causes[0].recent_occurrence_count = "01";
    },
    (value) => {
      value.causes[0].latest_result_persisted_at.rfc3339 =
        '<img src=x onerror="boom">';
    },
    (value) => {
      value.causes[0].latest_result_persisted_at.rfc3339 =
        "2023-11-14T22:13:20.000000000Z";
    },
  ];
  for (const mutate of mutations) {
    const invalid = errorFixture();
    mutate(invalid);
    assert.throws(
      () => validateSyncEventErrors(invalid, ROBOT_ID, BOOT_ID),
      /authority|identity|order|reason|uint64|timestamp|time|deterministic/i,
    );
  }
});

test("ordinary sync-index timestamps enforce exact Protobuf UTC values", () => {
  const mismatched = {
    seconds: "1700000001",
    nanos: 0,
    rfc3339: "2023-11-14T22:13:20.000000000Z",
  };
  const timestampFields = [
    (value) => {
      value.robots[0].active_manifest.registered_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].active_session_opened_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].head_updated_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].latest_result_persisted_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].evidence.latest_ticket_issued_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].evidence.latest_upload_verified_at = mismatched;
    },
    (value) => {
      value.robots[0].boots[0].evidence.latest_durability_persisted_at =
        mismatched;
    },
  ];
  for (const setTimestamp of timestampFields) {
    const value = fixture();
    setTimestamp(value);
    assert.throws(
      () => validateSyncIndex(value),
      /canonical|seconds and nanos|timestamp/i,
    );
  }

  const outsideRange = fixture();
  outsideRange.robots[0].boots[0].head_updated_at = {
    seconds: "253402300800",
    nanos: 0,
    rfc3339: "9999-12-31T23:59:59.000000000Z",
  };
  assert.throws(
    () => validateSyncIndex(outsideRange),
    /Protobuf timestamp range/i,
  );
});

test("Event failure response rejects redaction leaks and preserves an accessible exact-target panel", () => {
  const redacted = errorFixture();
  redacted.secret_digest = "deadbeef";
  assert.throws(
    () => validateSyncEventErrors(redacted, ROBOT_ID, BOOT_ID),
    /unexpected field set/,
  );

  const indexHtml = renderSyncIndex(fixture());
  const action = indexHtml.match(
    /<button class="event-error-action"[^>]*aria-controls="([^"]+)"[^>]*aria-label="([^"]+)"[^>]*>/,
  );
  assert.ok(action);
  assert.equal(
    action[2],
    `Explain Event failures for robot ${ROBOT_ID} boot ${BOOT_ID}`,
  );
  assert.match(
    indexHtml,
    new RegExp(
      `id="${action[1]}"[^>]*role="region"[^>]*aria-label="Event failure explanation for robot ${ROBOT_ID} boot ${BOOT_ID}"`,
    ),
  );
  const detailHtml = renderSyncEventErrors(errorFixture());
  const title = detailHtml.match(
    /<section class="sync-error-panel" aria-labelledby="([^"]+)">[\s\S]*?<h4 id="([^\"]+)">/,
  );
  assert.ok(title);
  assert.equal(title[1], title[2]);
  assert.match(title[2], new RegExp(`${ROBOT_ID}-${BOOT_ID}`));
});

test("Event failure response rejects zero-count, duplicate, and over-cardinality groups", () => {
  const zeroCount = errorFixture({ included_error_count: "1" });
  zeroCount.causes[0].recent_occurrence_count = "0";
  assert.throws(
    () => validateSyncEventErrors(zeroCount, ROBOT_ID, BOOT_ID),
    /positive|occurrence/i,
  );

  const duplicate = errorFixture();
  duplicate.causes[1].result_status = duplicate.causes[0].result_status;
  duplicate.causes[1].reason_code = duplicate.causes[0].reason_code;
  assert.throws(
    () => validateSyncEventErrors(duplicate, ROBOT_ID, BOOT_ID),
    /duplicate|unique/i,
  );

  const overCardinality = errorFixture({
    included_error_count: "13",
    causes: Array.from({ length: 13 }, (_, index) => ({
      result_status: "REJECTED",
      reason_code: "INVALID_ENVELOPE",
      recent_occurrence_count: "1",
      latest_result_persisted_at: eventTime(1_700_000_100 - index),
    })),
  });
  assert.throws(
    () => validateSyncEventErrors(overCardinality, ROBOT_ID, BOOT_ID),
    /12|group/i,
  );
});

test("Event error timestamps enforce the Protobuf range and exact UTC nanoseconds", () => {
  const boundary = (seconds, nanos, rfc3339) =>
    errorFixture({
      included_error_count: "1",
      causes: [
        {
          result_status: "REJECTED",
          reason_code: "SCOPE_MISMATCH",
          recent_occurrence_count: "1",
          latest_result_persisted_at: { seconds, nanos, rfc3339 },
        },
      ],
    });

  assert.doesNotThrow(() =>
    validateSyncEventErrors(
      boundary("-62135596800", 999999999, "0001-01-01T00:00:00.999999999Z"),
      ROBOT_ID,
      BOOT_ID,
    ),
  );
  assert.doesNotThrow(() =>
    validateSyncEventErrors(
      boundary("253402300799", 999999999, "9999-12-31T23:59:59.999999999Z"),
      ROBOT_ID,
      BOOT_ID,
    ),
  );

  for (const invalid of [
    boundary("-62135596801", 0, "0000-12-31T23:59:59.000000000Z"),
    boundary("253402300800", 0, "9999-12-31T23:59:59.000000000Z"),
  ]) {
    assert.throws(
      () => validateSyncEventErrors(invalid, ROBOT_ID, BOOT_ID),
      /Protobuf timestamp range/i,
    );
  }
  assert.throws(
    () =>
      validateSyncEventErrors(
        boundary("-62135596800", 1, "0001-01-01T00:00:00.000000000Z"),
        ROBOT_ID,
        BOOT_ID,
      ),
    /seconds and nanos|nanoseconds/i,
  );
});

test("sync Inspector rejects duplicate robot identities and duplicate boot targets", () => {
  const duplicateRobot = fixture();
  duplicateRobot.robots.push({ ...duplicateRobot.robots[0], boots: [] });
  assert.throws(
    () => validateSyncIndex(duplicateRobot),
    /duplicate|unique.*robot|robot.*unique/i,
  );

  const duplicateBoot = fixture();
  duplicateBoot.robots[0].boots.push({ ...duplicateBoot.robots[0].boots[0] });
  assert.throws(
    () => validateSyncIndex(duplicateBoot),
    /duplicate|unique.*boot|target/i,
  );
});

test("sync Inspector rejects fabricated authority, liveness, controls, and malformed exact values", () => {
  for (const mutate of [
    (value) => {
      value.authority_evaluated = true;
    },
    (value) => {
      value.connectivity_status_available = false;
    },
    (value) => {
      value.robots[0].connectivity_status = "INVALID";
    },
    (value) => {
      value.robots[0].controls_available = true;
    },
    (value) => {
      value.robots[0].boots[0].active_session_epoch = "01";
    },
  ]) {
    const invalid = fixture();
    mutate(invalid);
    assert.throws(
      () => renderSyncIndex(invalid),
      /authority|connectivity|control|uint64/i,
    );
  }
});

test("sync Inspector escapes hostile stored text and rejects remote capability targets", async () => {
  const hostile = fixture();
  hostile.robots[0].boots[0].selected_protocol_version =
    '<img src=x onerror="boom">';
  const html = renderSyncIndex(hostile);
  assert.doesNotMatch(html, /<img/);
  assert.match(html, /&lt;img/);

  await assert.rejects(
    loadSyncIndex("https://api.example.com", CAPABILITY, async () => {
      throw new Error("remote fetch must not run");
    }),
    /loopback/i,
  );
});

test("an older overlapping sync response cannot replace the latest projection", async () => {
  let resolveFirst;
  let resolveSecond;
  const firstResponse = new Promise((resolve) => {
    resolveFirst = resolve;
  });
  const secondResponse = new Promise((resolve) => {
    resolveSecond = resolve;
  });
  const requests = createLatestRequestGate();
  const response = (body) => ({
    ok: true,
    status: 200,
    async json() {
      return body;
    },
  });
  const firstSequence = requests.next();
  const first = loadLatestSyncIndex(
    requests,
    firstSequence,
    "http://127.0.0.1:8081",
    CAPABILITY,
    (url) => (url.includes(":8081") ? firstResponse : secondResponse),
  );
  const secondSequence = requests.next();
  const second = loadLatestSyncIndex(
    requests,
    secondSequence,
    "http://127.0.0.1:8082",
    CAPABILITY,
    (url) => (url.includes(":8081") ? firstResponse : secondResponse),
  );

  const latest = fixture();
  latest.robots[0].boots[0].active_session_epoch = "3";
  resolveSecond(response(latest));
  assert.equal((await second).robots[0].boots[0].active_session_epoch, "3");
  resolveFirst(response(fixture()));
  assert.equal(await first, null);
});

test("an older overlapping Event error response cannot replace the latest boot explanation", async () => {
  let resolveFirst;
  let resolveSecond;
  const firstResponse = new Promise((resolve) => {
    resolveFirst = resolve;
  });
  const secondResponse = new Promise((resolve) => {
    resolveSecond = resolve;
  });
  const requests = createLatestRequestGate();
  const response = (body) => ({
    ok: true,
    status: 200,
    async json() {
      return body;
    },
  });
  const firstSequence = requests.next();
  const first = loadLatestSyncEventErrors(
    requests,
    firstSequence,
    "http://127.0.0.1:8081",
    CAPABILITY,
    ROBOT_ID,
    BOOT_ID,
    () => firstResponse,
  );
  const secondSequence = requests.next();
  const second = loadLatestSyncEventErrors(
    requests,
    secondSequence,
    "http://127.0.0.1:8082",
    CAPABILITY,
    ROBOT_ID,
    BOOT_ID,
    () => secondResponse,
  );
  resolveSecond(response(errorFixture({ included_error_count: "3" })));
  assert.equal((await second).included_error_count, "3");
  resolveFirst(response(errorFixture({ included_error_count: "3" })));
  assert.equal(await first, null);
});

test("two Event-error actions clear the superseded target and keep only the latest target populated", async () => {
  class FakeElement {
    constructor(attributes = {}) {
      this.attributes = new Map(Object.entries(attributes));
      this.listeners = new Map();
      this.children = [];
      this.parentNode = null;
      this.innerHTML = "";
      this.hidden = false;
      this.textContent = "";
      this.value = "";
    }

    addEventListener(type, listener) {
      this.listeners.set(type, listener);
    }

    dispatchEvent(event) {
      this.listeners.get(event.type)?.(event);
      this.parentNode?.dispatchEvent(event);
    }

    append(...children) {
      for (const child of children) {
        child.parentNode = this;
        this.children.push(child);
      }
    }

    contains(node) {
      return (
        node === this || this.children.some((child) => child.contains(node))
      );
    }

    closest(selector) {
      return selector === "[data-sync-event-errors-robot]" &&
        this.getAttribute("data-sync-event-errors-robot")
        ? this
        : null;
    }

    getAttribute(name) {
      return this.attributes.get(name) ?? null;
    }

    setAttribute(name, value) {
      this.attributes.set(name, String(value));
    }

    focus() {}
  }

  const form = new FakeElement();
  const apiBase = new FakeElement();
  apiBase.value = "http://127.0.0.1:8081";
  const capability = new FakeElement();
  capability.value = CAPABILITY;
  form.elements = { api_base: apiBase, memory_capability: capability };
  const status = new FakeElement();
  const results = new FakeElement();
  const panelOne = new FakeElement({
    id: "sync-event-errors-one",
    "aria-busy": "false",
  });
  const panelTwo = new FakeElement({
    id: "sync-event-errors-two",
    "aria-busy": "false",
  });
  const actionOne = new FakeElement({
    "aria-controls": "sync-event-errors-one",
    "aria-expanded": "false",
    "data-sync-event-errors-robot": ROBOT_ID,
    "data-sync-event-errors-boot": BOOT_ID,
  });
  const actionTwo = new FakeElement({
    "aria-controls": "sync-event-errors-two",
    "aria-expanded": "false",
    "data-sync-event-errors-robot": ROBOT_ID,
    "data-sync-event-errors-boot": SECOND_BOOT_ID,
  });
  results.append(actionOne, panelOne, actionTwo, panelTwo);
  const byId = new Map([
    ["sync-event-errors-one", panelOne],
    ["sync-event-errors-two", panelTwo],
  ]);
  const documentRef = {
    querySelector(selector) {
      return {
        "#sync-inspector-form": form,
        "#sync-inspector-status": status,
        "#sync-inspector-results": results,
      }[selector];
    },
    getElementById(id) {
      return byId.get(id) ?? null;
    },
  };
  const pending = [];
  const priorElement = globalThis.Element;
  const priorFetch = globalThis.fetch;
  globalThis.Element = FakeElement;
  globalThis.fetch = async (_url, options) =>
    new Promise((resolve) => pending.push({ resolve, signal: options.signal }));

  try {
    boot(documentRef);
    results.dispatchEvent({ type: "click", target: actionOne });
    assert.equal(pending.length, 1);
    pending[0].resolve({
      ok: true,
      status: 200,
      async json() {
        return errorFixture({ included_error_count: "3" });
      },
    });
    await new Promise((resolve) => setImmediate(resolve));
    assert.match(panelOne.innerHTML, /EVENT FAILURE CAUSES/);
    assert.equal(panelOne.hidden, false);
    assert.equal(actionOne.getAttribute("aria-expanded"), "true");

    results.dispatchEvent({ type: "click", target: actionTwo });
    assert.equal(pending.length, 2);
    assert.equal(panelOne.innerHTML, "");
    assert.equal(panelOne.hidden, true);
    assert.equal(actionOne.getAttribute("aria-expanded"), "false");
    assert.equal(panelOne.getAttribute("aria-busy"), "false");
    assert.equal(panelTwo.getAttribute("aria-busy"), "true");

    pending[1].resolve({
      ok: true,
      status: 200,
      async json() {
        return errorFixture({ robot_boot_id: SECOND_BOOT_ID });
      },
    });
    await new Promise((resolve) => setImmediate(resolve));
    const latestHtml = panelTwo.innerHTML;
    assert.equal(panelTwo.getAttribute("aria-busy"), "false");
    assert.match(latestHtml, new RegExp(SECOND_BOOT_ID));
    assert.equal(panelOne.innerHTML, "");
    assert.equal(panelOne.hidden, true);
    assert.equal(actionOne.getAttribute("aria-expanded"), "false");
    assert.equal(panelTwo.getAttribute("aria-busy"), "false");
    assert.equal(panelTwo.innerHTML, latestHtml);
  } finally {
    if (priorElement === undefined) delete globalThis.Element;
    else globalThis.Element = priorElement;
    globalThis.fetch = priorFetch;
  }
});

test("contract-valid long diagnostic versions wrap instead of clipping", async () => {
  const envelope = fixture();
  envelope.robots[0].active_manifest.active_manifest_version = "m".repeat(256);
  envelope.robots[0].boots[0].selected_protocol_version = "p".repeat(128);
  assert.match(renderSyncIndex(envelope), new RegExp(`m{256}|p{128}`));

  const css = await readFile(
    new URL("../app/sync/styles.css", import.meta.url),
    "utf8",
  );
  assert.match(css, /\.sync-(?:robot|boot) dd[^}]*overflow-wrap:\s*anywhere/s);
});

test("page copy does not overwrite persisted runtime facts with a global unknown claim", async () => {
  const [html, script] = await Promise.all([
    readFile(new URL("../app/sync/index.html", import.meta.url), "utf8"),
    readFile(new URL("../app/sync/app.js", import.meta.url), "utf8"),
  ]);

  assert.doesNotMatch(
    html,
    /without inventing robot liveness\s+or Edge runtime state/,
  );
  assert.doesNotMatch(
    script,
    /Connectivity and Edge runtime state remain unknown/,
  );
  assert.match(html, /retained Edge runtime\s+observations/);
  assert.match(script, /not present-tense reachability/);
});
