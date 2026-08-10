const HASH = /^[0-9a-f]{64}$/;
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const DECIMAL_CURSOR = /^(?:0|[1-9]\d*)$/;
const U64_MAX = 18_446_744_073_709_551_615n;
const PILOT_CAPABILITIES = new Set([
  "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT",
  "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT",
]);
const PROCEDURE_RUN_STATUSES = new Set([
  "SUCCEEDED",
  "FAILED",
  "CANCELLED",
  "OUTCOME_UNKNOWN",
]);
const PROCEDURE_STEP_STATUSES = new Set([
  ...PROCEDURE_RUN_STATUSES,
  "RECOVERED",
]);
const OPERATOR_TERMINATION_KINDS = new Set(["COMPLETED", "SAFE_STOPPED"]);
const OPERATOR_EFFECT_VERDICTS = new Set([
  "ACHIEVED",
  "NOT_ACHIEVED",
  "UNKNOWN",
]);
const OPERATOR_EFFECT_REASONS = {
  ACHIEVED: new Set(["EXPECTED_EFFECT_OBSERVED", "UNEXPECTED_EFFECT_OBSERVED"]),
  NOT_ACHIEVED: new Set(["EXPECTED_EFFECT_NOT_ACHIEVED"]),
  UNKNOWN: new Set([
    "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED",
    "EFFECT_EVIDENCE_UNRESOLVED",
  ]),
};
const LATE_OPERATOR_EFFECT_REASONS = {
  ACHIEVED: "LATE_EVIDENCE_SUPPORTS_EFFECT",
  NOT_ACHIEVED: "LATE_EVIDENCE_CONTRADICTS_EFFECT",
  UNKNOWN: "LATE_EVIDENCE_INCONCLUSIVE",
};
const LATE_EVIDENCE_MAY_CHANGE = [
  "EFFECT_VERDICTS",
  "COMPENSATION_NEEDED",
  "CURRENT_ASSURANCE",
];
const LATE_EVIDENCE_CANNOT_CHANGE = [
  "ACTION_OUTCOME_STATUS",
  "EXECUTION_HISTORY",
  "RECORDED_TERMINATION",
];
const CANCELLED_PREFIX_STATUSES = new Set(["SUCCEEDED", "RECOVERED", "FAILED"]);
const PROCESS_FIXTURE_ADAPTER_ID = "engram-sim/process-fixture";
const PROCESS_FIXTURE_ADAPTER_VERSION = "v4";
const PILOT_ROBOTS = new Set(["robot_a", "robot_b"]);
const ROBOT_LOCAL_MARKERS = [
  "controller_gain",
  "joint_trajectory",
  "actuator_command",
  "calibration_payload",
];
const SHARED_FIELDS = [
  "goal",
  "preconditions",
  "constraints",
  "checkpoints",
  "failure_recovery",
  "validity_conditions",
];

export const INCOMPATIBLE_ROBOT_EXAMPLE = Object.freeze({
  robot_id: "robot_b",
  case_label: "REDUCED MANIFEST TEST CASE",
  compatible: false,
  source: "BindingError::IncompatibleRobot",
  reasons: Object.freeze([
    "manipulation capability required",
    "minimum payload 1000g exceeds robot payload 500g",
    "required sensor missing: rgb",
    "required slot has no compatible skill: grasp -> held($item)",
  ]),
});

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function exact(value) {
  return `<code>${escapeHtml(value)}</code>`;
}

function label(value) {
  return String(value ?? "").replaceAll("_", " ");
}

function requireText(value, path) {
  if (typeof value !== "string" || !value.trim()) {
    throw new Error(`${path} must be a non-empty string.`);
  }
}

function requireArray(value, path) {
  if (!Array.isArray(value)) {
    throw new Error(`${path} must be an array.`);
  }
}

function requireUuid(value, path) {
  const id = String(value ?? "").trim();
  if (!UUID_V7.test(id)) {
    throw new Error(`${path} must be a canonical UUIDv7.`);
  }
  return id.toLowerCase();
}

export function generateProcedureAssessmentId({
  now = Date.now(),
  cryptography = globalThis.crypto,
} = {}) {
  if (
    !Number.isSafeInteger(now) ||
    now < 0 ||
    now > 0xffffffffffff ||
    typeof cryptography?.getRandomValues !== "function"
  ) {
    throw new Error(
      "A supported clock and secure browser randomness are required for a procedure assessment UUIDv7.",
    );
  }
  const bytes = new Uint8Array(16);
  let timestamp = BigInt(now);
  for (let index = 5; index >= 0; index -= 1) {
    bytes[index] = Number(timestamp & 0xffn);
    timestamp >>= 8n;
  }
  cryptography.getRandomValues(bytes.subarray(6));
  bytes[6] = 0x70 | (bytes[6] & 0x0f);
  bytes[8] = 0x80 | (bytes[8] & 0x3f);
  const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, "0"));
  return requireUuid(
    `${hex.slice(0, 4).join("")}-${hex.slice(4, 6).join("")}-${hex.slice(6, 8).join("")}-${hex.slice(8, 10).join("")}-${hex.slice(10).join("")}`,
    "Generated procedure assessment ID",
  );
}

function requireExactText(value, path) {
  if (typeof value !== "string" || !value || value !== value.trim()) {
    throw new Error(`${path} must be exact non-empty text.`);
  }
  return value;
}

function requireAssessmentCapability(value) {
  if (
    typeof value !== "string" ||
    !value.length ||
    new TextEncoder().encode(value).byteLength > 4096 ||
    /[\r\n\0]/.test(value)
  ) {
    throw new Error(
      "Assessment capability must be non-empty opaque header text without line breaks or NUL bytes.",
    );
  }
  return value;
}

function requirePageCursor(value, path = "page_cursor") {
  if (
    typeof value !== "string" ||
    !value.length ||
    new TextEncoder().encode(value).byteLength > 2048 ||
    /[\r\n\0]/.test(value)
  ) {
    throw new Error(
      `${path} must be a non-empty opaque cursor without line breaks or NUL bytes.`,
    );
  }
  return value;
}

function requireStatus(value, path, allowed, domain) {
  const status = requireExactText(value, path);
  if (!allowed.has(status)) {
    throw new Error(`${path} must be a supported ${domain} status.`);
  }
  return status;
}

function requireExactStringArray(value, path, expected = null) {
  requireArray(value, path);
  value.forEach((item, index) => requireExactText(item, `${path}[${index}]`));
  if (
    expected &&
    (value.length !== expected.length ||
      value.some((item, index) => item !== expected[index]))
  ) {
    throw new Error(`${path} must match the supported ordered values.`);
  }
  return value;
}

function sameJsonValue(left, right) {
  if (Object.is(left, right)) return true;
  if (Array.isArray(left) || Array.isArray(right)) {
    return (
      Array.isArray(left) &&
      Array.isArray(right) &&
      left.length === right.length &&
      left.every((value, index) => sameJsonValue(value, right[index]))
    );
  }
  if (
    !left ||
    !right ||
    typeof left !== "object" ||
    typeof right !== "object"
  ) {
    return false;
  }
  const leftKeys = Object.keys(left).sort();
  const rightKeys = Object.keys(right).sort();
  return (
    leftKeys.length === rightKeys.length &&
    leftKeys.every(
      (key, index) =>
        key === rightKeys[index] && sameJsonValue(left[key], right[key]),
    )
  );
}

function revisionZeroEvidenceReferences(revisionZero) {
  const references = [];
  const seen = new Set();
  const remember = (reference) => {
    if (!seen.has(reference)) {
      seen.add(reference);
      references.push(reference);
    }
  };
  revisionZero.effects.forEach((effect) =>
    effect.evidence_refs.forEach(remember),
  );
  if (revisionZero.termination.kind === "SAFE_STOPPED") {
    remember(revisionZero.termination.evidence_ref);
  }
  return references;
}

function canonicalRevisionZeroEvidence(revisionZero, references, path) {
  requireExactStringArray(references, path);
  if (!references.length) {
    throw new Error(`${path} must contain revision-0 evidence.`);
  }
  const evidenceOrder = revisionZeroEvidenceReferences(revisionZero);
  const evidenceRank = new Map(
    evidenceOrder.map((reference, index) => [reference, index]),
  );
  const seen = new Set();
  for (const reference of references) {
    if (seen.has(reference) || !evidenceRank.has(reference)) {
      throw new Error(`${path} must contain unique revision-0 evidence.`);
    }
    seen.add(reference);
  }
  return [...references].sort(
    (left, right) => evidenceRank.get(left) - evidenceRank.get(right),
  );
}

function expectedOperatorEffectClassification({
  safeStopped,
  terminalEffectVerdict,
  observed,
  supportedObservation,
  conflictingObservation,
  attempted,
}) {
  if (observed && supportedObservation) {
    return ["ACHIEVED", "EXPECTED_EFFECT_OBSERVED"];
  }
  if (observed && conflictingObservation) {
    return ["UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED"];
  }
  if (observed || supportedObservation || conflictingObservation) {
    return null;
  }
  if (safeStopped && attempted) {
    return ["UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED"];
  }
  if (safeStopped) {
    return ["UNKNOWN", "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED"];
  }
  return {
    UNKNOWN: ["UNKNOWN", "EFFECT_EVIDENCE_UNRESOLVED"],
    NOT_ACHIEVED: ["NOT_ACHIEVED", "EXPECTED_EFFECT_NOT_ACHIEVED"],
    ACHIEVED: null,
  }[terminalEffectVerdict];
}

function validateOperatorProjection(run, cancelRequestId) {
  const projection = run.operator_projection;
  if (!projection || typeof projection !== "object") {
    throw new Error("operator_projection must be an object.");
  }
  if (projection.schema_version !== 1) {
    throw new Error("operator_projection.schema_version must be 1.");
  }
  if (!Number.isSafeInteger(projection.revision) || projection.revision < 0) {
    throw new Error(
      "operator_projection.revision must be a non-negative safe integer.",
    );
  }

  const termination = projection.termination;
  if (!termination || typeof termination !== "object") {
    throw new Error("operator_projection.termination must be an object.");
  }
  requireStatus(
    termination.kind,
    "operator_projection.termination.kind",
    OPERATOR_TERMINATION_KINDS,
    "termination",
  );
  if (termination.kind === "SAFE_STOPPED") {
    if (run.status !== "CANCELLED") {
      throw new Error("SAFE_STOPPED termination requires a CANCELLED Outcome.");
    }
    const cancellationId = requireUuid(
      termination.cancellation_id,
      "operator_projection.termination.cancellation_id",
    );
    const evidenceRef = requireExactText(
      termination.evidence_ref,
      "operator_projection.termination.evidence_ref",
    );
    if (
      run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT" &&
      evidenceRef !==
        `fixture://${run.execution_id}/${run.robot_id}/safe-stop/${cancellationId}`
    ) {
      throw new Error(
        "operator_projection termination cancellation ID must match its evidence reference.",
      );
    }
    if (cancelRequestId && cancellationId !== cancelRequestId) {
      throw new Error(
        "operator_projection termination must match the session cancellation request.",
      );
    }
    if (evidenceRef !== run.outcome.evidence_refs.at(-1)) {
      throw new Error(
        "operator_projection termination evidence must match the final Outcome evidence reference.",
      );
    }
  } else {
    if (run.status === "CANCELLED") {
      throw new Error("A CANCELLED Outcome requires SAFE_STOPPED termination.");
    }
    if (
      Object.hasOwn(termination, "cancellation_id") ||
      Object.hasOwn(termination, "evidence_ref")
    ) {
      throw new Error(
        "COMPLETED termination must not carry cancellation evidence.",
      );
    }
  }
  const terminalEffectVerdict = requireStatus(
    projection.effect_verdict_at_termination,
    "operator_projection.effect_verdict_at_termination",
    OPERATOR_EFFECT_VERDICTS,
    "terminal effect verdict",
  );
  if (termination.kind === "COMPLETED") {
    const expectedStatus = {
      ACHIEVED: "SUCCEEDED",
      NOT_ACHIEVED: "FAILED",
      UNKNOWN: "OUTCOME_UNKNOWN",
    }[terminalEffectVerdict];
    if (run.status !== expectedStatus) {
      throw new Error(
        "COMPLETED termination effect verdict must match the legacy Outcome status.",
      );
    }
  }

  requireArray(projection.effects, "operator_projection.effects");
  if (!projection.effects.length) {
    throw new Error("operator_projection.effects must not be empty.");
  }
  const projectedEffectNames = new Set();
  let unexpectedEffectSeen = false;
  const laterAssessment = projection.revision > 0;
  for (const [index, effect] of projection.effects.entries()) {
    const path = `operator_projection.effects[${index}]`;
    if (effect?.sequence !== index + 1) {
      throw new Error(
        "operator_projection.effects must use contiguous one-based sequence values.",
      );
    }
    requireExactText(effect.effect, `${path}.effect`);
    if (projectedEffectNames.has(effect.effect)) {
      throw new Error("operator_projection.effects must not repeat an effect.");
    }
    projectedEffectNames.add(effect.effect);
    if (typeof effect.expected !== "boolean") {
      throw new Error(`${path}.expected must be true or false.`);
    }
    const verdict = requireStatus(
      effect.verdict,
      `${path}.verdict`,
      OPERATOR_EFFECT_VERDICTS,
      "effect verdict",
    );
    const reason = requireStatus(
      effect.reason_code,
      `${path}.reason_code`,
      laterAssessment
        ? new Set([
            ...OPERATOR_EFFECT_REASONS[verdict],
            LATE_OPERATOR_EFFECT_REASONS[verdict],
          ])
        : OPERATOR_EFFECT_REASONS[verdict],
      `${verdict} effect reason`,
    );
    if (
      !laterAssessment &&
      verdict === "ACHIEVED" &&
      effect.expected !== (reason === "EXPECTED_EFFECT_OBSERVED")
    ) {
      throw new Error(
        `${path}.expected must agree with its achieved effect reason.`,
      );
    }
    if (
      !laterAssessment &&
      verdict === "NOT_ACHIEVED" &&
      effect.expected !== true
    ) {
      throw new Error(`${path}.NOT_ACHIEVED must describe an expected effect.`);
    }
    if (!effect.expected) {
      if (!laterAssessment && verdict !== "ACHIEVED") {
        throw new Error(`${path}.unexpected effect must be ACHIEVED.`);
      }
      unexpectedEffectSeen = true;
    } else if (effect.expected && unexpectedEffectSeen) {
      throw new Error(
        "operator_projection expected effects must precede unexpected effects.",
      );
    }
    requireExactStringArray(effect.evidence_refs, `${path}.evidence_refs`);
    if (
      effect.evidence_refs.some(
        (reference) => !run.outcome.evidence_refs.includes(reference),
      )
    ) {
      throw new Error(
        `${path}.evidence_refs must be retained by the immutable Outcome.`,
      );
    }
  }

  const bindingEffects = [];
  for (const step of run.steps) {
    if (!bindingEffects.includes(step.expected_effect)) {
      bindingEffects.push(step.expected_effect);
    }
  }
  const projectedExpectedEffects = projection.effects
    .filter((effect) => effect.expected)
    .map((effect) => effect.effect);
  if (
    projectedExpectedEffects.length < bindingEffects.length ||
    projectedExpectedEffects.length > bindingEffects.length + 1 ||
    bindingEffects.some(
      (effect, index) => projectedExpectedEffects[index] !== effect,
    )
  ) {
    throw new Error(
      "operator_projection expected effects must preserve binding order and may append only the procedure goal.",
    );
  }
  const outcomeObservedEffects = run.outcome.observed_effects;
  for (const effect of projection.effects.filter((effect) => effect.expected)) {
    const observed = outcomeObservedEffects.includes(effect.effect);
    const supportedObservation = run.steps.some(
      (step) =>
        step.observed_effects.includes(effect.effect) &&
        (step.status === "SUCCEEDED" || step.status === "RECOVERED"),
    );
    const conflictingObservation = run.steps.some(
      (step) =>
        step.observed_effects.includes(effect.effect) &&
        (step.status === "FAILED" || step.status === "OUTCOME_UNKNOWN"),
    );
    const attempted = run.steps.some(
      (step) =>
        step.expected_effect === effect.effect && step.status !== "CANCELLED",
    );
    const classification = expectedOperatorEffectClassification({
      safeStopped: termination.kind === "SAFE_STOPPED",
      terminalEffectVerdict,
      observed,
      supportedObservation,
      conflictingObservation,
      attempted,
    });
    if (
      (!laterAssessment && !classification) ||
      (!laterAssessment && effect.verdict !== classification[0]) ||
      (!laterAssessment && effect.reason_code !== classification[1])
    ) {
      throw new Error(
        "operator_projection expected effect verdict and reason must match its exact terminal evidence matrix.",
      );
    }
  }
  if (
    !laterAssessment &&
    terminalEffectVerdict === "ACHIEVED" &&
    projection.effects.some(
      (effect) => effect.expected && effect.verdict !== "ACHIEVED",
    )
  ) {
    throw new Error(
      "operator_projection aggregate ACHIEVED requires every expected effect to be ACHIEVED.",
    );
  }
  const projectedAchievedEffects = projection.effects
    .filter((effect) => effect.verdict === "ACHIEVED")
    .map((effect) => effect.effect);
  if (
    !laterAssessment &&
    (new Set(projectedAchievedEffects).size !==
      projectedAchievedEffects.length ||
      new Set(outcomeObservedEffects).size !== outcomeObservedEffects.length ||
      projectedAchievedEffects.some(
        (effect) => !outcomeObservedEffects.includes(effect),
      ))
  ) {
    throw new Error(
      "operator_projection ACHIEVED effects must be supported by Outcome observations.",
    );
  }
  for (const observedEffect of outcomeObservedEffects) {
    const projected = projection.effects.find(
      (effect) => effect.effect === observedEffect,
    );
    if (!projected) {
      throw new Error(
        "operator_projection must retain every Outcome observation.",
      );
    }
  }

  const compensation = projection.compensation;
  if (!compensation || typeof compensation !== "object") {
    throw new Error("operator_projection.compensation must be an object.");
  }
  if (
    compensation.needed !== "UNKNOWN" ||
    compensation.action_authorized !== false
  ) {
    throw new Error(
      "operator_projection compensation must remain UNKNOWN and unauthorized.",
    );
  }
  const compensationReasons = requireExactStringArray(
    compensation.reason_codes,
    "operator_projection.compensation.reason_codes",
  );
  const expectedCompensationReasons = [];
  if (projection.effects.some((effect) => effect.verdict === "ACHIEVED")) {
    expectedCompensationReasons.push("ACHIEVED_EFFECTS_REMAIN");
  }
  if (
    terminalEffectVerdict === "UNKNOWN" ||
    projection.effects.some((effect) => effect.verdict === "UNKNOWN")
  ) {
    expectedCompensationReasons.push("EFFECTS_UNRESOLVED");
  }
  expectedCompensationReasons.push("NO_COMPENSATION_POLICY_DECISION");
  if (
    compensationReasons.length !== expectedCompensationReasons.length ||
    compensationReasons.some(
      (reason, index) => reason !== expectedCompensationReasons[index],
    )
  ) {
    throw new Error(
      "operator_projection compensation reason_codes must exactly match its effect verdicts.",
    );
  }

  const lateEvidence = projection.late_evidence;
  if (!lateEvidence || typeof lateEvidence !== "object") {
    throw new Error("operator_projection.late_evidence must be an object.");
  }
  if (
    lateEvidence.apply_as !== "APPEND_AND_REPROJECT" ||
    lateEvidence.fresh_authorization_required !== true
  ) {
    throw new Error(
      "operator_projection late evidence must append, reproject, and require fresh authorization.",
    );
  }
  requireExactStringArray(
    lateEvidence.may_change,
    "operator_projection.late_evidence.may_change",
    LATE_EVIDENCE_MAY_CHANGE,
  );
  requireExactStringArray(
    lateEvidence.cannot_change,
    "operator_projection.late_evidence.cannot_change",
    LATE_EVIDENCE_CANNOT_CHANGE,
  );
  return projection;
}

function requireTimestamp(value, path) {
  const timestamp = requireExactText(value, path);
  if (!RFC3339_EXACT.test(timestamp)) {
    throw new Error(
      `${path} must be an RFC 3339 timestamp with an explicit offset.`,
    );
  }
  return timestamp;
}

function pilotApiUrl(apiBase, action) {
  let url;
  try {
    url = new URL(String(apiBase ?? "").trim());
  } catch {
    throw new Error("API base URL must be a valid URL.");
  }
  if (!new Set(["http:", "https:"]).has(url.protocol)) {
    throw new Error("API base URL must use HTTP or HTTPS.");
  }
  if (url.username || url.password) {
    throw new Error("API base URL must not contain credentials.");
  }
  url.pathname = `${url.pathname.replace(/\/+$/, "")}/v1/procedure-runs:${action}`;
  url.search = "";
  url.hash = "";
  return url;
}

function procedureProjectionUrl(apiBase, executionId) {
  const url = pilotApiUrl(apiBase, "projection");
  url.pathname = url.pathname.replace(
    "/v1/procedure-runs:projection",
    `/v1/procedure-runs/${requireUuid(executionId, "Execution ID")}/projection`,
  );
  return url;
}

function procedureAssessmentWorkspaceUrl(apiBase, executionId, pageCursor) {
  const url = pilotApiUrl(apiBase, "assessment-workspace");
  url.pathname = url.pathname.replace(
    "/v1/procedure-runs:assessment-workspace",
    `/v1/procedure-runs/${requireUuid(executionId, "Execution ID")}/assessment-workspace`,
  );
  if (pageCursor != null) {
    url.searchParams.set("page_cursor", requirePageCursor(pageCursor));
  }
  return url;
}

function validateProcedureProjectionResponse(response, immutableRun) {
  if (!response || typeof response !== "object") {
    throw new Error("Procedure projection response must be an object.");
  }
  const executionId = requireUuid(
    response.execution_id,
    "procedure projection execution_id",
  );
  if (executionId !== immutableRun.execution_id) {
    throw new Error(
      "Procedure projection execution_id must match the receipt.",
    );
  }
  if (!response.cursor || typeof response.cursor !== "object") {
    throw new Error("Procedure projection cursor must be an object.");
  }
  if (
    !Number.isSafeInteger(response.cursor.revision) ||
    response.cursor.revision < 0 ||
    !HASH.test(response.cursor.projection_hash)
  ) {
    throw new Error(
      "Procedure projection cursor must be exact and hash-bound.",
    );
  }
  if (
    response.current_projection?.revision !== response.cursor.revision ||
    response.current_projection?.schema_version !== 1
  ) {
    throw new Error(
      "Procedure projection cursor must match its current projection.",
    );
  }
  if (
    (response.cursor.revision === 0 && response.latest_assessment !== null) ||
    (response.cursor.revision > 0 &&
      (!response.latest_assessment ||
        response.latest_assessment.revision !== response.cursor.revision))
  ) {
    throw new Error(
      "Procedure projection latest assessment must match the current revision.",
    );
  }
  const revisionZero = immutableRun.operator_projection;
  if (revisionZero?.schema_version !== 1 || revisionZero?.revision !== 0) {
    throw new Error(
      "Latest assessment requires the immutable revision-0 terminal projection.",
    );
  }
  if (response.cursor.revision === 0) {
    if (!sameJsonValue(response.current_projection, revisionZero)) {
      throw new Error(
        "Revision 0 must exactly match the immutable terminal projection.",
      );
    }
  } else {
    validateLatestAssessmentRecord(
      response.latest_assessment,
      response.cursor,
      response.current_projection,
      revisionZero,
      executionId,
    );
  }
  const run = structuredClone(immutableRun);
  run.operator_projection = response.current_projection;
  validateProcedureRun(run);
  return { ...response, run };
}

function validateLatestAssessmentRecord(
  assessment,
  cursor,
  current,
  revisionZero,
  executionId,
) {
  requireUuid(assessment.assessment_id, "latest_assessment.assessment_id");
  if (
    requireUuid(assessment.execution_id, "latest_assessment.execution_id") !==
    executionId
  ) {
    throw new Error("Latest assessment must name the immutable Execution.");
  }
  if (
    assessment.revision !== cursor.revision ||
    !assessment.based_on ||
    assessment.based_on.revision !== cursor.revision - 1 ||
    !HASH.test(assessment.based_on.projection_hash) ||
    !HASH.test(assessment.command_hash) ||
    assessment.projection_hash !== cursor.projection_hash ||
    !sameJsonValue(assessment.resulting_projection, current)
  ) {
    throw new Error(
      "Latest assessment record, cursor, and resulting projection must be exactly bound.",
    );
  }
  requireUuid(assessment.actor_id, "latest_assessment.actor_id");
  requireExactText(assessment.projector_id, "latest_assessment.projector_id");
  requireExactText(
    assessment.projector_version,
    "latest_assessment.projector_version",
  );
  requireTimestamp(assessment.recorded_at, "latest_assessment.recorded_at");

  if (
    !sameJsonValue(current.termination, revisionZero.termination) ||
    current.effect_verdict_at_termination !==
      revisionZero.effect_verdict_at_termination ||
    !sameJsonValue(current.late_evidence, revisionZero.late_evidence) ||
    current.effects?.length !== revisionZero.effects?.length
  ) {
    throw new Error(
      "Later assessment must preserve immutable revision-0 execution facts.",
    );
  }
  const revisionZeroEvidenceOrder =
    revisionZeroEvidenceReferences(revisionZero);
  const revisionZeroEvidence = new Set(revisionZeroEvidenceOrder);
  const revisionZeroEvidenceRank = new Map(
    revisionZeroEvidenceOrder.map((reference, index) => [reference, index]),
  );
  const followsRevisionZeroEvidenceOrder = (references) => {
    let previousRank = -1;
    return references.every((reference) => {
      const rank = revisionZeroEvidenceRank.get(reference);
      if (rank === undefined || rank <= previousRank) return false;
      previousRank = rank;
      return true;
    });
  };
  for (const [index, effect] of current.effects.entries()) {
    const original = revisionZero.effects[index];
    if (
      effect.sequence !== original.sequence ||
      effect.effect !== original.effect ||
      effect.expected !== original.expected ||
      new Set(effect.evidence_refs).size !== effect.evidence_refs.length ||
      effect.evidence_refs.some(
        (reference) => !revisionZeroEvidence.has(reference),
      ) ||
      !followsRevisionZeroEvidenceOrder(effect.evidence_refs)
    ) {
      throw new Error(
        "Later assessment may change only existing effect verdicts, reasons, and revision-0 evidence references in revision-0 evidence order.",
      );
    }
  }

  requireArray(
    assessment.effect_refinements,
    "latest_assessment.effect_refinements",
  );
  if (!assessment.effect_refinements.length) {
    throw new Error("Latest assessment must contain an effect refinement.");
  }
  const refinedSequences = new Set();
  for (const [index, refinement] of assessment.effect_refinements.entries()) {
    const path = `latest_assessment.effect_refinements[${index}]`;
    if (
      !Number.isSafeInteger(refinement?.sequence) ||
      refinement.sequence < 1 ||
      refinedSequences.has(refinement.sequence)
    ) {
      throw new Error(`${path}.sequence must name one effect exactly once.`);
    }
    refinedSequences.add(refinement.sequence);
    const verdict = requireStatus(
      refinement.verdict,
      `${path}.verdict`,
      OPERATOR_EFFECT_VERDICTS,
      "effect verdict",
    );
    if (refinement.reason_code !== LATE_OPERATOR_EFFECT_REASONS[verdict]) {
      throw new Error(`${path}.reason_code must match its later verdict.`);
    }
    requireExactStringArray(refinement.evidence_refs, `${path}.evidence_refs`);
    if (
      !refinement.evidence_refs.length ||
      new Set(refinement.evidence_refs).size !==
        refinement.evidence_refs.length ||
      refinement.evidence_refs.some(
        (reference) => !revisionZeroEvidence.has(reference),
      ) ||
      !followsRevisionZeroEvidenceOrder(refinement.evidence_refs)
    ) {
      throw new Error(
        `${path}.evidence_refs must be unique revision-0 evidence in revision-0 evidence order.`,
      );
    }
    const effect = current.effects[refinement.sequence - 1];
    if (
      !effect ||
      effect.verdict !== verdict ||
      effect.reason_code !== refinement.reason_code ||
      !sameJsonValue(effect.evidence_refs, refinement.evidence_refs)
    ) {
      throw new Error(`${path} must exactly match its resulting effect.`);
    }
  }
}

function validateProjectionCursor(cursor, path) {
  if (
    !cursor ||
    typeof cursor !== "object" ||
    !Number.isSafeInteger(cursor.revision) ||
    cursor.revision < 0 ||
    !HASH.test(cursor.projection_hash)
  ) {
    throw new Error(`${path} must be exact and hash-bound.`);
  }
  return cursor;
}

function validateWorkspaceProjection(snapshot, immutableRun) {
  if (!snapshot || typeof snapshot !== "object") {
    throw new Error("assessment workspace snapshot must be an object.");
  }
  const cursor = validateProjectionCursor(
    snapshot.cursor,
    "assessment workspace snapshot.cursor",
  );
  const current = snapshot.current_projection;
  if (
    !current ||
    current.schema_version !== 1 ||
    current.revision !== cursor.revision
  ) {
    throw new Error(
      "Assessment workspace snapshot cursor must match its current projection.",
    );
  }
  const revisionZero = immutableRun.operator_projection;
  if (revisionZero?.schema_version !== 1 || revisionZero.revision !== 0) {
    throw new Error(
      "Assessment workspace terminal_receipt must carry immutable projection revision 0.",
    );
  }
  if (cursor.revision === 0) {
    if (!sameJsonValue(current, revisionZero)) {
      throw new Error(
        "Assessment workspace revision 0 must exactly match the terminal receipt.",
      );
    }
  } else {
    if (
      !sameJsonValue(current.termination, revisionZero.termination) ||
      current.effect_verdict_at_termination !==
        revisionZero.effect_verdict_at_termination ||
      !sameJsonValue(current.late_evidence, revisionZero.late_evidence) ||
      current.effects?.length !== revisionZero.effects.length
    ) {
      throw new Error(
        "Assessment workspace projection must preserve immutable revision-0 execution facts.",
      );
    }
    const evidenceOrder = revisionZeroEvidenceReferences(revisionZero);
    const evidenceRank = new Map(
      evidenceOrder.map((reference, index) => [reference, index]),
    );
    for (const [index, effect] of current.effects.entries()) {
      const original = revisionZero.effects[index];
      let previousRank = -1;
      if (
        effect.sequence !== original.sequence ||
        effect.effect !== original.effect ||
        effect.expected !== original.expected ||
        new Set(effect.evidence_refs).size !== effect.evidence_refs.length ||
        !effect.evidence_refs.every((reference) => {
          const rank = evidenceRank.get(reference);
          if (rank === undefined || rank <= previousRank) return false;
          previousRank = rank;
          return true;
        })
      ) {
        throw new Error(
          "Assessment workspace projection may change only verdicts, reasons, and ordered revision-0 evidence references.",
        );
      }
    }
  }
  const run = structuredClone(immutableRun);
  run.operator_projection = structuredClone(current);
  validateProcedureRun(run);
  return run;
}

function validateAssessmentGate(gate) {
  if (!gate || typeof gate !== "object") {
    throw new Error("Assessment workspace append_gate must be an object.");
  }
  if (!HASH.test(gate.gate_hash)) {
    throw new Error(
      "Assessment workspace append_gate.gate_hash must be a lowercase 64-character hex string.",
    );
  }
  requireUuid(gate.actor_id, "assessment workspace append_gate.actor_id");
  if (gate.mechanism !== "DRAFT_LOCAL_CAPABILITY_V1") {
    throw new Error(
      "Assessment workspace append_gate.mechanism must be DRAFT_LOCAL_CAPABILITY_V1.",
    );
  }
  requireExactText(
    gate.policy_version,
    "assessment workspace append_gate.policy_version",
  );
  if (!HASH.test(gate.configuration_hash)) {
    throw new Error(
      "Assessment workspace append_gate.configuration_hash must be a lowercase 64-character hex string.",
    );
  }
  requireTimestamp(
    gate.expires_at,
    "assessment workspace append_gate.expires_at",
  );
  if (gate.authority_evaluated !== false) {
    throw new Error(
      "Assessment workspace append_gate.authority_evaluated must be false.",
    );
  }
  return gate;
}

function validateAssessmentAccessReceipt(accessReceipt, assessment, path) {
  if (accessReceipt === null) return null;
  if (
    !accessReceipt ||
    typeof accessReceipt !== "object" ||
    !accessReceipt.receipt ||
    typeof accessReceipt.receipt !== "object" ||
    !HASH.test(accessReceipt.receipt_hash)
  ) {
    throw new Error(
      `${path} access receipt must be null for a legacy row or carry a semantic receipt and receipt_hash.`,
    );
  }
  const receipt = accessReceipt.receipt;
  if (receipt.schema_version !== 1 || receipt.decision !== "ALLOWED") {
    throw new Error(
      `${path} access receipt must be schema 1 with decision ALLOWED.`,
    );
  }
  requireUuid(receipt.tenant_id, `${path}.receipt.tenant_id`);
  requireUuid(receipt.site_id, `${path}.receipt.site_id`);
  const actorId = requireUuid(receipt.actor_id, `${path}.receipt.actor_id`);
  if (assessment && actorId !== assessment.actor_id) {
    throw new Error(`${path} access receipt actor must match the assessment.`);
  }
  if (receipt.mechanism !== "DRAFT_LOCAL_CAPABILITY_V1") {
    throw new Error(
      `${path}.receipt.mechanism must be DRAFT_LOCAL_CAPABILITY_V1.`,
    );
  }
  requireExactText(receipt.purpose, `${path}.receipt.purpose`);
  if (receipt.operation !== "APPEND") {
    throw new Error(`${path}.receipt.operation must be APPEND.`);
  }
  const executionId = requireUuid(
    receipt.execution_id,
    `${path}.receipt.execution_id`,
  );
  if (assessment && executionId !== assessment.execution_id) {
    throw new Error(`${path} access receipt execution_id must match.`);
  }
  requireExactText(receipt.policy_version, `${path}.receipt.policy_version`);
  if (!HASH.test(receipt.configuration_hash)) {
    throw new Error(
      `${path}.receipt.configuration_hash must be a lowercase 64-character hex string.`,
    );
  }
  const evaluatedAt = requireTimestamp(
    receipt.evaluated_at,
    `${path}.receipt.evaluated_at`,
  );
  const expiresAt = requireTimestamp(
    receipt.expires_at,
    `${path}.receipt.expires_at`,
  );
  if (
    !Number.isFinite(Date.parse(evaluatedAt)) ||
    !Number.isFinite(Date.parse(expiresAt)) ||
    Date.parse(evaluatedAt) >= Date.parse(expiresAt)
  ) {
    throw new Error(`${path} access receipt must expire after evaluation.`);
  }
  if (receipt.authority_evaluated !== false) {
    throw new Error(`${path}.receipt.authority_evaluated must be false.`);
  }
  if (!HASH.test(receipt.assessment_gate_hash)) {
    throw new Error(`${path}.receipt.assessment_gate_hash must be hash-bound.`);
  }
  return accessReceipt;
}

function validateAssessmentEvidenceCatalog(catalog, immutableRun, revision) {
  requireArray(catalog, "assessment workspace evidence_references");
  const expected = revisionZeroEvidenceReferences(
    immutableRun.operator_projection,
  );
  if (
    catalog.length !== expected.length ||
    catalog.some((item, index) => item?.reference !== expected[index])
  ) {
    throw new Error(
      "Assessment workspace evidence_references must exactly catalog revision-0 receipt lineage in canonical order.",
    );
  }
  for (const [index, item] of catalog.entries()) {
    const path = `assessment workspace evidence_references[${index}]`;
    requireExactText(item.reference, `${path}.reference`);
    requireArray(item.origins, `${path}.origins`);
    if (!item.origins.length) {
      throw new Error(`${path}.origins must not be empty.`);
    }
    const expectedOrigins = immutableRun.operator_projection.effects
      .filter((effect) => effect.evidence_refs.includes(item.reference))
      .map((effect) => `EFFECT:${effect.sequence}`);
    if (
      immutableRun.operator_projection.termination.kind === "SAFE_STOPPED" &&
      immutableRun.operator_projection.termination.evidence_ref ===
        item.reference
    ) {
      expectedOrigins.push("SAFE_STOP");
    }
    const actualOrigins = [];
    for (const [originIndex, origin] of item.origins.entries()) {
      const originPath = `${path}.origins[${originIndex}]`;
      if (!origin || typeof origin !== "object") {
        throw new Error(`${originPath} must be an object.`);
      }
      if (origin.kind === "EFFECT") {
        const effect = immutableRun.operator_projection.effects.find(
          (candidate) => candidate.sequence === origin.effect_sequence,
        );
        if (!effect || !effect.evidence_refs.includes(item.reference)) {
          throw new Error(
            `${originPath} EFFECT origin must name an effect that owns this receipt reference.`,
          );
        }
        actualOrigins.push(`EFFECT:${origin.effect_sequence}`);
      } else if (origin.kind === "SAFE_STOP") {
        if (
          Object.hasOwn(origin, "effect_sequence") ||
          immutableRun.operator_projection.termination.kind !==
            "SAFE_STOPPED" ||
          immutableRun.operator_projection.termination.evidence_ref !==
            item.reference
        ) {
          throw new Error(
            `${originPath} SAFE_STOP origin must own the terminal receipt reference.`,
          );
        }
        actualOrigins.push("SAFE_STOP");
      } else {
        throw new Error(
          `${originPath}.kind must be EFFECT or SAFE_STOP receipt lineage.`,
        );
      }
    }
    if (
      actualOrigins.length !== expectedOrigins.length ||
      new Set(actualOrigins).size !== actualOrigins.length ||
      expectedOrigins.some((origin) => !actualOrigins.includes(origin))
    ) {
      throw new Error(`${path}.origins must exactly match receipt lineage.`);
    }
    if (!Number.isSafeInteger(item.reuse_count) || item.reuse_count < 0) {
      throw new Error(`${path}.reuse_count must be a non-negative integer.`);
    }
    if (
      (item.reuse_count === 0 && item.latest_reuse_revision !== null) ||
      (item.reuse_count > 0 &&
        (!Number.isSafeInteger(item.latest_reuse_revision) ||
          item.latest_reuse_revision < 1 ||
          item.latest_reuse_revision > revision))
    ) {
      throw new Error(
        `${path}.latest_reuse_revision must match the bounded reuse count.`,
      );
    }
    if (item.catalog_status !== "RECEIPT_ONLY") {
      throw new Error(`${path}.catalog_status must be RECEIPT_ONLY.`);
    }
  }
  return catalog;
}

function validateProcedureAssessmentWorkspace(
  response,
  { requireCurrentHistory = true, expectedExecutionId = null } = {},
) {
  if (!response || typeof response !== "object") {
    throw new Error("Procedure assessment workspace must be an object.");
  }
  const executionId = requireUuid(
    response.execution_id,
    "assessment workspace execution_id",
  );
  if (expectedExecutionId !== null && executionId !== expectedExecutionId) {
    throw new Error(
      "Assessment workspace execution_id must match the requested Execution.",
    );
  }
  const receiptExecutionId = requireUuid(
    response.terminal_receipt?.execution_id,
    "assessment workspace terminal_receipt execution_id",
  );
  if (
    receiptExecutionId !== executionId ||
    (expectedExecutionId !== null && receiptExecutionId !== expectedExecutionId)
  ) {
    throw new Error(
      "Assessment workspace terminal_receipt execution_id must match the requested Execution.",
    );
  }
  const immutableRun = validateProcedureRun(response.terminal_receipt);
  if (immutableRun.operator_projection?.revision !== 0) {
    throw new Error(
      "Procedure assessment workspace terminal_receipt must retain immutable projection revision 0.",
    );
  }
  const run = validateWorkspaceProjection(response.snapshot, immutableRun);
  validateAssessmentGate(response.append_gate);
  const history = response.history;
  if (!history || typeof history !== "object") {
    throw new Error("Assessment workspace history must be an object.");
  }
  if (!sameJsonValue(history.snapshot_cursor, response.snapshot.cursor)) {
    throw new Error(
      "Assessment workspace history.snapshot_cursor must match the frozen snapshot cursor.",
    );
  }
  requireArray(history.items, "assessment workspace history.items");
  let previousAssessment = null;
  for (const [index, item] of history.items.entries()) {
    const path = `assessment workspace history.items[${index}]`;
    if (!item || typeof item !== "object" || !item.assessment) {
      throw new Error(`${path} must carry an assessment.`);
    }
    const assessment = item.assessment;
    if (
      !Number.isSafeInteger(assessment.revision) ||
      assessment.revision < 1 ||
      (previousAssessment &&
        (assessment.revision !== previousAssessment.revision - 1 ||
          previousAssessment.based_on?.projection_hash !==
            assessment.projection_hash)) ||
      assessment.revision > response.snapshot.cursor.revision
    ) {
      throw new Error(
        "Assessment workspace history must be a contiguous newest-first projection-hash chain within the frozen snapshot.",
      );
    }
    previousAssessment = assessment;
    validateProcedureProjectionResponse(
      {
        execution_id: immutableRun.execution_id,
        cursor: {
          revision: assessment.revision,
          projection_hash: assessment.projection_hash,
        },
        latest_assessment: assessment,
        current_projection: assessment.resulting_projection,
      },
      immutableRun,
    );
    validateAssessmentAccessReceipt(item.access_receipt, assessment, path);
  }
  if (
    requireCurrentHistory &&
    response.snapshot.cursor.revision > 0 &&
    (history.items[0]?.assessment?.revision !==
      response.snapshot.cursor.revision ||
      history.items[0]?.assessment?.projection_hash !==
        response.snapshot.cursor.projection_hash ||
      !sameJsonValue(
        history.items[0]?.assessment?.resulting_projection,
        response.snapshot.current_projection,
      ))
  ) {
    throw new Error(
      "Assessment workspace first history page must exactly bind the current snapshot revision.",
    );
  }
  if (
    history.next_page_cursor !== null &&
    history.next_page_cursor !== undefined
  ) {
    requirePageCursor(
      history.next_page_cursor,
      "assessment workspace history.next_page_cursor",
    );
  } else if (history.next_page_cursor !== null) {
    throw new Error(
      "Assessment workspace history.next_page_cursor must be opaque text or null.",
    );
  }
  validateAssessmentEvidenceCatalog(
    response.evidence_references,
    immutableRun,
    response.snapshot.cursor.revision,
  );
  return { ...response, run };
}

function validateProcedureRun(run, cancelRequestId = null) {
  if (!run || typeof run !== "object") {
    throw new Error("Procedure run response must be an object.");
  }
  if (!PILOT_CAPABILITIES.has(run.capability)) {
    throw new Error("capability is not a supported procedure pilot.");
  }
  if (typeof run.replayed !== "boolean") {
    throw new Error("replayed must be true or false.");
  }
  if (typeof run.runtime_replayed !== "boolean") {
    throw new Error("runtime_replayed must be true or false.");
  }
  for (const field of ["proposal_id", "decision_id", "execution_id"]) {
    requireUuid(run[field], field);
  }
  for (const field of [
    "idempotency_key",
    "procedure_id",
    "procedure_version",
    "robot_manifest_version",
    "adapter_id",
    "adapter_version",
  ]) {
    requireExactText(run[field], field);
  }
  requireStatus(run.status, "status", PROCEDURE_RUN_STATUSES, "procedure run");
  if (
    run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT" &&
    (run.adapter_id !== PROCESS_FIXTURE_ADAPTER_ID ||
      run.adapter_version !== PROCESS_FIXTURE_ADAPTER_VERSION)
  ) {
    throw new Error(
      "out-of-process pilot must use the bundled software fixture engram-sim/process-fixture@v4.",
    );
  }
  if (!PILOT_ROBOTS.has(run.robot_id)) {
    throw new Error("robot_id must be robot_a or robot_b.");
  }
  for (const field of ["source_procedure_hash", "binding_hash"]) {
    if (!HASH.test(run[field])) {
      throw new Error(`${field} must be a lowercase 64-character hex string.`);
    }
  }
  requireArray(run.steps, "steps");
  if (!run.steps.length) {
    throw new Error("steps must contain at least one ordered step.");
  }
  for (const [index, step] of run.steps.entries()) {
    if (step?.sequence !== index + 1) {
      throw new Error("steps must use contiguous one-based sequence values.");
    }
    for (const field of [
      "slot",
      "skill_id",
      "skill_version",
      "expected_effect",
    ]) {
      requireExactText(step?.[field], `steps[${index}].${field}`);
    }
    requireStatus(
      step?.status,
      `steps[${index}].status`,
      PROCEDURE_STEP_STATUSES,
      "procedure step",
    );
    requireArray(step.observed_effects, `steps[${index}].observed_effects`);
    step.observed_effects.forEach((effect, effectIndex) =>
      requireExactText(
        effect,
        `steps[${index}].observed_effects[${effectIndex}]`,
      ),
    );
    if (step.checkpoint !== null) {
      requireExactText(step.checkpoint, `steps[${index}].checkpoint`);
    }
    if (step.recovery !== null) {
      for (const field of ["failure_code", "action"]) {
        requireExactText(
          step.recovery?.[field],
          `steps[${index}].recovery.${field}`,
        );
      }
      if (
        !Number.isSafeInteger(step.recovery.attempt) ||
        step.recovery.attempt < 1
      ) {
        throw new Error(
          `steps[${index}].recovery.attempt must be a positive safe integer.`,
        );
      }
      if (step.recovery.bounded !== true) {
        throw new Error(`steps[${index}].recovery must be bounded.`);
      }
    }
  }
  if (!run.outcome || typeof run.outcome !== "object") {
    throw new Error("outcome must be an object.");
  }
  requireUuid(run.outcome.outcome_id, "outcome.outcome_id");
  requireStatus(
    run.outcome.status,
    "outcome.status",
    PROCEDURE_RUN_STATUSES,
    "procedure run",
  );
  if (run.outcome.status !== run.status) {
    throw new Error("outcome.status must match the procedure run status.");
  }
  requireTimestamp(run.outcome.started_at, "outcome.started_at");
  requireTimestamp(run.outcome.ended_at, "outcome.ended_at");
  requireArray(run.outcome.observed_effects, "outcome.observed_effects");
  run.outcome.observed_effects.forEach((effect, index) =>
    requireExactText(effect, `outcome.observed_effects[${index}]`),
  );
  requireArray(run.outcome.evidence_refs, "outcome.evidence_refs");
  run.outcome.evidence_refs.forEach((reference, index) =>
    requireExactText(reference, `outcome.evidence_refs[${index}]`),
  );
  if (run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT") {
    let evidencedSteps = run.steps;
    let evidenceCancelRequestId =
      cancelRequestId == null
        ? null
        : requireUuid(cancelRequestId, "cancel_request_id");
    if (run.status === "CANCELLED") {
      const firstCancelled = run.steps.findIndex(
        (step) => step.status === "CANCELLED",
      );
      const cancellationBoundary =
        firstCancelled < 0 ? run.steps.length : firstCancelled;
      evidencedSteps = run.steps.slice(0, cancellationBoundary);
      const cancelledSuffix = run.steps.slice(cancellationBoundary);
      if (
        evidencedSteps.some(
          (step) => !CANCELLED_PREFIX_STATUSES.has(step.status),
        ) ||
        cancelledSuffix.some(
          (step) =>
            step.status !== "CANCELLED" ||
            step.observed_effects.length !== 0 ||
            step.checkpoint !== null ||
            step.recovery !== null,
        )
      ) {
        throw new Error(
          "CANCELLED steps must form one contiguous effect-free suffix after the attempted prefix.",
        );
      }

      const expectedEffects = [];
      const seenEffects = new Set();
      for (const step of evidencedSteps) {
        for (const effect of step.observed_effects) {
          if (!seenEffects.has(effect)) {
            seenEffects.add(effect);
            expectedEffects.push(effect);
          }
        }
      }
      if (
        run.outcome.observed_effects.length !== expectedEffects.length ||
        run.outcome.observed_effects.some(
          (effect, index) => effect !== expectedEffects[index],
        )
      ) {
        throw new Error(
          "outcome.observed_effects must exactly deduplicate and flatten achieved prefix effects.",
        );
      }

      const safeStopPrefix = `fixture://${run.execution_id}/${run.robot_id}/safe-stop/`;
      const lastEvidence = run.outcome.evidence_refs.at(-1);
      if (
        typeof lastEvidence !== "string" ||
        !lastEvidence.startsWith(safeStopPrefix)
      ) {
        throw new Error(
          "The exact safe-stop evidence reference must be last in outcome.evidence_refs.",
        );
      }
      if (evidenceCancelRequestId == null) {
        evidenceCancelRequestId = requireUuid(
          lastEvidence.slice(safeStopPrefix.length),
          "final safe-stop evidence cancellation ID",
        );
      }
      if (lastEvidence !== `${safeStopPrefix}${evidenceCancelRequestId}`) {
        throw new Error(
          "The exact safe-stop evidence reference must be last in outcome.evidence_refs.",
        );
      }
    }
    const evidenceBearingSteps =
      run.status === "CANCELLED"
        ? evidencedSteps.filter((step) => step.observed_effects.length > 0)
        : evidencedSteps;
    const expectedEvidenceRefs = evidenceBearingSteps.map((step) => {
      const attempt =
        step.status === "RECOVERED" ? step.recovery.attempt + 1 : 1;
      return `fixture://${run.execution_id}/${run.robot_id}/${step.slot}/${attempt}`;
    });
    if (run.status === "CANCELLED") {
      expectedEvidenceRefs.push(
        `fixture://${run.execution_id}/${run.robot_id}/safe-stop/${evidenceCancelRequestId}`,
      );
    }
    if (
      run.outcome.evidence_refs.length !== expectedEvidenceRefs.length ||
      run.outcome.evidence_refs.some(
        (reference, index) => reference !== expectedEvidenceRefs[index],
      )
    ) {
      throw new Error(
        "outcome.evidence_refs must exactly match this Execution, robot, and ordered emitted fixture observations.",
      );
    }
  }
  if (Object.hasOwn(run, "operator_projection")) {
    validateOperatorProjection(run, cancelRequestId);
  }
  return run;
}

function requireCursor(value, path = "state.cursor") {
  if (
    typeof value !== "string" ||
    !DECIMAL_CURSOR.test(value) ||
    BigInt(value) > U64_MAX
  ) {
    throw new Error(
      `${path} must be a canonical unsigned 64-bit decimal string.`,
    );
  }
  return value;
}

function validateActiveProgress(progress) {
  if (!progress || typeof progress !== "object") {
    throw new Error("Confirmed active state must carry robot-local progress.");
  }
  if (progress.source !== "ROBOT_LOCAL" || progress.provisional !== true) {
    throw new Error("state.progress must be provisional ROBOT_LOCAL progress.");
  }
  requireCursor(progress.version, "state.progress.version");
  requireArray(progress.items, "state.progress.items");
  if (
    (progress.version === "0") !== (progress.items.length === 0) ||
    BigInt(progress.version) > BigInt(progress.items.length)
  ) {
    throw new Error(
      "state.progress.version must count the durable source prefix represented by items.",
    );
  }
  for (const [index, item] of progress.items.entries()) {
    if (item?.sequence !== index + 1) {
      throw new Error(
        "state.progress.items must use contiguous one-based sequence values.",
      );
    }
    if (item.kind === "STEP") {
      for (const field of ["slot", "skill_id", "skill_version"]) {
        requireExactText(
          item[field],
          `state.progress.items[${index}].${field}`,
        );
      }
      if (!Number.isSafeInteger(item.attempt) || item.attempt < 1) {
        throw new Error(
          `state.progress.items[${index}].attempt must be a positive safe integer.`,
        );
      }
      if (typeof item.succeeded !== "boolean") {
        throw new Error(
          `state.progress.items[${index}].succeeded must be true or false.`,
        );
      }
      requireArray(
        item.observed_effects,
        `state.progress.items[${index}].observed_effects`,
      );
      requireArray(
        item.evidence_refs,
        `state.progress.items[${index}].evidence_refs`,
      );
      item.observed_effects.forEach((effect, effectIndex) =>
        requireExactText(
          effect,
          `state.progress.items[${index}].observed_effects[${effectIndex}]`,
        ),
      );
      item.evidence_refs.forEach((reference, referenceIndex) =>
        requireExactText(
          reference,
          `state.progress.items[${index}].evidence_refs[${referenceIndex}]`,
        ),
      );
      if (
        item.succeeded ? item.failure_code !== null : item.failure_code == null
      ) {
        throw new Error(
          `state.progress.items[${index}].failure_code must match the step result.`,
        );
      }
      if (item.failure_code !== null) {
        requireExactText(
          item.failure_code,
          `state.progress.items[${index}].failure_code`,
        );
      }
    } else if (item.kind === "RECOVERY") {
      requireExactText(
        item.failure_code,
        `state.progress.items[${index}].failure_code`,
      );
      requireArray(item.actions, `state.progress.items[${index}].actions`);
      if (!item.actions.length) {
        throw new Error(
          `state.progress.items[${index}].actions must not be empty.`,
        );
      }
      item.actions.forEach((action, actionIndex) =>
        requireExactText(
          action,
          `state.progress.items[${index}].actions[${actionIndex}]`,
        ),
      );
    } else if (item.kind === "CHECKPOINT") {
      requireExactText(
        item.after_slot,
        `state.progress.items[${index}].after_slot`,
      );
      requireExactText(
        item.expected_effect,
        `state.progress.items[${index}].expected_effect`,
      );
      if (typeof item.passed !== "boolean") {
        throw new Error(
          `state.progress.items[${index}].passed must be true or false.`,
        );
      }
    } else {
      throw new Error(
        "Active progress supports only STEP, RECOVERY, and CHECKPOINT items.",
      );
    }
  }
  return progress;
}

function validateProcedureSession(session) {
  if (!session || typeof session !== "object") {
    throw new Error("Procedure session response must be an object.");
  }
  const executionId = requireUuid(session.execution_id, "execution_id");
  const state = session.state;
  if (!state || typeof state !== "object") {
    throw new Error("state must be a procedure session state object.");
  }
  if (
    new Set(["RUNNING", "CANCEL_REQUESTED", "RECONCILIATION_REQUIRED"]).has(
      state.kind,
    )
  ) {
    for (const field of ["receipt", "outcome"]) {
      if (Object.hasOwn(state, field)) {
        throw new Error(`Nonterminal state must not carry ${field}.`);
      }
    }
    requireCursor(state.cursor);
    if (state.kind === "RECONCILIATION_REQUIRED") {
      if (Object.hasOwn(state, "progress")) {
        throw new Error(
          "RECONCILIATION_REQUIRED must not expose unconfirmed active progress.",
        );
      }
    } else {
      validateActiveProgress(state.progress);
    }
    if (state.kind === "CANCEL_REQUESTED" && state.cancel_request_id == null) {
      throw new Error(
        "CANCEL_REQUESTED state must carry its exact cancel_request_id.",
      );
    }
    if (state.cancel_request_id != null) {
      if (state.kind === "RUNNING") {
        throw new Error(
          "state.cancel_request_id is valid only for cancellation or reconciliation state.",
        );
      }
      requireUuid(state.cancel_request_id, "state.cancel_request_id");
    }
    return session;
  }
  if (state.kind !== "TERMINAL") {
    throw new Error("state.kind is not a supported procedure session state.");
  }
  if (Object.hasOwn(state, "progress")) {
    throw new Error("TERMINAL must use its receipt, not active progress.");
  }
  requireCursor(state.cursor);
  const cancelRequestId =
    state.cancel_request_id == null
      ? null
      : requireUuid(state.cancel_request_id, "state.cancel_request_id");
  const receipt = validateProcedureRun(state.receipt, cancelRequestId);
  if (receipt.execution_id !== executionId) {
    throw new Error("Terminal receipt execution_id must match the session.");
  }
  if (receipt.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT") {
    const expectedCursor = receipt.status === "CANCELLED" ? "3" : "2";
    if (state.cursor !== expectedCursor) {
      throw new Error(
        `Terminal ${receipt.status} process-fixture cursor must be ${expectedCursor}.`,
      );
    }
  }
  if (receipt.status === "CANCELLED" && !cancelRequestId) {
    throw new Error(
      "A cancelled terminal receipt must carry its exact cancel_request_id.",
    );
  }
  return session;
}

function requireCapabilityTransport(url, options) {
  if (
    !Object.hasOwn(options?.headers ?? {}, "X-Engram-Assessment-Capability")
  ) {
    return;
  }
  const requestUrl = new URL(url);
  if (
    requestUrl.protocol === "http:" &&
    !["localhost", "127.0.0.1", "[::1]"].includes(requestUrl.hostname)
  ) {
    throw new Error(
      "Draft assessment capability requires HTTPS or a literal loopback host.",
    );
  }
}

async function requestPilotJson(fetcher, url, options, validate) {
  requireCapabilityTransport(url, options);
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
    const apiError = body?.error;
    const requestError = new Error(
      `${apiError?.code || `HTTP_${response.status}`}: ${apiError?.message || "Procedure request failed."}`,
    );
    requestError.status = response.status;
    requestError.apiError = apiError;
    throw requestError;
  }
  return validate(body);
}

export function reconciliationSessionFromError(error) {
  const apiError = error?.apiError;
  const relatedObjectIds = apiError?.related_object_ids;
  if (
    error?.status !== 503 ||
    apiError?.code !== "ENGRAM_EXECUTION_RECONCILIATION_REQUIRED" ||
    apiError?.retryable !== true ||
    !Array.isArray(relatedObjectIds) ||
    relatedObjectIds.length !== 1 ||
    typeof relatedObjectIds[0] !== "string" ||
    !UUID_V7.test(relatedObjectIds[0])
  ) {
    return null;
  }
  return validateProcedureSession({
    execution_id: relatedObjectIds[0],
    state: { kind: "RECONCILIATION_REQUIRED", cursor: "0" },
  });
}

function postPilotJson(
  apiBase,
  action,
  body,
  fetcher,
  validate,
  extraHeaders = {},
) {
  return requestPilotJson(
    fetcher,
    pilotApiUrl(apiBase, action).href,
    {
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
        ...extraHeaders,
      },
      body: JSON.stringify(body),
    },
    validate,
  );
}

export async function loadProcedureAssessmentWorkspace(
  apiBase,
  { executionId, capability, pageCursor = null },
  fetcher = globalThis.fetch,
) {
  const capabilityToken = requireAssessmentCapability(capability);
  const requestedExecutionId = requireUuid(executionId, "Execution ID");
  return requestPilotJson(
    fetcher,
    procedureAssessmentWorkspaceUrl(apiBase, requestedExecutionId, pageCursor)
      .href,
    {
      method: "GET",
      cache: "no-store",
      headers: {
        Accept: "application/json",
        "X-Engram-Assessment-Capability": capabilityToken,
      },
    },
    (response) =>
      validateProcedureAssessmentWorkspace(response, {
        requireCurrentHistory: pageCursor == null,
        expectedExecutionId: requestedExecutionId,
      }),
  );
}

export function mergeProcedureAssessmentWorkspaceHistory(current, older) {
  const currentWorkspace = validateProcedureAssessmentWorkspace(current);
  const olderWorkspace = validateProcedureAssessmentWorkspace(older, {
    requireCurrentHistory: false,
  });
  for (const field of [
    "terminal_receipt",
    "snapshot",
    "append_gate",
    "evidence_references",
  ]) {
    if (!sameJsonValue(currentWorkspace[field], olderWorkspace[field])) {
      throw new Error(
        `Older assessment history page must preserve the workspace ${field}.`,
      );
    }
  }
  const currentItems = currentWorkspace.history.items;
  const olderItems = olderWorkspace.history.items;
  if (
    olderItems.length &&
    currentItems.length &&
    (olderItems[0].assessment.revision !==
      currentItems.at(-1).assessment.revision - 1 ||
      currentItems.at(-1).assessment.based_on.projection_hash !==
        olderItems[0].assessment.projection_hash)
  ) {
    throw new Error(
      "The next assessment history page must continue the exact older projection-hash chain.",
    );
  }
  if (!olderItems.length && olderWorkspace.history.next_page_cursor !== null) {
    throw new Error(
      "An empty assessment history page cannot advertise another older page.",
    );
  }
  const items = [...currentItems, ...olderItems];
  if (
    new Set(items.map((item) => item.assessment.revision)).size !== items.length
  ) {
    throw new Error("Assessment history pages must not contain duplicates.");
  }
  return {
    ...currentWorkspace,
    append_gate: olderWorkspace.append_gate,
    history: {
      ...currentWorkspace.history,
      items,
      next_page_cursor: olderWorkspace.history.next_page_cursor,
    },
  };
}

export async function executeProcedureRun(
  apiBase,
  { proposalId, decisionId, robotId, idempotencyKey },
  fetcher = globalThis.fetch,
) {
  const robot = requireExactText(robotId, "Robot ID");
  if (!PILOT_ROBOTS.has(robot)) {
    throw new Error("Robot ID must be robot_a or robot_b.");
  }
  const body = {
    proposal_id: requireUuid(proposalId, "Proposal ID"),
    decision_id: requireUuid(decisionId, "Decision ID"),
    robot_id: robot,
    idempotency_key: requireExactText(idempotencyKey, "Idempotency key"),
  };
  return postPilotJson(apiBase, "execute", body, fetcher, validateProcedureRun);
}

export async function reconnectProcedureRun(
  apiBase,
  { executionId, afterCursor },
  fetcher = globalThis.fetch,
) {
  return postPilotJson(
    apiBase,
    "reconnect",
    {
      execution_id: requireUuid(executionId, "Execution ID"),
      after_cursor: requireCursor(afterCursor, "after_cursor"),
    },
    fetcher,
    validateProcedureSession,
  );
}

export async function cancelProcedureRun(
  apiBase,
  { executionId, cancelRequestId, reason },
  fetcher = globalThis.fetch,
) {
  const exactReason = requireExactText(reason, "Cancellation reason");
  if (
    new TextEncoder().encode(exactReason).byteLength > 256 ||
    exactReason.includes("\0")
  ) {
    throw new Error(
      "Cancellation reason must be at most 256 UTF-8 bytes without NUL bytes.",
    );
  }
  return postPilotJson(
    apiBase,
    "cancel",
    {
      execution_id: requireUuid(executionId, "Execution ID"),
      cancel_request_id: requireUuid(
        cancelRequestId,
        "Cancellation request ID",
      ),
      reason: exactReason,
    },
    fetcher,
    validateProcedureSession,
  );
}

export async function latestProcedureProjection(
  apiBase,
  { executionId, immutableRun, capability },
  fetcher = globalThis.fetch,
) {
  const capabilityToken = requireAssessmentCapability(capability);
  if (!immutableRun || immutableRun.execution_id !== executionId) {
    throw new Error(
      "Reconnect the immutable terminal receipt before loading its latest projection.",
    );
  }
  return requestPilotJson(
    fetcher,
    procedureProjectionUrl(apiBase, executionId).href,
    {
      method: "GET",
      cache: "no-store",
      headers: {
        Accept: "application/json",
        "X-Engram-Assessment-Capability": capabilityToken,
      },
    },
    (response) => validateProcedureProjectionResponse(response, immutableRun),
  );
}

export async function appendProcedureAssessment(
  apiBase,
  {
    assessmentId,
    immutableRun,
    basedOn,
    assessmentGateHash,
    capability,
    refinement,
  },
  fetcher = globalThis.fetch,
) {
  const capabilityToken = requireAssessmentCapability(capability);
  if (!HASH.test(assessmentGateHash)) {
    throw new Error(
      "Assessment gate hash must be a lowercase 64-character hex string.",
    );
  }
  const snapshot = validateProcedureProjectionResponse(basedOn, immutableRun);
  const assessmentIdValue = requireUuid(
    assessmentId,
    "Procedure assessment ID",
  );
  const sequence = refinement?.sequence;
  if (!Number.isSafeInteger(sequence) || sequence < 1) {
    throw new Error(
      "Assessment effect sequence must be a positive safe integer.",
    );
  }
  if (
    !snapshot.current_projection.effects.some(
      (effect) => effect.sequence === sequence,
    )
  ) {
    throw new Error("Assessment effect sequence must name an existing effect.");
  }
  const verdict = requireStatus(
    refinement?.verdict,
    "Assessment verdict",
    OPERATOR_EFFECT_VERDICTS,
    "effect verdict",
  );
  const evidenceRefs = canonicalRevisionZeroEvidence(
    immutableRun.operator_projection,
    refinement?.evidenceRefs,
    "Assessment evidence references",
  );
  const effectRefinement = {
    sequence,
    verdict,
    reason_code: LATE_OPERATOR_EFFECT_REASONS[verdict],
    evidence_refs: evidenceRefs,
  };
  const command = {
    assessment_id: assessmentIdValue,
    execution_id: immutableRun.execution_id,
    based_on: snapshot.cursor,
    assessment_gate_hash: assessmentGateHash,
    effect_refinements: [effectRefinement],
  };
  return postPilotJson(
    apiBase,
    "assess",
    command,
    fetcher,
    (response) => {
      if (
        !response ||
        typeof response !== "object" ||
        typeof response.replayed !== "boolean" ||
        response.assessment?.assessment_id !== command.assessment_id ||
        response.assessment?.execution_id !== command.execution_id ||
        !sameJsonValue(response.assessment?.based_on, command.based_on) ||
        !sameJsonValue(
          response.assessment?.effect_refinements,
          command.effect_refinements,
        )
      ) {
        throw new Error(
          "Procedure assessment response must exactly match the submitted command.",
        );
      }
      const submittedAssessment = validateProcedureProjectionResponse(
        {
          execution_id: response.assessment.execution_id,
          cursor: {
            revision: response.assessment.revision,
            projection_hash: response.assessment.projection_hash,
          },
          latest_assessment: response.assessment,
          current_projection: response.assessment.resulting_projection,
        },
        immutableRun,
      );
      const accessReceipt = validateAssessmentAccessReceipt(
        response.access_receipt,
        response.assessment,
        "procedure assessment response.access_receipt",
      );
      if (!accessReceipt && !response.replayed) {
        throw new Error(
          "New procedure assessment response must carry its access receipt.",
        );
      }
      if (
        !response.replayed &&
        accessReceipt.receipt.assessment_gate_hash !== assessmentGateHash
      ) {
        throw new Error(
          "Procedure assessment access receipt must match the submitted gate hash.",
        );
      }
      const validatedSnapshot = validateProcedureProjectionResponse(
        response.latest,
        immutableRun,
      );
      if (
        validatedSnapshot.cursor.revision <
          submittedAssessment.cursor.revision ||
        (!response.replayed &&
          validatedSnapshot.latest_assessment?.assessment_id !==
            response.assessment.assessment_id)
      ) {
        throw new Error(
          "Procedure assessment latest envelope must be the actual current head.",
        );
      }
      return { ...response, snapshot: validatedSnapshot };
    },
    { "X-Engram-Assessment-Capability": capabilityToken },
  );
}

function validateBoundProcedure(bound, path) {
  if (!bound || typeof bound !== "object") {
    throw new Error(`${path} must be a BoundProcedure object.`);
  }
  for (const field of [
    "procedure_id",
    "procedure_version",
    "source_procedure_hash",
    "robot_id",
    "robot_manifest_version",
    "execution_target",
    "binding_hash",
    "target_document",
  ]) {
    requireText(bound[field], `${path}.${field}`);
  }
  if (
    !HASH.test(bound.source_procedure_hash) ||
    !HASH.test(bound.binding_hash)
  ) {
    throw new Error(
      `${path} hashes must be lowercase 64-character hex strings.`,
    );
  }
  for (const field of [
    "bindings",
    "omitted_optional_slots",
    "checkpoints",
    "preconditions",
    "constraints",
    "validity_conditions",
  ]) {
    requireArray(bound[field], `${path}.${field}`);
  }
  if (!bound.goal || !bound.failure_recovery) {
    throw new Error(`${path} must include goal and failure_recovery.`);
  }
  for (const [index, binding] of bound.bindings.entries()) {
    for (const field of [
      "slot",
      "required_effect",
      "skill_id",
      "skill_version",
      "safety_class",
    ]) {
      requireText(binding?.[field], `${path}.bindings[${index}].${field}`);
    }
  }
}

function validateReceipt(receipt, incompatibility) {
  if (!receipt || typeof receipt !== "object") {
    throw new Error("Skill IR demo receipt must be an object.");
  }
  if (receipt.capability !== "SKILL_IR_TWO_ROBOT_REUSE") {
    throw new Error("Unexpected Skill IR demo capability.");
  }
  requireText(receipt.procedure_id, "procedure_id");
  requireText(receipt.procedure_version, "procedure_version");
  validateBoundProcedure(receipt.robot_a, "robot_a");
  validateBoundProcedure(receipt.robot_b, "robot_b");

  for (const bound of [receipt.robot_a, receipt.robot_b]) {
    if (
      bound.procedure_id !== receipt.procedure_id ||
      bound.procedure_version !== receipt.procedure_version
    ) {
      throw new Error("BoundProcedure identity must match the demo procedure.");
    }
  }
  if (
    receipt.same_semantic_procedure !== true ||
    receipt.robot_a.source_procedure_hash !==
      receipt.robot_b.source_procedure_hash
  ) {
    throw new Error("Two-robot reuse requires the same source procedure hash.");
  }
  for (const field of SHARED_FIELDS) {
    if (
      JSON.stringify(receipt.robot_a[field]) !==
      JSON.stringify(receipt.robot_b[field])
    ) {
      throw new Error(`Two-robot reuse requires matching ${field}.`);
    }
  }
  if (receipt.robot_a.binding_hash === receipt.robot_b.binding_hash) {
    throw new Error("Robot-local binding hashes must remain distinct.");
  }
  if (receipt.robot_local_payload_transferred !== false) {
    throw new Error(
      "Portable receipt must declare robot-local payload absent.",
    );
  }
  const serializedBindings = JSON.stringify([receipt.robot_a, receipt.robot_b]);
  const leaked = ROBOT_LOCAL_MARKERS.filter((marker) =>
    serializedBindings.includes(marker),
  );
  if (leaked.length) {
    throw new Error(`Robot-local payload marker leaked: ${leaked.join(", ")}.`);
  }

  if (
    !incompatibility ||
    incompatibility.compatible !== false ||
    !Array.isArray(incompatibility.reasons) ||
    incompatibility.reasons.length === 0
  ) {
    throw new Error(
      "Incompatible robot example must include explicit reasons.",
    );
  }
  requireText(incompatibility.robot_id, "incompatibility.robot_id");
  requireText(incompatibility.case_label, "incompatibility.case_label");
  requireText(incompatibility.source, "incompatibility.source");
}

function predicate(value) {
  const args = Array.isArray(value?.args) ? value.args.join(",") : "";
  return `${value?.predicate || "unknown"}(${args})`;
}

function renderCodeList(values, empty = "None returned") {
  if (!Array.isArray(values) || values.length === 0) {
    return `<span class="quiet">${escapeHtml(empty)}</span>`;
  }
  return `<ul class="code-list">${values
    .map((value) => `<li>${exact(value)}</li>`)
    .join("")}</ul>`;
}

function renderBindings(bound, robotLabel) {
  const bindings = bound.bindings
    .map(
      (binding, index) => `<li class="binding-row">
        <span class="binding-index">${String(index + 1).padStart(2, "0")}</span>
        <div class="slot-effect">
          <span>SEMANTIC SLOT</span>
          <strong>${escapeHtml(binding.slot)}</strong>
          ${exact(binding.required_effect)}
        </div>
        <span class="binding-arrow" aria-hidden="true">→</span>
        <div class="local-skill">
          <span>ROBOT-LOCAL SKILL</span>
          <strong>${escapeHtml(binding.skill_id)}</strong>
          <small>v${escapeHtml(binding.skill_version)} · ${escapeHtml(binding.safety_class)}</small>
        </div>
      </li>`,
    )
    .join("");
  const omitted = bound.omitted_optional_slots.length
    ? renderCodeList(bound.omitted_optional_slots)
    : '<strong class="none-omitted">None omitted</strong> <code>[]</code>';

  return `<article class="robot-card">
    <header>
      <div>
        <p class="eyebrow">${escapeHtml(robotLabel)} / COMPATIBLE</p>
        <h3>${escapeHtml(bound.robot_id)}</h3>
        <p>Manifest ${exact(bound.robot_manifest_version)} → ${exact(bound.execution_target)}</p>
      </div>
      <span class="compatibility-badge">BOUND</span>
    </header>
    <dl class="hash-receipts">
      <div><dt>Source procedure hash</dt><dd>${exact(bound.source_procedure_hash)}</dd></div>
      <div><dt>Robot-local binding hash</dt><dd>${exact(bound.binding_hash)}</dd></div>
    </dl>
    <ol class="binding-list">${bindings}</ol>
    <div class="omitted-slots">
      <span>OMITTED OPTIONAL SLOTS</span>
      <div>${omitted}</div>
    </div>
  </article>`;
}

function renderSemanticReceipt(bound) {
  const constraints = bound.constraints
    .map(
      (constraint) =>
        `<li><strong>${escapeHtml(constraint.id)}</strong>${exact(constraint.expression)}</li>`,
    )
    .join("");
  return `<section class="semantic-section" aria-labelledby="semantic-title">
    <div class="section-heading">
      <div><p class="kicker">02 / PORTABLE SEMANTICS</p><h2 id="semantic-title">What transfers between bodies</h2></div>
      <p>The semantic receipt is shared. Each robot selects its own local skills.</p>
    </div>
    <div class="semantic-grid">
      <article class="semantic-goal">
        <span>GOAL</span>
        <strong>${escapeHtml(predicate(bound.goal))}</strong>
        <small>Portable intent, not a controller command.</small>
      </article>
      <article>
        <span>PRECONDITIONS</span>
        ${renderCodeList(bound.preconditions.map(predicate))}
      </article>
      <article>
        <span>CONSTRAINTS</span>
        <ul class="constraint-list">${constraints}</ul>
      </article>
      <article>
        <span>VALIDITY CONDITIONS</span>
        ${renderCodeList(bound.validity_conditions)}
      </article>
      <aside class="source-gap">
        <strong>Source episode boundary</strong>
        <span>demonstration_refs is not serialized in BoundProcedure.</span>
        <small>The browser does not invent episode lineage missing from this receipt.</small>
      </aside>
    </div>
  </section>`;
}

function renderExecutionGuards(robotA, robotB) {
  const gates = ["MemorySnapshotCurrent", "AuthorizationCurrent"];
  const gateCards = gates
    .map((gate) => {
      const present = [robotA, robotB].every((bound) =>
        bound.target_document.includes(gate),
      );
      return `<article class="guard-card" data-present="${present}">
        <span>COMPILED CONDITION</span>
        <strong>${escapeHtml(gate)}</strong>
        <small>${present ? "Present in both robot targets" : "Missing from at least one target"}</small>
      </article>`;
    })
    .join("");
  const checkpoints = robotA.checkpoints
    .map(
      (checkpoint) => `<li>
        <span>AFTER ${escapeHtml(checkpoint.after_slot)}</span>
        ${exact(checkpoint.verify)}
      </li>`,
    )
    .join("");
  const recovery = Object.entries(robotA.failure_recovery)
    .map(
      ([failure, actions]) => `<li>
        <strong>${escapeHtml(label(failure))}</strong>
        <span>${actions.map(exact).join('<span class="recovery-arrow">→</span>')}</span>
      </li>`,
    )
    .join("");

  return `<section class="guard-section" aria-labelledby="guard-title">
    <div class="section-heading">
      <div><p class="kicker">04 / CHECKPOINTS + RECOVERY</p><h2 id="guard-title">Memory and Authority stay live</h2></div>
      <p>Compiled conditions and semantic checkpoints survive binding; execution is not shown or implied.</p>
    </div>
    <div class="guard-grid">${gateCards}</div>
    <div class="checkpoint-recovery">
      <article><span>VERIFICATION CHECKPOINTS</span><ol>${checkpoints}</ol></article>
      <article><span>FAILURE RECOVERY</span><ul>${recovery}</ul></article>
    </div>
    <div class="target-documents">
      ${[robotA, robotB]
        .map(
          (bound) => `<details>
            <summary>${escapeHtml(bound.robot_id)} exact BehaviorTree.CPP target</summary>
            <pre><code>${escapeHtml(bound.target_document)}</code></pre>
          </details>`,
        )
        .join("")}
    </div>
  </section>`;
}

function renderFailureExample(example) {
  return `<section class="failure-section" aria-labelledby="failure-title">
    <div class="section-heading">
      <div><p class="kicker">05 / FAIL CLOSED</p><h2 id="failure-title">Why a target robot can be incompatible</h2></div>
      <p>Current Robot B is compatible. This separate reduced-manifest contract case is rejected.</p>
    </div>
    <article class="failure-card">
      <header>
        <div><span>${escapeHtml(example.case_label)}</span><strong>${escapeHtml(example.robot_id)}</strong></div>
        <code>${escapeHtml(example.source)}</code>
      </header>
      <ol>${example.reasons
        .map(
          (reason, index) =>
            `<li><span>${String(index + 1).padStart(2, "0")}</span><code>${escapeHtml(reason)}</code></li>`,
        )
        .join("")}</ol>
      <p>No BoundProcedure is emitted; unsupported body or skill assumptions are never silently bound.</p>
    </article>
  </section>`;
}

export function renderProcedureReceipt(
  receipt,
  incompatibility = INCOMPATIBLE_ROBOT_EXAMPLE,
) {
  validateReceipt(receipt, incompatibility);
  const { robot_a: robotA, robot_b: robotB } = receipt;

  return `<div class="procedure-receipt">
    <section class="transfer-summary" aria-labelledby="transfer-title">
      <div class="transfer-copy">
        <p class="eyebrow">${escapeHtml(label(receipt.capability))}</p>
        <h2 id="transfer-title">One procedure. Two robot bodies.</h2>
        <p>${exact(receipt.procedure_id)} · <strong>Procedure version ${escapeHtml(receipt.procedure_version)}</strong></p>
      </div>
      <dl class="transfer-facts">
        <div><dt>Same semantic procedure?</dt><dd>YES</dd></div>
        <div><dt>Source procedure hash</dt><dd>${exact(robotA.source_procedure_hash)}</dd></div>
        <div><dt>Binding hashes</dt><dd>DIFFERENT BY ROBOT</dd></div>
      </dl>
    </section>

    <section class="payload-boundary" aria-labelledby="payload-title">
      <div>
        <p class="payload-verdict">ROBOT-LOCAL PAYLOAD TRANSFERRED? NO</p>
        <h2 id="payload-title">The procedure moved. The controller did not.</h2>
        <p>Only semantic intent, constraints, bindings, checkpoints, recovery, and validity appear in the portable receipts.</p>
      </div>
      <ul aria-label="Robot-local payload excluded">
        <li><span>Controller gains</span><strong>STAY LOCAL</strong></li>
        <li><span>Joint trajectories</span><strong>STAY LOCAL</strong></li>
        <li><span>Actuator commands</span><strong>STAY LOCAL</strong></li>
        <li><span>Calibration</span><strong>STAY LOCAL</strong></li>
      </ul>
    </section>

    ${renderSemanticReceipt(robotA)}

    <section class="binding-section" aria-labelledby="binding-title">
      <div class="section-heading">
        <div><p class="kicker">03 / ROBOT BINDINGS</p><h2 id="binding-title">Same slots, different local skills</h2></div>
        <p>Both bindings are compatible; their distinct hashes preserve robot-local selection.</p>
      </div>
      <div class="robot-grid">
        ${renderBindings(robotA, "ROBOT A")}
        ${renderBindings(robotB, "ROBOT B")}
      </div>
    </section>

    ${renderExecutionGuards(robotA, robotB)}
    ${renderFailureExample(incompatibility)}
  </div>`;
}

function renderRunEffects(effects, empty = "None returned") {
  if (!effects.length) {
    return `<span class="quiet">${escapeHtml(empty)}</span>`;
  }
  return `<ul class="run-effect-list">${effects
    .map((effect) => `<li>${exact(effect)}</li>`)
    .join("")}</ul>`;
}

function renderRunStep(step) {
  const checkpoint = step.checkpoint
    ? `<div class="step-checkpoint"><span>CHECKPOINT</span>${exact(step.checkpoint)}</div>`
    : '<div class="step-checkpoint quiet"><span>CHECKPOINT</span>None declared</div>';
  const recovery = step.recovery
    ? `<div class="step-recovery">
        <span>BOUNDED RECOVERY</span>
        <strong>${escapeHtml(label(step.recovery.failure_code))}</strong>
        ${exact(label(step.recovery.action))}
        <small>BOUNDED / ATTEMPT ${escapeHtml(step.recovery.attempt)}</small>
      </div>`
    : '<div class="step-recovery quiet"><span>RECOVERY</span>Not required</div>';

  return `<li class="run-step">
    <header>
      <span class="step-sequence">${String(step.sequence).padStart(2, "0")}</span>
      <div><small>SEMANTIC SLOT</small><strong>${escapeHtml(step.slot)}</strong></div>
      <div><small>ROBOT-LOCAL SKILL</small><strong>${escapeHtml(step.skill_id)}</strong><code>v${escapeHtml(step.skill_version)}</code></div>
      <span class="run-status">${escapeHtml(label(step.status))}</span>
    </header>
    <div class="step-effects">
      <div><span>EXPECTED EFFECT</span>${exact(step.expected_effect)}</div>
      <div><span>OBSERVED EFFECTS</span>${renderRunEffects(step.observed_effects)}</div>
    </div>
    <div class="step-controls">${checkpoint}${recovery}</div>
  </li>`;
}

function renderActiveProgressItem(item) {
  const sequence = String(item.sequence).padStart(2, "0");
  if (item.kind === "STEP") {
    const result = item.succeeded ? "SUCCEEDED" : "FAILED";
    const failure = item.failure_code
      ? `<div><span>FAILURE CODE</span>${exact(item.failure_code)}</div>`
      : '<div><span>FAILURE CODE</span><span class="quiet">None reported</span></div>';
    return `<li class="progress-item progress-step">
      <header><span class="step-sequence">${sequence}</span><div><small>STEP ATTEMPT</small><strong>${escapeHtml(item.slot)}</strong><code>${escapeHtml(item.skill_id)}@${escapeHtml(item.skill_version)}</code></div><strong>${result}</strong></header>
      <p>Attempt ${escapeHtml(item.attempt)}</p>
      <div class="progress-details">
        <div><span>OBSERVED EFFECTS</span>${renderRunEffects(item.observed_effects, "None reported")}</div>
        <div><span>EVIDENCE REFERENCES</span>${renderRunEffects(item.evidence_refs, "None reported")}</div>
        ${failure}
      </div>
    </li>`;
  }
  if (item.kind === "RECOVERY") {
    return `<li class="progress-item progress-recovery">
      <header><span class="step-sequence">${sequence}</span><div><small>RECOVERY REPORTED</small><strong>${escapeHtml(item.failure_code)}</strong></div></header>
      <div class="progress-details"><div><span>RECOVERY ACTIONS</span>${renderRunEffects(item.actions)}</div></div>
    </li>`;
  }
  return `<li class="progress-item progress-checkpoint">
    <header><span class="step-sequence">${sequence}</span><div><small>CHECKPOINT ${item.passed ? "PASSED" : "FAILED"}</small><strong>${escapeHtml(item.after_slot)}</strong></div></header>
    <div class="progress-details"><div><span>EXPECTED EFFECT</span>${exact(item.expected_effect)}</div></div>
  </li>`;
}

function renderActiveProgress(progress) {
  const items = progress.items.length
    ? `<ol>${progress.items.map(renderActiveProgressItem).join("")}</ol>`
    : '<p class="progress-empty">No robot-local progress items have been durably reported yet.</p>';
  return `<section class="active-progress" aria-label="Robot-local provisional progress">
    <header>
      <strong>ROBOT-LOCAL PROVISIONAL PROGRESS — NOT AN OUTCOME</strong>
      <span>Durable progress version ${exact(progress.version)}</span>
    </header>
    ${items}
  </section>`;
}

function renderAssessmentAccessReceipt(accessReceipt) {
  if (accessReceipt === null) {
    return `<section class="assessment-access-receipt legacy-access-receipt" data-access-state="LEGACY_MISSING">
      <strong>LEGACY ACCESS RECEIPT NOT RECORDED</strong>
      <p>This assessment predates durable access-receipt capture. Its actor attribution is preserved, but the historical capability check cannot be reconstructed.</p>
    </section>`;
  }
  const receipt = accessReceipt.receipt;
  return `<section class="assessment-access-receipt" data-access-state="RECORDED">
    <header><span>ACCESS RECEIPT</span><strong>${escapeHtml(label(receipt.decision))}</strong></header>
    <dl>
      <div><dt>Actor</dt><dd>${exact(receipt.actor_id)}</dd></div>
      <div><dt>Mechanism</dt><dd>${escapeHtml(label(receipt.mechanism))}</dd></div>
      <div><dt>Policy</dt><dd>${exact(receipt.policy_version)}</dd></div>
      <div><dt>Purpose / operation</dt><dd>${escapeHtml(receipt.purpose)} · ${escapeHtml(label(receipt.operation))}</dd></div>
      <div><dt>Evaluated / expires</dt><dd>${exact(receipt.evaluated_at)}${exact(receipt.expires_at)}</dd></div>
      <div><dt>Configuration hash</dt><dd>${exact(receipt.configuration_hash)}</dd></div>
      <div><dt>Assessment gate hash</dt><dd>${exact(receipt.assessment_gate_hash)}</dd></div>
      <div><dt>Receipt hash</dt><dd>${exact(accessReceipt.receipt_hash)}</dd></div>
    </dl>
    <p>Draft capability admission was recorded. Authority was not evaluated.</p>
  </section>`;
}

function renderAssessmentHistoryItem(item) {
  const assessment = item.assessment;
  const refinements = assessment.effect_refinements
    .map(
      (refinement) => `<li>
        <span>Effect ${refinement.sequence}</span>
        <strong>${escapeHtml(label(refinement.verdict))}</strong>
        <small>${escapeHtml(label(refinement.reason_code))}</small>
        ${renderRunEffects(refinement.evidence_refs, "No evidence references")}
      </li>`,
    )
    .join("");
  return `<article class="assessment-history-item" data-assessment-revision="${assessment.revision}">
    <header>
      <div><span>REVISION ${assessment.revision}</span><strong>${exact(assessment.assessment_id)}</strong></div>
      <time datetime="${escapeHtml(assessment.recorded_at)}">${escapeHtml(assessment.recorded_at)}</time>
    </header>
    <dl class="assessment-history-binding">
      <div><dt>Actor</dt><dd>${exact(assessment.actor_id)}</dd></div>
      <div><dt>Based on</dt><dd>revision ${assessment.based_on.revision}${exact(assessment.based_on.projection_hash)}</dd></div>
      <div><dt>Projection hash</dt><dd>${exact(assessment.projection_hash)}</dd></div>
      <div><dt>Command hash</dt><dd>${exact(assessment.command_hash)}</dd></div>
    </dl>
    <ol class="assessment-refinements">${refinements}</ol>
    ${renderAssessmentAccessReceipt(item.access_receipt)}
  </article>`;
}

function renderEvidenceCatalogItem(item) {
  const origins = item.origins
    .map(
      (origin) =>
        `<li>${escapeHtml(label(origin.kind))}${Object.hasOwn(origin, "effect_sequence") ? ` · sequence ${origin.effect_sequence}` : ""}</li>`,
    )
    .join("");
  const latestReuse =
    item.latest_reuse_revision === null
      ? "Never reused by a later assessment"
      : `Latest reuse revision ${item.latest_reuse_revision}`;
  return `<article class="assessment-evidence-reference" data-catalog-status="${item.catalog_status}">
    <header><strong>${exact(item.reference)}</strong><span>${escapeHtml(label(item.catalog_status))}</span></header>
    <div><span>RECEIPT ORIGINS</span><ul>${origins}</ul></div>
    <p>${item.reuse_count} later ${item.reuse_count === 1 ? "reuse" : "reuses"} · ${latestReuse}</p>
  </article>`;
}

export function renderProcedureAssessmentWorkspace(workspace) {
  const validated = validateProcedureAssessmentWorkspace(workspace);
  const gate = validated.append_gate;
  const nextPage = validated.history.next_page_cursor
    ? `<button class="secondary-action assessment-history-next" type="button" data-page-cursor="${escapeHtml(validated.history.next_page_cursor)}">Load next older page</button>`
    : '<p class="assessment-history-end">Complete history through revision 1.</p>';
  const history = validated.history.items.length
    ? validated.history.items.map(renderAssessmentHistoryItem).join("")
    : '<p class="assessment-history-empty">No later assessment exists. The immutable terminal projection remains revision 0.</p>';
  return `<section class="procedure-assessment-workspace" aria-label="Procedure assessment workspace">
    <header class="assessment-workspace-verdict" role="status" aria-live="polite">
      <div><span>CURRENT PERMISSION</span><strong>DRAFT LOCAL CAPABILITY</strong></div>
      <p>NOT AUTHORITY · local Draft Interface admission only</p>
      <small>Authority evaluated: false</small>
    </header>
    <section class="assessment-gate" aria-label="Current append gate">
      <header><span>APPEND GATE</span><strong>${escapeHtml(label(gate.mechanism))}</strong></header>
      <dl>
        <div><dt>Actor</dt><dd>${exact(gate.actor_id)}</dd></div>
        <div><dt>Policy version</dt><dd>${exact(gate.policy_version)}</dd></div>
        <div><dt>Expires</dt><dd>${exact(gate.expires_at)}</dd></div>
        <div><dt>Gate hash</dt><dd>${exact(gate.gate_hash)}</dd></div>
        <div><dt>Configuration hash</dt><dd>${exact(gate.configuration_hash)}</dd></div>
      </dl>
    </section>
    <p class="assessment-snapshot-boundary">Immutable terminal receipt revision 0 · current projection revision ${validated.snapshot.cursor.revision} · history snapshot ${exact(validated.snapshot.cursor.projection_hash)}</p>
    <section class="assessment-history" aria-label="Immutable assessment history">
      <header><div><span>IMMUTABLE ASSESSMENT HISTORY</span><strong>Newest first</strong></div><p>Every row is append-only and bound to its prior projection hash.</p></header>
      <div class="assessment-history-items">${history}</div>
      ${nextPage}
    </section>
    <section class="assessment-evidence-catalog" aria-label="Receipt evidence lineage catalog">
      <header><div><span>RECEIPT-LINEAGE CATALOG</span><strong>RECEIPT ONLY</strong></div><p>No evidence blob is returned; these receipt references are not physical proof.</p></header>
      <div>${validated.evidence_references.map(renderEvidenceCatalogItem).join("")}</div>
    </section>
  </section>`;
}

function renderOperatorEffect(effect) {
  const expectation = effect.expected ? "EXPECTED EFFECT" : "UNEXPECTED EFFECT";
  return `<li class="operator-effect" data-verdict="${effect.verdict}">
    <header>
      <span>${String(effect.sequence).padStart(2, "0")} · ${expectation}</span>
      <strong>${escapeHtml(label(effect.verdict))}</strong>
    </header>
    ${exact(effect.effect)}
    <p>Reason: ${escapeHtml(label(effect.reason_code))}</p>
    <div><span>EVIDENCE REFERENCES</span>${renderRunEffects(effect.evidence_refs, "None recorded")}</div>
  </li>`;
}

function renderOperatorProjection(run) {
  const projection = run.operator_projection;
  if (!projection) return "";

  const counts = projection.effects.reduce(
    (result, effect) => {
      result[effect.verdict] += 1;
      return result;
    },
    { ACHIEVED: 0, NOT_ACHIEVED: 0, UNKNOWN: 0 },
  );
  const safeStopped = projection.termination.kind === "SAFE_STOPPED";
  const terminationEvidence = safeStopped
    ? `<dl class="operator-termination-evidence">
        <div><dt>Cancellation ID</dt><dd>${exact(projection.termination.cancellation_id)}</dd></div>
        <div><dt>Termination evidence</dt><dd>${exact(projection.termination.evidence_ref)}</dd></div>
      </dl>`
    : "";
  const remainingEffects =
    safeStopped && counts.ACHIEVED > 0
      ? "<p><strong>Achieved effects remain after cancellation.</strong></p>"
      : "";
  const proofBoundary =
    run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT"
      ? "Software-fixture process-adapter evidence is not hardware proof."
      : "In-process simulation evidence is not hardware proof.";

  return `<section class="operator-projection" aria-label="Operator outcome projection">
    <header class="operator-projection-summary" role="status" aria-live="polite">
      <div>
        <span>TERMINATION</span>
        <strong>${escapeHtml(label(projection.termination.kind))}</strong>
      </div>
      <p>Terminal effect quality: ${escapeHtml(label(projection.effect_verdict_at_termination))}</p>
      <p>${counts.ACHIEVED} achieved · ${counts.NOT_ACHIEVED} not achieved · ${counts.UNKNOWN} unknown</p>
      <small>Projection schema ${projection.schema_version} · revision ${projection.revision}</small>
    </header>
    <div class="operator-truth-boundary">
      <p>${proofBoundary}</p>
      ${remainingEffects}
      ${terminationEvidence}
    </div>
    <section class="operator-effects" aria-label="Ordered effect verdicts">
      <header><span>EFFECT VERDICTS</span><strong>Procedure order</strong></header>
      <ol>${projection.effects.map(renderOperatorEffect).join("")}</ol>
    </section>
    <div class="operator-guidance">
      <section aria-label="Compensation guidance">
        <span>COMPENSATION</span>
        <strong>${escapeHtml(label(projection.compensation.needed))}</strong>
        <p>Compensation is unknown. No compensating action is authorized.</p>
        <div><span>REASON CODES</span>${renderRunEffects(projection.compensation.reason_codes)}</div>
      </section>
      <section aria-label="Late evidence guidance">
        <span>LATE EVIDENCE</span>
        <strong>${escapeHtml(label(projection.late_evidence.apply_as))}</strong>
        <p>Late evidence may refine this projection but cannot rewrite historical records. Any follow-up action requires fresh authorization.</p>
        <div><span>MAY CHANGE</span>${renderRunEffects(projection.late_evidence.may_change)}</div>
        <div><span>CANNOT CHANGE</span>${renderRunEffects(projection.late_evidence.cannot_change)}</div>
      </section>
    </div>
  </section>`;
}

export function renderProcedureRun(run, cancelRequestId = null) {
  validateProcedureRun(run, cancelRequestId);
  const processFixture =
    run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT";
  const pilotLabel = processFixture
    ? "OUT-OF-PROCESS SIMULATED TWO-EMBODIMENT PILOT"
    : "DETERMINISTIC SIMULATED TWO-EMBODIMENT PILOT";
  const honestyBoundary = processFixture
    ? "SOFTWARE FIXTURE — NOT A REAL ROBOT · No BehaviorTree.CPP or ROS dispatch is claimed."
    : "SIMULATED — NOT A REAL ROBOT · No BehaviorTree.CPP or ROS dispatch is claimed.";
  const centralReplay = run.replayed
    ? "CENTRAL RECEIPT REPLAYED — NO SECOND OUTCOME"
    : "CENTRAL OUTCOME RECORDED";
  const runtimeReplay = run.runtime_replayed
    ? "RUNTIME RECONCILED — ROBOT-LOCAL RECEIPT REPLAYED; NO SECOND SOFTWARE-FIXTURE DISPATCH"
    : processFixture
      ? "NEW SOFTWARE-FIXTURE PROCESS RECEIPT"
      : "NEW IN-PROCESS SIMULATION RECEIPT";
  const cancellationBoundary =
    processFixture && run.status === "CANCELLED"
      ? `<section class="run-cancellation-boundary" aria-label="Verified cancellation boundary">
          <span>PARTIAL OUTCOME · REPORTED-PREFIX / ACHIEVED-BEFORE-SAFE-STOP BOUNDARY</span>
          <strong>SAFE STOP VERIFIED</strong>
          <p>Effects reported before the verified safe stop are preserved below. Cancellation intent may predate in-flight effects; the final evidence reference proves only the software fixture safe-stop boundary.</p>
        </section>`
      : "";
  const operatorProjection = renderOperatorProjection(run);

  return `<article class="live-run-receipt" data-replayed="${run.replayed}" data-runtime-replayed="${run.runtime_replayed}">
    <header class="run-verdict">
      <div>
        <p class="pilot-label">${pilotLabel}</p>
        <p class="eyebrow">${escapeHtml(label(run.capability))}</p>
        <h3>${escapeHtml(run.robot_id)} · ${escapeHtml(label(run.status))}</h3>
        <p>${honestyBoundary}</p>
      </div>
      <div class="replay-badges">
        <span class="replay-badge">${centralReplay}</span>
        <span class="runtime-replay-badge">${runtimeReplay}</span>
      </div>
    </header>

    <dl class="run-lineage">
      <div><dt>Procedure</dt><dd>${exact(run.procedure_id)}<strong>Procedure version ${escapeHtml(run.procedure_version)}</strong></dd></div>
      <div><dt>Source procedure hash</dt><dd>${exact(run.source_procedure_hash)}</dd></div>
      <div><dt>Robot manifest</dt><dd>${exact(run.robot_id)}${exact(run.robot_manifest_version)}</dd></div>
      <div><dt>Robot-local adapter</dt><dd>${exact(run.adapter_id)}${exact(run.adapter_version)}</dd></div>
      <div><dt>Binding hash</dt><dd>${exact(run.binding_hash)}</dd></div>
      <div><dt>Idempotency key</dt><dd>${exact(run.idempotency_key)}</dd></div>
      <div><dt>Proposal ID</dt><dd>${exact(run.proposal_id)}</dd></div>
      <div><dt>Decision ID</dt><dd>${exact(run.decision_id)}</dd></div>
      <div><dt>Execution ID</dt><dd>${exact(run.execution_id)}</dd></div>
    </dl>

    <section class="run-steps" aria-label="Ordered procedure steps">
      <div class="run-subheading"><span>ORDERED EXECUTION RECEIPT</span><strong>${run.steps.length} local skill steps</strong></div>
      <ol>${run.steps.map(renderRunStep).join("")}</ol>
    </section>

    ${operatorProjection}

    ${cancellationBoundary}

    <section class="run-outcome" aria-label="Procedure outcome">
      <div><span>OUTCOME ID</span>${exact(run.outcome.outcome_id)}</div>
      <div><span>FINAL STATUS</span><strong>${escapeHtml(label(run.outcome.status))}</strong></div>
      <div><span>STARTED / ENDED</span>${exact(run.outcome.started_at)}${exact(run.outcome.ended_at)}</div>
      <div><span>OBSERVED EFFECTS</span>${renderRunEffects(run.outcome.observed_effects)}</div>
      <div><span>SYNTHETIC EVIDENCE REFERENCES</span>${renderRunEffects(run.outcome.evidence_refs, "None returned by the in-process simulator")}</div>
    </section>
  </article>`;
}

export function renderProcedureSession(session) {
  validateProcedureSession(session);
  const { execution_id: executionId, state } = session;
  if (state.kind === "TERMINAL") {
    const cancellationLine = state.cancel_request_id
      ? `<p class="session-boundary">Cancellation request ${exact(state.cancel_request_id)} is linked; the verified terminal receipt remains authoritative.</p>`
      : "";
    return `<section class="procedure-session terminal-session" data-state="TERMINAL">
      <header class="session-verdict">
        <div><span>LIFECYCLE STATE</span><strong>TERMINAL</strong></div>
        <p>A verified terminal runtime receipt exists. The exact persisted Outcome appears below.</p>
      </header>
      <p class="session-boundary">TERMINAL CURSOR ${exact(state.cursor)} · SOFTWARE FIXTURE ONLY</p>
      ${cancellationLine}
      ${renderProcedureRun(state.receipt, state.cancel_request_id ?? null)}
    </section>`;
  }

  const copy = {
    RUNNING: {
      verdict: "RUNNING",
      detail:
        "The robot-local software fixture reports active work. No terminal receipt or Outcome exists yet.",
    },
    CANCEL_REQUESTED: {
      verdict: "SAFE STOP NOT YET VERIFIED",
      detail:
        "The cancellation request is durable. Cursor 1 means the latest robot-local observation still precedes STOP_REQUESTED; cursor 2 means the fixture recorded it. Neither is proof that work stopped. Reconnect for a terminal safe-stop receipt.",
    },
    RECONCILIATION_REQUIRED: {
      verdict: "START REMAINS UNCONFIRMED",
      detail: state.cancel_request_id
        ? "The central cancellation intent is durable, but runtime acknowledgement and the execution start state remain unconfirmed. Reconnect observes durable robot-local state and never starts work."
        : "The central reservation exists without a confirmed runtime state. Reconnect observes durable robot-local state and never starts work.",
    },
  }[state.kind];
  const cancelRequest = state.cancel_request_id
    ? `<div><dt>Cancellation request ID</dt><dd>${exact(state.cancel_request_id)}</dd></div>`
    : "";
  const progress =
    state.kind === "RECONCILIATION_REQUIRED"
      ? ""
      : renderActiveProgress(state.progress);

  return `<article class="procedure-session active-session" data-state="${state.kind}">
    <header class="session-verdict">
      <div><span>LIFECYCLE STATE</span><strong>${state.kind}</strong></div>
      <p>${copy.detail}</p>
    </header>
    <dl class="session-receipt">
      <div><dt>Execution ID</dt><dd>${exact(executionId)}</dd></div>
      <div><dt>Resume cursor</dt><dd>${exact(state.cursor)}</dd></div>
      ${cancelRequest}
    </dl>
    ${progress}
    <p class="session-boundary">${copy.verdict} · SOFTWARE FIXTURE ONLY</p>
  </article>`;
}

export function procedureSessionAnnouncement(session) {
  validateProcedureSession(session);
  const { state } = session;
  const progress =
    state.kind === "RUNNING" || state.kind === "CANCEL_REQUESTED"
      ? ` Robot-local provisional progress version ${state.progress.version} contains ${state.progress.items.length} ${state.progress.items.length === 1 ? "item" : "items"}.`
      : "";
  return {
    RUNNING: `Execution remains RUNNING at cursor ${state.cursor}.${progress} No Outcome exists yet.`,
    CANCEL_REQUESTED: `Cancellation request recorded at cursor ${state.cursor}.${progress} Safe stop is not yet verified. Reconnect to observe terminal state.`,
    RECONCILIATION_REQUIRED: state.cancel_request_id
      ? `Cancellation request ${state.cancel_request_id} is durable centrally at cursor ${state.cursor}; runtime acknowledgement and the execution start state remain unconfirmed.`
      : `Execution start remains unconfirmed at cursor ${state.cursor}; reconnect again to observe durable state.`,
    TERMINAL: `Loaded the verified terminal ${state.receipt?.status} receipt at cursor ${state.cursor} and its persisted Outcome.`,
  }[state.kind];
}

function renderError(error) {
  return `<div class="state-card error"><strong>Procedure receipt unavailable</strong><span>${escapeHtml(error?.message || "The demo receipt could not be loaded.")}</span></div>`;
}

function renderRunError(error) {
  return `<div class="state-card error"><strong>Procedure run unavailable</strong><span>${escapeHtml(error?.message || "The procedure run could not be executed.")}</span></div>`;
}

export function setProcedureAssessmentPending(
  form,
  apiInput,
  pending,
  competingActions = [],
  sealedInputs = [],
) {
  if (!form) return;
  const wasPending = form.dataset.pending === "true";
  form.dataset.pending = pending ? "true" : "false";
  form.setAttribute("aria-busy", pending ? "true" : "false");
  form.elements.effectSequence.disabled = pending;
  form.elements.verdict.disabled = pending;
  form
    .querySelectorAll('input[name="evidenceRef"]')
    .forEach((input) => (input.disabled = pending));
  if (pending || wasPending) {
    if (apiInput) apiInput.disabled = pending;
    competingActions.forEach((action) => (action.disabled = pending));
    sealedInputs.forEach((input) => (input.disabled = pending));
  }
  form.querySelector('button[type="submit"]').textContent = pending
    ? "Retry exact post-run assessment"
    : "Append post-run assessment";
}

export function procedureAssessmentRequiresFreshWorkspace(error) {
  return [
    "ENGRAM_ASSESSMENT_GATE_STALE",
    "ENGRAM_PROJECTION_STALE",
    "ENGRAM_IDEMPOTENCY_CONFLICT",
  ].includes(error?.apiError?.code);
}

function resetProcedureAssessmentForm(
  form,
  apiInput,
  competingActions = [],
  sealedInputs = [],
) {
  if (!form) return;
  setProcedureAssessmentPending(
    form,
    apiInput,
    false,
    competingActions,
    sealedInputs,
  );
  form.hidden = true;
  form.dataset.ready = "false";
  delete form.dataset.assessmentGateHash;
  form.elements.assessmentId.value = "";
  form.elements.effectSequence.replaceChildren();
  form.querySelector(".assessment-evidence-options").replaceChildren();
  form.querySelector('button[type="submit"]').disabled = true;
}

export function procedureAssessmentWorkspaceState(workspace) {
  const validated = validateProcedureAssessmentWorkspace(workspace);
  const immutableRun = structuredClone(validated.terminal_receipt);
  const latestAssessment =
    validated.snapshot.cursor.revision === 0
      ? null
      : validated.history.items[0].assessment;
  const snapshot = validateProcedureProjectionResponse(
    {
      execution_id: immutableRun.execution_id,
      cursor: structuredClone(validated.snapshot.cursor),
      latest_assessment: structuredClone(latestAssessment),
      current_projection: structuredClone(
        validated.snapshot.current_projection,
      ),
    },
    immutableRun,
  );
  return {
    immutableRun,
    snapshot,
    appendGate: structuredClone(validated.append_gate),
    evidenceReferences: structuredClone(validated.evidence_references),
  };
}

export function prepareProcedureAssessmentForm(
  form,
  workspaceState,
  { generateAssessmentId = generateProcedureAssessmentId } = {},
) {
  if (!form || !workspaceState || typeof workspaceState !== "object") {
    throw new Error("Assessment form requires a validated workspace state.");
  }
  const immutableRun = validateProcedureRun(workspaceState.immutableRun);
  const snapshot = validateProcedureProjectionResponse(
    workspaceState.snapshot,
    immutableRun,
  );
  const gate = validateAssessmentGate(workspaceState.appendGate);
  validateAssessmentEvidenceCatalog(
    workspaceState.evidenceReferences,
    immutableRun,
    snapshot.cursor.revision,
  );
  const effectSelect = form.elements.effectSequence;
  effectSelect.innerHTML = snapshot.current_projection.effects
    .map(
      (effect) =>
        `<option value="${effect.sequence}">${effect.sequence} · ${escapeHtml(effect.effect)} · current ${escapeHtml(effect.verdict)}</option>`,
    )
    .join("");
  const preferredEffect = snapshot.current_projection.effects.find(
    (effect) => effect.verdict === "UNKNOWN",
  );
  effectSelect.value = String(
    preferredEffect?.sequence ??
      snapshot.current_projection.effects[0].sequence,
  );

  const evidence = workspaceState.evidenceReferences;
  const evidenceOptions = form.querySelector(".assessment-evidence-options");
  evidenceOptions.innerHTML = evidence.length
    ? evidence
        .map(
          (
            item,
            index,
          ) => `<label class="assessment-evidence-choice" for="assessment-evidence-${index}">
              <input id="assessment-evidence-${index}" name="evidenceRef" type="checkbox" value="${escapeHtml(item.reference)}" />
              <span><code>${escapeHtml(item.reference)}</code><small>${escapeHtml(label(item.catalog_status))} · ${item.origins.length} receipt ${item.origins.length === 1 ? "origin" : "origins"}</small></span>
            </label>`,
        )
        .join("")
    : "<p>No revision-0 evidence is available, so this run cannot be assessed through the current Draft Interface.</p>";
  let authoringError = null;
  try {
    form.elements.assessmentId.value = generateAssessmentId();
  } catch (error) {
    form.elements.assessmentId.value = "";
    authoringError = error;
  }
  form.hidden = false;
  form.dataset.assessmentGateHash = gate.gate_hash;
  form.dataset.ready = evidence.length && !authoringError ? "true" : "false";
  form.querySelector('button[type="submit"]').disabled =
    !evidence.length || Boolean(authoringError);
  return { snapshot, authoringError };
}

function setupLiveProcedureRuns() {
  const form = document.querySelector("#procedure-run-form");
  const sessionForm = document.querySelector("#procedure-session-form");
  const assessmentForm = document.querySelector("#procedure-assessment-form");
  const workspaceContainer = document.querySelector(
    "#procedure-assessment-workspace",
  );
  const status = document.querySelector("#procedure-run-status");
  const result = document.querySelector("#procedure-run-result");
  const competingAssessmentActions = [
    form?.querySelector('button[type="submit"]'),
    ...(sessionForm?.querySelectorAll('button[type="submit"]') ?? []),
  ].filter(Boolean);
  const assessmentCapabilityInput =
    sessionForm?.elements.assessmentCapability ?? null;
  const sealedAssessmentInputs = [assessmentCapabilityInput].filter(Boolean);
  let immutableTerminalRun = null;
  let assessmentSnapshot = null;
  let loadedAssessmentWorkspace = null;
  let pendingAssessmentAttempt = null;
  if (!form || !status || !result) return;
  const clearWorkspace = () => {
    loadedAssessmentWorkspace = null;
    if (workspaceContainer) {
      workspaceContainer.hidden = true;
      workspaceContainer.replaceChildren();
    }
  };
  resetProcedureAssessmentForm(
    assessmentForm,
    form.elements.apiBase,
    competingAssessmentActions,
    sealedAssessmentInputs,
  );

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    immutableTerminalRun = null;
    assessmentSnapshot = null;
    pendingAssessmentAttempt = null;
    clearWorkspace();
    resetProcedureAssessmentForm(
      assessmentForm,
      form.elements.apiBase,
      competingAssessmentActions,
      sealedAssessmentInputs,
    );
    const submit = form.querySelector('button[type="submit"]');
    submit.disabled = true;
    status.dataset.tone = "loading";
    status.textContent = "Executing the authorized procedure target…";
    result.innerHTML =
      '<div class="state-card loading"><strong>Procedure run in progress</strong><span>Dispatching the exact manifest-bound target to the selected software fixture.</span></div>';
    try {
      const run = await executeProcedureRun(form.elements.apiBase.value, {
        proposalId: form.elements.proposalId.value,
        decisionId: form.elements.decisionId.value,
        robotId: form.elements.robotId.value,
        idempotencyKey: form.elements.idempotencyKey.value,
      });
      immutableTerminalRun = structuredClone(run);
      result.innerHTML = renderProcedureRun(run);
      if (sessionForm) {
        sessionForm.elements.executionId.value = run.execution_id;
      }
      status.dataset.tone = "success";
      status.textContent = run.replayed
        ? "Loaded the prior durable run; no second Outcome was created."
        : run.runtime_replayed
          ? "Recovered the robot-local software-fixture receipt and recorded its central Outcome; no second fixture dispatch occurred."
          : `Recorded one ${run.robot_id} software-only procedure run through ${run.adapter_id}.`;
    } catch (error) {
      const reconciliation = reconciliationSessionFromError(error);
      if (reconciliation && sessionForm) {
        sessionForm.elements.executionId.value = reconciliation.execution_id;
        sessionForm.elements.afterCursor.value = reconciliation.state.cursor;
        result.innerHTML = renderProcedureSession(reconciliation);
        status.dataset.tone = "loading";
        status.textContent =
          "Execution start remains unconfirmed at cursor 0; reconnect or request cancellation to observe durable state.";
      } else {
        result.innerHTML = renderRunError(error);
        status.dataset.tone = "error";
        status.textContent = error.message;
      }
    } finally {
      submit.disabled = false;
    }
  });

  if (!sessionForm) return;
  sessionForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const action = event.submitter?.value || "reconnect";
    const buttons = sessionForm.querySelectorAll('button[type="submit"]');
    const requestLocks = [
      ...buttons,
      form.querySelector('button[type="submit"]'),
      form.elements.apiBase,
      assessmentCapabilityInput,
    ].filter(Boolean);
    assessmentSnapshot = null;
    pendingAssessmentAttempt = null;
    clearWorkspace();
    resetProcedureAssessmentForm(
      assessmentForm,
      form.elements.apiBase,
      competingAssessmentActions,
      sealedAssessmentInputs,
    );
    requestLocks.forEach((control) => (control.disabled = true));
    status.dataset.tone = "loading";
    status.textContent =
      action === "cancel"
        ? "Recording the exact cancellation request and asking the runtime to stop safely…"
        : action === "assessment-workspace"
          ? "Loading the terminal receipt, current projection, immutable history, and Draft Interface append gate…"
          : action === "latest-assessment"
            ? "Loading the deterministic latest assessment without rewriting the receipt…"
            : "Reconnecting to durable robot-local state without starting work…";
    result.innerHTML = `<div class="state-card loading"><strong>${
      action === "cancel"
        ? "Cancellation request in progress"
        : action === "assessment-workspace"
          ? "Loading assessment workspace"
          : action === "latest-assessment"
            ? "Loading latest assessment"
            : "Reconnecting"
    }</strong><span>Observing the existing software-fixture Execution. This cannot create a new dispatch.</span></div>`;
    try {
      const inputs = {
        executionId: sessionForm.elements.executionId.value,
        afterCursor: sessionForm.elements.afterCursor.value,
        cancelRequestId: sessionForm.elements.cancelRequestId.value,
        reason: sessionForm.elements.reason.value,
        capability: assessmentCapabilityInput?.value ?? "",
      };
      if (action === "assessment-workspace") {
        const workspace = await loadProcedureAssessmentWorkspace(
          form.elements.apiBase.value,
          {
            executionId: inputs.executionId,
            capability: inputs.capability,
          },
        );
        const workspaceState = procedureAssessmentWorkspaceState(workspace);
        const prepared = prepareProcedureAssessmentForm(
          assessmentForm,
          workspaceState,
        );
        immutableTerminalRun = workspaceState.immutableRun;
        assessmentSnapshot = prepared.snapshot;
        loadedAssessmentWorkspace = workspace;
        result.innerHTML = renderProcedureRun(workspace.run);
        if (workspaceContainer) {
          workspaceContainer.innerHTML =
            renderProcedureAssessmentWorkspace(workspace);
          workspaceContainer.hidden = false;
        }
        if (prepared.authoringError) {
          status.dataset.tone = "error";
          status.textContent = `Loaded assessment workspace at revision ${workspace.snapshot.cursor.revision}; authoring is disabled: ${prepared.authoringError.message}`;
        } else {
          status.dataset.tone = "success";
          status.textContent = `Loaded immutable receipt revision 0, current projection revision ${workspace.snapshot.cursor.revision}, ${workspace.history.items.length} history ${workspace.history.items.length === 1 ? "row" : "rows"}, and one Draft Interface append gate. This is not Authority.`;
        }
        return;
      }
      if (action === "latest-assessment") {
        const latest = await latestProcedureProjection(
          form.elements.apiBase.value,
          {
            executionId: inputs.executionId,
            immutableRun: immutableTerminalRun,
            capability: inputs.capability,
          },
        );
        result.innerHTML = renderProcedureRun(latest.run);
        status.dataset.tone = "success";
        status.textContent = `Loaded legacy read-only projection revision ${latest.cursor.revision}. Load the capability-bound assessment workspace to inspect history or append.`;
        return;
      }
      const session =
        action === "cancel"
          ? await cancelProcedureRun(form.elements.apiBase.value, inputs)
          : await reconnectProcedureRun(form.elements.apiBase.value, inputs);
      sessionForm.elements.afterCursor.value = session.state.cursor;
      immutableTerminalRun =
        session.state.kind === "TERMINAL"
          ? structuredClone(session.state.receipt)
          : null;
      result.innerHTML = renderProcedureSession(session);
      status.dataset.tone =
        session.state.kind === "TERMINAL" ? "success" : "loading";
      status.textContent = procedureSessionAnnouncement(session);
    } catch (error) {
      result.innerHTML = renderRunError(error);
      status.dataset.tone = "error";
      status.textContent = error.message;
    } finally {
      requestLocks.forEach((control) => (control.disabled = false));
    }
  });

  workspaceContainer?.addEventListener("click", async (event) => {
    const nextButton = event.target.closest?.(
      "button.assessment-history-next[data-page-cursor]",
    );
    if (!nextButton) return;
    const pageCursor = nextButton.dataset.pageCursor;
    if (!loadedAssessmentWorkspace || !pageCursor) return;
    const controls = [
      nextButton,
      ...competingAssessmentActions,
      assessmentForm?.querySelector('button[type="submit"]'),
      form.elements.apiBase,
      assessmentCapabilityInput,
    ].filter(Boolean);
    controls.forEach((control) => (control.disabled = true));
    status.dataset.tone = "loading";
    status.textContent = "Loading the next older immutable history page…";
    try {
      const olderPage = await loadProcedureAssessmentWorkspace(
        form.elements.apiBase.value,
        {
          executionId: loadedAssessmentWorkspace.terminal_receipt.execution_id,
          capability: assessmentCapabilityInput.value,
          pageCursor,
        },
      );
      loadedAssessmentWorkspace = mergeProcedureAssessmentWorkspaceHistory(
        loadedAssessmentWorkspace,
        olderPage,
      );
      workspaceContainer.innerHTML = renderProcedureAssessmentWorkspace(
        loadedAssessmentWorkspace,
      );
      status.dataset.tone = "success";
      status.textContent = `Loaded ${loadedAssessmentWorkspace.history.items.length} immutable assessment history rows, newest first.`;
    } catch (error) {
      status.dataset.tone = "error";
      status.textContent = error.message;
    } finally {
      controls.forEach((control) => (control.disabled = false));
      if (assessmentForm?.dataset.ready !== "true") {
        assessmentForm
          ?.querySelector('button[type="submit"]')
          ?.setAttribute("disabled", "");
      }
    }
  });

  if (!assessmentForm) return;
  assessmentForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const submit = assessmentForm.querySelector('button[type="submit"]');
    submit.disabled = true;
    status.dataset.tone = "loading";
    status.textContent =
      "Appending one actor-attributed post-run assessment without rewriting the receipt…";
    let dispatched = false;
    try {
      if (
        !immutableTerminalRun ||
        !assessmentSnapshot ||
        !loadedAssessmentWorkspace
      ) {
        throw new Error(
          "Load the assessment workspace before making a new post-run assessment.",
        );
      }
      if (!pendingAssessmentAttempt) {
        pendingAssessmentAttempt = {
          apiBase: form.elements.apiBase.value,
          input: {
            assessmentId: assessmentForm.elements.assessmentId.value,
            immutableRun: structuredClone(immutableTerminalRun),
            basedOn: structuredClone(assessmentSnapshot),
            assessmentGateHash: assessmentForm.dataset.assessmentGateHash,
            capability: assessmentCapabilityInput.value,
            refinement: {
              sequence: Number(assessmentForm.elements.effectSequence.value),
              verdict: assessmentForm.elements.verdict.value,
              evidenceRefs: [
                ...assessmentForm.querySelectorAll(
                  'input[name="evidenceRef"]:checked',
                ),
              ].map((input) => input.value),
            },
          },
        };
      }
      setProcedureAssessmentPending(
        assessmentForm,
        form.elements.apiBase,
        true,
        competingAssessmentActions,
        sealedAssessmentInputs,
      );
      const appended = await appendProcedureAssessment(
        pendingAssessmentAttempt.apiBase,
        pendingAssessmentAttempt.input,
        (url, options) => {
          dispatched = true;
          return globalThis.fetch(url, options);
        },
      );
      result.innerHTML = `${renderProcedureRun(appended.snapshot.run)}${renderAssessmentAccessReceipt(appended.access_receipt)}`;
      status.dataset.tone = "success";
      pendingAssessmentAttempt = null;
      setProcedureAssessmentPending(
        assessmentForm,
        form.elements.apiBase,
        false,
        competingAssessmentActions,
        sealedAssessmentInputs,
      );
      assessmentSnapshot = null;
      clearWorkspace();
      resetProcedureAssessmentForm(
        assessmentForm,
        form.elements.apiBase,
        competingAssessmentActions,
        sealedAssessmentInputs,
      );
      status.textContent = `${appended.replayed ? "Replayed exact" : "Recorded"} assessment revision ${appended.assessment.revision}; current head is revision ${appended.snapshot.cursor.revision}. The immutable receipt remains revision 0. Load a fresh workspace before another assessment.`;
    } catch (error) {
      status.dataset.tone = "error";
      if (procedureAssessmentRequiresFreshWorkspace(error)) {
        pendingAssessmentAttempt = null;
        assessmentSnapshot = null;
        clearWorkspace();
        resetProcedureAssessmentForm(
          assessmentForm,
          form.elements.apiBase,
          competingAssessmentActions,
          sealedAssessmentInputs,
        );
        status.textContent = `${error.message} Load a fresh workspace and make a new explicit assessment.`;
      } else if (
        dispatched &&
        (error?.status === undefined || error?.apiError?.retryable === true)
      ) {
        setProcedureAssessmentPending(
          assessmentForm,
          form.elements.apiBase,
          true,
          competingAssessmentActions,
          sealedAssessmentInputs,
        );
        status.textContent = `${error.message} The exact endpoint, capability token, gate hash, UUID, cursor, verdict, and evidence selection are sealed for retry.`;
      } else {
        pendingAssessmentAttempt = null;
        setProcedureAssessmentPending(
          assessmentForm,
          form.elements.apiBase,
          false,
          competingAssessmentActions,
          sealedAssessmentInputs,
        );
        status.textContent = error.message;
      }
    } finally {
      submit.disabled = assessmentForm.dataset.ready !== "true";
    }
  });
}

async function setupProcedureInspector() {
  const status = document.querySelector("#procedure-status");
  const results = document.querySelector("#procedure-results");
  try {
    const response = await fetch("./demo-receipt.json", {
      headers: { Accept: "application/json" },
    });
    if (!response.ok) {
      throw new Error(`Demo receipt returned HTTP ${response.status}.`);
    }
    const receipt = await response.json();
    results.innerHTML = renderProcedureReceipt(receipt);
    status.textContent = `Loaded exact ${receipt.capability} receipt for ${receipt.procedure_id}@${receipt.procedure_version}.`;
    status.dataset.tone = "success";
  } catch (error) {
    results.innerHTML = renderError(error);
    status.textContent = error.message;
    status.dataset.tone = "error";
  }
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#procedure-results")
) {
  setupProcedureInspector();
  setupLiveProcedureRuns();
}
