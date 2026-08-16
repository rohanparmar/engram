import { createLatestRequestGate } from "../events/app.js";

export { createLatestRequestGate };

const CONTRACT = "engram.inspector-robot-index/draft-v1";
const HISTORY_CONTRACT = "engram.inspector-robot-manifest-history/draft-v1";
const ACCESS = "engram.local-memory-inspector-capability/v1";
const DECLARATIONS = "RETAINED_MANIFEST_DECLARATIONS";
const PROJECTION = "BOUNDED_SAFE_MANIFEST_PROJECTION";
const PROJECTION_OMISSIONS = [
  "SOFTWARE_VERSIONS",
  "SENSOR_LIMITS",
  "EFFECTOR_LIMITS",
  "PAYLOAD_AND_REACH_LIMITS",
  "SKILL_PROCEDURE_IDS",
  "FRAME_TRANSFORM_VALUES",
  "SIGNATURE_CERTIFICATE_AND_EVIDENCE_BYTES",
];
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SHA256 = /^[0-9a-f]{64}$/;
const UNSIGNED_DECIMAL = /^(?:0|[1-9][0-9]*)$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const UINT64_MAX = 18_446_744_073_709_551_615n;
const MIN_PROTOBUF_TIMESTAMP_SECONDS = -62_135_596_800n;
const MAX_PROTOBUF_TIMESTAMP_SECONDS = 253_402_300_799n;
const PRINTABLE_ASCII = /^[\x20-\x7e]+$/;
const MAX_CORE_TOKEN_BYTES = 256;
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
const COMPATIBILITY = new Set([
  "COMPATIBLE",
  "ADDITIVE",
  "RESTRICTIVE",
  "MIXED",
  "INDETERMINATE",
]);
const MANIFEST_DOMAINS = new Set([
  "EMBODIMENT",
  "SOFTWARE",
  "SENSORS",
  "EFFECTORS",
  "SKILLS",
  "FRAMES",
  "PAYLOAD_AND_REACH",
  "PRIVACY",
  "LOCAL_MODELS",
  "NETWORK",
  "SAFETY",
]);
const MANIFEST_PROJECTION_FIELDS = [
  "manifest_storage_sha256",
  "declared_content_hash",
  "integrity_verified",
  "signature_present",
  "embodiment_family",
  "issued_at",
  "sensors",
  "effectors",
  "skills",
  "frames",
  "privacy_classes",
  "local_model_capabilities",
  "network",
  "offline_capabilities_defined",
  "safety_profile",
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
    throw new Error(`${label} has unexpected fields`);
  }
}

function string(value, label) {
  if (
    typeof value !== "string" ||
    value.length === 0 ||
    value.trim() !== value ||
    !PRINTABLE_ASCII.test(value) ||
    new TextEncoder().encode(value).byteLength > MAX_CORE_TOKEN_BYTES
  ) {
    throw new Error(`${label} must be 1 to 256 UTF-8 bytes of printable ASCII`);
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
  exactKeys(value, ["seconds", "nanos", "rfc3339"], label);
  if (
    typeof value.seconds !== "string" ||
    value.seconds.length > 12 ||
    !SIGNED_DECIMAL.test(value.seconds) ||
    !Number.isInteger(value.nanos) ||
    value.nanos < 0 ||
    value.nanos > 999_999_999
  ) {
    throw new Error(
      `${label} must be canonical RFC 3339 UTC matching exact seconds and nanos`,
    );
  }
  const seconds = BigInt(value.seconds);
  if (
    seconds < MIN_PROTOBUF_TIMESTAMP_SECONDS ||
    seconds > MAX_PROTOBUF_TIMESTAMP_SECONDS
  ) {
    throw new Error(
      `${label} must be canonical RFC 3339 UTC matching exact seconds and nanos`,
    );
  }
  const wholeSecond = new Date(Number(seconds * 1000n)).toISOString();
  const canonical = `${wholeSecond.slice(0, 19)}.${String(value.nanos).padStart(9, "0")}Z`;
  if (value.rfc3339 !== canonical) {
    throw new Error(
      `${label} must be canonical RFC 3339 UTC matching exact seconds and nanos`,
    );
  }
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
  exactKeys(
    value,
    [
      "robot_id",
      "active_manifest_version",
      "activation_generation",
      "registered_at",
      ...MANIFEST_PROJECTION_FIELDS,
    ],
    `robots[${index}]`,
  );
  if (!UUID_V7.test(value.robot_id)) throw new Error("robot_id must be UUIDv7");
  string(value.active_manifest_version, "active_manifest_version");
  if (uint64(value.activation_generation, "activation_generation") === "0") {
    throw new Error("activation_generation must be positive");
  }
  exactTime(value.registered_at, "registered_at");
  validateManifestProjection(value);
}

function validateManifestProjection(value) {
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

  boundedArray(value.sensors, "sensors").forEach((sensor) => {
    object(sensor, "sensor");
    exactKeys(
      sensor,
      [
        "capability_id",
        "modality",
        "coordinate_frames",
        "status",
        "maximum_privacy_class",
      ],
      "sensor",
    );
    string(sensor.capability_id, "sensor.capability_id");
    string(sensor.modality, "sensor.modality");
    strings(sensor.coordinate_frames, "sensor.coordinate_frames");
    if (!STATUS.has(sensor.status)) throw new Error("sensor status is invalid");
    if (!PRIVACY.has(sensor.maximum_privacy_class))
      throw new Error("sensor privacy is invalid");
  });
  boundedArray(value.effectors, "effectors").forEach((effector) => {
    object(effector, "effector");
    exactKeys(
      effector,
      [
        "capability_id",
        "effector_type",
        "coordinate_frames",
        "protected_effect_classes",
        "status",
      ],
      "effector",
    );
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
    exactKeys(
      skill,
      ["skill_name", "versions", "adapter_id", "certificate_present", "status"],
      "skill",
    );
    string(skill.skill_name, "skill.skill_name");
    strings(skill.versions, "skill.versions");
    if (skill.adapter_id !== null) string(skill.adapter_id, "skill.adapter_id");
    if (typeof skill.certificate_present !== "boolean")
      throw new Error("skill certificate flag is invalid");
    if (!STATUS.has(skill.status)) throw new Error("skill status is invalid");
  });
  boundedArray(value.frames, "frames").forEach((frame) => {
    object(frame, "frame");
    exactKeys(
      frame,
      [
        "frame_id",
        "parent_frame_id",
        "transform_present",
        "transform_evidence_present",
      ],
      "frame",
    );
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
  exactKeys(
    value.network,
    [
      "public_cloud_available",
      "site_network_available",
      "estimated_upstream_bytes_per_second",
      "estimated_downstream_bytes_per_second",
      "supported_transports",
    ],
    "network",
  );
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
  exactKeys(
    value.safety_profile,
    [
      "profile_id",
      "version",
      "protected_effect_classes",
      "hard_stop_conditions",
      "declared_content_hash",
    ],
    "safety_profile",
  );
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
  exactKeys(
    value,
    [
      "contract_version",
      "authority_evaluated",
      "runtime_capability_evaluated",
      "connectivity_status_available",
      "access_profile",
      "declaration_profile",
      "projection_profile",
      "projection_omissions",
      "integrity_profile",
      "robots",
    ],
    "robot registry envelope",
  );
  if (value.contract_version !== CONTRACT)
    throw new Error("unexpected robot registry contract");
  if (value.authority_evaluated !== false)
    throw new Error("robot registry must not claim Authority");
  if (
    value.runtime_capability_evaluated !== false ||
    value.connectivity_status_available !== false
  ) {
    throw new Error(
      "robot registry must not claim runtime capability or connectivity",
    );
  }
  if (value.access_profile !== ACCESS)
    throw new Error("unexpected robot registry access profile");
  if (value.declaration_profile !== DECLARATIONS)
    throw new Error("unexpected robot declaration profile");
  if (
    value.projection_profile !== PROJECTION ||
    JSON.stringify(value.projection_omissions) !==
      JSON.stringify(PROJECTION_OMISSIONS)
  ) {
    throw new Error("unexpected bounded manifest projection profile");
  }
  if (value.integrity_profile !== "UNVERIFIED_DRAFT")
    throw new Error("unexpected integrity profile");
  boundedArray(value.robots, "robots").forEach(validateRobot);
  return value;
}

function validateCompatibility(value, previousVersion) {
  object(value, "change_from_previous_activation");
  exactKeys(
    value,
    [
      "previous_manifest_version",
      "compatibility_kind",
      "changed_domains",
      "invalidates_bindings",
      "invalidates_compiled_memory",
      "requires_immediate_activation",
      "may_require_operator_approval",
      "classification_only",
    ],
    "change_from_previous_activation",
  );
  if (value.previous_manifest_version !== previousVersion) {
    throw new Error(
      "previous manifest version does not match activation order",
    );
  }
  if (!COMPATIBILITY.has(value.compatibility_kind)) {
    throw new Error("compatibility kind is invalid");
  }
  const domains = strings(value.changed_domains, "changed_domains");
  if (
    domains.some((domain) => !MANIFEST_DOMAINS.has(domain)) ||
    new Set(domains).size !== domains.length
  ) {
    throw new Error("changed manifest domains are invalid");
  }
  for (const field of [
    "invalidates_bindings",
    "invalidates_compiled_memory",
    "requires_immediate_activation",
    "may_require_operator_approval",
  ]) {
    if (typeof value[field] !== "boolean") {
      throw new Error(`${field} must be boolean`);
    }
  }
  if (value.classification_only !== true) {
    throw new Error("compatibility must be a classification signal only");
  }
}

function validateHistoryEnvelope(value) {
  object(value, "robot manifest history envelope");
  exactKeys(
    value,
    [
      "contract_version",
      "authority_evaluated",
      "activation_approval_evaluated",
      "runtime_capability_evaluated",
      "connectivity_status_available",
      "access_profile",
      "declaration_profile",
      "projection_profile",
      "projection_omissions",
      "integrity_profile",
      "scope_interpretation",
      "diff_basis",
      "diff_recorded_at_activation",
      "robot_id",
      "active_manifest_version_at_read",
      "active_activation_generation_at_read",
      "versions",
    ],
    "robot manifest history envelope",
  );
  if (value.contract_version !== HISTORY_CONTRACT)
    throw new Error("unexpected robot manifest history contract");
  if (value.authority_evaluated !== false)
    throw new Error("manifest history must not claim Authority");
  if (value.activation_approval_evaluated !== false)
    throw new Error("manifest history must not claim activation approval");
  if (
    value.runtime_capability_evaluated !== false ||
    value.connectivity_status_available !== false
  ) {
    throw new Error(
      "manifest history must not claim runtime capability or connectivity",
    );
  }
  if (value.access_profile !== ACCESS)
    throw new Error("unexpected robot manifest history access profile");
  if (value.declaration_profile !== DECLARATIONS)
    throw new Error("unexpected robot declaration profile");
  if (
    value.projection_profile !== PROJECTION ||
    JSON.stringify(value.projection_omissions) !==
      JSON.stringify(PROJECTION_OMISSIONS)
  ) {
    throw new Error("unexpected bounded manifest projection profile");
  }
  if (value.integrity_profile !== "UNVERIFIED_DRAFT")
    throw new Error("unexpected manifest history integrity profile");
  if (
    value.scope_interpretation !== "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE"
  ) {
    throw new Error("unexpected manifest history Scope interpretation");
  }
  if (
    value.diff_basis !== "RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER" ||
    value.diff_recorded_at_activation !== false
  ) {
    throw new Error("manifest history must identify current recomputation");
  }
  if (!UUID_V7.test(value.robot_id)) throw new Error("robot_id must be UUIDv7");
  string(
    value.active_manifest_version_at_read,
    "active_manifest_version_at_read",
  );
  const activeGeneration = uint64(
    value.active_activation_generation_at_read,
    "active_activation_generation_at_read",
  );
  if (activeGeneration === "0")
    throw new Error("active generation must be positive");

  const versions = boundedArray(value.versions, "versions");
  if (versions.length === 0)
    throw new Error("manifest history cannot be empty");
  const seenVersions = new Set();
  let previousActivated = null;
  let inactiveSeen = false;
  let activeMatches = 0;
  for (const [index, version] of versions.entries()) {
    object(version, `versions[${index}]`);
    exactKeys(
      version,
      [
        "manifest_version",
        "activation_generation",
        "active_at_read",
        "registered_at",
        "activated_at",
        "change_from_previous_activation",
        ...MANIFEST_PROJECTION_FIELDS,
      ],
      `versions[${index}]`,
    );
    const manifestVersion = string(
      version.manifest_version,
      "manifest_version",
    );
    if (seenVersions.has(manifestVersion))
      throw new Error("manifest versions must be unique");
    seenVersions.add(manifestVersion);
    exactTime(version.registered_at, "registered_at");
    validateManifestProjection(version);
    if (typeof version.active_at_read !== "boolean") {
      throw new Error("active_at_read must be boolean");
    }

    if (version.activation_generation === null) {
      inactiveSeen = true;
      if (
        version.activated_at !== null ||
        version.change_from_previous_activation !== null ||
        version.active_at_read
      ) {
        throw new Error(
          "never-activated version contains fabricated activation facts",
        );
      }
      continue;
    }
    if (inactiveSeen)
      throw new Error("activated versions must precede inactive versions");
    const generation = uint64(
      version.activation_generation,
      "activation_generation",
    );
    if (generation === "0")
      throw new Error("activation generation must be positive");
    exactTime(version.activated_at, "activated_at");
    if (previousActivated === null) {
      if (
        generation !== "1" ||
        version.change_from_previous_activation !== null
      ) {
        throw new Error(
          "first activation must be generation one without a previous diff",
        );
      }
    } else {
      if (BigInt(generation) !== BigInt(previousActivated.generation) + 1n) {
        throw new Error("activation generations must be contiguous");
      }
      validateCompatibility(
        version.change_from_previous_activation,
        previousActivated.manifestVersion,
      );
    }
    previousActivated = { generation, manifestVersion };
    if (version.active_at_read) {
      activeMatches += 1;
      if (
        manifestVersion !== value.active_manifest_version_at_read ||
        generation !== activeGeneration
      ) {
        throw new Error(
          "active-at-read marker does not match the envelope token",
        );
      }
    }
  }
  if (activeMatches !== 1)
    throw new Error("history must identify one active version at read");
  if (
    previousActivated.generation !== activeGeneration ||
    previousActivated.manifestVersion !== value.active_manifest_version_at_read
  ) {
    throw new Error("active-at-read token must identify the final activation");
  }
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

export async function loadRobotManifestHistory(
  base,
  robotId,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  if (!UUID_V7.test(robotId)) throw new Error("robot_id must be UUIDv7");
  const response = await fetchImpl(
    `${apiBase(base)}/v1/robots/${robotId}/manifest-history`,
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
      `Robot manifest history request failed with HTTP ${response.status}`,
    );
  }
  const envelope = validateHistoryEnvelope(await response.json());
  if (envelope.robot_id !== robotId) {
    throw new Error(
      "manifest history robot does not match the requested robot",
    );
  }
  return envelope;
}

export async function loadLatestRobotManifestHistory(
  requests,
  sequence,
  base,
  robotId,
  memoryCapability,
  fetchImpl = fetch,
  signal = null,
) {
  const envelope = await loadRobotManifestHistory(
    base,
    robotId,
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
              `<article><strong>${escapeHtml(summary(value))}</strong><span>DECLARED ${escapeHtml(value.status ?? "STRUCTURAL")}</span></article>`,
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
        <span class="status-chip">ACTIVE AT READ · v${escapeHtml(robot.active_manifest_version)}</span>
      </header>
      <p class="quiet">These are retained declarations, not runtime availability, connectivity, or proof that a physical capability works.</p>
      <p class="source-gap"><strong>Bounded manifest summary</strong><br />Software versions, sensor limits, effector limits, detailed payload/reach limits, procedure IDs, transform values/evidence, and signature/certificate/evidence bytes are not exposed here.</p>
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
      <section class="robot-domain"><h3>Network declaration</h3>${tokens(robot.network.supported_transports)}<p class="quiet">Declared site-network capability: ${robot.network.site_network_available}; declared public-cloud capability: ${robot.network.public_cloud_available}. Current connectivity is not available.</p></section>
      <section class="robot-domain source-gap"><h3>Offline capabilities</h3><strong>Offline semantics not defined</strong><p>The Draft manifest records network facts but no offline operation, storage, or synchronization bounds.</p></section>
      <section class="robot-domain"><h3>Safety profile</h3><p><strong>${escapeHtml(robot.safety_profile.profile_id)} · v${escapeHtml(robot.safety_profile.version)}</strong></p>${tokens(robot.safety_profile.hard_stop_conditions)}</section>
      <section class="robot-domain history-launch"><button class="history-action" type="button" data-robot-id="${escapeHtml(robot.robot_id)}" aria-label="Load retained history for robot ${escapeHtml(robot.robot_id)}" aria-controls="robot-history-results">Load retained history</button><p class="quiet">Recomputes adjacent compatibility classifications from retained Draft manifests.</p></section>
    </article>`,
    )
    .join("")}</div>`;
}

function manifestSnapshot(version) {
  return `
    ${capabilityCards(version.sensors, "Declared sensors", (value) => `${value.capability_id} · ${value.modality}`)}
    ${capabilityCards(version.effectors, "Declared effectors", (value) => `${value.capability_id} · ${value.effector_type}`)}
    ${capabilityCards(version.skills, "Declared skills", (value) => `${value.skill_name} · ${value.adapter_id ?? "certificate"}`)}
    ${capabilityCards(version.frames, "Declared coordinate frames", (value) => `${value.frame_id} ← ${value.parent_frame_id ?? "ROOT"}`)}
    <section class="robot-domain"><h3>Declared privacy classes</h3>${tokens(version.privacy_classes)}</section>
    <section class="robot-domain"><h3>Declared local models</h3>${tokens(version.local_model_capabilities)}</section>
    <section class="robot-domain"><h3>Network declaration</h3>${tokens(version.network.supported_transports)}<p class="quiet">Declared site-network capability: ${version.network.site_network_available}; declared public-cloud capability: ${version.network.public_cloud_available}. Current connectivity is not available.</p></section>
    <section class="robot-domain source-gap"><h3>Offline capabilities</h3><strong>Offline semantics not defined</strong><p>The Draft manifest records network facts but no offline operation, storage, or synchronization bounds.</p></section>
    <section class="robot-domain"><h3>Declared safety profile</h3><p><strong>${escapeHtml(version.safety_profile.profile_id)} · v${escapeHtml(version.safety_profile.version)}</strong></p>${tokens(version.safety_profile.hard_stop_conditions)}</section>`;
}

function compatibilitySummary(version) {
  const change = version.change_from_previous_activation;
  if (change === null) {
    return version.activation_generation === null
      ? '<p class="quiet">Never activated; adjacent activation classification is not applicable and was not computed.</p>'
      : '<p class="quiet">First activation; there is no preceding activation to classify.</p>';
  }
  return `<section class="compatibility-summary">
    <p class="kicker">CURRENT DRAFT RECOMPUTATION</p>
    <h4>${escapeHtml(change.compatibility_kind)}</h4>
    <p>Compared with v${escapeHtml(change.previous_manifest_version)} across ${change.changed_domains.length === 0 ? "no classified capability domain" : escapeHtml(change.changed_domains.join(", "))}.</p>
    <p class="quiet">This is a classification signal only, recomputed now. It is not activation approval, a recorded activation decision, Authority, or proof of physical behavior.</p>
  </section>`;
}

export function renderRobotManifestHistory(envelope) {
  validateHistoryEnvelope(envelope);
  return `<section class="manifest-history" tabindex="-1">
    <header><div><p class="kicker">RETAINED VERSION HISTORY</p><h3>${escapeHtml(envelope.robot_id)}</h3></div><span class="status-chip">ACTIVE AT READ · v${escapeHtml(envelope.active_manifest_version_at_read)}</span></header>
    <div class="integrity-warning"><strong>UNVERIFIED DRAFT</strong><span>History is Scope-filtered. Absence means not visible in the current Scope, not global non-existence.</span></div>
    <p class="quiet">Activated versions are ordered only by server-owned activation generation. Never-activated retained versions follow them. Runtime capability and connectivity are not evaluated.</p>
    <p class="source-gap"><strong>Bounded manifest summary</strong><br />Software versions, sensor limits, effector limits, detailed payload/reach limits, procedure IDs, transform values/evidence, and signature/certificate/evidence bytes are not exposed here. A changed domain can therefore name detail that is intentionally omitted.</p>
    <div class="manifest-version-list">${envelope.versions
      .map((version) => {
        const activation =
          version.activation_generation === null
            ? "NEVER ACTIVATED"
            : `GENERATION ${escapeHtml(version.activation_generation)}`;
        const active = version.active_at_read ? " · ACTIVE AT READ" : "";
        return `<details class="manifest-version"${version.active_at_read ? " open" : ""}>
          <summary><strong>v${escapeHtml(version.manifest_version)}</strong><span>${activation}${active}</span></summary>
          <div class="manifest-version-body">
            ${compatibilitySummary(version)}
            <dl class="detail-grid">
              <div><dt>Registered</dt><dd>${escapeHtml(version.registered_at.rfc3339)}</dd></div>
              <div><dt>Activated</dt><dd>${version.activated_at === null ? "Never" : escapeHtml(version.activated_at.rfc3339)}</dd></div>
              <div><dt>Storage SHA-256</dt><dd><code>${version.manifest_storage_sha256}</code></dd></div>
              <div><dt>Declared content hash</dt><dd><code>${version.declared_content_hash}</code></dd></div>
              <div><dt>Issued</dt><dd>${escapeHtml(version.issued_at.rfc3339)}</dd></div>
              <div><dt>Signature assertion</dt><dd>${version.signature_present ? "Present, unverified" : "Not supplied"}</dd></div>
            </dl>
            ${manifestSnapshot(version)}
          </div>
        </details>`;
      })
      .join("")}</div>
  </section>`;
}

function boot() {
  const form = document.querySelector("#robot-registry-form");
  if (!form) return;
  const status = document.querySelector("#robot-registry-status");
  const results = document.querySelector("#robot-registry-results");
  const historyResults = document.querySelector("#robot-history-results");
  const requests = createLatestRequestGate();
  const historyRequests = createLatestRequestGate();
  let abortController = null;
  let historyAbortController = null;
  let activeHistoryButton = null;

  function invalidateScope() {
    requests.next();
    historyRequests.next();
    abortController?.abort();
    historyAbortController?.abort();
    if (activeHistoryButton) activeHistoryButton.disabled = false;
    abortController = null;
    historyAbortController = null;
    activeHistoryButton = null;
    form.setAttribute("aria-busy", "false");
    results.setAttribute("aria-busy", "false");
    status.textContent =
      "Robot registry scope changed. Load the bounded registry again.";
    results.innerHTML =
      '<div class="state-card"><strong>Registry cleared</strong><span>No robot from the previous API base or memory capability remains visible.</span></div>';
    if (historyResults) {
      historyResults.setAttribute("aria-busy", "false");
      historyResults.innerHTML =
        '<div class="state-card"><strong>History cleared</strong><span>No retained version from the previous Scope remains visible.</span></div>';
    }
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
    historyRequests.next();
    abortController?.abort();
    historyAbortController?.abort();
    if (activeHistoryButton) activeHistoryButton.disabled = false;
    historyAbortController = null;
    activeHistoryButton = null;
    if (historyResults) {
      historyResults.setAttribute("aria-busy", "false");
      historyResults.innerHTML =
        '<div class="state-card"><strong>No history loaded</strong><span>Select a robot after the scoped registry finishes loading.</span></div>';
    }
    const controller = new AbortController();
    abortController = controller;
    form.setAttribute("aria-busy", "true");
    results.setAttribute("aria-busy", "true");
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
        results.setAttribute("aria-busy", "false");
        abortController = null;
      }
    }
  });

  results.addEventListener("click", async (event) => {
    const button = event.target.closest?.(".history-action");
    if (!button || !results.contains(button)) return;
    const robotId = button.dataset.robotId;
    if (!UUID_V7.test(robotId)) return;
    if (!historyResults) return;

    const sequence = historyRequests.next();
    historyAbortController?.abort();
    if (activeHistoryButton) activeHistoryButton.disabled = false;
    const controller = new AbortController();
    historyAbortController = controller;
    activeHistoryButton = button;
    button.disabled = true;
    historyResults.setAttribute("aria-busy", "true");
    historyResults.innerHTML =
      '<div class="state-card"><strong>Loading retained history…</strong><span>Recomputing bounded adjacent classifications from immutable Draft manifests.</span></div>';
    try {
      const history = await loadLatestRobotManifestHistory(
        historyRequests,
        sequence,
        form.elements.api_base.value,
        robotId,
        form.elements.memory_capability.value,
        fetch,
        controller.signal,
      );
      if (history === null) return;
      historyResults.innerHTML = renderRobotManifestHistory(history);
      historyResults.querySelector(".manifest-history")?.focus?.();
    } catch (error) {
      if (
        !historyRequests.isCurrent(sequence) ||
        error?.name === "AbortError"
      ) {
        return;
      }
      historyResults.innerHTML = `<div class="state-card error"><strong>History unavailable</strong><span>${escapeHtml(error instanceof Error ? error.message : "Unknown error")}</span></div>`;
    } finally {
      if (historyRequests.isCurrent(sequence)) {
        historyResults.setAttribute("aria-busy", "false");
        button.disabled = false;
        historyAbortController = null;
        activeHistoryButton = null;
      }
    }
  });
}

if (typeof document !== "undefined") boot();
