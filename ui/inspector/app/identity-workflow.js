const CONTRACT_VERSION = "engram.identity-review/draft-v1";
const CAPABILITY_HEADER = "X-Engram-Identity-Capability";
const ACCESS_PROFILE = "engram.local-identity-capability/v1";
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const EXACT_TIME = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{9}Z$/;

export function createLatestRequestGate() {
  let sequence = 0;
  return {
    next() {
      sequence += 1;
      return sequence;
    },
    isCurrent(value) {
      return value === sequence;
    },
  };
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function requireUuid(value, label) {
  if (typeof value !== "string" || !UUID_V7.test(value)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return value;
}

function requireCapability(value) {
  if (
    typeof value !== "string" ||
    value.length < 32 ||
    value.length > 256 ||
    ![...value].every((character) => {
      const code = character.codePointAt(0);
      return code >= 0x20 && code <= 0x7e;
    })
  ) {
    throw new Error(
      "Identity capability must be 32 to 256 printable ASCII bytes.",
    );
  }
  return value;
}

function loopbackBase(value) {
  let url;
  try {
    url = new URL(value);
  } catch {
    throw new Error("API base URL must be literal loopback HTTP.");
  }
  if (
    url.protocol !== "http:" ||
    !["127.0.0.1", "[::1]"].includes(url.hostname) ||
    url.username ||
    url.password ||
    (url.pathname !== "/" && url.pathname !== "") ||
    url.search ||
    url.hash
  ) {
    throw new Error("API base URL must be literal loopback HTTP.");
  }
  return url.origin;
}

function requireProbability(value, label) {
  if (
    typeof value !== "number" ||
    !Number.isFinite(value) ||
    value < 0 ||
    value > 1
  ) {
    throw new Error(`${label} must be a finite probability from 0 to 1.`);
  }
  return value;
}

function requireUuidArray(value, label) {
  if (!Array.isArray(value) || !value.length) {
    throw new Error(`${label} must be a non-empty array.`);
  }
  const seen = new Set();
  return value.map((item, index) => {
    requireUuid(item, `${label}[${index}]`);
    if (seen.has(item))
      throw new Error(`${label} must not contain duplicates.`);
    seen.add(item);
    return item;
  });
}

function requireExactTime(value, label) {
  if (typeof value !== "string" || !EXACT_TIME.test(value)) {
    throw new Error(`${label} must be an exact nanosecond RFC3339 string.`);
  }
  return value;
}

function equalSets(first, second) {
  return (
    first.length === second.length &&
    first.every((value) => second.includes(value))
  );
}

function validateCandidates(value, observedEntityId) {
  if (!Array.isArray(value) || !value.length || value.length > 256) {
    throw new Error("hypothesis.candidates must contain 1 to 256 candidates.");
  }
  let newEntityCount = 0;
  let total = 0;
  const known = new Set();
  for (const [index, candidate] of value.entries()) {
    const label = `hypothesis.candidates[${index}]`;
    if (
      !candidate ||
      typeof candidate !== "object" ||
      Array.isArray(candidate)
    ) {
      throw new Error(`${label} must be an object.`);
    }
    if (
      "selected" in candidate ||
      "checked" in candidate ||
      "default" in candidate
    ) {
      throw new Error(`${label} must not preselect an identity.`);
    }
    total += requireProbability(candidate.probability, `${label}.probability`);
    if (candidate.kind === "NEW_ENTITY") {
      if (candidate.entity_id != null) {
        throw new Error(`${label} NEW_ENTITY must not carry an entity_id.`);
      }
      newEntityCount += 1;
    } else if (candidate.kind === "ENTITY") {
      requireUuid(candidate.entity_id, `${label}.entity_id`);
      if (
        candidate.entity_id === observedEntityId ||
        known.has(candidate.entity_id)
      ) {
        throw new Error(`${label} repeats or self-selects an Entity.`);
      }
      known.add(candidate.entity_id);
    } else {
      throw new Error(`${label}.kind is invalid.`);
    }
  }
  if (newEntityCount !== 1 || Math.abs(total - 1) > 0.000001) {
    throw new Error(
      "Identity distribution must contain exactly one NEW_ENTITY arm and sum to one.",
    );
  }
}

function validateWorkspace(payload) {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    throw new Error("Identity response must be an object.");
  }
  if (
    payload.contract_version !== CONTRACT_VERSION ||
    payload.authority_evaluated !== false ||
    payload.access_profile !== ACCESS_PROFILE
  ) {
    throw new Error(
      "Identity response contract or Authority boundary is invalid.",
    );
  }
  if (
    "selected_candidate_entity_id" in payload ||
    "selected_identity" in payload ||
    "default_candidate_entity_id" in payload
  ) {
    throw new Error("Identity response must not preselect an identity.");
  }
  const hypothesis = payload.hypothesis;
  if (
    !hypothesis ||
    typeof hypothesis !== "object" ||
    Array.isArray(hypothesis)
  ) {
    throw new Error("hypothesis must be an object.");
  }
  requireUuid(hypothesis.hypothesis_id, "hypothesis.hypothesis_id");
  requireUuid(hypothesis.observed_entity_id, "hypothesis.observed_entity_id");
  requireUuid(
    hypothesis.observation_event_id,
    "hypothesis.observation_event_id",
  );
  requireUuid(
    hypothesis.proposed_by_actor_id,
    "hypothesis.proposed_by_actor_id",
  );
  requireExactTime(hypothesis.recorded_at, "hypothesis.recorded_at");
  if (hypothesis.status !== "UNRESOLVED" || hypothesis.immutable !== true) {
    throw new Error("Immutable identity hypothesis status must be UNRESOLVED.");
  }
  validateCandidates(hypothesis.candidates, hypothesis.observed_entity_id);
  requireUuidArray(
    hypothesis.evidence_segment_ids,
    "hypothesis.evidence_segment_ids",
  );

  const resolution = payload.resolution;
  if (resolution !== null) {
    if (
      !resolution ||
      typeof resolution !== "object" ||
      Array.isArray(resolution)
    ) {
      throw new Error("resolution must be an object or null.");
    }
    requireUuid(resolution.resolution_id, "resolution.resolution_id");
    requireUuid(
      resolution.resolution_event_id,
      "resolution.resolution_event_id",
    );
    requireReason(resolution.reason);
    requireUuid(resolution.actor_id, "resolution.actor_id");
    requireExactTime(resolution.recorded_at, "resolution.recorded_at");
    if (
      resolution.outcome === "REMAIN_UNRESOLVED" ||
      resolution.outcome === "CONFIRM_NEW_ENTITY"
    ) {
      if (resolution.candidate_entity_id !== null) {
        throw new Error(
          `${resolution.outcome} must not carry a candidate Entity.`,
        );
      }
    } else if (resolution.outcome === "MERGE_EXISTING_ENTITY") {
      requireUuid(
        resolution.candidate_entity_id,
        "resolution.candidate_entity_id",
      );
      if (
        !hypothesis.candidates.some(
          (candidate) =>
            candidate.kind === "ENTITY" &&
            candidate.entity_id === resolution.candidate_entity_id,
        )
      ) {
        throw new Error(
          "resolution candidate is not in the immutable hypothesis.",
        );
      }
    } else {
      throw new Error("resolution.outcome is invalid.");
    }
  }

  const merge = payload.merge;
  if (merge !== null) {
    if (!merge || typeof merge !== "object" || Array.isArray(merge)) {
      throw new Error("merge must be an object or null.");
    }
    requireUuid(merge.merge_id, "merge.merge_id");
    if (!["HUMAN", "AUTOMATIC"].includes(merge.decision_basis)) {
      throw new Error("merge.decision_basis is invalid.");
    }
    requireUuidArray(merge.source_entity_ids, "merge.source_entity_ids");
    requireUuid(merge.target_entity_id, "merge.target_entity_id");
    requireUuid(merge.source_event_id, "merge.source_event_id");
    requireUuid(merge.actor_id, "merge.actor_id");
    requireProbability(merge.confidence, "merge.confidence");
    requireUuidArray(merge.affected_claim_ids, "merge.affected_claim_ids");
    requireExactTime(merge.recorded_at, "merge.recorded_at");
    if (merge.decision_basis === "HUMAN") {
      requireUuid(merge.resolution_id, "merge.resolution_id");
      if (
        resolution?.outcome !== "MERGE_EXISTING_ENTITY" ||
        resolution.resolution_id !== merge.resolution_id ||
        resolution.candidate_entity_id !== merge.target_entity_id ||
        resolution.resolution_event_id !== merge.source_event_id ||
        resolution.actor_id !== merge.actor_id
      ) {
        throw new Error(
          "human merge does not match the current explicit resolution.",
        );
      }
    } else if (merge.resolution_id !== null || resolution !== null) {
      throw new Error(
        "automatic-policy merge must not claim human resolution lineage.",
      );
    }
    if (
      !merge.source_entity_ids.includes(hypothesis.observed_entity_id) ||
      merge.source_entity_ids.includes(merge.target_entity_id)
    ) {
      throw new Error("merge Entity lineage is invalid.");
    }
  } else if (resolution?.outcome === "MERGE_EXISTING_ENTITY") {
    throw new Error("MERGE_EXISTING_ENTITY requires merge lineage.");
  }

  const split = payload.split;
  if (split !== null) {
    if (!split || typeof split !== "object" || Array.isArray(split)) {
      throw new Error("split must be an object or null.");
    }
    requireUuid(split.split_id, "split.split_id");
    requireUuid(split.compensates_merge_id, "split.compensates_merge_id");
    requireUuid(split.source_entity_id, "split.source_entity_id");
    requireUuidArray(split.target_entity_ids, "split.target_entity_ids");
    requireUuid(split.source_event_id, "split.source_event_id");
    requireUuid(split.actor_id, "split.actor_id");
    requireUuidArray(split.affected_claim_ids, "split.affected_claim_ids");
    requireExactTime(split.recorded_at, "split.recorded_at");
    if (
      merge === null ||
      split.compensates_merge_id !== merge.merge_id ||
      split.source_entity_id !== merge.target_entity_id ||
      !equalSets(split.target_entity_ids, merge.source_entity_ids) ||
      !equalSets(split.affected_claim_ids, merge.affected_claim_ids)
    ) {
      throw new Error("split does not exactly compensate the merge.");
    }
  }

  const receipt = payload.receipt;
  if (receipt !== null) {
    if (!receipt || typeof receipt !== "object" || Array.isArray(receipt)) {
      throw new Error("receipt must be an object or null.");
    }
    if (!["APPLIED", "DUPLICATE"].includes(receipt.disposition)) {
      throw new Error("receipt.disposition is invalid.");
    }
    requireUuid(receipt.record_id, "receipt.record_id");
    if (
      (receipt.operation === "REVIEW" &&
        (resolution === null ||
          receipt.record_id !== resolution.resolution_id)) ||
      (receipt.operation === "REVERSE_MERGE" &&
        (split === null || receipt.record_id !== split.split_id)) ||
      !["REVIEW", "REVERSE_MERGE"].includes(receipt.operation)
    ) {
      throw new Error(
        "receipt does not match the canonical identity operation.",
      );
    }
  }
  return payload;
}

async function responseJson(response) {
  let payload;
  try {
    payload = await response.json();
  } catch {
    throw new Error("Identity endpoint returned invalid JSON.");
  }
  if (!response.ok) {
    throw new Error(payload?.error?.message || "Identity request failed.");
  }
  return payload;
}

function validateWriteResponse(payload, operation, recordId) {
  validateWorkspace(payload);
  if (
    payload.receipt?.operation !== operation ||
    payload.receipt.record_id !== recordId
  ) {
    throw new Error(
      `Identity write must return the exact ${operation} receipt.`,
    );
  }
  return payload;
}

function requireReason(value) {
  if (
    typeof value !== "string" ||
    !value.trim() ||
    value !== value.trim() ||
    value.includes("\0") ||
    new TextEncoder().encode(value).length > 256
  ) {
    throw new Error("reason must be 1 to 256 trimmed UTF-8 bytes without NUL.");
  }
  return value;
}

function validateResolutionCommand(command) {
  if (!command || typeof command !== "object" || Array.isArray(command)) {
    throw new Error("Identity review command must be an object.");
  }
  requireUuid(command.resolution_id, "resolution_id");
  requireUuid(command.resolution_event_id, "resolution_event_id");
  requireReason(command.reason);
  if (
    command.outcome === "REMAIN_UNRESOLVED" ||
    command.outcome === "CONFIRM_NEW_ENTITY"
  ) {
    if (command.candidate_entity_id != null) {
      throw new Error(`${command.outcome} must not carry candidate_entity_id.`);
    }
  } else if (command.outcome === "MERGE_EXISTING_ENTITY") {
    requireUuid(command.candidate_entity_id, "candidate_entity_id");
  } else {
    throw new Error("Identity review outcome is invalid.");
  }
  return command;
}

export async function openIdentityHypothesis(
  apiBase,
  hypothesisId,
  capability,
  fetchImpl = fetch,
  signal,
) {
  const base = loopbackBase(apiBase);
  requireUuid(hypothesisId, "hypothesis_id");
  requireCapability(capability);
  const response = await fetchImpl(
    `${base}/v1/identity-hypotheses/${encodeURIComponent(hypothesisId)}`,
    {
      headers: { Accept: "application/json", [CAPABILITY_HEADER]: capability },
      signal,
    },
  );
  return validateWorkspace(await responseJson(response));
}

export async function submitIdentityReview(
  apiBase,
  hypothesisId,
  capability,
  command,
  fetchImpl = fetch,
  signal,
) {
  const base = loopbackBase(apiBase);
  requireUuid(hypothesisId, "hypothesis_id");
  requireCapability(capability);
  validateResolutionCommand(command);
  const body = {
    resolution_id: command.resolution_id,
    resolution_event_id: command.resolution_event_id,
    outcome: command.outcome,
    reason: command.reason,
  };
  if (command.outcome === "MERGE_EXISTING_ENTITY") {
    body.candidate_entity_id = command.candidate_entity_id;
  }
  const response = await fetchImpl(
    `${base}/v1/identity-hypotheses/${encodeURIComponent(hypothesisId)}:review`,
    {
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
        [CAPABILITY_HEADER]: capability,
      },
      body: JSON.stringify(body),
      signal,
    },
  );
  return validateWriteResponse(
    await responseJson(response),
    "REVIEW",
    command.resolution_id,
  );
}

function validateReversalCommand(command) {
  if (!command || typeof command !== "object" || Array.isArray(command)) {
    throw new Error("Identity reversal command must be an object.");
  }
  requireUuid(command.split_id, "split_id");
  requireUuid(command.compensation_event_id, "compensation_event_id");
  return command;
}

export async function reverseIdentityMerge(
  apiBase,
  mergeId,
  capability,
  command,
  fetchImpl = fetch,
  signal,
) {
  const base = loopbackBase(apiBase);
  requireUuid(mergeId, "merge_id");
  requireCapability(capability);
  validateReversalCommand(command);
  const response = await fetchImpl(
    `${base}/v1/entity-merges/${encodeURIComponent(mergeId)}:reverse`,
    {
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
        [CAPABILITY_HEADER]: capability,
      },
      body: JSON.stringify({
        split_id: command.split_id,
        compensation_event_id: command.compensation_event_id,
      }),
      signal,
    },
  );
  return validateWriteResponse(
    await responseJson(response),
    "REVERSE_MERGE",
    command.split_id,
  );
}

export function renderIdentityReceipt(payload) {
  validateWorkspace(payload);
  const { hypothesis, merge, receipt, resolution, split } = payload;
  if (receipt === null)
    throw new Error("Identity response has no canonical receipt.");
  const linked = [
    ["Record", receipt.record_id],
    ["Resolution", resolution?.resolution_id],
    ["Resolution Event", resolution?.resolution_event_id],
    ["Hypothesis", hypothesis.hypothesis_id],
    ["Observed Entity", hypothesis.observed_entity_id],
    ["Candidate Entity", resolution?.candidate_entity_id],
    ["Merge", merge?.merge_id],
    ["Split", split?.split_id],
    ["Compensation Event", split?.source_event_id],
  ].filter(([, value]) => value != null);
  return `<section class="memory-section identity-receipt" aria-labelledby="identity-receipt-title">
    <header class="section-heading"><div><p class="kicker">IDENTITY / HUMAN REVIEW RECEIPT</p><h2 id="identity-receipt-title">${escapeHtml(receipt.operation.replaceAll("_", " "))}</h2></div><code class="status-chip">${escapeHtml(receipt.disposition)}</code></header>
    <p><code>authority_evaluated: false</code></p>
    <dl class="detail-grid">${linked.map(([label, value]) => `<div><dt>${escapeHtml(label)}</dt><dd><code>${escapeHtml(value)}</code></dd></div>`).join("")}</dl>
  </section>`;
}

function candidateItem(candidate) {
  if (candidate.kind === "NEW_ENTITY") {
    return `<li><article><strong>NEW ENTITY</strong><span>Probability <code>${escapeHtml(candidate.probability)}</code></span></article></li>`;
  }
  return `<li><article><strong>Known Entity</strong><a href="../entities/?id=${encodeURIComponent(candidate.entity_id)}"><code>${escapeHtml(candidate.entity_id)}</code></a><span>Probability <code>${escapeHtml(candidate.probability)}</code></span></article></li>`;
}

export function renderMergeCandidateOptions(payload) {
  validateWorkspace(payload);
  const known = payload.hypothesis.candidates.filter(
    ({ kind }) => kind === "ENTITY",
  );
  return known
    .map(
      (candidate) =>
        `<label><input type="radio" name="merge-candidate" value="${escapeHtml(candidate.entity_id)}" /> <code>${escapeHtml(candidate.entity_id)}</code> · probability ${escapeHtml(candidate.probability)}</label>`,
    )
    .join("");
}

export function canReverseHumanMerge(payload) {
  validateWorkspace(payload);
  return Boolean(
    payload.resolution &&
      payload.merge?.decision_basis === "HUMAN" &&
      payload.merge.resolution_id === payload.resolution.resolution_id &&
      payload.split === null,
  );
}

export function identityControlAvailability(payload, busy = false) {
  if (payload !== null) validateWorkspace(payload);
  const reversible = payload !== null && canReverseHumanMerge(payload);
  return {
    reviewDisabled:
      busy ||
      payload === null ||
      payload.resolution !== null ||
      payload.merge !== null,
    reverseVisible: reversible,
    reverseDisabled: busy || !reversible,
  };
}

function renderResolutionState(resolution) {
  if (resolution === null)
    return '<p class="quiet">No human review recorded.</p>';
  const candidate = resolution.candidate_entity_id
    ? `<div><dt>Candidate Entity</dt><dd><a href="../entities/?id=${encodeURIComponent(resolution.candidate_entity_id)}"><code>${escapeHtml(resolution.candidate_entity_id)}</code></a></dd></div>`
    : "";
  return `<dl class="detail-grid"><div><dt>Outcome</dt><dd><code>${escapeHtml(resolution.outcome)}</code></dd></div><div><dt>Resolution</dt><dd><code>${escapeHtml(resolution.resolution_id)}</code></dd></div><div><dt>Resolution Event</dt><dd><a href="../events/?event_id=${encodeURIComponent(resolution.resolution_event_id)}"><code>${escapeHtml(resolution.resolution_event_id)}</code></a></dd></div>${candidate}<div><dt>Actor</dt><dd><code>${escapeHtml(resolution.actor_id)}</code></dd></div><div><dt>Recorded at</dt><dd><code>${escapeHtml(resolution.recorded_at)}</code></dd></div></dl><p>${escapeHtml(resolution.reason)}</p>`;
}

function renderMergeState(merge) {
  if (merge === null) return '<p class="quiet">No merge recorded.</p>';
  return `<dl class="detail-grid"><div><dt>Merge</dt><dd><code>${escapeHtml(merge.merge_id)}</code></dd></div><div><dt>Decision basis</dt><dd><code>${escapeHtml(merge.decision_basis)}</code></dd></div><div><dt>Resolution</dt><dd><code>${escapeHtml(merge.resolution_id ?? "Not a human resolution")}</code></dd></div><div><dt>Target Entity</dt><dd><a href="../entities/?id=${encodeURIComponent(merge.target_entity_id)}"><code>${escapeHtml(merge.target_entity_id)}</code></a></dd></div><div><dt>Source Event</dt><dd><a href="../events/?event_id=${encodeURIComponent(merge.source_event_id)}"><code>${escapeHtml(merge.source_event_id)}</code></a></dd></div><div><dt>Recorded candidate probability</dt><dd><code>${escapeHtml(merge.confidence)}</code></dd></div><div><dt>Sources</dt><dd>${merge.source_entity_ids.map((id) => `<code>${escapeHtml(id)}</code>`).join(" ")}</dd></div><div><dt>Affected Claims</dt><dd>${merge.affected_claim_ids.map((id) => `<a href="../claims/?id=${encodeURIComponent(id)}"><code>${escapeHtml(id)}</code></a>`).join(" ")}</dd></div></dl>`;
}

function renderSplitState(split, merge) {
  if (split === null) {
    return merge === null
      ? '<p class="quiet">No merge exists to reverse.</p>'
      : merge.decision_basis === "HUMAN"
        ? '<p class="quiet">This human merge has no compensating split.</p>'
        : '<p class="quiet">Automatic-policy merges are not reversible through the human review control.</p>';
  }
  return `<dl class="detail-grid"><div><dt>Split</dt><dd><code>${escapeHtml(split.split_id)}</code></dd></div><div><dt>Compensates merge</dt><dd><code>${escapeHtml(split.compensates_merge_id)}</code></dd></div><div><dt>Compensation Event</dt><dd><a href="../events/?event_id=${encodeURIComponent(split.source_event_id)}"><code>${escapeHtml(split.source_event_id)}</code></a></dd></div><div><dt>Source Entity</dt><dd><code>${escapeHtml(split.source_entity_id)}</code></dd></div><div><dt>Restored Entities</dt><dd>${split.target_entity_ids.map((id) => `<a href="../entities/?id=${encodeURIComponent(id)}"><code>${escapeHtml(id)}</code></a>`).join(" ")}</dd></div><div><dt>Recorded at</dt><dd><code>${escapeHtml(split.recorded_at)}</code></dd></div></dl>`;
}

export function renderIdentityWorkflow(payload) {
  validateWorkspace(payload);
  const { hypothesis, merge, receipt, resolution, split } = payload;
  return `<article class="memory-document identity-document">
    <aside class="authority-notice"><strong>DRAFT LOCAL CAPABILITY / NOT AUTHORITY</strong><span><code>authority_evaluated: false</code></span></aside>
    <section class="memory-section" aria-labelledby="hypothesis-title">
      <header class="section-heading"><div><p class="kicker">IDENTITY / IMMUTABLE HYPOTHESIS</p><h2 id="hypothesis-title">Hypothesis status: ${escapeHtml(hypothesis.status)}</h2></div><code class="status-chip">${escapeHtml(hypothesis.status)}</code></header>
      <dl class="detail-grid"><div><dt>Hypothesis</dt><dd><code>${escapeHtml(hypothesis.hypothesis_id)}</code></dd></div><div><dt>Observed Entity</dt><dd><a href="../entities/?id=${encodeURIComponent(hypothesis.observed_entity_id)}"><code>${escapeHtml(hypothesis.observed_entity_id)}</code></a></dd></div><div><dt>Observation Event</dt><dd><a href="../events/?event_id=${encodeURIComponent(hypothesis.observation_event_id)}"><code>${escapeHtml(hypothesis.observation_event_id)}</code></a></dd></div><div><dt>Proposed by actor</dt><dd><code>${escapeHtml(hypothesis.proposed_by_actor_id)}</code></dd></div><div><dt>Recorded at</dt><dd><code>${escapeHtml(hypothesis.recorded_at)}</code></dd></div><div><dt>Immutable</dt><dd><code>true</code></dd></div></dl>
      <h3>Every candidate</h3><ol class="card-list">${hypothesis.candidates.map(candidateItem).join("")}</ol>
      <h3>Evidence segment IDs</h3><ul class="id-list">${hypothesis.evidence_segment_ids.map((id) => `<li><code>${escapeHtml(id)}</code></li>`).join("")}</ul>
    </section>
    <section class="memory-section" aria-labelledby="review-title">
      <header class="section-heading"><div><p class="kicker">IDENTITY / HUMAN REVIEW</p><h2 id="review-title">Current review outcome</h2></div><p>The immutable hypothesis remains visible.</p></header>${renderResolutionState(resolution)}
      <h3>Merge lineage</h3>${renderMergeState(merge)}
      <h3>Compensating history</h3>${renderSplitState(split, merge)}
      <h3>Latest canonical receipt</h3>${receipt === null ? '<p class="quiet">No operation receipt returned.</p>' : `<dl class="detail-grid"><div><dt>Operation</dt><dd><code>${escapeHtml(receipt.operation.replaceAll("_", " "))}</code></dd></div><div><dt>Disposition</dt><dd><code>${escapeHtml(receipt.disposition)}</code></dd></div><div><dt>Record</dt><dd><code>${escapeHtml(receipt.record_id)}</code></dd></div></dl>`}
    </section>
  </article>`;
}

function stateCard(title, detail, tone = "") {
  return `<div class="state-card"${tone ? ` data-tone="${escapeHtml(tone)}"` : ""}><strong>${escapeHtml(title)}</strong><span>${escapeHtml(detail)}</span></div>`;
}

export function setupIdentityWorkflow(
  documentRef = document,
  fetchImpl = fetch,
) {
  const queryForm = documentRef.querySelector("#identity-query-form");
  if (!queryForm) return;
  const apiBase = documentRef.querySelector("#api-base");
  const capability = documentRef.querySelector("#identity-capability");
  const hypothesisId = documentRef.querySelector("#hypothesis-id");
  const status = documentRef.querySelector("#identity-status");
  const results = documentRef.querySelector("#identity-results");
  const reviewForm = documentRef.querySelector("#identity-review-form");
  const reviewFields = documentRef.querySelector("#identity-review-fields");
  const candidateOptions = documentRef.querySelector(
    "#merge-candidate-options",
  );
  const receiptResults = documentRef.querySelector("#identity-receipt-results");
  const reversePanel = documentRef.querySelector("#reverse-merge-panel");
  const reverseForm = documentRef.querySelector("#reverse-merge-form");
  const reverseFields = documentRef.querySelector("#reverse-merge-fields");
  const requests = createLatestRequestGate();
  let current = null;
  let abortController = null;

  function setStatus(message, tone = "") {
    status.textContent = message;
    status.dataset.tone = tone;
  }

  function updateAvailability(busy = false) {
    const availability = identityControlAvailability(current, busy);
    for (const control of queryForm.elements) control.disabled = busy;
    reviewFields.disabled = availability.reviewDisabled;
    reversePanel.hidden = !availability.reverseVisible;
    reverseFields.disabled = availability.reverseDisabled;
    results.setAttribute("aria-busy", String(busy));
    receiptResults.setAttribute("aria-busy", String(busy));
    queryForm.setAttribute("aria-busy", String(busy));
  }

  function showPayload(payload) {
    current = payload;
    results.innerHTML = renderIdentityWorkflow(payload);
    candidateOptions.innerHTML = `<legend>Known Entity candidate</legend>${renderMergeCandidateOptions(payload) || '<p class="quiet">No known Entity candidates returned.</p>'}`;
    if (payload.receipt) {
      receiptResults.innerHTML = renderIdentityReceipt(payload);
      receiptResults.focus();
    }
    updateAvailability(false);
    results.focus();
  }

  async function runRequest(work, loadingMessage) {
    const sequence = requests.next();
    abortController?.abort();
    const controller = new AbortController();
    abortController = controller;
    updateAvailability(true);
    setStatus(loadingMessage);
    try {
      const payload = await work(controller.signal);
      if (!requests.isCurrent(sequence)) return;
      showPayload(payload);
      setStatus(
        `Loaded immutable hypothesis ${payload.hypothesis.hypothesis_id}.`,
        "success",
      );
    } catch (error) {
      if (!requests.isCurrent(sequence) || error?.name === "AbortError") return;
      receiptResults.innerHTML = stateCard(
        "Identity workflow unavailable",
        error.message,
        "error",
      );
      setStatus(error.message, "error");
    } finally {
      if (requests.isCurrent(sequence)) {
        abortController = null;
        updateAvailability(false);
      }
    }
  }

  queryForm.addEventListener("submit", (event) => {
    event.preventDefault();
    runRequest(
      (signal) =>
        openIdentityHypothesis(
          apiBase.value,
          hypothesisId.value,
          capability.value,
          fetchImpl,
          signal,
        ),
      "Loading immutable identity hypothesis…",
    );
  });

  reviewForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const outcome = event.submitter?.value;
    const candidate = candidateOptions.querySelector(
      'input[name="merge-candidate"]:checked',
    );
    const command = {
      resolution_id: documentRef.querySelector("#resolution-id").value,
      resolution_event_id: documentRef.querySelector("#resolution-event-id")
        .value,
      outcome,
      reason: documentRef.querySelector("#identity-reason").value,
    };
    if (outcome === "MERGE_EXISTING_ENTITY") {
      command.candidate_entity_id = candidate?.value;
    }
    runRequest(
      (signal) =>
        submitIdentityReview(
          apiBase.value,
          current?.hypothesis.hypothesis_id,
          capability.value,
          command,
          fetchImpl,
          signal,
        ),
      "Appending explicit human identity review…",
    );
  });

  reverseForm.addEventListener("submit", (event) => {
    event.preventDefault();
    const mergeId =
      current && canReverseHumanMerge(current) ? current.merge.merge_id : null;
    runRequest(
      (signal) =>
        reverseIdentityMerge(
          apiBase.value,
          mergeId,
          capability.value,
          {
            split_id: documentRef.querySelector("#split-id").value,
            compensation_event_id: documentRef.querySelector(
              "#compensation-event-id",
            ).value,
          },
          fetchImpl,
          signal,
        ),
      "Appending exact compensating split…",
    );
  });

  for (const input of queryForm.elements) {
    input.addEventListener("input", () => {
      abortController?.abort();
      abortController = null;
      requests.next();
      current = null;
      updateAvailability(false);
      setStatus("Query changed. Load the exact hypothesis again.");
    });
  }

  const query = new URLSearchParams(globalThis.location?.search || "");
  hypothesisId.value = query.get("id") || "";
  updateAvailability(false);
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#identity-query-form")
) {
  setupIdentityWorkflow();
}
