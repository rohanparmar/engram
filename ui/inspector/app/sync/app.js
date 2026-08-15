import { createLatestRequestGate } from "../events/app.js";

export { createLatestRequestGate };

const CONTRACT = "engram.inspector-sync-index/draft-v1";
const ACCESS = "engram.local-memory-inspector-capability/v1";
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const UNSIGNED_DECIMAL = /^(?:0|[1-9][0-9]*)$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const UINT64_MAX = 18_446_744_073_709_551_615n;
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
  boundedArray(value.robots, "robots").forEach((robot, index) => {
    validateRobot(robot, index);
    bootCount += robot.boots.length;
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

function renderBoot(boot) {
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
    </dl><p class="quiet">Detailed Event error reasons · NOT INCLUDED IN THIS BOUNDED INDEX.</p></section>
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
      : robot.boots.map(renderBoot).join("");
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

function boot() {
  const form = document.querySelector("#sync-inspector-form");
  if (!form) return;
  const status = document.querySelector("#sync-inspector-status");
  const results = document.querySelector("#sync-inspector-results");
  const requests = createLatestRequestGate();
  let abortController = null;

  function invalidateScope() {
    requests.next();
    abortController?.abort();
    abortController = null;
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
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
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
