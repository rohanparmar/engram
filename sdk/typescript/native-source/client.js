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

function identityTime(value, label = "Native identity checked_at") {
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

export function validateNativeHumanTeaching(
  payload,
  expectedImport = null,
  expectedAssertion = null,
) {
  measurementObject(
    payload,
    [
      "contract_version",
      "import_id",
      "assertion_event_id",
      "claim_id",
      "subject_entity_id",
      "predicate",
      "place_entity_id",
      "claim_status",
      "proposer_type",
      "source_event_id",
      "proposed_by_actor_id",
      "valid_from",
      "valid_until",
      "recorded_at",
      "initial_confidence",
      "initial_confidence_ieee754_hex",
      "independently_observed",
      "source_evidence",
    ],
    "Native HUMAN teaching",
  );
  if (
    payload.contract_version !== "engram.native-human-teaching-read/draft-v1" ||
    payload.predicate !== "normal_location" ||
    payload.claim_status !== "PROPOSED" ||
    payload.proposer_type !== "HUMAN" ||
    payload.independently_observed !== false
  )
    throw new Error(
      "Native teaching must remain an attributed HUMAN PROPOSED Claim.",
    );
  for (const field of [
    "import_id",
    "assertion_event_id",
    "claim_id",
    "subject_entity_id",
    "place_entity_id",
    "source_event_id",
    "proposed_by_actor_id",
  ])
    measurementUuid(payload[field], field);
  if (
    (expectedImport && payload.import_id !== expectedImport) ||
    (expectedAssertion && payload.assertion_event_id !== expectedAssertion) ||
    payload.source_event_id !== payload.assertion_event_id
  )
    throw new Error(
      "Native teaching source correlation does not match the request.",
    );
  const start = measurementTime(payload.valid_from, "Teaching valid_from");
  if (
    payload.valid_until !== null &&
    measurementTime(payload.valid_until, "Teaching valid_until") <= start
  )
    throw new Error("Teaching valid interval is empty or reversed.");
  measurementTime(payload.recorded_at, "Teaching recorded_at");
  if (
    typeof payload.initial_confidence !== "number" ||
    !Number.isFinite(payload.initial_confidence) ||
    payload.initial_confidence < 0 ||
    payload.initial_confidence > 1
  )
    throw new Error("Teaching must retain a finite HUMAN prior in [0,1].");
  if (
    typeof payload.initial_confidence_ieee754_hex !== "string" ||
    !/^[0-9a-f]{16}$/.test(payload.initial_confidence_ieee754_hex)
  )
    throw new Error("Teaching must retain the exact HUMAN prior bits.");
  const prior = new DataView(new ArrayBuffer(8));
  prior.setBigUint64(0, BigInt(`0x${payload.initial_confidence_ieee754_hex}`));
  // JSON number serialization may collapse signed zero; the hex retains that sign.
  if (prior.getFloat64(0) !== payload.initial_confidence)
    throw new Error("Teaching prior bits and numeric value disagree.");
  const selections = array(payload.source_evidence, "source_evidence");
  if (selections.length === 0 || selections.length > 256)
    throw new Error(
      "Teaching source evidence exceeds its bounded selection limit.",
    );
  const seen = new Set();
  for (const selection of selections) {
    measurementObject(
      selection,
      ["event_id", "reference_ordinal", "evidence_path"],
      "Teaching evidence",
    );
    measurementUuid(selection.event_id, "Teaching source Event");
    const ordinal = selection.reference_ordinal;
    const key = `${selection.event_id}/${ordinal}`;
    if (
      !Number.isInteger(ordinal) ||
      ordinal < 0 ||
      ordinal > 255 ||
      seen.has(key) ||
      selection.evidence_path !==
        `/v1/homewalk/imports/${payload.import_id}/evidence/${key}`
    )
      throw new Error(
        "Teaching evidence must be an exact unique import-bound selection.",
      );
    seen.add(key);
  }
  return payload;
}

export async function readNativeHumanTeaching(
  apiBase,
  importId,
  assertionId,
  capability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const id = requireUuid(importId, "Import ID");
  const assertion = requireUuid(assertionId, "HUMAN assertion Event ID");
  const url = apiUrl(
    apiBase,
    `/v1/homewalk/imports/${id}/human-teachings/${assertion}`,
  );
  const deadline = AbortSignal.timeout(35_000);
  return validateNativeHumanTeaching(
    await nativeSourceJson(fetcher, url.href, {
      headers: {
        Accept: "application/json",
        [MEMORY_CAPABILITY_HEADER]: token,
      },
      cache: "no-store",
      redirect: "error",
      signal: signal ? AbortSignal.any([signal, deadline]) : deadline,
    }),
    id,
    assertion,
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

function evidenceOrdinal(value) {
  if (
    typeof value !== "string" ||
    !/^(0|[1-9][0-9]{0,2})$/.test(value) ||
    Number(value) > 255
  )
    throw new Error(
      "Evidence reference ordinal must be canonical decimal zero through 255.",
    );
}

export function validateNativeSourceEvidence(payload, expected = null) {
  measurementObject(
    payload,
    [
      "contract_version",
      "import_id",
      "checked_at",
      "canonical_observations_available",
      "semantic_media_decoded",
      "request_sha256",
      "source_policy_sha256",
      "event_id",
      "event_wire_sha256",
      "reference_ordinal",
      "evidence_id",
      "selector_profile",
      "content_sha256",
      "file_bytes",
      "privacy_class",
      "topic",
      "selection",
      "messages",
    ],
    "Native source evidence",
  );
  if (
    payload.contract_version !== "engram.native-source-evidence/draft-v1" ||
    payload.canonical_observations_available !== false ||
    payload.semantic_media_decoded !== false ||
    payload.selector_profile !== "mcap-log-time-channel-order-half-open-v0"
  )
    throw new Error("Unsupported native source evidence contract.");
  for (const field of ["import_id", "event_id", "evidence_id"])
    measurementUuid(payload[field], field);
  evidenceOrdinal(payload.reference_ordinal);
  if (
    expected &&
    (payload.import_id !== expected.import_id ||
      payload.event_id !== expected.event_id ||
      payload.reference_ordinal !== expected.reference_ordinal)
  )
    throw new Error(
      "Native source evidence names a different import or selector.",
    );
  identityTime(payload.checked_at, "Evidence checked at");
  for (const field of [
    "request_sha256",
    "source_policy_sha256",
    "event_wire_sha256",
    "content_sha256",
  ])
    measurementHash(payload[field], field);
  measurementU64(payload.file_bytes, "Evidence file bytes");
  if (
    ![
      "PUBLIC",
      "SITE_INTERNAL",
      "PERSONAL",
      "SENSITIVE_PERSONAL",
      "RESTRICTED_OPERATIONAL",
      "SAFETY_CRITICAL",
    ].includes(payload.privacy_class)
  )
    throw new Error("Unsupported evidence privacy class.");
  if (
    typeof payload.topic !== "string" ||
    payload.topic.length === 0 ||
    !payload.topic.isWellFormed() ||
    new TextEncoder().encode(payload.topic).length > 4096 ||
    /[\u0000-\u001f\u007f-\u009f]/.test(payload.topic)
  )
    throw new Error("Evidence topic must retain bounded signed UTF-8 text.");
  measurementObject(
    payload.selection,
    [
      "start_time_ns",
      "end_time_exclusive_ns",
      "frame_start",
      "frame_end_exclusive",
    ],
    "Evidence selection",
  );
  for (const [field, value] of Object.entries(payload.selection))
    if (value !== null) measurementU64(value, field);
  // Mirror the existing MCAP selector profile: no end-only or empty ranges.
  for (const [start, end] of [
    ["start_time_ns", "end_time_exclusive_ns"],
    ["frame_start", "frame_end_exclusive"],
  ]) {
    const from = payload.selection[start],
      to = payload.selection[end];
    if (to !== null && (from === null || BigInt(to) <= BigInt(from)))
      throw new Error(
        "Evidence selector must contain increasing paired bounds.",
      );
  }
  if (
    payload.selection.frame_start === "18446744073709551615" &&
    payload.selection.frame_end_exclusive === null
  )
    throw new Error(
      "Evidence single-frame selector overflows its exclusive end.",
    );
  const withinSelection = (value, start, end) =>
    start === null ||
    (end === null
      ? value === BigInt(start)
      : value >= BigInt(start) && value < BigInt(end));
  let previous = null,
    channel = null;
  const channelOrdinals = new Set();
  const messages = array(payload.messages, "Evidence messages");
  if (messages.length > 256)
    throw new Error("Evidence message limit exceeded.");
  for (const message of messages) {
    measurementObject(
      message,
      [
        "message_ordinal",
        "channel_message_ordinal",
        "channel_id",
        "log_time_ns",
        "publish_time_ns",
      ],
      "Evidence message",
    );
    for (const [field, value] of Object.entries(message))
      measurementU64(value, field);
    if (BigInt(message.channel_id) > 65535n)
      throw new Error("Evidence channel ID exceeds uint16.");
    const ordinal = BigInt(message.message_ordinal);
    if (
      (previous !== null && ordinal <= previous) ||
      channelOrdinals.has(message.channel_message_ordinal) ||
      (channel !== null && channel !== message.channel_id)
    )
      throw new Error(
        "Evidence messages must retain unique physical order on one channel.",
      );
    if (
      !withinSelection(
        BigInt(message.log_time_ns),
        payload.selection.start_time_ns,
        payload.selection.end_time_exclusive_ns,
      ) ||
      !withinSelection(
        BigInt(message.channel_message_ordinal),
        payload.selection.frame_start,
        payload.selection.frame_end_exclusive,
      )
    )
      throw new Error("Evidence message lies outside its signed selector.");
    previous = ordinal;
    channel = message.channel_id;
    channelOrdinals.add(message.channel_message_ordinal);
  }
  return payload;
}

export async function readNativeSourceEvidence(
  apiBase,
  importId,
  eventId,
  referenceOrdinal,
  memoryCapability,
  evidenceCapability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const memoryToken = requireCapability(memoryCapability, "Memory Inspector");
  const evidenceToken = requireCapability(
    evidenceCapability,
    "Evidence Inspector",
  );
  measurementUuid(importId, "Import ID");
  measurementUuid(eventId, "Event ID");
  evidenceOrdinal(referenceOrdinal);
  const url = apiUrl(
    apiBase,
    `/v1/homewalk/imports/${importId}/evidence/${eventId}/${referenceOrdinal}`,
  );
  const deadline = AbortSignal.timeout(35_000);
  const options = {
    headers: {
      Accept: "application/json",
      [MEMORY_CAPABILITY_HEADER]: memoryToken,
      "X-Engram-Evidence-Capability": evidenceToken,
    },
    cache: "no-store",
    redirect: "error",
    signal: signal ? AbortSignal.any([signal, deadline]) : deadline,
  };
  return validateNativeSourceEvidence(
    await nativeSourceJson(fetcher, url.href, options),
    {
      import_id: importId,
      event_id: eventId,
      reference_ordinal: referenceOrdinal,
    },
  );
}
