import { createLatestRequestGate } from "../events/app.js";

export { createLatestRequestGate };

const CONTRACT = "engram.inspector-robot-index/draft-v1";
const ACCESS = "engram.local-memory-inspector-capability/v1";
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SHA256 = /^[0-9a-f]{64}$/;
const UNSIGNED_DECIMAL = /^(?:0|[1-9][0-9]*)$/;
const UINT64_MAX = 18_446_744_073_709_551_615n;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const STATUS = new Set(["AVAILABLE", "DEGRADED", "UNAVAILABLE", "REVOKED"]);
const PRIVACY = new Set([
  "PUBLIC",
  "SITE_INTERNAL",
  "PERSONAL",
  "SENSITIVE_PERSONAL",
  "RESTRICTED_OPERATIONAL",
  "SAFETY_CRITICAL",
]);

function object(value, label) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} must be an object`);
  }
  return value;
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

function strings(value, label) {
  if (!Array.isArray(value) || value.length > 256) {
    throw new Error(`${label} must be a bounded array`);
  }
  return value.map((item, index) => string(item, `${label}[${index}]`));
}

function exactTime(value, label) {
  object(value, label);
  if (!/^-?\d+$/.test(value.seconds) || !Number.isInteger(value.nanos)) {
    throw new Error(`${label} must preserve exact seconds and nanos`);
  }
  string(value.rfc3339, `${label}.rfc3339`);
}

function boundedArray(value, label) {
  if (!Array.isArray(value) || value.length > 256) {
    throw new Error(`${label} must be a bounded array`);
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

function validateRobot(value, index) {
  object(value, `robots[${index}]`);
  if (!UUID_V7.test(value.robot_id)) throw new Error("robot_id must be UUIDv7");
  string(value.active_manifest_version, "active_manifest_version");
  if (uint64(value.activation_generation, "activation_generation") === "0") {
    throw new Error("activation_generation must be positive");
  }
  if (
    !SHA256.test(value.manifest_storage_sha256) ||
    !SHA256.test(value.declared_content_hash)
  ) {
    throw new Error("manifest digests must be lowercase SHA-256");
  }
  if (value.integrity_verified !== false) {
    throw new Error(
      "Draft manifest integrity cannot be represented as verified",
    );
  }
  if (typeof value.signature_present !== "boolean")
    throw new Error("signature_present must be boolean");
  string(value.embodiment_family, "embodiment_family");
  exactTime(value.issued_at, "issued_at");
  exactTime(value.registered_at, "registered_at");

  boundedArray(value.sensors, "sensors").forEach((sensor) => {
    object(sensor, "sensor");
    string(sensor.capability_id, "sensor.capability_id");
    string(sensor.modality, "sensor.modality");
    strings(sensor.coordinate_frames, "sensor.coordinate_frames");
    if (!STATUS.has(sensor.status)) throw new Error("sensor status is invalid");
    if (!PRIVACY.has(sensor.maximum_privacy_class))
      throw new Error("sensor privacy is invalid");
  });
  boundedArray(value.effectors, "effectors").forEach((effector) => {
    object(effector, "effector");
    string(effector.capability_id, "effector.capability_id");
    string(effector.effector_type, "effector.effector_type");
    strings(effector.coordinate_frames, "effector.coordinate_frames");
    strings(
      effector.protected_effect_classes,
      "effector.protected_effect_classes",
    );
    if (!STATUS.has(effector.status))
      throw new Error("effector status is invalid");
  });
  boundedArray(value.skills, "skills").forEach((skill) => {
    object(skill, "skill");
    string(skill.skill_name, "skill.skill_name");
    strings(skill.versions, "skill.versions");
    if (skill.adapter_id !== null) string(skill.adapter_id, "skill.adapter_id");
    if (typeof skill.certificate_present !== "boolean")
      throw new Error("skill certificate flag is invalid");
    if (!STATUS.has(skill.status)) throw new Error("skill status is invalid");
  });
  boundedArray(value.frames, "frames").forEach((frame) => {
    object(frame, "frame");
    string(frame.frame_id, "frame.frame_id");
    if (frame.parent_frame_id !== null)
      string(frame.parent_frame_id, "frame.parent_frame_id");
    if (
      typeof frame.transform_present !== "boolean" ||
      typeof frame.transform_evidence_present !== "boolean"
    ) {
      throw new Error("frame transform flags are invalid");
    }
  });
  strings(value.privacy_classes, "privacy_classes").forEach((item) => {
    if (!PRIVACY.has(item)) throw new Error("privacy class is invalid");
  });
  strings(value.local_model_capabilities, "local_model_capabilities");
  object(value.network, "network");
  if (
    typeof value.network.public_cloud_available !== "boolean" ||
    typeof value.network.site_network_available !== "boolean"
  ) {
    throw new Error("network availability must be boolean");
  }
  for (const field of [
    "estimated_upstream_bytes_per_second",
    "estimated_downstream_bytes_per_second",
  ]) {
    uint64(value.network[field], `network.${field}`);
  }
  strings(value.network.supported_transports, "network.supported_transports");
  if (value.offline_capabilities_defined !== false) {
    throw new Error(
      "offline capability semantics are not defined by the Draft contract",
    );
  }
  object(value.safety_profile, "safety_profile");
  string(value.safety_profile.profile_id, "safety_profile.profile_id");
  string(value.safety_profile.version, "safety_profile.version");
  strings(
    value.safety_profile.protected_effect_classes,
    "safety_profile.protected_effect_classes",
  );
  strings(
    value.safety_profile.hard_stop_conditions,
    "safety_profile.hard_stop_conditions",
  );
  if (!SHA256.test(value.safety_profile.declared_content_hash)) {
    throw new Error("safety profile digest must be lowercase SHA-256");
  }
}

function validateEnvelope(value) {
  object(value, "robot registry envelope");
  if (value.contract_version !== CONTRACT)
    throw new Error("unexpected robot registry contract");
  if (value.authority_evaluated !== false)
    throw new Error("robot registry must not claim Authority");
  if (value.access_profile !== ACCESS)
    throw new Error("unexpected robot registry access profile");
  if (value.integrity_profile !== "UNVERIFIED_DRAFT")
    throw new Error("unexpected integrity profile");
  boundedArray(value.robots, "robots").forEach(validateRobot);
  return value;
}

function apiBase(value) {
  const url = new URL(String(value).trim());
  if (!new Set(["http:", "https:"]).has(url.protocol))
    throw new Error("API base must use HTTP or HTTPS");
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

export async function loadRobotRegistry(
  base,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  const response = await fetchImpl(`${apiBase(base)}/v1/robots`, {
    method: "GET",
    headers: {
      Accept: "application/json",
      "X-Engram-Memory-Capability": capability(memoryCapability),
    },
    ...(signal ? { signal } : {}),
  });
  if (!response.ok)
    throw new Error(
      `Robot registry request failed with HTTP ${response.status}`,
    );
  return validateEnvelope(await response.json());
}

export async function loadLatestRobotRegistry(
  requests,
  sequence,
  base,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  const envelope = await loadRobotRegistry(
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

function tokens(values) {
  if (values.length === 0) return '<span class="quiet">None declared</span>';
  return `<ul class="token-list">${values.map((value) => `<li>${escapeHtml(value)}</li>`).join("")}</ul>`;
}

function capabilityCards(values, title, summary) {
  return `<section class="robot-domain"><h3>${title}</h3><div class="robot-capability-grid">${
    values.length === 0
      ? '<p class="quiet">None declared.</p>'
      : values
          .map(
            (value) =>
              `<article><strong>${escapeHtml(summary(value))}</strong><span>${escapeHtml(value.status ?? "STRUCTURAL")}</span></article>`,
          )
          .join("")
  }</div></section>`;
}

export function renderRobotRegistry(envelope) {
  validateEnvelope(envelope);
  if (envelope.robots.length === 0) {
    return '<div class="state-card"><strong>No active robot manifests</strong><span>Register a bounded immutable version to populate this view.</span></div>';
  }
  return `<div class="robot-registry">${envelope.robots
    .map(
      (robot) => `
    <article class="robot-card">
      <header>
        <div><p class="kicker">${escapeHtml(robot.embodiment_family)}</p><h2>${escapeHtml(robot.robot_id)}</h2></div>
        <span class="status-chip">ACTIVE · v${escapeHtml(robot.active_manifest_version)}</span>
      </header>
      <div class="integrity-warning"><strong>UNVERIFIED DRAFT</strong><span>Declared hashes and signatures are visible, but no canonical manifest signature preimage exists.</span></div>
      <dl class="detail-grid">
        <div><dt>Activation token</dt><dd>activation generation ${robot.activation_generation}</dd></div>
        <div><dt>Storage SHA-256</dt><dd><code>${robot.manifest_storage_sha256}</code></dd></div>
        <div><dt>Declared content hash</dt><dd><code>${robot.declared_content_hash}</code></dd></div>
        <div><dt>Issued</dt><dd>${escapeHtml(robot.issued_at.rfc3339)}</dd></div>
        <div><dt>Registered</dt><dd>${escapeHtml(robot.registered_at.rfc3339)}</dd></div>
        <div><dt>Signature assertion</dt><dd>${robot.signature_present ? "Present, unverified" : "Not supplied"}</dd></div>
      </dl>
      ${capabilityCards(robot.sensors, "Sensors", (value) => `${value.capability_id} · ${value.modality}`)}
      ${capabilityCards(robot.effectors, "Effectors", (value) => `${value.capability_id} · ${value.effector_type}`)}
      ${capabilityCards(robot.skills, "Skills", (value) => `${value.skill_name} · ${value.adapter_id ?? "certificate"}`)}
      ${capabilityCards(robot.frames, "Coordinate frames", (value) => `${value.frame_id} ← ${value.parent_frame_id ?? "ROOT"}`)}
      <section class="robot-domain"><h3>Privacy classes</h3>${tokens(robot.privacy_classes)}</section>
      <section class="robot-domain"><h3>Local models</h3>${tokens(robot.local_model_capabilities)}</section>
      <section class="robot-domain"><h3>Network</h3>${tokens(robot.network.supported_transports)}<p class="quiet">Site network: ${robot.network.site_network_available ? "available" : "unavailable"}; public cloud: ${robot.network.public_cloud_available ? "available" : "unavailable"}.</p></section>
      <section class="robot-domain source-gap"><h3>Offline capabilities</h3><strong>Offline semantics not defined</strong><p>The Draft manifest records network facts but no offline operation, storage, or synchronization bounds.</p></section>
      <section class="robot-domain"><h3>Safety profile</h3><p><strong>${escapeHtml(robot.safety_profile.profile_id)} · v${escapeHtml(robot.safety_profile.version)}</strong></p>${tokens(robot.safety_profile.hard_stop_conditions)}</section>
    </article>`,
    )
    .join("")}</div>`;
}

function boot() {
  const form = document.querySelector("#robot-registry-form");
  if (!form) return;
  const status = document.querySelector("#robot-registry-status");
  const results = document.querySelector("#robot-registry-results");
  const requests = createLatestRequestGate();
  let abortController = null;

  function invalidateScope() {
    requests.next();
    abortController?.abort();
    abortController = null;
    form.setAttribute("aria-busy", "false");
    status.textContent =
      "Robot registry scope changed. Load the bounded registry again.";
    results.innerHTML =
      '<div class="state-card"><strong>Registry cleared</strong><span>No robot from the previous API base or memory capability remains visible.</span></div>';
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
    status.textContent = "Loading the scoped active manifest registry…";
    try {
      const envelope = await loadLatestRobotRegistry(
        requests,
        sequence,
        form.elements.api_base.value,
        form.elements.memory_capability.value,
        fetch,
        controller.signal,
      );
      if (envelope === null) return;
      results.innerHTML = renderRobotRegistry(envelope);
      status.textContent = `Loaded ${envelope.robots.length} active robot manifest${envelope.robots.length === 1 ? "" : "s"}.`;
      results.focus();
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      results.innerHTML = `<div class="state-card error"><strong>Registry unavailable</strong><span>${escapeHtml(error instanceof Error ? error.message : "Unknown error")}</span></div>`;
      status.textContent = "The robot registry failed closed.";
    } finally {
      if (requests.isCurrent(sequence)) {
        form.setAttribute("aria-busy", "false");
        abortController = null;
      }
    }
  });
}

if (typeof document !== "undefined") boot();
