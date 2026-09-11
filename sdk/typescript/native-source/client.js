// Canonical public local native-source explanation client.
// Pure readers and validators; rendering and request lifecycle belong to callers.
export const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
export const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
export const SHA256_HEX = /^[0-9a-f]{64}$/;
const LOCAL_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
export const MEMORY_CAPABILITY_HEADER = "X-Engram-Memory-Capability";

export function array(value, label) {
  if (!Array.isArray(value)) {
    throw new Error(`Inspector response must contain ${label} as an array.`);
  }
  return value;
}

export function requireUuid(value, label) {
  const id = String(value ?? "").trim();
  if (!UUID_V7.test(id)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return id;
}

export function requireCapability(value, label) {
  const capability = String(value ?? "");
  if (!LOCAL_CAPABILITY.test(capability)) {
    throw new Error(
      `${label} capability must be 32 to 256 printable ASCII bytes.`,
    );
  }
  return capability;
}

export function apiUrl(apiBase, path) {
  const url = new URL(String(apiBase).trim());
  if (!new Set(["http:", "https:"]).has(url.protocol)) {
    throw new Error("API base URL must use HTTP or HTTPS.");
  }
  if (url.username || url.password) {
    throw new Error("API base URL must not contain credentials.");
  }
  if (!LOOPBACK_HOSTNAMES.has(url.hostname.toLowerCase())) {
    throw new Error(
      "API base URL must use the literal loopback host localhost, 127.0.0.1, or [::1].",
    );
  }
  url.pathname = `${url.pathname.replace(/\/$/, "")}${path}`;
  url.search = "";
  url.hash = "";
  return url;
}

export function validateExactTime(value, label) {
  if (
    !value ||
    typeof value !== "object" ||
    !SIGNED_DECIMAL.test(value.seconds) ||
    !Number.isInteger(value.nanos) ||
    value.nanos < 0 ||
    value.nanos > 999_999_999 ||
    !RFC3339_EXACT.test(value.rfc3339)
  ) {
    throw new Error(
      `${label} must contain exact seconds, nanos, and RFC 3339 text.`,
    );
  }
  return value;
}

function identityTime(value) {
  const label = "Native identity checked_at";
  measurementObject(value, ["seconds", "nanos", "rfc3339"], label);
  if (typeof value.seconds !== "string" || typeof value.rfc3339 !== "string")
    throw new Error(`${label} must contain exact time strings.`);
  validateExactTime(value, label);
  const parts =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})(?:\.(\d{1,9}))?Z$/.exec(
      value.rfc3339,
    );
  if (
    !parts ||
    value.seconds.length > 12 ||
    BigInt(value.seconds) < -62135596800n ||
    BigInt(value.seconds) > 253402300799n
  )
    throw new Error(
      `${label} must be exact UTC within years 0001 through 9999.`,
    );
  const date = new Date(`${parts[1]}-${parts[2]}-${parts[3]}T00:00:00Z`);
  const milliseconds = Date.parse(value.rfc3339);
  if (
    !Number.isFinite(milliseconds) ||
    date.getUTCDate() !== Number(parts[3]) ||
    Number(parts[4]) > 23 ||
    Number(parts[5]) > 59 ||
    Number(parts[6]) > 59 ||
    BigInt(Math.floor(milliseconds / 1000)) !== BigInt(value.seconds) ||
    Number((parts[7] || "").padEnd(9, "0")) !== value.nanos
  )
    throw new Error(`${label} has inconsistent exact time components.`);
}

export function validateNativeIdentityReport(payload, expectedImport = null) {
  measurementObject(
    payload,
    [
      "contract_version",
      "import_id",
      "checked_at",
      "canonical_observations_available",
      "identity_checks",
    ],
    "Native identity response",
  );
  if (
    payload?.contract_version !==
      "engram.native-identity-explanation/draft-v1" ||
    payload.canonical_observations_available !== false
  ) {
    throw new Error(
      "Native identity response is not a supported source explanation.",
    );
  }
  measurementUuid(payload.import_id, "Import ID");
  const id = payload.import_id;
  if (expectedImport && id !== expectedImport)
    throw new Error("Native identity response names a different import.");
  identityTime(payload.checked_at);
  const checks = array(payload.identity_checks, "identity_checks");
  if (checks.length > 256)
    throw new Error("Native identity response exceeds the candidate limit.");
  const statuses = new Set([
    "CURRENT",
    "UNAVAILABLE",
    "NO_LONGER_CURRENT",
    "REJECTED",
    "UNRESOLVED",
  ]);
  const candidates = new Set();
  for (const check of checks) {
    measurementObject(
      check,
      [
        "candidate_id",
        "external_identity_id",
        "status",
        "observed_entity_id",
        "resolved_entity_id",
        "hypothesis_id",
        "review_hypothesis_id",
      ],
      "Native identity check",
    );
    for (const field of ["candidate_id", "external_identity_id"]) {
      if (
        typeof check[field] !== "string" ||
        !check[field].length ||
        new TextEncoder().encode(check[field]).length > 256 ||
        /[\u0000-\u001f\u007f-\u009f]/.test(check[field])
      ) {
        throw new Error(
          "Native identity candidate identifiers must be bounded source values.",
        );
      }
    }
    if (!statuses.has(check.status) || candidates.has(check.candidate_id))
      throw new Error("Native identity status or candidate is ambiguous.");
    candidates.add(check.candidate_id);
    if (check.review_hypothesis_id !== null)
      measurementUuid(check.review_hypothesis_id, "Review hypothesis ID");
    if (
      check.status === "CURRENT" &&
      check.review_hypothesis_id !== check.hypothesis_id
    ) {
      throw new Error(
        "Current identity must retain the same review hypothesis.",
      );
    }
    if (check.status === "UNAVAILABLE" && check.review_hypothesis_id !== null) {
      throw new Error(
        "Unavailable source cannot supply retained review navigation.",
      );
    }
    for (const field of [
      "observed_entity_id",
      "resolved_entity_id",
      "hypothesis_id",
    ]) {
      if (check.status === "CURRENT")
        measurementUuid(check[field], `Current ${field}`);
      else if (check[field] !== null)
        throw new Error(
          "An unresolved source cannot supply a current identity.",
        );
    }
  }
  return payload;
}

async function nativeSourceJson(fetcher, url, options) {
  const response = await fetcher(url, options);
  if (!response.ok) {
    response.body?.cancel().catch(() => {});
    throw new Error(
      "Native source read is unavailable. Check current access and retry.",
    );
  }
  const reader = response.body?.getReader();
  if (!reader) throw new Error("Native source response is unavailable.");
  const chunks = [];
  let size = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      size += value.byteLength;
      if (size > 1_048_576) {
        reader.cancel().catch(() => {});
        throw new Error(
          "Native source response exceeds its bounded byte limit.",
        );
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  const bytes = new Uint8Array(size);
  let offset = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, offset);
    offset += chunk.byteLength;
  }
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch {
    throw new Error("Native source response is unavailable or invalid.");
  }
}

export async function openNativeIdentityReport(
  apiBase,
  importId,
  capability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const id = requireUuid(importId, "Import ID");
  const url = apiUrl(
    apiBase,
    `/v1/homewalk/imports/${encodeURIComponent(id)}/identity`,
  );
  const options = {
    headers: { Accept: "application/json", [MEMORY_CAPABILITY_HEADER]: token },
    cache: "no-store",
    redirect: "error",
  };
  const deadline = AbortSignal.timeout(35_000);
  options.signal = signal ? AbortSignal.any([signal, deadline]) : deadline;
  return validateNativeIdentityReport(
    await nativeSourceJson(fetcher, url.href, options),
    id,
  );
}

function measurementObject(value, fields, label) {
  if (
    !value ||
    typeof value !== "object" ||
    Array.isArray(value) ||
    Object.keys(value).length !== fields.length ||
    fields.some((key) => !Object.hasOwn(value, key))
  )
    throw new Error(`${label} must contain exactly its declared fields.`);
}

function measurementText(value, label) {
  if (
    typeof value !== "string" ||
    !value.length ||
    new TextEncoder().encode(value).length > 256 ||
    /[\u0000-\u001f\u007f-\u009f]/.test(value)
  )
    throw new Error(`${label} must be bounded source text.`);
}

function measurementHash(value, label) {
  if (typeof value !== "string" || !SHA256_HEX.test(value))
    throw new Error(`${label} must be SHA256 hex.`);
}

function measurementUuid(value, label) {
  if (typeof value !== "string" || !UUID_V7.test(value))
    throw new Error(`${label} must be a canonical UUIDv7.`);
}

function measurementU64(value, label) {
  if (
    typeof value !== "string" ||
    !/^(0|[1-9][0-9]{0,19})$/.test(value) ||
    BigInt(value) > 18446744073709551615n
  )
    throw new Error(
      `${label} must be an exact unsigned 64-bit decimal string.`,
    );
}

function measurementTime(value, label) {
  measurementObject(value, ["seconds", "nanos", "rfc3339"], label);
  validateExactTime(value, label);
  if (typeof value.seconds !== "string" || typeof value.rfc3339 !== "string")
    throw new Error(`${label} must contain exact time strings.`);
  const parts =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2}):(\d{2})\.(\d{9})Z$/.exec(
      value.rfc3339,
    );
  if (
    !parts ||
    value.seconds.length > 12 ||
    BigInt(value.seconds) < -62135596800n ||
    BigInt(value.seconds) > 253402300799n
  )
    throw new Error(
      `${label} must be canonical UTC nanoseconds within years 0001 through 9999.`,
    );
  const date = new Date(`${parts[1]}-${parts[2]}-${parts[3]}T00:00:00Z`);
  const milliseconds = Date.parse(value.rfc3339);
  if (
    !Number.isFinite(milliseconds) ||
    date.getUTCDate() !== Number(parts[3]) ||
    Number(parts[4]) > 23 ||
    Number(parts[5]) > 59 ||
    Number(parts[6]) > 59 ||
    BigInt(Math.floor(milliseconds / 1000)) !== BigInt(value.seconds) ||
    Number((parts[7] || "").padEnd(9, "0")) !== value.nanos
  )
    throw new Error(`${label} has inconsistent exact time components.`);
  return BigInt(value.seconds) * 1000000000n + BigInt(value.nanos);
}

function measurementArtifact(value, kind) {
  measurementObject(
    value,
    ["kind", "hash_profile", "artifact"],
    "Artifact reference",
  );
  measurementObject(
    value.artifact,
    ["name", "version", "content_hash"],
    "Artifact version",
  );
  if (
    value?.kind !== `HOMEWALK_ARTIFACT_KIND_${kind}` ||
    value.hash_profile !== "HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES"
  )
    throw new Error(
      "Measurement artifact kind or hash profile is unsupported.",
    );
  measurementText(value.artifact?.name, "Artifact name");
  measurementText(value.artifact?.version, "Artifact version");
  measurementHash(value.artifact?.content_hash, "Artifact content hash");
}

function measurementBounds(value) {
  if (value === null) return;
  measurementObject(
    value,
    [
      "coordinate_frame",
      "min_x_m",
      "min_y_m",
      "min_z_m",
      "max_x_m",
      "max_y_m",
      "max_z_m",
    ],
    "Bounds",
  );
  measurementText(value?.coordinate_frame, "Coordinate frame");
  for (const axis of ["x", "y", "z"]) {
    const min = value[`min_${axis}_m`];
    const max = value[`max_${axis}_m`];
    if (
      typeof min !== "number" ||
      typeof max !== "number" ||
      !Number.isFinite(min) ||
      !Number.isFinite(max) ||
      min > max
    )
      throw new Error(
        "Measurement bounds must contain ordered finite coordinates.",
      );
  }
}

export function validateNativeMeasurementReport(
  payload,
  expectedImport = null,
) {
  measurementObject(
    payload,
    [
      "contract_version",
      "import_id",
      "checked_at",
      "canonical_observations_available",
      "validator_version",
      "request_sha256",
      "world_profile_sha256",
      "source_policy_sha256",
      "installed_measurement_artifacts",
      "candidates",
      "measurement_sources",
    ],
    "Measurement response",
  );
  measurementObject(
    payload.installed_measurement_artifacts,
    ["clock", "frame", "quality"],
    "Installed artifacts",
  );
  if (
    payload?.contract_version !==
      "engram.native-measurement-explanation/draft-v1" ||
    payload.canonical_observations_available !== false
  )
    throw new Error(
      "Measurement response is not a supported source explanation.",
    );
  measurementUuid(payload.import_id, "Import ID");
  if (expectedImport && payload.import_id !== expectedImport)
    throw new Error("Measurement response names a different import.");
  measurementTime(payload.checked_at, "Checked at");
  measurementText(payload.validator_version, "Validator version");
  for (const key of [
    "request_sha256",
    "world_profile_sha256",
    "source_policy_sha256",
  ])
    measurementHash(payload[key], key);
  for (const [key, kind] of [
    ["clock", "CLOCK_QUALIFICATION"],
    ["frame", "FRAME_QUALIFICATION"],
    ["quality", "WORLD_PROFILE"],
  ])
    measurementArtifact(payload.installed_measurement_artifacts?.[key], kind);
  const candidates = array(payload.candidates, "Candidates");
  const sources = array(payload.measurement_sources, "Measurement sources");
  if (candidates.length > 256 || sources.length > 256)
    throw new Error("Measurement response exceeds its bounded item limit.");
  const ids = new Set();
  for (const candidate of candidates) {
    measurementObject(
      candidate,
      ["candidate_id", "verdict", "reasons"],
      "Candidate verdict",
    );
    measurementText(candidate?.candidate_id, "Candidate ID");
    if (
      ids.has(candidate.candidate_id) ||
      !["SUPPORT", "CONTRADICT", "UNKNOWN"].includes(candidate.verdict)
    )
      throw new Error("Measurement candidate or verdict is ambiguous.");
    ids.add(candidate.candidate_id);
    const reasons = array(candidate.reasons, "Reasons");
    if (reasons.length > 256)
      throw new Error("Measurement reasons exceed the bounded item limit.");
    for (const reason of reasons) {
      measurementText(reason, "Reason code");
      if (!/^[A-Z][A-Z0-9_]*$/.test(reason))
        throw new Error("Measurement reason code is invalid.");
    }
  }
  const events = new Set();
  for (const source of sources) {
    measurementObject(
      source,
      [
        "event_id",
        "actor_id",
        "event_wire_sha256",
        "measurement_contract_version",
        "candidate",
        "source_evidence",
        "source_frame",
        "measured_at",
        "measurement_valid_time",
        "clock_uncertainty_ns",
        "subject_bounds",
        "reference_bounds",
        "subject_error_bound_m",
        "reference_error_bound_m",
        "clock_qualification",
        "frame_qualification",
        "quality_profile",
      ],
      "Measurement source",
    );
    measurementUuid(source?.event_id, "Measurement Event");
    measurementUuid(source.actor_id, "Measurement actor");
    measurementHash(source.event_wire_sha256, "Event wire hash");
    if (
      events.has(source.event_id) ||
      source.measurement_contract_version !==
        "engram.homewalk-observation-measurement/v1"
    )
      throw new Error("Measurement Event or contract is ambiguous.");
    events.add(source.event_id);
    const candidate = source.candidate;
    measurementObject(
      candidate,
      [
        "source_session_id",
        "source_package_sha256",
        "imported_revision",
        "candidate_batch_event_id",
        "candidate_batch_sha256",
        "external_candidate_id",
        "candidate_sha256",
      ],
      "Source candidate",
    );
    measurementText(candidate?.source_session_id, "Source session");
    measurementText(candidate.external_candidate_id, "External candidate ID");
    if (!ids.has(candidate.external_candidate_id))
      throw new Error("Measurement source names an absent candidate.");
    for (const key of [
      "source_package_sha256",
      "candidate_batch_sha256",
      "candidate_sha256",
    ])
      measurementHash(candidate[key], key);
    measurementUuid(
      candidate.candidate_batch_event_id,
      "Candidate batch Event",
    );
    measurementU64(candidate.imported_revision, "Imported revision");
    if (candidate.imported_revision === "0")
      throw new Error("Imported revision must be positive.");
    const selectors = array(source.source_evidence, "Source evidence");
    if (!selectors.length || selectors.length > 256)
      throw new Error("Source evidence must have bounded selectors.");
    for (const selector of selectors) {
      measurementObject(
        selector,
        ["event_id", "evidence_ref_ordinal"],
        "Source selector",
      );
      measurementUuid(selector?.event_id, "Evidence Event");
      if (
        !Number.isInteger(selector.evidence_ref_ordinal) ||
        selector.evidence_ref_ordinal < 0 ||
        selector.evidence_ref_ordinal > 255
      )
        throw new Error("Evidence reference ordinal is invalid.");
    }
    measurementText(source.source_frame, "Source frame");
    measurementTime(source.measured_at, "Measured at");
    const interval = source.measurement_valid_time;
    measurementObject(interval, ["start", "end"], "Measurement interval");
    const start = measurementTime(interval?.start, "Measurement valid start");
    if (
      interval.end !== null &&
      measurementTime(interval.end, "Measurement valid end") <= start
    )
      throw new Error("Measurement interval must be increasing and half-open.");
    if (source.clock_uncertainty_ns !== null)
      measurementU64(source.clock_uncertainty_ns, "Clock uncertainty");
    measurementBounds(source.subject_bounds);
    measurementBounds(source.reference_bounds);
    for (const key of ["subject_error_bound_m", "reference_error_bound_m"])
      if (
        source[key] !== null &&
        (typeof source[key] !== "number" ||
          !Number.isFinite(source[key]) ||
          source[key] < 0)
      )
        throw new Error(
          "Measurement error bound must be null or a finite nonnegative number.",
        );
    for (const [key, kind] of [
      ["clock_qualification", "CLOCK_QUALIFICATION"],
      ["frame_qualification", "FRAME_QUALIFICATION"],
      ["quality_profile", "WORLD_PROFILE"],
    ])
      measurementArtifact(source[key], kind);
  }
  return payload;
}

export async function openNativeMeasurementReport(
  apiBase,
  importId,
  capability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const id = requireUuid(importId, "Import ID");
  const url = apiUrl(
    apiBase,
    `/v1/homewalk/imports/${encodeURIComponent(id)}/measurements`,
  );
  const deadline = AbortSignal.timeout(35_000);
  const options = {
    headers: { Accept: "application/json", [MEMORY_CAPABILITY_HEADER]: token },
    cache: "no-store",
    redirect: "error",
    signal: signal ? AbortSignal.any([signal, deadline]) : deadline,
  };
  return validateNativeMeasurementReport(
    await nativeSourceJson(fetcher, url.href, options),
    id,
  );
}
