import { createLatestRequestGate } from "../events/app.js";

export { createLatestRequestGate };

const CONTRACT = "engram.inspector-sync-index/draft-v1";
const EVENT_ERRORS_CONTRACT = "engram.inspector-sync-event-errors/draft-v1";
const ACCESS = "engram.local-memory-inspector-capability/v1";
const EVENT_ERRORS_OBSERVATION = "PERSISTED_HUB_EVENT_RESULT_REASONS_ONLY";
const EVENT_ERRORS_WINDOW = "LATEST_64_PERSISTED_ERROR_RESULTS";
const EVENT_ERRORS_SCOPE = "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE";
const EVENT_ERRORS_DIAGNOSES = new Set([
  "CAUSES_FOUND",
  "NO_REJECTED_OR_QUARANTINED_RESULTS",
]);
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const UNSIGNED_DECIMAL = /^(?:0|[1-9][0-9]*)$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const UINT64_MAX = 18_446_744_073_709_551_615n;
const MIN_TIMESTAMP_SECONDS = -62_135_596_800n;
const MAX_TIMESTAMP_SECONDS = 253_402_300_799n;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const NOT_REPORTED_FIELDS = [
  "edge_event_backlog_status",
  "edge_evidence_backlog_status",
  "edge_disk_status",
  "degraded_mode_status",
  "policy_version_status",
  "model_version_status",
  "artifact_update_hint_status",
];
const EVENT_ERROR_STATUSES = ["REJECTED", "QUARANTINED"];
const EVENT_ERROR_REASONS = [
  "INVALID_ENVELOPE",
  "UNKNOWN_SCHEMA",
  "INTEGRITY_OR_SOURCE_REJECTED",
  "SCOPE_MISMATCH",
  "STALE_POLICY_MATCH",
  "IDENTITY_CONFLICT",
];
const RFC3339_EXACT = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{9}Z$/;

function object(value, label) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} must be an object`);
  }
  return value;
}

function exactKeys(value, expected, label) {
  const actual = Object.keys(value).sort();
  const wanted = [...expected].sort();
  if (
    actual.length !== wanted.length ||
    actual.some((key, index) => key !== wanted[index])
  ) {
    throw new Error(`${label} has an unexpected field set`);
  }
}

function string(value, label) {
  if (
    typeof value !== "string" ||
    value.length === 0 ||
    value.trim() !== value
  ) {
    throw new Error(`${label} must be an exact nonempty string`);
  }
  return value;
}

function uint64(value, label) {
  if (
    typeof value !== "string" ||
    !UNSIGNED_DECIMAL.test(value) ||
    BigInt(value) > UINT64_MAX
  ) {
    throw new Error(`${label} must be an exact uint64 decimal string`);
  }
  return value;
}

function nullableUint64(value, label) {
  return value === null ? null : uint64(value, label);
}

function exactTime(value, label) {
  object(value, label);
  exactKeys(value, ["seconds", "nanos", "rfc3339"], label);
  if (
    typeof value.seconds !== "string" ||
    !SIGNED_DECIMAL.test(value.seconds) ||
    !Number.isInteger(value.nanos) ||
    value.nanos < 0 ||
    value.nanos > 999_999_999
  ) {
    throw new Error(`${label} must preserve exact seconds and nanos`);
  }
  string(value.rfc3339, `${label}.rfc3339`);
  return value;
}

function exactEventTime(value, label) {
  exactTime(value, label);
  if (!RFC3339_EXACT.test(value.rfc3339)) {
    throw new Error(`${label} must be an exact RFC3339 timestamp`);
  }
  const seconds = BigInt(value.seconds);
  if (seconds < MIN_TIMESTAMP_SECONDS || seconds > MAX_TIMESTAMP_SECONDS) {
    throw new Error(`${label} must be inside the Protobuf timestamp range`);
  }
  const milliseconds =
    seconds * 1000n + BigInt(Math.floor(value.nanos / 1_000_000));
  const date = new Date(Number(milliseconds));
  if (Number.isNaN(date.getTime())) {
    throw new Error(`${label} is outside the exact timestamp range`);
  }
  const canonical = date
    .toISOString()
    .replace(/\.\d{3}Z$/, `.${String(value.nanos).padStart(9, "0")}Z`);
  if (value.rfc3339 !== canonical) {
    throw new Error(
      `${label} seconds and nanos must match its exact UTC RFC3339 timestamp`,
    );
  }
  return value;
}

function nullableTime(value, label) {
  return value === null ? null : exactTime(value, label);
}

function boundedArray(value, label) {
  if (!Array.isArray(value) || value.length > 256) {
    throw new Error(`${label} must be a bounded array`);
  }
  return value;
}

function uuid(value, label) {
  if (!UUID_V7.test(value)) throw new Error(`${label} must be UUIDv7`);
  return value;
}

function validateManifest(value, label) {
  if (value === null) return;
  object(value, label);
  exactKeys(
    value,
    [
      "active_manifest_version",
      "activation_generation",
      "registered_at",
      "integrity_verified",
    ],
    label,
  );
  string(value.active_manifest_version, `${label}.active_manifest_version`);
  if (
    uint64(value.activation_generation, `${label}.activation_generation`) ===
    "0"
  ) {
    throw new Error("activation_generation must be positive");
  }
  exactTime(value.registered_at, `${label}.registered_at`);
  if (value.integrity_verified !== false) {
    throw new Error(
      "Draft manifest integrity cannot be represented as verified",
    );
  }
}

function validateEventResults(value, label) {
  object(value, label);
  exactKeys(value, ["accepted", "duplicate", "rejected", "quarantined"], label);
  for (const field of ["accepted", "duplicate", "rejected", "quarantined"]) {
    uint64(value[field], `${label}.${field}`);
  }
}

function validateEventErrorCause(value, label, previous) {
  object(value, label);
  exactKeys(
    value,
    [
      "result_status",
      "reason_code",
      "recent_occurrence_count",
      "latest_result_persisted_at",
    ],
    label,
  );
  if (!EVENT_ERROR_STATUSES.includes(value.result_status)) {
    throw new Error(`${label}.status must be REJECTED or QUARANTINED`);
  }
  if (!EVENT_ERROR_REASONS.includes(value.reason_code)) {
    throw new Error(`${label}.reason_code is not a stable Event reason code`);
  }
  const count = uint64(
    value.recent_occurrence_count,
    `${label}.recent_occurrence_count`,
  );
  if (count === "0") {
    throw new Error(`${label}.recent_occurrence_count must be positive`);
  }
  exactEventTime(
    value.latest_result_persisted_at,
    `${label}.latest_result_persisted_at`,
  );
  const timestamp = {
    seconds: BigInt(value.latest_result_persisted_at.seconds),
    nanos: value.latest_result_persisted_at.nanos,
  };
  const tieBreak =
    EVENT_ERROR_STATUSES.indexOf(value.result_status) *
      EVENT_ERROR_REASONS.length +
    EVENT_ERROR_REASONS.indexOf(value.reason_code);
  if (previous !== null) {
    if (
      timestamp.seconds > previous.timestamp.seconds ||
      (timestamp.seconds === previous.timestamp.seconds &&
        timestamp.nanos > previous.timestamp.nanos) ||
      (timestamp.seconds === previous.timestamp.seconds &&
        timestamp.nanos === previous.timestamp.nanos &&
        tieBreak <= previous.tieBreak)
    ) {
      throw new Error(
        "Event error causes must be newest first in deterministic order",
      );
    }
  }
  return {
    count,
    timestamp,
    tieBreak,
    identity: `${value.result_status}\0${value.reason_code}`,
  };
}

export function validateSyncEventErrors(value, robotId, bootId) {
  object(value, "sync Event error envelope");
  exactKeys(
    value,
    [
      "contract_version",
      "authority_evaluated",
      "access_profile",
      "receipt_authority",
      "observation_profile",
      "window_profile",
      "scope_interpretation",
      "newest_first",
      "robot_id",
      "robot_boot_id",
      "diagnosis",
      "included_error_count",
      "more_errors_available",
      "causes",
    ],
    "sync Event error envelope",
  );
  if (value.contract_version !== EVENT_ERRORS_CONTRACT) {
    throw new Error("unexpected sync Event error contract");
  }
  if (value.authority_evaluated !== false) {
    throw new Error("Event error view must not claim authority");
  }
  if (value.access_profile !== ACCESS) {
    throw new Error("unexpected sync Event error access profile");
  }
  if (value.receipt_authority !== "LOCAL_DEVELOPMENT_ONLY") {
    throw new Error("unexpected sync Event error receipt authority");
  }
  if (value.observation_profile !== EVENT_ERRORS_OBSERVATION) {
    throw new Error("unexpected sync Event error observation profile");
  }
  if (value.window_profile !== EVENT_ERRORS_WINDOW) {
    throw new Error("unexpected sync Event error window profile");
  }
  if (value.scope_interpretation !== EVENT_ERRORS_SCOPE) {
    throw new Error("unexpected sync Event error scope");
  }
  if (value.newest_first !== true) {
    throw new Error("Event error causes must be newest first");
  }
  uuid(value.robot_id, "robot_id");
  uuid(value.robot_boot_id, "robot_boot_id");
  if (robotId !== undefined && value.robot_id !== robotId) {
    throw new Error("Event error robot identity does not match the request");
  }
  if (bootId !== undefined && value.robot_boot_id !== bootId) {
    throw new Error("Event error boot identity does not match the request");
  }
  if (typeof value.more_errors_available !== "boolean") {
    throw new Error("Event error availability must be a boolean");
  }
  if (!EVENT_ERRORS_DIAGNOSES.has(value.diagnosis)) {
    throw new Error("unexpected Event error diagnosis");
  }
  boundedArray(value.causes, "causes");
  if (
    value.causes.length >
    EVENT_ERROR_STATUSES.length * EVENT_ERROR_REASONS.length
  ) {
    throw new Error("Event error causes must be limited to 12 unique groups");
  }
  const included = uint64(value.included_error_count, "included_error_count");
  const includedCount = BigInt(included);
  if (includedCount > 64n) {
    throw new Error("included_error_count must fit the latest 64-result bound");
  }
  if (value.more_errors_available && included !== "64") {
    throw new Error(
      "more_errors_available requires exactly 64 included Event error results",
    );
  }
  let previous = null;
  let countTotal = 0n;
  const identities = new Set();
  for (const [index, cause] of value.causes.entries()) {
    previous = validateEventErrorCause(cause, `causes[${index}]`, previous);
    if (identities.has(previous.identity)) {
      throw new Error("Event error cause groups must be unique");
    }
    identities.add(previous.identity);
    countTotal += BigInt(previous.count);
  }
  if (includedCount !== countTotal) {
    throw new Error(
      "included_error_count must equal the grouped occurrence count",
    );
  }
  if (
    (value.causes.length === 0 &&
      value.diagnosis !== "NO_REJECTED_OR_QUARANTINED_RESULTS") ||
    (value.causes.length > 0 && value.diagnosis !== "CAUSES_FOUND")
  ) {
    throw new Error("Event error diagnosis must match the visible causes");
  }
  return value;
}

function validateEvidence(value, label) {
  object(value, label);
  exactKeys(
    value,
    [
      "ticket_count",
      "upload_observation_count",
      "durability_receipt_count",
      "tickets_without_upload_observation_count",
      "uploads_without_durability_receipt_count",
      "latest_ticket_issued_at",
      "latest_upload_verified_at",
      "latest_durability_persisted_at",
    ],
    label,
  );
  for (const field of [
    "ticket_count",
    "upload_observation_count",
    "durability_receipt_count",
    "tickets_without_upload_observation_count",
    "uploads_without_durability_receipt_count",
  ]) {
    uint64(value[field], `${label}.${field}`);
  }
  for (const field of [
    "latest_ticket_issued_at",
    "latest_upload_verified_at",
    "latest_durability_persisted_at",
  ]) {
    nullableTime(value[field], `${label}.${field}`);
  }
}

function validateBoot(value, label) {
  object(value, label);
  exactKeys(
    value,
    [
      "robot_boot_id",
      "active_session_id",
      "active_session_epoch",
      "session_count",
      "selected_protocol_version",
      "active_session_opened_at",
      "head_updated_at",
      "cursor_receipt_id",
      "resolved_through_source_sequence",
      "durable_watermark",
      "durable_beyond_contiguous_prefix",
      "event_batch_operation_count",
      "event_results",
      "event_result_reason_detail_status",
      "latest_result_persisted_at",
      "evidence",
    ],
    label,
  );
  uuid(value.robot_boot_id, `${label}.robot_boot_id`);
  uuid(value.active_session_id, `${label}.active_session_id`);
  uuid(value.cursor_receipt_id, `${label}.cursor_receipt_id`);
  uint64(value.active_session_epoch, `${label}.active_session_epoch`);
  if (uint64(value.session_count, `${label}.session_count`) === "0") {
    throw new Error("session_count must be positive");
  }
  string(value.selected_protocol_version, `${label}.selected_protocol_version`);
  exactTime(
    value.active_session_opened_at,
    `${label}.active_session_opened_at`,
  );
  exactTime(value.head_updated_at, `${label}.head_updated_at`);
  const resolved = nullableUint64(
    value.resolved_through_source_sequence,
    `${label}.resolved_through_source_sequence`,
  );
  const watermark = nullableUint64(
    value.durable_watermark,
    `${label}.durable_watermark`,
  );
  const derivedGap =
    watermark !== null &&
    (resolved === null || BigInt(watermark) > BigInt(resolved));
  if (value.durable_beyond_contiguous_prefix !== derivedGap) {
    throw new Error("durable gap flag must match exact cursor values");
  }
  uint64(
    value.event_batch_operation_count,
    `${label}.event_batch_operation_count`,
  );
  validateEventResults(value.event_results, `${label}.event_results`);
  if (value.event_result_reason_detail_status !== "NOT_INCLUDED") {
    throw new Error(
      "Event result reason detail must remain explicitly unavailable",
    );
  }
  nullableTime(
    value.latest_result_persisted_at,
    `${label}.latest_result_persisted_at`,
  );
  validateEvidence(value.evidence, `${label}.evidence`);
}

function validateRobot(value, index) {
  const label = `robots[${index}]`;
  object(value, label);
  exactKeys(
    value,
    [
      "robot_id",
      "connectivity_status",
      ...NOT_REPORTED_FIELDS,
      "controls_available",
      "active_manifest",
      "boots",
    ],
    label,
  );
  uuid(value.robot_id, `${label}.robot_id`);
  if (value.connectivity_status !== "UNKNOWN") {
    throw new Error(
      "connectivity must remain UNKNOWN without a heartbeat source",
    );
  }
  for (const field of NOT_REPORTED_FIELDS) {
    if (value[field] !== "NOT_REPORTED") {
      throw new Error(`${field} must remain NOT_REPORTED`);
    }
  }
  if (value.controls_available !== false) {
    throw new Error(
      "sync controls are unavailable without audited authorization",
    );
  }
  validateManifest(value.active_manifest, `${label}.active_manifest`);
  boundedArray(value.boots, `${label}.boots`).forEach((boot, bootIndex) =>
    validateBoot(boot, `${label}.boots[${bootIndex}]`),
  );
}

export function validateSyncIndex(value) {
  object(value, "sync Inspector envelope");
  exactKeys(
    value,
    [
      "contract_version",
      "authority_evaluated",
      "access_profile",
      "observation_profile",
      "receipt_authority",
      "connectivity_status_available",
      "edge_runtime_status_available",
      "controls_available",
      "robots",
    ],
    "sync Inspector envelope",
  );
  if (value.contract_version !== CONTRACT)
    throw new Error("unexpected sync contract");
  if (value.authority_evaluated !== false)
    throw new Error("sync view must not claim authority");
  if (value.access_profile !== ACCESS)
    throw new Error("unexpected sync access profile");
  if (value.observation_profile !== "PERSISTED_HUB_FACTS_ONLY") {
    throw new Error("unexpected observation profile");
  }
  if (value.receipt_authority !== "LOCAL_DEVELOPMENT_ONLY") {
    throw new Error("unexpected receipt authority");
  }
  if (value.connectivity_status_available !== false) {
    throw new Error("connectivity is not available from persisted Hub facts");
  }
  if (value.edge_runtime_status_available !== false) {
    throw new Error("Edge runtime state is not available from this contract");
  }
  if (value.controls_available !== false) {
    throw new Error(
      "sync controls are unavailable without audited authorization",
    );
  }
  let bootCount = 0;
  const robotIds = new Set();
  const bootTargets = new Set();
  boundedArray(value.robots, "robots").forEach((robot, index) => {
    if (robotIds.has(robot.robot_id)) {
      throw new Error("sync Inspector robot IDs must be unique");
    }
    robotIds.add(robot.robot_id);
    validateRobot(robot, index);
    for (const boot of robot.boots) {
      const target = `${robot.robot_id}\0${boot.robot_boot_id}`;
      if (bootTargets.has(target)) {
        throw new Error("sync Inspector robot/boot targets must be unique");
      }
      bootTargets.add(target);
      bootCount += 1;
    }
  });
  if (bootCount > 256) throw new Error("boots must be a bounded array");
  return value;
}

function apiBase(value) {
  const url = new URL(String(value).trim());
  if (!new Set(["http:", "https:"]).has(url.protocol)) {
    throw new Error("API base must use HTTP or HTTPS");
  }
  if (url.username || url.password)
    throw new Error("API base cannot contain credentials");
  if (!LOOPBACK_HOSTNAMES.has(url.hostname.toLowerCase())) {
    throw new Error(
      "API base must use the literal loopback host localhost, 127.0.0.1, or [::1]",
    );
  }
  url.search = "";
  url.hash = "";
  url.pathname = url.pathname.replace(/\/+$/, "");
  return url.toString().replace(/\/$/, "");
}

function capability(value) {
  if (typeof value !== "string" || !/^[!-~]{32,256}$/.test(value)) {
    throw new Error(
      "memory capability must be 32 to 256 printable ASCII bytes",
    );
  }
  return value;
}

export async function loadSyncIndex(
  base,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  const response = await fetchImpl(`${apiBase(base)}/v1/sync`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      "X-Engram-Memory-Capability": capability(memoryCapability),
    },
    ...(signal ? { signal } : {}),
  });
  if (!response.ok) {
    throw new Error(
      `Sync Inspector request failed with HTTP ${response.status}`,
    );
  }
  return validateSyncIndex(await response.json());
}

export async function loadSyncEventErrors(
  base,
  memoryCapability,
  robotId,
  bootId,
  fetchImpl = fetch,
  signal = null,
) {
  uuid(robotId, "robot_id");
  uuid(bootId, "robot_boot_id");
  const response = await fetchImpl(
    `${apiBase(base)}/v1/sync/${robotId}/boots/${bootId}/event-errors`,
    {
      method: "GET",
      headers: {
        Accept: "application/json",
        "X-Engram-Memory-Capability": capability(memoryCapability),
      },
      ...(signal ? { signal } : {}),
    },
  );
  if (!response.ok) {
    throw new Error(
      `Sync Event error request failed with HTTP ${response.status}`,
    );
  }
  return validateSyncEventErrors(await response.json(), robotId, bootId);
}

export async function loadLatestSyncIndex(
  requests,
  sequence,
  base,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  const envelope = await loadSyncIndex(
    base,
    memoryCapability,
    fetchImpl,
    signal,
  );
  return requests.isCurrent(sequence) ? envelope : null;
}

export async function loadLatestSyncEventErrors(
  requests,
  sequence,
  base,
  memoryCapability,
  robotId,
  bootId,
  fetchImpl = fetch,
  signal = null,
) {
  const envelope = await loadSyncEventErrors(
    base,
    memoryCapability,
    robotId,
    bootId,
    fetchImpl,
    signal,
  );
  return requests.isCurrent(sequence) ? envelope : null;
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function valueOrNone(value) {
  return value === null
    ? '<span class="quiet">None recorded</span>'
    : escapeHtml(value);
}

function timeOrNone(value) {
  return value === null ? "None recorded" : escapeHtml(value.rfc3339);
}

export function renderSyncEventErrors(envelope) {
  validateSyncEventErrors(envelope);
  const causes =
    envelope.causes.length === 0
      ? '<p class="quiet">No rejected or quarantined Event results are visible for this exact boot.</p>'
      : `<ul class="sync-error-causes">${envelope.causes
          .map(
            (cause) =>
              `<li><div><strong>${escapeHtml(cause.result_status)} · ${escapeHtml(cause.reason_code)}</strong><span>Recent occurrences ${escapeHtml(cause.recent_occurrence_count)} · Latest persisted ${escapeHtml(cause.latest_result_persisted_at.rfc3339)}</span></div><b aria-label="Recent occurrence count ${escapeHtml(cause.recent_occurrence_count)}">${escapeHtml(cause.recent_occurrence_count)}</b></li>`,
          )
          .join("")}</ul>`;
  const windowNote = envelope.more_errors_available
    ? "LATEST 64 ONLY — older persisted error results are omitted from this bounded read."
    : "LATEST 64 PERSISTED ERROR RESULTS — this bounded view does not claim complete history.";
  return `<section class="sync-error-panel" aria-labelledby="sync-error-title-${escapeHtml(envelope.robot_id)}-${escapeHtml(envelope.robot_boot_id)}">
    <header><div><p class="kicker">EVENT FAILURE CAUSES</p><h4 id="sync-error-title-${escapeHtml(envelope.robot_id)}-${escapeHtml(envelope.robot_boot_id)}">Robot ${escapeHtml(envelope.robot_id)} · boot ${escapeHtml(envelope.robot_boot_id)}</h4></div><span class="status-chip">HUB OBSERVATION</span></header>
    <p class="source-gap"><strong>Hub result dispositions only</strong><span>${escapeHtml(envelope.diagnosis)}. This does not establish liveness, Authority, or safe retry.</span></p>
    <p class="sync-error-count"><strong>Included recent error results</strong><span>${escapeHtml(envelope.included_error_count)}</span></p>
    ${causes}
    <p class="sync-error-window"><strong>${windowNote}</strong><span>Newest persisted result groups are shown first.</span></p>
  </section>`;
}

function eventErrorFailureMessage(error) {
  const status =
    error instanceof Error
      ? error.message.match(
          /^Sync Event error request failed with HTTP (\d{3})$/,
        )
      : null;
  return status
    ? `HTTP ${status[1]}. The exact scoped Event error read was denied or unavailable.`
    : "The bounded Event error response was malformed or unavailable.";
}

function hasEventFailures(boot) {
  return (
    BigInt(boot.event_results.rejected) +
      BigInt(boot.event_results.quarantined) >
    0n
  );
}

function eventErrorAction(robotId, boot) {
  if (!hasEventFailures(boot)) return "";
  const robot = escapeHtml(robotId);
  const bootId = escapeHtml(boot.robot_boot_id);
  const target = `sync-event-errors-${robot}-${bootId}`;
  return `<div class="sync-error-drilldown"><button class="event-error-action" type="button" aria-controls="${target}" aria-expanded="false" aria-label="Explain Event failures for robot ${robotId} boot ${boot.robot_boot_id}" data-sync-event-errors-robot="${robotId}" data-sync-event-errors-boot="${boot.robot_boot_id}">Explain Event failures</button><div id="${target}" class="sync-error-results" role="region" aria-label="Event failure explanation for robot ${robotId} boot ${boot.robot_boot_id}" aria-live="polite" aria-busy="false" tabindex="-1" hidden></div></div>`;
}

function renderBoot(boot, robotId) {
  return `<article class="sync-boot">
    <header><div><p class="kicker">ROBOT BOOT</p><h3>${escapeHtml(boot.robot_boot_id)}</h3></div><span class="status-chip">SESSION EPOCH ${escapeHtml(boot.active_session_epoch)}</span></header>
    <div class="source-gap"><strong>Connectivity unknown</strong><p>Head updated ${escapeHtml(boot.head_updated_at.rfc3339)}. This is a persisted lease/cursor mutation, not a heartbeat or last-seen signal.</p></div>
    <dl class="detail-grid">
      <div><dt>Protocol</dt><dd>${escapeHtml(boot.selected_protocol_version)}</dd></div>
      <div><dt>Sessions retained</dt><dd>${escapeHtml(boot.session_count)}</dd></div>
      <div><dt>Active session opened</dt><dd>${escapeHtml(boot.active_session_opened_at.rfc3339)}</dd></div>
      <div><dt>Cursor receipt</dt><dd><code>${escapeHtml(boot.cursor_receipt_id)}</code></dd></div>
      <div><dt>Hub-local contiguous sequence</dt><dd>${valueOrNone(boot.resolved_through_source_sequence)}</dd></div>
      <div><dt>Durable watermark</dt><dd>${valueOrNone(boot.durable_watermark)}${boot.durable_beyond_contiguous_prefix ? " · gap visible" : ""}</dd></div>
      <div><dt>Event batch operations</dt><dd>${escapeHtml(boot.event_batch_operation_count)}</dd></div>
      <div><dt>Latest Event result</dt><dd>${timeOrNone(boot.latest_result_persisted_at)}</dd></div>
    </dl>
    <section class="sync-domain"><h4>Durable Event results</h4><dl class="metric-grid">
      <div><dt>Accepted</dt><dd>${boot.event_results.accepted}</dd></div>
      <div><dt>Duplicate</dt><dd>${boot.event_results.duplicate}</dd></div>
      <div><dt>Rejected</dt><dd>${boot.event_results.rejected}</dd></div>
      <div><dt>Quarantined</dt><dd>${boot.event_results.quarantined}</dd></div>
    </dl><p class="quiet">Detailed Event error reasons · NOT INCLUDED IN THIS BOUNDED INDEX.</p>${eventErrorAction(robotId, boot)}</section>
    <section class="sync-domain"><h4>Hub Evidence transfer lifecycle</h4><dl class="metric-grid">
      <div><dt>Tickets</dt><dd>${boot.evidence.ticket_count}</dd></div>
      <div><dt>Upload observations</dt><dd>${boot.evidence.upload_observation_count}</dd></div>
      <div><dt>Durability receipts</dt><dd>${boot.evidence.durability_receipt_count}</dd></div>
      <div><dt>Tickets without upload observation</dt><dd>${boot.evidence.tickets_without_upload_observation_count}</dd></div>
      <div><dt>Uploads without durability receipt</dt><dd>${boot.evidence.uploads_without_durability_receipt_count}</dd></div>
    </dl><p class="quiet">Latest ticket ${timeOrNone(boot.evidence.latest_ticket_issued_at)} · upload ${timeOrNone(boot.evidence.latest_upload_verified_at)} · durability ${timeOrNone(boot.evidence.latest_durability_persisted_at)}.</p></section>
  </article>`;
}

function renderRobot(robot) {
  const manifest =
    robot.active_manifest === null
      ? '<div class="source-gap"><strong>No active manifest visible in this scope</strong><p>This sync head is visible without inventing a RobotManifest or claiming global absence.</p></div>'
      : `<dl class="detail-grid manifest-summary"><div><dt>Active manifest</dt><dd>v${escapeHtml(robot.active_manifest.active_manifest_version)}</dd></div><div><dt>Activation generation</dt><dd>${robot.active_manifest.activation_generation}</dd></div><div><dt>Integrity</dt><dd>UNVERIFIED DRAFT</dd></div><div><dt>Registered</dt><dd>${escapeHtml(robot.active_manifest.registered_at.rfc3339)}</dd></div></dl>`;
  const boots =
    robot.boots.length === 0
      ? '<div class="state-card"><strong>No Hub sync head visible in this scope</strong><span>The active manifest is visible, but this scoped read exposes no durable local sync boot.</span></div>'
      : robot.boots.map((boot) => renderBoot(boot, robot.robot_id)).join("");
  return `<article class="sync-robot"><header><div><p class="kicker">ROBOT</p><h2>${escapeHtml(robot.robot_id)}</h2></div><span class="status-chip">CONNECTIVITY UNKNOWN</span></header>
    ${manifest}
    <div class="unknown-grid" aria-label="Unavailable Edge observations">
      <span>Event backlog · NOT REPORTED</span><span>Evidence backlog · NOT REPORTED</span><span>Disk · NOT REPORTED</span><span>Degraded mode · NOT REPORTED</span><span>Policy/model versions · NOT REPORTED</span><span>Artifact hints · NOT REPORTED</span>
    </div>${boots}
    <section class="control-gap" aria-labelledby="controls-${escapeHtml(robot.robot_id)}"><h3 id="controls-${escapeHtml(robot.robot_id)}">Controls unavailable</h3><p id="control-note-${escapeHtml(robot.robot_id)}">No authorized, append-only audited sync-control endpoint exists.</p><div class="control-row"><button type="button" disabled aria-describedby="control-note-${escapeHtml(robot.robot_id)}">Retry unavailable</button><button type="button" disabled aria-describedby="control-note-${escapeHtml(robot.robot_id)}">Pause unavailable</button></div></section>
  </article>`;
}

export function renderSyncIndex(envelope) {
  validateSyncIndex(envelope);
  const notice =
    '<aside class="authority-notice" role="note"><strong>LOCAL DEVELOPMENT ONLY · OBSERVATION, NOT AUTHORITY</strong><span>Persisted Hub facts do not establish connectivity, Edge health, permission, or production receipt authority.</span></aside>';
  if (envelope.robots.length === 0) {
    return `${notice}<div class="state-card"><strong>No fleet observations</strong><span>No active manifest or Hub sync head is visible in this scoped local ledger.</span></div>`;
  }
  return `${notice}<div class="sync-fleet">${envelope.robots.map(renderRobot).join("")}</div>`;
}

export function boot(documentRef = globalThis.document) {
  const form = documentRef.querySelector("#sync-inspector-form");
  if (!form) return;
  const status = documentRef.querySelector("#sync-inspector-status");
  const results = documentRef.querySelector("#sync-inspector-results");
  const requests = createLatestRequestGate();
  const errorRequests = createLatestRequestGate();
  let abortController = null;
  let errorRequest = null;
  let eventErrorPanel = null;
  let eventErrorAction = null;

  function cancelEventErrorRequest() {
    errorRequests.next();
    const previous = errorRequest;
    if (previous && results.contains(previous.panel)) {
      previous.panel.setAttribute("aria-busy", "false");
    }
    previous?.controller.abort();
    if (eventErrorPanel && results.contains(eventErrorPanel)) {
      eventErrorPanel.innerHTML = "";
      eventErrorPanel.hidden = true;
      eventErrorPanel.setAttribute("aria-busy", "false");
    }
    eventErrorAction?.setAttribute("aria-expanded", "false");
    eventErrorPanel = null;
    eventErrorAction = null;
    errorRequest = null;
  }

  function invalidateScope() {
    requests.next();
    abortController?.abort();
    abortController = null;
    cancelEventErrorRequest();
    form.setAttribute("aria-busy", "false");
    results.setAttribute("aria-busy", "false");
    status.textContent =
      "Sync Inspector scope changed. Load the bounded projection again.";
    results.innerHTML =
      '<div class="state-card"><strong>Projection cleared</strong><span>No robot from the previous API base or memory capability remains visible.</span></div>';
  }

  for (const control of [
    form.elements.api_base,
    form.elements.memory_capability,
  ]) {
    control.addEventListener("input", invalidateScope);
  }
  results.addEventListener("click", async (event) => {
    const source = event.target;
    const action =
      typeof Element !== "undefined" && source instanceof Element
        ? source.closest("[data-sync-event-errors-robot]")
        : null;
    if (!action || !results.contains(action)) return;
    const panelId = action.getAttribute("aria-controls");
    const panel = panelId ? documentRef.getElementById(panelId) : null;
    if (!panel || !results.contains(panel)) return;

    const robotId = action.getAttribute("data-sync-event-errors-robot");
    const bootId = action.getAttribute("data-sync-event-errors-boot");
    cancelEventErrorRequest();
    const sequence = errorRequests.next();
    const controller = new AbortController();
    errorRequest = { controller, panel, sequence };
    eventErrorPanel = panel;
    eventErrorAction = action;
    action.setAttribute("aria-expanded", "true");
    panel.hidden = false;
    panel.setAttribute("aria-busy", "true");
    panel.innerHTML = `<div class="state-card"><strong>Loading Event failure causes</strong><span>Reading the latest bounded persisted results for robot ${escapeHtml(robotId)} boot ${escapeHtml(bootId)}.</span></div>`;

    try {
      const envelope = await loadLatestSyncEventErrors(
        errorRequests,
        sequence,
        form.elements.api_base.value,
        form.elements.memory_capability.value,
        robotId,
        bootId,
        fetch,
        controller.signal,
      );
      if (
        envelope === null ||
        !results.contains(panel) ||
        errorRequest?.sequence !== sequence ||
        errorRequest?.panel !== panel
      ) {
        return;
      }
      panel.innerHTML = renderSyncEventErrors(envelope);
      panel.setAttribute("aria-busy", "false");
      status.textContent = `Loaded bounded persisted Event failure causes for robot ${robotId} boot ${bootId}. This remains an observation only; liveness, Authority, and safe retry are unknown.`;
      panel.focus();
    } catch (error) {
      if (!errorRequests.isCurrent(sequence) || error?.name === "AbortError")
        return;
      panel.innerHTML = `<div class="state-card error" role="alert"><strong>Event failure explanation unavailable</strong><span>${escapeHtml(eventErrorFailureMessage(error))}</span></div>`;
      panel.setAttribute("aria-busy", "false");
      status.textContent =
        "The Event failure explanation failed closed; no retry or pause control is available.";
    } finally {
      if (
        errorRequests.isCurrent(sequence) &&
        errorRequest?.sequence === sequence &&
        errorRequest?.panel === panel
      ) {
        panel.setAttribute("aria-busy", "false");
        errorRequest = null;
      }
    }
  });
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    cancelEventErrorRequest();
    const sequence = requests.next();
    abortController?.abort();
    const controller = new AbortController();
    abortController = controller;
    form.setAttribute("aria-busy", "true");
    results.setAttribute("aria-busy", "true");
    status.textContent = "Loading bounded persisted Hub synchronization facts…";
    try {
      const envelope = await loadLatestSyncIndex(
        requests,
        sequence,
        form.elements.api_base.value,
        form.elements.memory_capability.value,
        fetch,
        controller.signal,
      );
      if (envelope === null) return;
      results.innerHTML = renderSyncIndex(envelope);
      status.textContent = `Loaded ${envelope.robots.length} scoped robot observation${envelope.robots.length === 1 ? "" : "s"}. Connectivity and Edge runtime state remain unknown.`;
      results.focus();
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      results.innerHTML = `<div class="state-card error"><strong>Sync projection unavailable</strong><span>${escapeHtml(error instanceof Error ? error.message : "Unknown error")}</span></div>`;
      status.textContent = "The sync Inspector failed closed.";
    } finally {
      if (requests.isCurrent(sequence)) {
        form.setAttribute("aria-busy", "false");
        results.setAttribute("aria-busy", "false");
        abortController = null;
      }
    }
  });
}

if (typeof document !== "undefined") boot();
