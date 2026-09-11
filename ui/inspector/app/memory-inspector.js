import {
  createLatestRequestGate,
  openEventEvidence,
  renderEvidenceResult,
} from "./events/app.js";

export { createLatestRequestGate };

export function changesEntityIndexScope(target) {
  return target?.id === "api-base" || target?.id === "memory-capability";
}

const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const SHA256_HEX = /^[0-9a-f]{64}$/;
const LOCAL_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const RESOURCE_KINDS = new Map([
  ["entities", "ENTITY"],
  ["claims", "CLAIM"],
  ["beliefs", "BELIEF"],
]);
const CONTRACT_VERSION = "engram.inspector-lineage/draft-v1";
const ENTITY_INDEX_CONTRACT_VERSION = "engram.inspector-entity-index/draft-v1";
const ACCESS_PROFILE = "engram.local-memory-inspector-capability/v1";
const RECORD_TIME_BASIS = "DATABASE_PRE_COMMIT_RECORDER_STAMP";
const MEMORY_CAPABILITY_HEADER = "X-Engram-Memory-Capability";
const MAX_ENTITY_INDEX_RESULTS = 256;
const MAX_SCOPE_VALUE_BYTES = 256;
const MAX_SCOPE_VALUES = 256;
const ASCII_GRAPHIC = /^[\x21-\x7e]+$/;
const ENTITY_TYPES = new Set([
  "PERSON",
  "ROBOT",
  "OBJECT_INSTANCE",
  "PLACE",
  "CONTAINER",
  "DEVICE",
  "TASK",
  "SKILL",
  "PROCEDURE",
  "POLICY",
  "ORGANIZATION",
  "SITE",
  "EXTERNAL_SYSTEM",
]);
const ENTITY_STATUSES = new Set([
  "ACTIVE",
  "UNRESOLVED",
  "MERGED",
  "SPLIT",
  "RETIRED",
  "REDACTED",
]);

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function humanLabel(value, fallback = "Unknown") {
  const raw = String(value ?? "").trim();
  if (!raw) return fallback;
  return raw.replaceAll("_", " ");
}

function array(value, label) {
  if (!Array.isArray(value)) {
    throw new Error(`Inspector response must contain ${label} as an array.`);
  }
  return value;
}

function requireUuid(value, label) {
  const id = String(value ?? "").trim();
  if (!UUID_V7.test(id)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return id;
}

function requireCapability(value, label) {
  const capability = String(value ?? "");
  if (!LOCAL_CAPABILITY.test(capability)) {
    throw new Error(
      `${label} capability must be 32 to 256 printable ASCII bytes.`,
    );
  }
  return capability;
}

function requireExactRequestTime(value, label) {
  const time = String(value ?? "").trim();
  if (time && !RFC3339_EXACT.test(time)) {
    throw new Error(
      `${label} must be an exact RFC 3339 timestamp with an explicit offset.`,
    );
  }
  return time;
}

function requireResourceKind(value) {
  const kind = String(value ?? "");
  if (!RESOURCE_KINDS.has(kind)) {
    throw new Error(
      "Inspector resource kind must be entities, claims, or beliefs.",
    );
  }
  return kind;
}

function apiUrl(apiBase, path) {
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

function validateExactTime(value, label) {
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

function optionalExactTime(value, label) {
  return value == null ? null : validateExactTime(value, label);
}

function requireProbability(value, label) {
  if (
    typeof value !== "number" ||
    !Number.isFinite(value) ||
    value < 0 ||
    value > 1
  ) {
    throw new Error(
      `${label} probability must be a finite number from 0 to 1.`,
    );
  }
  return value;
}

function requireUuidArray(value, label) {
  return array(value, label).map((id, index) =>
    requireUuid(id, `${label}[${index}]`),
  );
}

function requireTextArray(value, label) {
  return array(value, label).map((item, index) => {
    if (typeof item !== "string" || !item.trim()) {
      throw new Error(`${label}[${index}] must be non-empty text.`);
    }
    return item;
  });
}

function validateDisplayValue(value, label) {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} must be a display value object.`);
  }
  if (typeof value.kind !== "string" || !value.kind.trim()) {
    throw new Error(`${label}.kind must be non-empty text.`);
  }
  if (value.entity_id != null)
    requireUuid(value.entity_id, `${label}.entity_id`);
  if (value.probability != null) {
    requireProbability(value.probability, `${label}.probability`);
  }
  return value;
}

function validateInterval(interval, label) {
  if (!interval || typeof interval !== "object" || Array.isArray(interval)) {
    throw new Error(`${label} must be an exact time interval.`);
  }
  validateExactTime(interval.start, `${label}.start`);
  optionalExactTime(interval.end, `${label}.end`);
}

function validateEvidenceRefs(value, label) {
  array(value, label).forEach((reference, index) => {
    const item = `${label}[${index}]`;
    requireUuid(reference?.event_id, `${item}.event_id`);
    requireUuid(reference?.evidence_id, `${item}.evidence_id`);
    if (
      !Number.isInteger(reference?.reference_ordinal) ||
      reference.reference_ordinal < 0 ||
      reference.reference_ordinal > 255
    ) {
      throw new Error(
        `${item}.reference_ordinal must be an integer from 0 to 255.`,
      );
    }
  });
}

function validateClaimValidatorRuns(value, label) {
  array(value, label).forEach((run, index) => {
    const item = `${label}[${index}]`;
    for (const key of [
      "validator_kind",
      "validation_target_kind",
      "validator_version",
      "verdict",
    ]) {
      if (typeof run?.[key] !== "string" || !run[key].trim()) {
        throw new Error(`${item}.${key} must be non-empty text.`);
      }
    }
    if (
      !Number.isInteger(run.contract_version) ||
      run.contract_version < 0 ||
      run.contract_version > 65_535
    ) {
      throw new Error(
        `${item}.contract_version must be an unsigned 16-bit integer.`,
      );
    }
    requireTextArray(run.reason_codes, `${item}.reason_codes`);
    validateExactTime(run.evaluated_at, `${item}.evaluated_at`);
    if (run.other_target_claim_id != null) {
      requireUuid(run.other_target_claim_id, `${item}.other_target_claim_id`);
    }
    if (run.relation_edge_id != null) {
      requireUuid(run.relation_edge_id, `${item}.relation_edge_id`);
    }
  });
}

function validateBeliefValidatorRuns(value, label) {
  array(value, label).forEach((run, index) => {
    const item = `${label}[${index}]`;
    for (const key of ["validator_kind", "validator_version", "verdict"]) {
      if (typeof run?.[key] !== "string" || !run[key].trim()) {
        throw new Error(`${item}.${key} must be non-empty text.`);
      }
    }
    if (
      !Number.isInteger(run.contract_version) ||
      run.contract_version < 0 ||
      run.contract_version > 65_535
    ) {
      throw new Error(
        `${item}.contract_version must be an unsigned 16-bit integer.`,
      );
    }
    requireTextArray(run.reason_codes, `${item}.reason_codes`);
    for (const key of [
      "validation_target_sha256",
      "canonical_result_sha256",
      "validator_input_sha256",
    ]) {
      if (!SHA256_HEX.test(run[key] || "")) {
        throw new Error(`${item}.${key} must be lowercase SHA-256 hex.`);
      }
    }
  });
}

function validateScope(scope, label) {
  if (!scope || typeof scope !== "object" || Array.isArray(scope)) {
    throw new Error(`${label} must be a scope object.`);
  }
  requireUuid(scope.tenant_id, `${label}.tenant_id`);
  requireUuid(scope.site_id, `${label}.site_id`);
  for (const key of [
    "organization_scope_id",
    "household_scope_id",
    "user_scope_id",
    "robot_scope_id",
    "task_scope_id",
  ]) {
    if (scope[key] != null) requireUuid(scope[key], `${label}.${key}`);
  }
  requireTextArray(scope.visibility_groups, `${label}.visibility_groups`);
  if (typeof scope.purpose !== "string" || !scope.purpose.trim()) {
    throw new Error(`${label}.purpose must be non-empty text.`);
  }
}

function validateEntity(entity, recordedAsOf) {
  requireUuid(entity.entity_id, "entity.entity_id");
  if (typeof entity.projection_record_time_evaluated !== "boolean") {
    throw new Error(
      "entity.projection_record_time_evaluated must be a boolean.",
    );
  }
  if (entity.projection_record_time_evaluated !== (recordedAsOf == null)) {
    throw new Error(
      "Entity projection record-time evaluation must match the exact record cut.",
    );
  }
  validateExactTime(entity.created_at, "entity.created_at");
  optionalExactTime(entity.retired_at, "entity.retired_at");
  const privacyScope = requireTextArray(
    entity.privacy_scope,
    "entity.privacy_scope",
  );
  const purposeScope = requireTextArray(
    entity.purpose_scope,
    "entity.purpose_scope",
  );
  const aliases = array(entity.aliases, "entity.aliases");
  if (!entity.projection_record_time_evaluated) {
    for (const key of [
      "entity_type",
      "status",
      "canonical_name",
      "display_name",
      "retired_at",
      "privacy_class",
    ]) {
      if (entity[key] != null) {
        throw new Error(`Historical Entity source gap must redact ${key}.`);
      }
    }
    if (privacyScope.length || purposeScope.length || aliases.length) {
      throw new Error(
        "Historical Entity source gap must redact scopes, privacy, and aliases.",
      );
    }
  } else {
    for (const key of ["entity_type", "status"]) {
      if (typeof entity[key] !== "string" || !entity[key].trim()) {
        throw new Error(`Current Entity ${key} must be non-empty text.`);
      }
    }
    if (!privacyScope.length || !purposeScope.length) {
      throw new Error(
        "Current Entity privacy_scope and purpose_scope must not be empty.",
      );
    }
  }
  aliases.forEach((alias, index) => {
    const label = `entity.aliases[${index}]`;
    requireUuid(alias?.alias_id, `${label}.alias_id`);
    requireUuid(alias?.source_event_id, `${label}.source_event_id`);
    validateExactTime(alias?.valid_from, `${label}.valid_from`);
    optionalExactTime(alias?.valid_until, `${label}.valid_until`);
  });
  array(entity.identity_hypotheses, "entity.identity_hypotheses").forEach(
    (hypothesis, index) => {
      const label = `entity.identity_hypotheses[${index}]`;
      requireUuid(hypothesis?.hypothesis_id, `${label}.hypothesis_id`);
      validateExactTime(hypothesis?.recorded_at, `${label}.recorded_at`);
      array(hypothesis?.candidates, `${label}.candidates`).forEach(
        (candidate, candidateIndex) => {
          const candidateLabel = `${label}.candidates[${candidateIndex}]`;
          validateDisplayValue(candidate, candidateLabel);
          requireProbability(candidate.probability, candidateLabel);
        },
      );
      validateEvidenceRefs(hypothesis?.evidence_refs, `${label}.evidence_refs`);
    },
  );
  array(entity.merge_split_lineage, "entity.merge_split_lineage").forEach(
    (entry, index) => {
      const label = `entity.merge_split_lineage[${index}]`;
      requireUuid(entry?.operation_id, `${label}.operation_id`);
      requireUuid(entry?.event_id, `${label}.event_id`);
      validateExactTime(entry?.recorded_at, `${label}.recorded_at`);
      requireUuidArray(
        entry?.related_entity_ids,
        `${label}.related_entity_ids`,
      );
    },
  );
}

function validateClaim(claim, index) {
  const label = `claims[${index}]`;
  requireUuid(claim?.claim_id, `${label}.claim_id`);
  requireUuid(claim?.subject_entity_id, `${label}.subject_entity_id`);
  validateDisplayValue(claim?.object, `${label}.object`);
  validateInterval(claim?.valid_time, `${label}.valid_time`);
  validateExactTime(claim?.recorded_at, `${label}.recorded_at`);
  requireUuid(claim?.source_event_id, `${label}.source_event_id`);
  requireUuid(claim?.proposed_by_actor_id, `${label}.proposed_by_actor_id`);
  requireProbability(claim?.initial_confidence, `${label}.initial_confidence`);
  validateScope(claim?.scope, `${label}.scope`);
  array(claim?.edges, `${label}.edges`).forEach((edge, edgeIndex) => {
    const edgeLabel = `${label}.edges[${edgeIndex}]`;
    requireUuid(edge?.edge_id, `${edgeLabel}.edge_id`);
    if (edge?.related_claim_id != null) {
      requireUuid(edge.related_claim_id, `${edgeLabel}.related_claim_id`);
    }
  });
  validateEvidenceRefs(claim?.evidence_refs, `${label}.evidence_refs`);
  validateClaimValidatorRuns(claim?.validator_runs, `${label}.validator_runs`);
  requireUuidArray(claim?.affected_belief_ids, `${label}.affected_belief_ids`);
}

function validateBeliefProjection(belief, label, history = false) {
  if (!belief || typeof belief !== "object" || Array.isArray(belief)) {
    throw new Error(`${label} must be a Belief object.`);
  }
  if (history) {
    requireUuid(belief.belief_history_id, `${label}.belief_history_id`);
  } else {
    requireUuid(belief.belief_id, `${label}.belief_id`);
    requireUuid(belief.subject_entity_id, `${label}.subject_entity_id`);
  }
  if (belief.selected_value != null) {
    validateDisplayValue(belief.selected_value, `${label}.selected_value`);
  }
  const alternatives = array(
    belief.alternative_values,
    `${label}.alternative_values`,
  );
  alternatives.forEach((value, index) =>
    validateDisplayValue(value, `${label}.alternative_values[${index}]`),
  );
  requireProbability(belief.probability, `${label}.probability`);
  if (belief.status === "DISPUTED") {
    if (belief.selected_value != null) {
      throw new Error(
        `${label} is DISPUTED and must not contain a selected value.`,
      );
    }
    if (alternatives.length < 2) {
      throw new Error(
        `${label} is DISPUTED and must preserve all competing alternatives.`,
      );
    }
  }
  validateInterval(belief.valid_time, `${label}.valid_time`);
  validateExactTime(belief.evaluated_at, `${label}.evaluated_at`);
  validateExactTime(belief.computed_at, `${label}.computed_at`);
  if (history) validateExactTime(belief.recorded_at, `${label}.recorded_at`);
  requireUuidArray(
    belief.supporting_claim_ids,
    `${label}.supporting_claim_ids`,
  );
  requireUuidArray(
    belief.contradicting_claim_ids,
    `${label}.contradicting_claim_ids`,
  );
  requireUuidArray(
    belief.unresolved_claim_ids,
    `${label}.unresolved_claim_ids`,
  );
  if (history) {
    validateBeliefValidatorRuns(
      belief.validator_runs,
      `${label}.validator_runs`,
    );
    requireTextArray(
      belief.change_reason_codes,
      `${label}.change_reason_codes`,
    );
    return;
  }
  validateScope(belief.scope, `${label}.scope`);
  requireUuidArray(belief.claim_edge_ids, `${label}.claim_edge_ids`);
  requireUuidArray(
    belief.dominant_evidence_roots,
    `${label}.dominant_evidence_roots`,
  );
  validateEvidenceRefs(belief.evidence_refs, `${label}.evidence_refs`);
  if (
    !Number.isInteger(belief.independent_evidence_count) ||
    belief.independent_evidence_count < 0
  ) {
    throw new Error(
      `${label}.independent_evidence_count must be a non-negative integer.`,
    );
  }
}

function validateEnvelope(payload, expectedKind = null, expectedId = null) {
  if (!payload || typeof payload !== "object") {
    throw new Error("Inspector response must be an object.");
  }
  if (
    payload.contract_version !== CONTRACT_VERSION ||
    payload.authority_evaluated !== false ||
    payload.access_profile !== ACCESS_PROFILE ||
    payload.record_time_basis !== RECORD_TIME_BASIS
  ) {
    throw new Error(
      "Inspector response trust profile is missing or unsupported.",
    );
  }
  if (!payload.focus || !UUID_V7.test(payload.focus.id)) {
    throw new Error("Inspector response must contain a canonical focus.");
  }
  if (expectedKind && payload.focus.kind !== RESOURCE_KINDS.get(expectedKind)) {
    throw new Error(
      "Inspector response focus kind does not match the request.",
    );
  }
  if (expectedId && payload.focus.id !== expectedId) {
    throw new Error("Inspector response focus ID does not match the request.");
  }
  if (!payload.query || typeof payload.query !== "object") {
    throw new Error("Inspector response must contain exact query cuts.");
  }
  optionalExactTime(payload.query.world_at, "query.world_at");
  optionalExactTime(payload.query.recorded_as_of, "query.recorded_as_of");
  if (!payload.entity || typeof payload.entity !== "object") {
    throw new Error("Inspector response must contain an Entity.");
  }
  for (const key of ["claims", "belief_history", "conflicts", "corrections"]) {
    array(payload[key], key);
  }
  if (payload.belief != null && typeof payload.belief !== "object") {
    throw new Error("Inspector response belief must be an object or null.");
  }
  validateEntity(payload.entity, payload.query.recorded_as_of);
  payload.claims.forEach(validateClaim);
  if (payload.belief) validateBeliefProjection(payload.belief, "belief");
  payload.belief_history.forEach((belief, index) =>
    validateBeliefProjection(belief, `belief_history[${index}]`, true),
  );
  payload.conflicts.forEach((conflict, index) => {
    const label = `conflicts[${index}]`;
    requireUuid(conflict?.belief_id, `${label}.belief_id`);
    array(conflict?.alternative_values, `${label}.alternative_values`).forEach(
      (value, valueIndex) =>
        validateDisplayValue(
          value,
          `${label}.alternative_values[${valueIndex}]`,
        ),
    );
    requireUuidArray(
      conflict?.contradicting_claim_ids,
      `${label}.contradicting_claim_ids`,
    );
    requireUuidArray(
      conflict?.unresolved_claim_ids,
      `${label}.unresolved_claim_ids`,
    );
  });
  payload.corrections.forEach((correction, index) => {
    const label = `corrections[${index}]`;
    for (const key of [
      "correction_event_id",
      "target_claim_id",
      "new_claim_id",
      "corrects_edge_id",
      "actor_id",
    ]) {
      requireUuid(correction?.[key], `${label}.${key}`);
    }
    if (correction?.evidence_edge_id != null) {
      requireUuid(correction.evidence_edge_id, `${label}.evidence_edge_id`);
    }
    validateExactTime(correction?.accepted_at, `${label}.accepted_at`);
  });
  if (
    payload.focus.kind === "ENTITY" &&
    payload.entity.entity_id !== payload.focus.id
  ) {
    throw new Error("Inspector Entity focus is absent from the response.");
  }
  if (
    payload.focus.kind === "CLAIM" &&
    !payload.claims.some((claim) => claim?.claim_id === payload.focus.id)
  ) {
    throw new Error("Inspector Claim focus is absent from the response.");
  }
  if (
    payload.focus.kind === "BELIEF" &&
    payload.belief?.belief_id !== payload.focus.id
  ) {
    throw new Error("Inspector Belief focus is absent from the response.");
  }
  return payload;
}

function validateEntityIndex(payload) {
  if (
    !payload ||
    typeof payload !== "object" ||
    payload.contract_version !== ENTITY_INDEX_CONTRACT_VERSION ||
    payload.authority_evaluated !== false ||
    payload.access_profile !== ACCESS_PROFILE
  ) {
    throw new Error("Entity index trust profile is missing or unsupported.");
  }
  const entities = array(payload.entities, "entities");
  if (entities.length > MAX_ENTITY_INDEX_RESULTS) {
    throw new Error("Entity index exceeds its bounded result limit.");
  }
  let previousId = null;
  entities.forEach((entity, index) => {
    const label = `entities[${index}]`;
    const entityId = requireUuid(entity?.entity_id, `${label}.entity_id`);
    if (previousId !== null && entityId <= previousId) {
      throw new Error("Entity index must preserve strict UUID order.");
    }
    previousId = entityId;
    if (!ENTITY_TYPES.has(entity?.entity_type)) {
      throw new Error(`${label}.entity_type is unsupported.`);
    }
    if (!ENTITY_STATUSES.has(entity?.status)) {
      throw new Error(`${label}.status is unsupported.`);
    }
    const mergeTarget =
      entity.merge_target_entity_id == null
        ? null
        : requireUuid(
            entity.merge_target_entity_id,
            `${label}.merge_target_entity_id`,
          );
    if (
      (entity.status === "MERGED") !== (mergeTarget !== null) ||
      mergeTarget === entityId
    ) {
      throw new Error(`${label} has an invalid merge target.`);
    }
    const privacyScope = requireTextArray(
      entity.privacy_scope,
      `${label}.privacy_scope`,
    );
    if (!privacyScope.length || privacyScope.length > MAX_SCOPE_VALUES) {
      throw new Error(
        `${label}.privacy_scope must contain 1 to ${MAX_SCOPE_VALUES} values.`,
      );
    }
    const uniqueScope = new Set();
    privacyScope.forEach((value, scopeIndex) => {
      if (
        value.length > MAX_SCOPE_VALUE_BYTES ||
        !ASCII_GRAPHIC.test(value) ||
        uniqueScope.has(value)
      ) {
        throw new Error(
          `${label}.privacy_scope[${scopeIndex}] must be a unique bounded ASCII-graphic value.`,
        );
      }
      uniqueScope.add(value);
    });
  });
  return payload;
}

async function requestJson(fetcher, url, options) {
  if (typeof fetcher !== "function") {
    throw new Error("Fetch is unavailable in this browser.");
  }
  const response = await fetcher(url, options);
  let body;
  try {
    body = await response.json();
  } catch {
    throw new Error(`API returned non-JSON data (HTTP ${response.status}).`);
  }
  if (!response.ok) {
    const error = body?.error;
    const recovery = error?.suggested_recovery
      ? ` ${error.suggested_recovery}`
      : "";
    throw new Error(
      `${error?.code || `HTTP_${response.status}`}: ${error?.message || "Request failed."}${recovery}`,
    );
  }
  return body;
}

function validateNativeIdentityReport(payload, expectedImport = null) {
  if (
    payload?.contract_version !==
      "engram.native-identity-explanation/draft-v1" ||
    payload.canonical_observations_available !== false
  ) {
    throw new Error(
      "Native identity response is not a supported source explanation.",
    );
  }
  const id = requireUuid(payload.import_id, "Import ID");
  if (expectedImport && id !== expectedImport)
    throw new Error("Native identity response names a different import.");
  validateExactTime(payload.checked_at, "native identity checked_at");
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
      requireUuid(check.review_hypothesis_id, "Review hypothesis ID");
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
        requireUuid(check[field], `Current ${field}`);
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

export function renderNativeIdentityReport(payload) {
  validateNativeIdentityReport(payload);
  return `<section class="memory-section"><header class="section-heading"><div><p class="kicker">SOURCE IDENTITY</p><h2>Identities in the selected import</h2></div></header>
    <p>Import <code>${escapeHtml(payload.import_id)}</code>. These source reviews do not establish qualified memory or associate every candidate with the Entity open above.</p>
    ${exactTime(payload.checked_at, "Unavailable", "native identity checked_at")}
    ${payload.identity_checks.length ? `<ol class="card-list">${payload.identity_checks.map((check) => `<li><article><header><strong>${escapeHtml(check.status)}</strong><code>${escapeHtml(check.candidate_id)}</code></header><p>${escapeHtml(check.external_identity_id)}</p>${check.status === "CURRENT" ? `<p>Current reviewed identity</p><a href="../entities/?id=${encodeURIComponent(check.resolved_entity_id)}">Open Entity</a> <a href="../identity/?id=${encodeURIComponent(check.hypothesis_id)}">Open identity workflow</a>` : `<p>No current identity selected.</p>${check.review_hypothesis_id ? `<a href="../identity/?id=${encodeURIComponent(check.review_hypothesis_id)}">Review alternatives</a>` : "<p>Alternatives require a separately scoped identity review; retain the source candidate ID.</p>"}`}</article></li>`).join("")}</ol>` : '<p class="quiet">No source identity checks returned.</p>'}
    </section>`;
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

function validateNativeMeasurementReport(payload, expectedImport = null) {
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

function measurementFields(value) {
  return `<dl class="detail-grid">${Object.entries(value)
    .map(
      ([key, item]) =>
        `<div><dt>${escapeHtml(humanLabel(key))}</dt><dd><code>${escapeHtml(item === null ? "Unavailable" : item)}</code></dd></div>`,
    )
    .join("")}</dl>`;
}

function renderMeasurementArtifact(value) {
  return measurementFields({
    kind: value.kind,
    hash_profile: value.hash_profile,
    ...value.artifact,
  });
}

export function renderNativeMeasurementReport(payload) {
  validateNativeMeasurementReport(payload);
  const bounds = (value) =>
    value === null ? "<p>Bounds unavailable</p>" : measurementFields(value);
  return `<section class="memory-section"><h2>Measurements in the selected import</h2>
    <p>These are retained source explanations, not canonical observations. Candidate verdicts include all owner checks; geometry or freshness alone does not establish qualified memory.</p>
    ${measurementFields({ import_id: payload.import_id, validator_version: payload.validator_version, request_sha256: payload.request_sha256, world_profile_sha256: payload.world_profile_sha256, source_policy_sha256: payload.source_policy_sha256 })}
    <h3>Checked at</h3>${exactTime(payload.checked_at)}
    <h3>Installed measurement artifacts</h3>${Object.values(payload.installed_measurement_artifacts).map(renderMeasurementArtifact).join("")}
    <h3>Complete candidate verdicts</h3>${payload.candidates.length ? `<ol class="card-list">${payload.candidates.map((candidate) => `<li><strong>${escapeHtml(candidate.verdict)}</strong> <code>${escapeHtml(candidate.candidate_id)}</code>${candidate.reasons.length ? `<ul>${candidate.reasons.map((reason) => `<li><code>${escapeHtml(reason)}</code></li>`).join("")}</ul>` : "<p>No reasons returned.</p>"}</li>`).join("")}</ol>` : "<p>No candidates returned.</p>"}
    <h3>Retained measurement sources</h3>${
      payload.measurement_sources.length
        ? payload.measurement_sources
            .map(
              (source) => `<article class="memory-section">
      ${measurementFields({ event_id: source.event_id, actor_id: source.actor_id, event_wire_sha256: source.event_wire_sha256, measurement_contract_version: source.measurement_contract_version })}
      <h4>Exact candidate source</h4>${measurementFields(source.candidate)}
      <h4>Source evidence selectors</h4>${source.source_evidence.map(measurementFields).join("")}
      <h4>Measured at</h4>${exactTime(source.measured_at)}
      <h4>Measurement valid interval</h4>${exactInterval(source.measurement_valid_time, "Measurement valid interval")}
      ${measurementFields({ source_frame: source.source_frame, clock_uncertainty_ns: source.clock_uncertainty_ns === null ? "Uncertainty unavailable" : source.clock_uncertainty_ns, subject_error_bound_m: source.subject_error_bound_m, reference_error_bound_m: source.reference_error_bound_m })}
      <h4>Subject bounds (metres)</h4>${bounds(source.subject_bounds)}<h4>Reference bounds (metres)</h4>${bounds(source.reference_bounds)}
      <h4>Signed source artifacts</h4>${[source.clock_qualification, source.frame_qualification, source.quality_profile].map(renderMeasurementArtifact).join("")}
    </article>`,
            )
            .join("")
        : "<p>No retained measurement inputs. Consult the candidate reasons above.</p>"
    }
    </section>`;
}

export async function openInspectorResource(
  apiBase,
  resourceKind,
  resourceId,
  cuts,
  capability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const kind = requireResourceKind(resourceKind);
  const id = requireUuid(resourceId, "Resource ID");
  const worldAt = requireExactRequestTime(cuts?.worldAt, "World time");
  const recordedAsOf = requireExactRequestTime(
    cuts?.recordedAsOf,
    "Record time",
  );
  const url = apiUrl(apiBase, `/v1/${kind}/${encodeURIComponent(id)}`);
  if (worldAt) url.searchParams.set("world_at", worldAt);
  if (recordedAsOf) url.searchParams.set("recorded_as_of", recordedAsOf);
  const options = {
    headers: { Accept: "application/json", [MEMORY_CAPABILITY_HEADER]: token },
  };
  if (signal) options.signal = signal;
  return validateEnvelope(
    await requestJson(fetcher, url.href, options),
    kind,
    id,
  );
}

export async function openEntityIndex(
  apiBase,
  capability,
  fetcher = globalThis.fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const url = apiUrl(apiBase, "/v1/entities");
  const options = {
    headers: { Accept: "application/json", [MEMORY_CAPABILITY_HEADER]: token },
  };
  if (signal) options.signal = signal;
  return validateEntityIndex(await requestJson(fetcher, url.href, options));
}

export function openLineageEvidence(
  apiBase,
  reference,
  capability,
  fetcher = globalThis.fetch,
) {
  return openEventEvidence(
    apiBase,
    reference?.event_id,
    String(reference?.reference_ordinal ?? ""),
    reference?.evidence_id,
    capability,
    fetcher,
  );
}

export function historicalCutValues(history) {
  return {
    world: array(history, "belief_history").map(
      (snapshot, index) =>
        validateExactTime(
          snapshot?.evaluated_at,
          `belief_history[${index}].evaluated_at`,
        ).rfc3339,
    ),
    record: history.map(
      (snapshot, index) =>
        validateExactTime(
          snapshot?.recorded_at,
          `belief_history[${index}].recorded_at`,
        ).rfc3339,
    ),
  };
}

export function applyHistoricalCut(cuts, axis, value) {
  const rfc3339 = validateExactTime(value, `${axis} history cut`).rfc3339;
  if (axis === "world") return { ...cuts, worldAt: rfc3339 };
  if (axis === "record") return { ...cuts, recordedAsOf: rfc3339 };
  throw new Error("Historical cut axis must be world or record.");
}

function exactTime(value, empty = "Open-ended", label = "timestamp") {
  if (value == null) return `<span class="quiet">${escapeHtml(empty)}</span>`;
  const time = validateExactTime(value, label);
  return `<span class="exact-time"><code>${escapeHtml(time.rfc3339)}</code><small>seconds ${escapeHtml(time.seconds)} · nanos ${escapeHtml(time.nanos)}</small></span>`;
}

function exactInterval(interval, label) {
  if (!interval || typeof interval !== "object") {
    return '<span class="quiet">Not returned</span>';
  }
  return `${exactTime(interval.start, "Not returned", `${label}.start`)}<span aria-hidden="true"> → </span>${exactTime(interval.end, "Open-ended", `${label}.end`)}`;
}

function idLink(kind, id, label = id) {
  if (!UUID_V7.test(id || ""))
    return `<code>${escapeHtml(label || "Not returned")}</code>`;
  if (label === id) {
    return `<a href="../${escapeHtml(kind)}/?id=${encodeURIComponent(id)}"><code>${escapeHtml(id)}</code></a>`;
  }
  return `<a href="../${escapeHtml(kind)}/?id=${encodeURIComponent(id)}"><span>${escapeHtml(label || id)}</span><code>${escapeHtml(id)}</code></a>`;
}

function tokenList(values, empty = "None") {
  const items = Array.isArray(values) ? values : [];
  if (!items.length) return `<span class="quiet">${escapeHtml(empty)}</span>`;
  return `<ul class="token-list">${items.map((value) => `<li>${escapeHtml(humanLabel(value))}</li>`).join("")}</ul>`;
}

function renderValue(value, empty = "No value") {
  if (value == null) return `<strong>${escapeHtml(empty)}</strong>`;
  if (typeof value !== "object") return `<strong>${escapeHtml(value)}</strong>`;
  const display = value.display || humanLabel(value.kind, "Value");
  const probability =
    value.probability == null
      ? ""
      : `<small>Probability <code>${escapeHtml(value.probability)}</code></small>`;
  const identity = value.entity_id
    ? idLink("entities", value.entity_id, display)
    : `<strong>${escapeHtml(display)}</strong>`;
  return `<span class="memory-value">${identity}${probability}</span>`;
}

function renderValues(values, empty = "None returned") {
  const entries = Array.isArray(values) ? values : [];
  if (!entries.length) return `<span class="quiet">${escapeHtml(empty)}</span>`;
  return `<ul class="value-list">${entries.map((value) => `<li>${renderValue(value)}</li>`).join("")}</ul>`;
}

function renderScope(scope, privacyClass, purposeScope = null) {
  const entries = [];
  if (scope && typeof scope === "object" && !Array.isArray(scope)) {
    for (const [key, value] of Object.entries(scope)) {
      if (value == null || (Array.isArray(value) && !value.length)) continue;
      entries.push(
        `<div><dt>${escapeHtml(humanLabel(key))}</dt><dd>${Array.isArray(value) ? tokenList(value) : `<code>${escapeHtml(value)}</code>`}</dd></div>`,
      );
    }
  } else if (Array.isArray(scope)) {
    entries.push(
      `<div><dt>Privacy scope</dt><dd>${tokenList(scope)}</dd></div>`,
    );
    entries.push(
      `<div><dt>Purpose scope</dt><dd>${tokenList(purposeScope, "None returned")}</dd></div>`,
    );
  }
  entries.push(
    `<div><dt>Privacy class</dt><dd><code>${escapeHtml(privacyClass || "Not returned")}</code></dd></div>`,
  );
  return `<dl class="scope-grid">${entries.join("")}</dl>`;
}

function renderVersions(versions) {
  if (!versions || typeof versions !== "object") {
    return '<span class="quiet">No versions returned</span>';
  }
  return `<dl class="version-list">${Object.entries(versions)
    .map(
      ([name, value]) =>
        `<div><dt>${escapeHtml(humanLabel(name))}</dt><dd><code>${escapeHtml(value)}</code></dd></div>`,
    )
    .join("")}</dl>`;
}

function evidenceHref(reference) {
  const eventId = requireUuid(reference?.event_id, "Evidence Event ID");
  const ordinal = String(reference?.reference_ordinal ?? "");
  if (!/^(?:0|[1-9][0-9]{0,2})$/.test(ordinal)) {
    throw new Error(
      "Evidence reference ordinal must be an integer from 0 to 255.",
    );
  }
  requireUuid(reference?.evidence_id, "Evidence ID");
  return `../events/?event_id=${encodeURIComponent(eventId)}&evidence_ordinal=${encodeURIComponent(ordinal)}`;
}

function renderEvidenceReferences(references, empty = "No evidence returned") {
  const items = Array.isArray(references) ? references : [];
  if (!items.length) return `<p class="quiet">${escapeHtml(empty)}</p>`;
  return `<ul class="evidence-list">${items
    .map(
      (reference) => `<li>
        <div><strong>${escapeHtml(reference.label || "Evidence reference")}</strong><code>${escapeHtml(reference.evidence_id)}</code></div>
        <a href="${evidenceHref(reference)}">Event ${escapeHtml(reference.event_id)} · reference ${escapeHtml(reference.reference_ordinal)}</a>
        <button class="evidence-action" type="button" data-event-id="${escapeHtml(reference.event_id)}" data-reference-ordinal="${escapeHtml(reference.reference_ordinal)}" data-evidence-id="${escapeHtml(reference.evidence_id)}">Open exact evidence</button>
      </li>`,
    )
    .join("")}</ul>`;
}

function renderClaimLinks(ids, empty = "None") {
  const values = Array.isArray(ids) ? ids : [];
  if (!values.length) return `<span class="quiet">${escapeHtml(empty)}</span>`;
  return `<ul class="id-list">${values.map((id) => `<li>${idLink("claims", id)}</li>`).join("")}</ul>`;
}

function renderReceipt(payload) {
  return `<aside class="authority-notice" role="note">
    <strong>LOCAL DEVELOPMENT ONLY</strong>
    <span>Authority was not evaluated. Scope and privacy labels are metadata returned through the current local capability gate.</span>
    <span>Record-time basis · <b>DATABASE PRE COMMIT RECORDER STAMP</b> · not durable commit-final knowledge.</span>
  </aside>
  <dl class="query-receipt" aria-label="Exact temporal cuts">
    <div><dt>World time cut</dt><dd>${exactTime(payload.query.world_at, "All world time", "query.world_at")}</dd></div>
    <div><dt>Record time cut</dt><dd>${exactTime(payload.query.recorded_as_of, "All recorded time", "query.recorded_as_of")}</dd></div>
    <div><dt>Contract</dt><dd><code>${escapeHtml(payload.contract_version)}</code></dd></div>
  </dl>`;
}

function renderEntitySummary(entity) {
  const aliases = array(entity.aliases, "entity.aliases");
  if (!entity.projection_record_time_evaluated) {
    return `<section class="memory-section source-gap-section" aria-labelledby="entity-summary-title">
      <header class="section-heading"><div><p class="kicker">ENTITY / HISTORICAL RECORD CUT</p><h2 id="entity-summary-title">Historical Entity source gap</h2></div><code class="status-chip">SOURCE GAP</code></header>
      <aside class="authority-notice source-gap-notice" role="note">
        <strong>No append-only record-time projection exists for mutable Entity fields.</strong>
        <span>Type, name, status, retirement, scope, privacy, and aliases are withheld rather than copied from current state.</span>
        <span>Immutable identity and creation time remain visible. Independently record-filtered identity hypotheses and merge/split lineage remain available below.</span>
      </aside>
      <dl class="detail-grid">
        <div><dt>Entity ID</dt><dd><code>${escapeHtml(entity.entity_id)}</code></dd></div>
        <div><dt>Created</dt><dd>${exactTime(entity.created_at, "Not returned", "entity.created_at")}</dd></div>
      </dl>
    </section>`;
  }
  return `<section class="memory-section" aria-labelledby="entity-summary-title">
    <header class="section-heading"><div><p class="kicker">ENTITY / CURRENT</p><h2 id="entity-summary-title">${escapeHtml(entity.display_name || entity.canonical_name || "Unnamed entity")}</h2></div><code class="status-chip">${escapeHtml(entity.status || "UNKNOWN")}</code></header>
    <dl class="detail-grid">
      <div><dt>Entity ID</dt><dd><code>${escapeHtml(entity.entity_id)}</code></dd></div>
      <div><dt>Type</dt><dd><code>${escapeHtml(entity.entity_type || "Not returned")}</code></dd></div>
      <div><dt>Canonical name</dt><dd>${escapeHtml(entity.canonical_name || "Not returned")}</dd></div>
      <div><dt>Created</dt><dd>${exactTime(entity.created_at, "Not returned", "entity.created_at")}</dd></div>
      <div><dt>Retired</dt><dd>${exactTime(entity.retired_at, "Active", "entity.retired_at")}</dd></div>
    </dl>
    <h3>Scope and privacy</h3>${renderScope(entity.privacy_scope, entity.privacy_class, entity.purpose_scope)}
    <h3>Aliases</h3>${
      aliases.length
        ? `<ul class="card-list">${aliases.map((alias, index) => `<li><article><header><strong>${escapeHtml(humanLabel(alias.kind))}</strong><span>Version <code>${escapeHtml(alias.version)}</code></span></header><code>${escapeHtml(alias.value)}</code><span>${exactTime(alias.valid_from, "Not returned", `entity.aliases[${index}].valid_from`)} → ${exactTime(alias.valid_until, "Open-ended", `entity.aliases[${index}].valid_until`)}</span><a href="../events/?event_id=${encodeURIComponent(alias.source_event_id)}">Source Event <code>${escapeHtml(alias.source_event_id)}</code></a><small>Alias ID <code>${escapeHtml(alias.alias_id)}</code></small></article></li>`).join("")}</ul>`
        : '<p class="quiet">No aliases returned.</p>'
    }
  </section>`;
}

function renderIdentityHypotheses(entity) {
  const hypotheses = array(
    entity.identity_hypotheses,
    "entity.identity_hypotheses",
  );
  return `<section class="memory-section" aria-labelledby="identity-title">
    <header class="section-heading"><div><p class="kicker">IDENTITY / UNCERTAINTY</p><h2 id="identity-title">Identity hypotheses</h2></div><p>No candidate is silently promoted to one identity.</p></header>
    ${
      hypotheses.length
        ? `<ol class="card-list">${hypotheses.map((hypothesis, index) => `<li><article><header><strong>${escapeHtml(hypothesis.status || "UNRESOLVED")}</strong><code>${escapeHtml(hypothesis.hypothesis_id)}</code></header>${exactTime(hypothesis.recorded_at, "Not returned", `entity.identity_hypotheses[${index}].recorded_at`)}${renderValues(hypothesis.candidates)}${renderEvidenceReferences(hypothesis.evidence_refs)}<a href="../identity/?id=${encodeURIComponent(hypothesis.hypothesis_id)}">Open identity workflow</a></article></li>`).join("")}</ol>`
        : '<p class="quiet">No identity hypotheses returned.</p>'
    }
  </section>`;
}

function renderEntityHistory(entity) {
  const lineage = array(
    entity.merge_split_lineage,
    "entity.merge_split_lineage",
  );
  return `<section class="memory-section" aria-labelledby="entity-history-title">
    <header class="section-heading"><div><p class="kicker">ENTITY / HISTORY</p><h2 id="entity-history-title">Merge and split lineage</h2></div><p>Compensating history remains visible.</p></header>
    ${
      lineage.length
        ? `<ol class="history-list">${lineage.map((entry, index) => `<li><article><header><strong>${escapeHtml(entry.kind)}</strong><code>${escapeHtml(entry.operation_id)}</code></header>${exactTime(entry.recorded_at, "Not returned", `entity.merge_split_lineage[${index}].recorded_at`)}<a href="../events/?event_id=${encodeURIComponent(entry.event_id)}">Event <code>${escapeHtml(entry.event_id)}</code></a><div>${(entry.related_entity_ids || []).map((id) => idLink("entities", id)).join("")}</div></article></li>`).join("")}</ol>`
        : '<p class="quiet">No merge or split lineage returned.</p>'
    }
  </section>`;
}

function renderClaimEdges(edges) {
  const items = Array.isArray(edges) ? edges : [];
  if (!items.length) return '<p class="quiet">No Claim edges returned.</p>';
  return `<ul class="edge-list">${items.map((edge) => `<li><span><strong>${escapeHtml(edge.edge_type || edge.type || "UNKNOWN")}</strong> · ${escapeHtml(edge.direction || "UNKNOWN")}</span>${idLink("claims", edge.related_claim_id || edge.claim_id)}<code>${escapeHtml(edge.edge_id || "Edge ID not returned")}</code></li>`).join("")}</ul>`;
}

function renderClaimValidatorRuns(runs) {
  if (!runs.length) {
    return '<p class="quiet">No validator runs returned for the selected Belief revision.</p>';
  }
  return `<ol class="card-list">${runs
    .map(
      (run, index) => `<li><article>
        <header><strong>${escapeHtml(humanLabel(run.validator_kind))}</strong><code class="status-chip">${escapeHtml(run.verdict)}</code></header>
        <dl class="detail-grid">
          <div><dt>Target</dt><dd><code>${escapeHtml(run.validation_target_kind)}</code></dd></div>
          <div><dt>Validator version</dt><dd><code>${escapeHtml(run.validator_version)}</code></dd></div>
          <div><dt>Contract version</dt><dd><code>${escapeHtml(run.contract_version)}</code></dd></div>
          <div><dt>Evaluated at</dt><dd>${exactTime(run.evaluated_at, "Not returned", `claim.validator_runs[${index}].evaluated_at`)}</dd></div>
          <div><dt>Other target Claim</dt><dd>${run.other_target_claim_id ? idLink("claims", run.other_target_claim_id) : '<span class="quiet">None</span>'}</dd></div>
          <div><dt>Relation edge</dt><dd>${run.relation_edge_id ? `<code>${escapeHtml(run.relation_edge_id)}</code>` : '<span class="quiet">None</span>'}</dd></div>
        </dl>
        <h5>Reason codes</h5>${tokenList(run.reason_codes, "No reason codes returned")}
      </article></li>`,
    )
    .join("")}</ol>`;
}

function renderClaimCard(claim, headingLevel = 3) {
  const Heading = `h${headingLevel}`;
  return `<article class="claim-card" id="claim-${escapeHtml(claim.claim_id)}">
    <header><div><p class="kicker">${escapeHtml(claim.relationship_to_belief || "CLAIM")}</p><${Heading}>${escapeHtml(claim.predicate || "Unknown predicate")}</${Heading}></div><code class="status-chip">${escapeHtml(claim.status || "UNKNOWN")}</code></header>
    <nav class="lineage-flow" aria-label="Claim lineage navigation">
      <a href="../entities/?id=${encodeURIComponent(claim.subject_entity_id)}">ENTITY <code>${escapeHtml(claim.subject_entity_id)}</code></a><span aria-hidden="true">→</span>
      <a aria-current="location" href="../claims/?id=${encodeURIComponent(claim.claim_id)}">CLAIM <code>${escapeHtml(claim.claim_id)}</code></a><span aria-hidden="true">→</span>
      ${(claim.affected_belief_ids || []).map((id) => `<a href="../beliefs/?id=${encodeURIComponent(id)}">BELIEF <code>${escapeHtml(id)}</code></a>`).join("") || "<span>No affected Belief returned</span>"}
    </nav>
    <dl class="detail-grid">
      <div><dt>Subject</dt><dd>${idLink("entities", claim.subject_entity_id)}</dd></div>
      <div><dt>Value</dt><dd>${renderValue(claim.object || claim.value)}</dd></div>
      <div><dt>World-valid interval</dt><dd>${exactInterval(claim.valid_time, "claim.valid_time")}</dd></div>
      <div><dt>Recorded time</dt><dd>${exactTime(claim.recorded_at, "Not returned", "claim.recorded_at")}</dd></div>
      <div><dt>Source Event</dt><dd><a href="../events/?event_id=${encodeURIComponent(claim.source_event_id)}"><code>${escapeHtml(claim.source_event_id)}</code></a></dd></div>
      <div><dt>Proposed by Actor</dt><dd><code>${escapeHtml(claim.proposed_by_actor_id || "Not returned")}</code></dd></div>
      <div><dt>Initial confidence</dt><dd><code>${escapeHtml(claim.initial_confidence ?? "Not returned")}</code></dd></div>
    </dl>
    <h4>Scope and privacy</h4>${renderScope(claim.scope, claim.privacy_class)}
    <h4>Versions</h4>${renderVersions(claim.versions)}
    <h4>Edges</h4>${renderClaimEdges(claim.edges)}
    <h4>Supporting evidence</h4>${renderEvidenceReferences(claim.evidence_refs)}
    <h4>Validator runs</h4>${renderClaimValidatorRuns(claim.validator_runs)}
  </article>`;
}

function renderClaims(claims, title = "Claim lineage") {
  return `<section class="memory-section" aria-labelledby="claims-title">
    <header class="section-heading"><div><p class="kicker">CLAIMS / APPEND-ONLY</p><h2 id="claims-title">${escapeHtml(title)}</h2></div><p>Every Claim retains status, clocks, scope, and source.</p></header>
    ${claims.length ? `<ol class="claim-list">${claims.map((claim) => `<li>${renderClaimCard(claim)}</li>`).join("")}</ol>` : '<p class="quiet">No Claims returned.</p>'}
  </section>`;
}

function renderBeliefSummary(belief) {
  if (!belief) {
    return `<section class="memory-section" aria-labelledby="belief-title"><h2 id="belief-title">Why does Engram believe this?</h2><p class="quiet">No Belief projection was returned.</p></section>`;
  }
  const disputed = belief.status === "DISPUTED";
  const selected = belief.selected_value
    ? renderValue(belief.selected_value)
    : `<strong>${disputed ? "No single value selected" : "No value selected"}</strong>`;
  return `<section class="memory-section belief-summary" aria-labelledby="belief-title">
    <header class="section-heading"><div><p class="kicker">BELIEF / CURRENT PROJECTION</p><h2 id="belief-title">Why does Engram believe this?</h2></div><code class="status-chip">${escapeHtml(belief.status || "UNKNOWN")}</code></header>
    <div class="belief-answer"><div><span>Subject</span>${idLink("entities", belief.subject_entity_id)}</div><span aria-hidden="true">→</span><div><span>Selected value</span>${selected}</div></div>
    <dl class="detail-grid">
      <div><dt>Belief ID</dt><dd><code>${escapeHtml(belief.belief_id)}</code></dd></div>
      <div><dt>Predicate</dt><dd><code>${escapeHtml(belief.predicate || "Not returned")}</code></dd></div>
      <div><dt>Probability</dt><dd><code>${escapeHtml(belief.probability ?? "Not returned")}</code></dd></div>
      <div><dt>Projection revision</dt><dd><code>${escapeHtml(belief.projection_revision || "Not returned")}</code></dd></div>
      <div><dt>World-valid interval</dt><dd>${exactInterval(belief.valid_time, "belief.valid_time")}</dd></div>
      <div><dt>Evaluated at</dt><dd>${exactTime(belief.evaluated_at, "Not returned", "belief.evaluated_at")}</dd></div>
      <div><dt>Computed at</dt><dd>${exactTime(belief.computed_at, "Not returned", "belief.computed_at")}</dd></div>
      <div><dt>Independent root evidence</dt><dd><code>${escapeHtml(belief.independent_evidence_count ?? "Not returned")}</code></dd></div>
    </dl>
    <h3>All alternatives</h3>${renderValues(belief.alternative_values)}
    <div class="claim-set-grid"><div><h3>Supporting Claims</h3>${renderClaimLinks(belief.supporting_claim_ids)}</div><div><h3>Contradicting Claims</h3>${renderClaimLinks(belief.contradicting_claim_ids)}</div><div><h3>Unresolved Claims</h3>${renderClaimLinks(belief.unresolved_claim_ids)}</div></div>
    <h3>Dominant evidence roots</h3>${tokenList(belief.dominant_evidence_roots)}
    <h3>Scope and privacy</h3>${renderScope(belief.scope, belief.privacy_class)}
    <h3>Versions</h3>${renderVersions(belief.versions)}
    <h3>Evidence</h3>${renderEvidenceReferences(belief.evidence_refs)}
  </section>`;
}

function renderConflicts(conflicts) {
  return `<section class="memory-section conflict-section" aria-labelledby="conflicts-title">
    <header class="section-heading"><div><p class="kicker">CONFLICT / PRESERVED</p><h2 id="conflicts-title">Unresolved conflicts</h2></div><p>Conflict is explicit and never reduced to one value.</p></header>
    ${
      conflicts.length
        ? `<ol class="conflict-list">${conflicts.map((conflict) => `<li><article><strong>${escapeHtml(conflict.status || "UNRESOLVED")}</strong><p>${escapeHtml(conflict.summary || "Unresolved competing Claims")}</p><h3>Alternatives</h3>${renderValues(conflict.alternative_values)}<h3>Contradicting Claims</h3>${renderClaimLinks(conflict.contradicting_claim_ids)}<h3>Unresolved Claims</h3>${renderClaimLinks(conflict.unresolved_claim_ids)}</article></li>`).join("")}</ol>`
        : '<p class="quiet">No unresolved conflict returned.</p>'
    }
  </section>`;
}

function renderHistory(history) {
  if (!history.length) {
    return `<section class="memory-section" aria-labelledby="history-title"><h2 id="history-title">Belief history</h2><p class="quiet">No Belief history returned.</p></section>`;
  }
  const cuts = historicalCutValues(history);
  const last = String(history.length - 1);
  return `<section class="memory-section" aria-labelledby="history-title">
    <header class="section-heading"><div><p class="kicker">BELIEF / BITEMPORAL HISTORY</p><h2 id="history-title">Why the Belief changed</h2></div><p>Choose either axis independently, then load the selected exact cuts.</p></header>
    <div class="history-scrubbers">
      <label><span>World-history index</span><input class="history-scrubber" type="range" min="0" max="${last}" value="${last}" step="1" data-axis="world" aria-describedby="world-history-output" /></label>
      <output id="world-history-output">${escapeHtml(cuts.world.at(-1))}</output>
      <label><span>Record-history index</span><input class="history-scrubber" type="range" min="0" max="${last}" value="${last}" step="1" data-axis="record" aria-describedby="record-history-output" /></label>
      <output id="record-history-output">${escapeHtml(cuts.record.at(-1))}</output>
    </div>
    <ol class="history-list">${history.map((snapshot, index) => `<li><article><header><div><span>Revision ${escapeHtml(snapshot.projection_revision || index + 1)}</span><strong>${escapeHtml(snapshot.status || "UNKNOWN")}</strong></div><code>${escapeHtml(snapshot.belief_history_id || "History ID not returned")}</code></header><div class="history-value">${snapshot.selected_value ? renderValue(snapshot.selected_value) : `<strong>${snapshot.status === "DISPUTED" ? "No single value selected" : "No value selected"}</strong>`}</div><dl class="detail-grid"><div><dt>Probability</dt><dd><code>${escapeHtml(snapshot.probability ?? "Not returned")}</code></dd></div><div><dt>World cut</dt><dd>${exactTime(snapshot.evaluated_at, "Not returned", `belief_history[${index}].evaluated_at`)}</dd></div><div><dt>Record cut</dt><dd>${exactTime(snapshot.recorded_at, "Not returned", `belief_history[${index}].recorded_at`)}</dd></div><div><dt>Computed at</dt><dd>${exactTime(snapshot.computed_at, "Not returned", `belief_history[${index}].computed_at`)}</dd></div><div><dt>World-valid interval</dt><dd>${exactInterval(snapshot.valid_time, `belief_history[${index}].valid_time`)}</dd></div></dl><h3>Why it changed</h3>${tokenList(snapshot.change_reason_codes, "No change reasons returned")}<h3>Alternatives</h3>${renderValues(snapshot.alternative_values)}<div class="claim-set-grid"><div><h3>Supporting</h3>${renderClaimLinks(snapshot.supporting_claim_ids)}</div><div><h3>Contradicting</h3>${renderClaimLinks(snapshot.contradicting_claim_ids)}</div><div><h3>Unresolved</h3>${renderClaimLinks(snapshot.unresolved_claim_ids)}</div></div>${renderVersions(snapshot.versions)}</article></li>`).join("")}</ol>
  </section>`;
}

function renderCorrections(corrections) {
  return `<section class="memory-section correction-section" aria-labelledby="corrections-title">
    <header class="section-heading"><div><p class="kicker">CORRECTIONS / APPEND-ONLY</p><h2 id="corrections-title">Correction history</h2></div><p><strong>History preserved.</strong> Corrections append Claims and lineage; they do not rewrite the original.</p></header>
    ${
      corrections.length
        ? `<ol class="card-list">${corrections.map((correction, index) => `<li><article><header><strong>${escapeHtml(humanLabel(correction.propagation_state))}</strong>${exactTime(correction.accepted_at, "Not returned", `corrections[${index}].accepted_at`)}</header><div class="correction-flow">${idLink("claims", correction.new_claim_id, "New Claim")}<span> CORRECTS </span>${idLink("claims", correction.target_claim_id, "Original Claim")}</div><a href="../events/?event_id=${encodeURIComponent(correction.correction_event_id)}">Correction Event <code>${escapeHtml(correction.correction_event_id)}</code></a><dl class="detail-grid"><div><dt>Actor</dt><dd><code>${escapeHtml(correction.actor_id || "Not returned")}</code></dd></div><div><dt>CORRECTS edge</dt><dd><code>${escapeHtml(correction.corrects_edge_id || "Not returned")}</code></dd></div><div><dt>Evidence edge</dt><dd><code>${escapeHtml(correction.evidence_edge_id || "None")}</code></dd></div></dl></article></li>`).join("")}</ol>`
        : '<p class="quiet">No correction history returned.</p>'
    }
  </section>`;
}

function renderInlineEvidenceTarget() {
  return `<section class="memory-section" aria-labelledby="lineage-evidence-title"><header class="section-heading"><div><p class="kicker">EVENT / EVIDENCE</p><h2 id="lineage-evidence-title">Exact evidence</h2></div><p>Evidence resolves only after the separate local evidence capability is presented.</p></header><p id="lineage-evidence-status" class="status" role="status" aria-live="polite">Choose an exact Evidence reference above.</p><div id="lineage-evidence-results"><div class="state-card"><strong>No evidence loaded</strong><span>The selected Event and reference ordinal will be verified against the catalog.</span></div></div></section>`;
}

function renderDocument(payload, sections) {
  validateEnvelope(payload);
  return `<div class="memory-document">${renderReceipt(payload)}${sections.join("")}${renderInlineEvidenceTarget()}</div>`;
}

export function renderEntityInspector(payload) {
  validateEnvelope(payload);
  return renderDocument(payload, [
    renderEntitySummary(payload.entity),
    renderIdentityHypotheses(payload.entity),
    renderEntityHistory(payload.entity),
    renderBeliefSummary(payload.belief),
    renderConflicts(payload.conflicts),
    renderHistory(payload.belief_history),
    renderClaims(payload.claims, "Related Claim lineage"),
    renderCorrections(payload.corrections),
  ]);
}

export function renderEntityIndex(payload) {
  const entities = validateEntityIndex(payload).entities;
  if (!entities.length) {
    return stateCard(
      "No Entities in scope",
      "The current tenant, site, and purpose returned an empty registry.",
    );
  }
  return `<ol class="card-list entity-index-list">${entities
    .map(
      (entity) =>
        `<li><article><header><div><strong>${escapeHtml(humanLabel(entity.entity_type))}</strong><code>${escapeHtml(entity.entity_id)}</code></div><code class="status-chip">${escapeHtml(entity.status)}</code></header><div><span>Privacy scope</span>${tokenList(entity.privacy_scope)}</div>${
          entity.merge_target_entity_id
            ? `<div><span>Merged into</span>${idLink("entities", entity.merge_target_entity_id)}</div>`
            : ""
        }<a href="../entities/?id=${encodeURIComponent(entity.entity_id)}">Open exact Entity</a></article></li>`,
    )
    .join("")}</ol>`;
}

export function renderClaimInspector(payload) {
  validateEnvelope(payload);
  const claim = payload.claims.find(
    (candidate) => candidate?.claim_id === payload.focus.id,
  );
  if (!claim) throw new Error("Focused Claim was not returned.");
  const related = payload.claims.filter(
    (candidate) => candidate?.claim_id !== payload.focus.id,
  );
  return renderDocument(payload, [
    `<section class="memory-section" aria-labelledby="focused-claim-title"><header class="section-heading"><div><p class="kicker">CLAIM / IMMUTABLE</p><h2 id="focused-claim-title">Focused Claim</h2></div><p>Status is shown explicitly; this Claim is not presented as fact.</p></header>${renderClaimCard(claim)}</section>`,
    related.length ? renderClaims(related, "Related Claims") : "",
    renderBeliefSummary(payload.belief),
    renderConflicts(payload.conflicts),
    renderHistory(payload.belief_history),
    renderCorrections(payload.corrections),
  ]);
}

export function renderBeliefInspector(payload) {
  validateEnvelope(payload);
  if (!payload.belief) throw new Error("Focused Belief was not returned.");
  return renderDocument(payload, [
    renderBeliefSummary(payload.belief),
    renderConflicts(payload.conflicts),
    renderHistory(payload.belief_history),
    renderClaims(payload.claims),
    renderCorrections(payload.corrections),
  ]);
}

const renderers = {
  entities: renderEntityInspector,
  claims: renderClaimInspector,
  beliefs: renderBeliefInspector,
};

function stateCard(title, detail, tone = "") {
  return `<div class="state-card ${escapeHtml(tone)}"><strong>${escapeHtml(title)}</strong><span>${escapeHtml(detail)}</span></div>`;
}

function setupNativeIdentity(apiBase, memoryCapability) {
  const form = document.querySelector("#native-identity-form");
  if (!form) return;
  const importId = document.querySelector("#native-import-id");
  const status = document.querySelector("#native-identity-status");
  const results = document.querySelector("#native-identity-results");
  const requests = createLatestRequestGate();
  let controller = null;
  function invalidate() {
    controller?.abort();
    requests.next();
    results.innerHTML = "";
    status.textContent =
      "Check source identities again for the selected import and scope.";
    form.setAttribute("aria-busy", "false");
  }
  for (const input of [apiBase, memoryCapability, importId])
    input.addEventListener("input", invalidate);
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    controller?.abort();
    controller = new AbortController();
    const sequence = requests.next();
    results.innerHTML = "";
    status.textContent = "Checking current source identities…";
    form.setAttribute("aria-busy", "true");
    try {
      const payload = await openNativeIdentityReport(
        apiBase.value,
        importId.value,
        memoryCapability.value,
        fetch,
        controller.signal,
      );
      if (!requests.isCurrent(sequence)) return;
      results.innerHTML = renderNativeIdentityReport(payload);
      status.textContent = `Returned ${payload.identity_checks.length} source identity checks. No candidate was automatically selected.`;
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      results.innerHTML = stateCard(
        "Source identities unavailable",
        error.message,
        "error",
      );
      status.textContent = "No current identity result is available.";
    } finally {
      if (requests.isCurrent(sequence)) form.setAttribute("aria-busy", "false");
    }
  });
}

export function setupNativeMeasurements(
  apiBase,
  memoryCapability,
  root = document,
  fetcher = globalThis.fetch,
) {
  const button = root.querySelector("#native-measurements-button");
  if (!button) return;
  const importId = root.querySelector("#native-import-id");
  const status = root.querySelector("#native-measurements-status");
  const results = root.querySelector("#native-measurements-results");
  const requests = createLatestRequestGate();
  let controller = null;
  function invalidate() {
    controller?.abort();
    requests.next();
    results.innerHTML = "";
    status.textContent =
      "Check measurements again for the selected import and scope.";
    button.setAttribute("aria-busy", "false");
  }
  for (const input of [apiBase, memoryCapability, importId])
    input.addEventListener("input", invalidate);
  button.addEventListener("click", async () => {
    controller?.abort();
    controller = new AbortController();
    const sequence = requests.next();
    results.innerHTML = "";
    status.textContent = "Checking retained measurement sources…";
    button.setAttribute("aria-busy", "true");
    try {
      const payload = await openNativeMeasurementReport(
        apiBase.value,
        importId.value,
        memoryCapability.value,
        fetcher,
        controller.signal,
      );
      if (!requests.isCurrent(sequence)) return;
      results.innerHTML = renderNativeMeasurementReport(payload);
      status.textContent = `Returned ${payload.measurement_sources.length} retained measurement sources. These do not establish canonical observations.`;
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      results.innerHTML = stateCard(
        "Measurements unavailable",
        error.message,
        "error",
      );
      status.textContent = "No current measurement explanation is available.";
    } finally {
      if (requests.isCurrent(sequence))
        button.setAttribute("aria-busy", "false");
    }
  });
}

function setupInspector() {
  const resourceKind = document.body.dataset.resourceKind;
  if (!RESOURCE_KINDS.has(resourceKind)) return;
  const form = document.querySelector("#inspector-query-form");
  const apiBase = document.querySelector("#api-base");
  const memoryCapability = document.querySelector("#memory-capability");
  const evidenceCapability = document.querySelector("#evidence-capability");
  setupNativeIdentity(apiBase, memoryCapability);
  setupNativeMeasurements(apiBase, memoryCapability);
  const resourceId = document.querySelector("#resource-id");
  const worldAt = document.querySelector("#world-at");
  const recordedAsOf = document.querySelector("#recorded-as-of");
  const status = document.querySelector("#inspector-status");
  const results = document.querySelector("#inspector-results");
  const indexButton = document.querySelector("#list-entities");
  const indexStatus = document.querySelector("#entity-index-status");
  const indexResults = document.querySelector("#entity-index-results");
  const requests = createLatestRequestGate();
  const evidenceRequests = createLatestRequestGate();
  const indexRequests = createLatestRequestGate();
  let abortController = null;
  let indexAbortController = null;
  let currentCuts = null;

  function setStatus(message, tone = "") {
    status.textContent = message;
    status.dataset.tone = tone;
  }

  function setBusy(busy) {
    form.setAttribute("aria-busy", String(busy));
    results.setAttribute("aria-busy", String(busy));
    for (const control of form.elements) control.disabled = busy;
  }

  function invalidateEntityIndex() {
    if (!indexButton) return;
    indexAbortController?.abort();
    indexAbortController = null;
    indexRequests.next();
    indexButton.disabled = false;
    indexResults.setAttribute("aria-busy", "false");
    indexStatus.textContent =
      "Entity registry scope changed. Load the bounded registry again.";
    indexStatus.dataset.tone = "";
    indexResults.innerHTML = stateCard(
      "Entity registry cleared",
      "No Entity from the previous API base or memory capability remains visible.",
    );
  }

  indexButton?.addEventListener("click", async () => {
    const sequence = indexRequests.next();
    indexAbortController?.abort();
    const controller = new AbortController();
    indexAbortController = controller;
    indexButton.disabled = true;
    indexResults.setAttribute("aria-busy", "true");
    indexStatus.textContent = "Loading scoped Entity registry…";
    indexStatus.dataset.tone = "";
    indexResults.innerHTML = stateCard(
      "Loading Entities",
      "Waiting for the capability-gated bounded registry read.",
      "loading",
    );
    try {
      const payload = await openEntityIndex(
        apiBase.value,
        memoryCapability.value,
        fetch,
        controller.signal,
      );
      if (!indexRequests.isCurrent(sequence)) return;
      indexResults.innerHTML = renderEntityIndex(payload);
      indexStatus.textContent = `Loaded ${payload.entities.length} scoped Entities in deterministic UUID order.`;
      indexStatus.dataset.tone = "success";
      indexResults.focus();
    } catch (error) {
      if (!indexRequests.isCurrent(sequence) || error?.name === "AbortError")
        return;
      indexResults.innerHTML = stateCard(
        "Entity registry unavailable",
        error.message,
        "error",
      );
      indexStatus.textContent = error.message;
      indexStatus.dataset.tone = "error";
    } finally {
      if (indexRequests.isCurrent(sequence)) {
        indexButton.disabled = false;
        indexResults.setAttribute("aria-busy", "false");
        indexAbortController = null;
      }
    }
  });

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const sequence = requests.next();
    abortController?.abort();
    const controller = new AbortController();
    abortController = controller;
    setBusy(true);
    setStatus("Loading exact scoped memory lineage…");
    results.innerHTML = stateCard(
      "Loading memory lineage",
      "Waiting for the capability-gated localhost Inspector endpoint.",
      "loading",
    );
    try {
      const payload = await openInspectorResource(
        apiBase.value,
        resourceKind,
        resourceId.value,
        { worldAt: worldAt.value, recordedAsOf: recordedAsOf.value },
        memoryCapability.value,
        fetch,
        controller.signal,
      );
      if (!requests.isCurrent(sequence)) return;
      currentCuts = payload.belief_history.length
        ? historicalCutValues(payload.belief_history)
        : null;
      results.innerHTML = renderers[resourceKind](payload);
      setStatus(
        `Loaded ${humanLabel(payload.focus.kind).toLowerCase()} ${payload.focus.id} with ${payload.claims.length} Claims, ${payload.belief_history.length} historical Belief revisions, and ${payload.conflicts.length} unresolved conflicts.`,
        "success",
      );
      results.focus();
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      currentCuts = null;
      results.innerHTML = stateCard(
        "Memory lineage unavailable",
        error.message,
        "error",
      );
      setStatus(error.message, "error");
    } finally {
      if (requests.isCurrent(sequence)) {
        setBusy(false);
        abortController = null;
      }
    }
  });

  form.addEventListener("input", (event) => {
    abortController?.abort();
    abortController = null;
    requests.next();
    setBusy(false);
    if (changesEntityIndexScope(event.target)) invalidateEntityIndex();
    if (results.querySelector(".memory-document")) {
      setStatus("Query changed. Load the new exact temporal cuts.");
    }
  });

  results.addEventListener("input", (event) => {
    const scrubber =
      event.target instanceof Element
        ? event.target.closest(".history-scrubber")
        : null;
    if (!scrubber || !currentCuts) return;
    const axis = scrubber.dataset.axis;
    const cut = currentCuts[axis]?.[scrubber.value];
    if (!cut) return;
    const target = axis === "world" ? worldAt : recordedAsOf;
    target.value = cut;
    const output = document.querySelector(
      axis === "world" ? "#world-history-output" : "#record-history-output",
    );
    output.textContent = cut;
    setStatus(
      `${axis === "world" ? "World" : "Record"} cut selected exactly. Load to query without changing the other time axis.`,
    );
  });

  results.addEventListener("click", async (event) => {
    const action =
      event.target instanceof Element
        ? event.target.closest(".evidence-action")
        : null;
    if (!action) return;
    const sequence = evidenceRequests.next();
    const evidenceStatus = document.querySelector("#lineage-evidence-status");
    const evidenceResults = document.querySelector("#lineage-evidence-results");
    action.disabled = true;
    evidenceStatus.textContent = "Resolving exact Event evidence…";
    evidenceResults.innerHTML = stateCard(
      "Reading exact evidence",
      "Verifying the selected Event reference against the evidence catalog.",
      "loading",
    );
    try {
      const payload = await openLineageEvidence(
        apiBase.value,
        {
          event_id: action.dataset.eventId,
          reference_ordinal: action.dataset.referenceOrdinal,
          evidence_id: action.dataset.evidenceId,
        },
        evidenceCapability.value,
      );
      if (!evidenceRequests.isCurrent(sequence)) return;
      evidenceResults.innerHTML = renderEvidenceResult(payload);
      evidenceStatus.textContent = `${payload.messages.length} exact evidence messages resolved.`;
      evidenceResults.scrollIntoView({ behavior: "smooth", block: "start" });
    } catch (error) {
      if (!evidenceRequests.isCurrent(sequence)) return;
      evidenceResults.innerHTML = stateCard(
        "Evidence unavailable",
        error.message,
        "error",
      );
      evidenceStatus.textContent = error.message;
    } finally {
      action.disabled = false;
    }
  });

  const query = new URLSearchParams(globalThis.location?.search || "");
  resourceId.value = query.get("id") || "";
  worldAt.value = query.get("world_at") || "";
  recordedAsOf.value = query.get("recorded_as_of") || "";
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#inspector-query-form")
) {
  setupInspector();
}
