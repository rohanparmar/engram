const CONTRACT = "engram.inspector-model-proposal/draft-v1";
const ACCESS = "engram.local-memory-inspector-capability/v1";
const RUN_CONTRACT = "engram.model-proposal-run/v1";
const OUTPUT_CONTRACT = "engram.vlm-proposal-batch/v1";
const EVENT_SCHEMA = "draft-0001";
const PROPOSED_CLAIM_TOKEN = "PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED";
const NO_CANDIDATE_TOKEN = "NO_CANDIDATE_CLAIMS";
const QUARANTINED_TOKEN = "QUARANTINED_NO_CLAIM";
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SHA256 = /^[0-9a-f]{64}$/;
const TRACE_ID = /^[0-9a-f]{32}$/;
const UNSIGNED_DECIMAL = /^(?:0|[1-9][0-9]{0,19})$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]{0,20})$/;
const LOCAL_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const PRINTABLE_ASCII = /^[\x20-\x7e]+$/;
const BOUNDED_ASCII = /^[\x20-\x7e]*$/;
const UINT64_MAX = 18_446_744_073_709_551_615n;
const TIMESTAMP_MIN_NS = -62_135_596_800_000_000_000n;
const TIMESTAMP_MAX_NS = 253_402_300_799_999_999_999n;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const DISPOSITIONS = new Set([
  "PROPOSED",
  "QUARANTINED_CALIBRATION_DOMAIN",
  "QUARANTINED_PRIVACY_DOMAIN",
]);
const PRIVACY_CLASSES = new Set([
  "PUBLIC",
  "SITE_INTERNAL",
  "PERSONAL",
  "SENSITIVE_PERSONAL",
  "RESTRICTED_OPERATIONAL",
  "SAFETY_CRITICAL",
]);

function object(value, label) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${label} must be an object.`);
  }
  return value;
}

function exactKeys(value, expected, label) {
  const actual = Object.keys(object(value, label)).sort();
  const wanted = [...expected].sort();
  if (
    actual.length !== wanted.length ||
    actual.some((key, index) => key !== wanted[index])
  ) {
    throw new Error(`${label} has unexpected fields.`);
  }
}

function string(value, label, maximum = 256) {
  if (
    typeof value !== "string" ||
    value.length === 0 ||
    value.trim() !== value ||
    !PRINTABLE_ASCII.test(value) ||
    new TextEncoder().encode(value).byteLength > maximum
  ) {
    throw new Error(`${label} must be bounded printable ASCII.`);
  }
  return value;
}

function uuid(value, label) {
  if (typeof value !== "string" || !UUID_V7.test(value)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return value;
}

function digest(value, label, algorithm = "SHA-256") {
  if (typeof value !== "string" || !SHA256.test(value)) {
    throw new Error(`${label} must be lowercase ${algorithm}.`);
  }
  return value;
}

function blake3(value, label) {
  return digest(value, label, "BLAKE3-256");
}

function uint64(value, label) {
  if (
    typeof value !== "string" ||
    !UNSIGNED_DECIMAL.test(value) ||
    BigInt(value) > UINT64_MAX
  ) {
    throw new Error(`${label} must be an exact uint64 decimal string.`);
  }
  return value;
}

function exactNanoseconds(value, label) {
  if (
    typeof value !== "string" ||
    !SIGNED_DECIMAL.test(value) ||
    BigInt(value) < TIMESTAMP_MIN_NS ||
    BigInt(value) > TIMESTAMP_MAX_NS
  ) {
    throw new Error(`${label} must be canonical exact nanoseconds.`);
  }
  return value;
}

function boundedJsonObject(value, label) {
  object(value, label);
  if (
    Object.keys(value).length > 256 ||
    new TextEncoder().encode(JSON.stringify(value)).byteLength > 4096
  ) {
    throw new Error(`${label} exceeds its bounded JSON receipt.`);
  }
  return value;
}

function validateTruthBoundary(value, disposition, claimCount) {
  exactKeys(
    value,
    [
      "model_output_kind",
      "belief_status",
      "claim_materialization",
      "direct_belief_materialization_allowed",
    ],
    "truth_boundary",
  );
  const expectedMaterialization =
    disposition !== "PROPOSED"
      ? QUARANTINED_TOKEN
      : claimCount === 0
        ? NO_CANDIDATE_TOKEN
        : PROPOSED_CLAIM_TOKEN;
  if (
    value.model_output_kind !== "PROPOSAL" ||
    value.belief_status !== "NOT_A_BELIEF" ||
    value.claim_materialization !== expectedMaterialization ||
    value.direct_belief_materialization_allowed !== false
  ) {
    throw new Error("Proposal versus Belief truth boundary is invalid.");
  }
}

function validateRun(value) {
  exactKeys(
    value,
    [
      "event_id",
      "source_actor_id",
      "observed_at_ns",
      "recorded_at_ns",
      "trace_id",
      "content_blake3",
      "input_sha256",
      "privacy_class",
    ],
    "run",
  );
  uuid(value.event_id, "run.event_id");
  uuid(value.source_actor_id, "run.source_actor_id");
  exactNanoseconds(value.observed_at_ns, "run.observed_at_ns");
  exactNanoseconds(value.recorded_at_ns, "run.recorded_at_ns");
  if (!TRACE_ID.test(value.trace_id))
    throw new Error("run.trace_id is invalid.");
  blake3(value.content_blake3, "run.content_blake3");
  digest(value.input_sha256, "run.input_sha256");
  if (!PRIVACY_CLASSES.has(value.privacy_class)) {
    throw new Error("run.privacy_class is invalid.");
  }
}

function validateModel(value) {
  exactKeys(
    value,
    [
      "registry_id",
      "model_id",
      "version",
      "model_sha256",
      "vision_projector_sha256",
      "content_sha256",
      "serving_runtime",
      "calibration_domain",
    ],
    "model",
  );
  uuid(value.registry_id, "model.registry_id");
  string(value.model_id, "model.model_id");
  string(value.version, "model.version");
  digest(value.model_sha256, "model.model_sha256");
  digest(value.vision_projector_sha256, "model.vision_projector_sha256");
  digest(value.content_sha256, "model.content_sha256");
  string(value.serving_runtime, "model.serving_runtime");
  string(value.calibration_domain, "model.calibration_domain", 128);
}

function validatePrompt(value) {
  exactKeys(
    value,
    [
      "run_contract_version",
      "output_contract_version",
      "event_schema_version",
      "template_id",
      "prompt_sha256",
      "schema_sha256",
      "sampling_parameters",
    ],
    "prompt",
  );
  string(value.template_id, "prompt.template_id");
  if (
    value.run_contract_version !== RUN_CONTRACT ||
    value.output_contract_version !== OUTPUT_CONTRACT ||
    value.event_schema_version !== EVENT_SCHEMA
  ) {
    throw new Error("Prompt contract constants are invalid.");
  }
  digest(value.prompt_sha256, "prompt.prompt_sha256");
  digest(value.schema_sha256, "prompt.schema_sha256");
  boundedJsonObject(value.sampling_parameters, "prompt.sampling_parameters");
}

function validateRegion(value, label) {
  exactKeys(value, ["x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"], label);
  for (const field of ["x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"]) {
    if (
      !Number.isInteger(value[field]) ||
      value[field] < 0 ||
      value[field] > 1_000_000
    ) {
      throw new Error(`${label}.${field} must be integer parts-per-million.`);
    }
  }
  if (
    value.x_min_ppm !== 0 ||
    value.y_min_ppm !== 0 ||
    value.x_max_ppm !== 1_000_000 ||
    value.y_max_ppm !== 1_000_000
  ) {
    throw new Error(`${label} must be the exact full-frame region.`);
  }
}

function validateOutput(value) {
  exactKeys(value, ["sha256", "claims"], "output");
  digest(value.sha256, "output.sha256");
  if (!Array.isArray(value.claims) || value.claims.length > 1) {
    throw new Error("output.claims must contain at most one bounded proposal.");
  }
  value.claims.forEach((claim, index) => {
    const label = `output.claims[${index}]`;
    exactKeys(
      claim,
      [
        "subject_entity_id",
        "predicate",
        "object_entity_id",
        "confidence_ppm",
        "alternatives",
        "evidence_region",
        "status",
      ],
      label,
    );
    uuid(claim.subject_entity_id, `${label}.subject_entity_id`);
    string(claim.predicate, `${label}.predicate`);
    uuid(claim.object_entity_id, `${label}.object_entity_id`);
    if (
      claim.subject_entity_id === claim.object_entity_id ||
      !Number.isInteger(claim.confidence_ppm) ||
      claim.confidence_ppm < 0 ||
      claim.confidence_ppm > 1_000_000 ||
      claim.status !== "PROPOSED"
    ) {
      throw new Error(`${label} is not a bounded PROPOSED assertion.`);
    }
    if (!Array.isArray(claim.alternatives) || claim.alternatives.length !== 0) {
      throw new Error(
        `${label}.alternatives must be empty in the current bounded model profile.`,
      );
    }
    claim.alternatives.forEach((alternative, alternativeIndex) => {
      const alternativeLabel = `${label}.alternatives[${alternativeIndex}]`;
      exactKeys(
        alternative,
        ["object_entity_id", "confidence_ppm"],
        alternativeLabel,
      );
      uuid(
        alternative.object_entity_id,
        `${alternativeLabel}.object_entity_id`,
      );
      if (
        !Number.isInteger(alternative.confidence_ppm) ||
        alternative.confidence_ppm < 0 ||
        alternative.confidence_ppm > 1_000_000
      ) {
        throw new Error(`${alternativeLabel}.confidence_ppm is invalid.`);
      }
    });
    validateRegion(claim.evidence_region, `${label}.evidence_region`);
  });
}

function validateEvidence(value) {
  exactKeys(
    value,
    [
      "event_id",
      "reference_ordinal",
      "evidence_id",
      "start_time_ns",
      "end_time_ns",
      "frame_start",
      "frame_end",
      "coordinate_frame",
      "channel_or_topic",
      "transcript_span",
      "exact_mcap_available",
      "rerun_available",
    ],
    "evidence",
  );
  uuid(value.event_id, "evidence.event_id");
  uuid(value.evidence_id, "evidence.evidence_id");
  if (
    !Number.isInteger(value.reference_ordinal) ||
    value.reference_ordinal < 0 ||
    value.reference_ordinal > 255
  ) {
    throw new Error("evidence.reference_ordinal is invalid.");
  }
  if (value.start_time_ns === null) {
    if (value.end_time_ns !== null) {
      throw new Error("evidence.end_time_ns requires start_time_ns.");
    }
  } else {
    exactNanoseconds(value.start_time_ns, "evidence.start_time_ns");
    if (value.end_time_ns !== null) {
      exactNanoseconds(value.end_time_ns, "evidence.end_time_ns");
      if (BigInt(value.end_time_ns) < BigInt(value.start_time_ns)) {
        throw new Error("Evidence time window is out of order.");
      }
    }
  }
  if (value.frame_start === null) {
    if (value.frame_end !== null) {
      throw new Error("evidence.frame_end requires frame_start.");
    }
  } else {
    uint64(value.frame_start, "evidence.frame_start");
    if (value.frame_end !== null) {
      uint64(value.frame_end, "evidence.frame_end");
      if (BigInt(value.frame_end) < BigInt(value.frame_start)) {
        throw new Error("Evidence frame window is out of order.");
      }
    }
  }
  boundedAscii(value.coordinate_frame, "evidence.coordinate_frame");
  boundedAscii(value.channel_or_topic, "evidence.channel_or_topic");
  if (value.transcript_span !== "")
    string(value.transcript_span, "evidence.transcript_span", 4096);
  if (
    typeof value.exact_mcap_available !== "boolean" ||
    typeof value.rerun_available !== "boolean"
  ) {
    throw new Error("Evidence availability flags must be boolean.");
  }
}

function boundedAscii(value, label, maximum = 256) {
  if (
    typeof value !== "string" ||
    !BOUNDED_ASCII.test(value) ||
    new TextEncoder().encode(value).byteLength > maximum
  ) {
    throw new Error(`${label} must be bounded printable ASCII.`);
  }
  return value;
}

function validateUsage(value) {
  exactKeys(
    value,
    [
      "prompt_tokens",
      "completion_tokens",
      "media_units",
      "latency_us",
      "cost_microusd",
      "cache_status",
    ],
    "usage",
  );
  for (const field of [
    "prompt_tokens",
    "completion_tokens",
    "media_units",
    "latency_us",
    "cost_microusd",
  ]) {
    uint64(value[field], `usage.${field}`);
  }
  string(value.cache_status, "usage.cache_status", 32);
}

export function validateModelProposal(value) {
  exactKeys(
    value,
    [
      "contract_version",
      "authority_evaluated",
      "access_profile",
      "receipt_authority",
      "truth_boundary",
      "durable_disposition",
      "run",
      "model",
      "prompt",
      "output",
      "evidence",
      "usage",
      "safety_filters",
      "policy",
    ],
    "model proposal response",
  );
  if (
    value.contract_version !== CONTRACT ||
    value.authority_evaluated !== false ||
    value.access_profile !== ACCESS ||
    value.receipt_authority !== "LOCAL_DEVELOPMENT_ONLY" ||
    !DISPOSITIONS.has(value.durable_disposition)
  ) {
    throw new Error("Model proposal response authority contract is invalid.");
  }
  validateRun(value.run);
  validateModel(value.model);
  validatePrompt(value.prompt);
  validateOutput(value.output);
  validateTruthBoundary(
    value.truth_boundary,
    value.durable_disposition,
    value.output.claims.length,
  );
  validateEvidence(value.evidence);
  validateUsage(value.usage);
  boundedJsonObject(value.safety_filters, "safety_filters");
  exactKeys(value.policy, ["epoch", "sha256"], "policy");
  if (uint64(value.policy.epoch, "policy.epoch") === "0") {
    throw new Error("policy.epoch must be positive.");
  }
  digest(value.policy.sha256, "policy.sha256");
  return value;
}

function apiUrl(apiBase, eventId) {
  const url = new URL(String(apiBase).trim());
  if (!new Set(["http:", "https:"]).has(url.protocol)) {
    throw new Error("API base URL must use HTTP or HTTPS.");
  }
  if (url.username || url.password) {
    throw new Error("API base URL must not contain credentials.");
  }
  if (!LOOPBACK_HOSTNAMES.has(url.hostname.toLowerCase())) {
    throw new Error("API base URL must use a literal loopback host.");
  }
  url.pathname = `${url.pathname.replace(/\/$/, "")}/v1/model-proposals/${uuid(eventId, "Model-run Event ID")}`;
  url.search = "";
  url.hash = "";
  return url;
}

export async function loadModelProposal(
  apiBase,
  capability,
  eventId,
  fetchImpl = fetch,
) {
  if (typeof capability !== "string" || !LOCAL_CAPABILITY.test(capability)) {
    throw new Error(
      "Memory capability must be 32 to 256 printable ASCII bytes.",
    );
  }
  const response = await fetchImpl(apiUrl(apiBase, eventId).toString(), {
    method: "GET",
    headers: {
      Accept: "application/json",
      "X-Engram-Memory-Capability": capability,
    },
  });
  const payload = await response.json();
  if (!response.ok) {
    throw new Error(
      payload?.error?.message ||
        `Model proposal request failed with HTTP ${response.status}.`,
    );
  }
  const receipt = validateModelProposal(payload);
  if (receipt.run.event_id !== eventId) {
    throw new Error(
      "run.event_id does not match requested Model-run Event ID.",
    );
  }
  return receipt;
}

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function formatCount(value) {
  return BigInt(value).toLocaleString("en-US");
}

function field(label, value, className = "") {
  return `<div class="trace-field ${className}"><dt>${escapeHtml(label)}</dt><dd>${escapeHtml(value)}</dd></div>`;
}

function digestField(label, value) {
  return field(label, value, "digest-field");
}

function confidence(value) {
  return `${(value / 10_000).toFixed(4)}%`;
}

function region(value) {
  const percentage = (coordinate) => `${(coordinate / 10_000).toFixed(2)}%`;
  return `x ${percentage(value.x_min_ppm)}–${percentage(value.x_max_ppm)} · y ${percentage(value.y_min_ppm)}–${percentage(value.y_max_ppm)}`;
}

export function evidenceTargetUrl(value) {
  const receipt = validateModelProposal(value);
  const ordinal = receipt.evidence.exact_mcap_available
    ? `&evidence_ordinal=${receipt.evidence.reference_ordinal}`
    : "";
  return `../events/?event_id=${encodeURIComponent(receipt.evidence.event_id)}${ordinal}`;
}

function renderAlternatives(alternatives) {
  if (!alternatives.length) {
    return '<p class="empty-note">No alternatives returned by this bounded model profile.</p>';
  }
  return `<ol class="alternative-list">${alternatives
    .map(
      (alternative) =>
        `<li><code>${escapeHtml(alternative.object_entity_id)}</code><span>${confidence(alternative.confidence_ppm)}</span></li>`,
    )
    .join("")}</ol>`;
}

function renderClaim(claim, index) {
  return `<article class="proposal-card" aria-labelledby="proposal-${index}-title">
    <header>
      <div>
        <p class="eyebrow">MODEL OUTPUT ${index + 1}</p>
        <h3 id="proposal-${index}-title">${escapeHtml(claim.predicate)}</h3>
      </div>
      <span class="semantic-badge proposed">PROPOSED</span>
    </header>
    <p class="proposition"><code>${escapeHtml(claim.subject_entity_id)}</code><strong>${escapeHtml(claim.predicate)}</strong><code>${escapeHtml(claim.object_entity_id)}</code></p>
    <dl class="trace-grid">
      ${field("Initial confidence", confidence(claim.confidence_ppm))}
      ${field("Evidence region", region(claim.evidence_region))}
    </dl>
    <section aria-label="Model alternatives">
      <h4>Alternatives</h4>
      ${renderAlternatives(claim.alternatives)}
    </section>
  </article>`;
}

function evidenceWindow(receipt) {
  const evidence = receipt.evidence;
  const exactAction = evidence.exact_mcap_available
    ? `<a class="evidence-action" href="${escapeHtml(evidenceTargetUrl(receipt))}">Open exact source Evidence</a>`
    : `<a class="evidence-action secondary" href="${escapeHtml(evidenceTargetUrl(receipt))}">Open signed Evidence reference</a>`;
  return `<article class="evidence-window">
    <header><div><p class="eyebrow">SIGNED SOURCE WINDOW</p><h3>Evidence reference ${evidence.reference_ordinal + 1}</h3></div><span class="availability">${evidence.exact_mcap_available ? "EXACT MCAP AVAILABLE" : "REFERENCE ONLY"}</span></header>
    <dl class="trace-grid">
      ${field("Source Event", evidence.event_id, "digest-field")}
      ${field("Evidence ID", evidence.evidence_id, "digest-field")}
      ${field("Time window", evidence.start_time_ns === null ? "Not bounded" : `${evidence.start_time_ns} → ${evidence.end_time_ns ?? "open"} ns`)}
      ${field("Frame window", evidence.frame_start === null ? "Not bounded" : `${evidence.frame_start} → ${evidence.frame_end ?? "open"}`)}
      ${field("Coordinate frame", evidence.coordinate_frame || "Not declared")}
      ${field("Channel / topic", evidence.channel_or_topic || "Not declared")}
    </dl>
    ${exactAction}
    <p class="receipt-note">The target is the immutable source Event and signed Evidence ordinal. The model region remains visible above; Rerun availability is ${evidence.rerun_available ? "configured" : "not configured"}.</p>
  </article>`;
}

export function renderProposal(value) {
  const receipt = validateModelProposal(value);
  const claims = receipt.output.claims.length
    ? receipt.output.claims.map(renderClaim).join("")
    : `<div class="state-card"><strong>${escapeHtml(receipt.truth_boundary.claim_materialization)}</strong><span>No candidate assertions were returned by this model run.</span></div>`;
  return `<section class="truth-boundary" aria-label="Proposal truth boundary">
      <div><p class="eyebrow">TRUTH BOUNDARY</p><h2>PROPOSED is not BELIEF</h2></div>
      <div class="semantic-pair"><span class="semantic-badge proposed">PROPOSED</span><span aria-hidden="true">≠</span><span class="semantic-badge belief">NOT A BELIEF</span></div>
      <p>No accepted Belief is asserted by this model-run receipt. Direct Belief materialization is forbidden; adjudication is a separate process.</p>
      <p class="disposition">Durable disposition: <strong>${escapeHtml(receipt.durable_disposition)}</strong> · Truth token: <code>${escapeHtml(receipt.truth_boundary.claim_materialization)}</code></p>
    </section>
    <section class="proposal-stack" aria-label="Model proposal output">${claims}</section>
    ${evidenceWindow(receipt)}`;
}

export function renderModelTrace(value) {
  const receipt = validateModelProposal(value);
  return `<article class="model-trace">
    <header>
      <div><p class="eyebrow">EXACT MODEL RUN</p><h2>${escapeHtml(receipt.model.model_id)}</h2><p>${escapeHtml(receipt.model.version)}</p></div>
      <span class="semantic-badge proposed">${escapeHtml(receipt.durable_disposition)}</span>
    </header>
    <section aria-labelledby="identity-title"><h3 id="identity-title">Identity and runtime</h3><dl class="trace-grid">
      ${field("Registry ID", receipt.model.registry_id, "digest-field")}
      ${field("Serving runtime", receipt.model.serving_runtime)}
      ${field("Calibration domain", receipt.model.calibration_domain)}
      ${field("Privacy class", receipt.run.privacy_class)}
      ${digestField("Model SHA-256", receipt.model.model_sha256)}
      ${digestField("Vision projector SHA-256", receipt.model.vision_projector_sha256)}
      ${digestField("Artifact-set SHA-256", receipt.model.content_sha256)}
    </dl></section>
    <section aria-labelledby="prompt-title"><h3 id="prompt-title">Prompt and schema</h3><dl class="trace-grid">
      ${field("Prompt template", receipt.prompt.template_id)}
      ${field("Run contract", receipt.prompt.run_contract_version)}
      ${field("Output contract", receipt.prompt.output_contract_version)}
      ${field("Event schema version", receipt.prompt.event_schema_version)}
      ${digestField("Prompt SHA-256", receipt.prompt.prompt_sha256)}
      ${digestField("Schema SHA-256", receipt.prompt.schema_sha256)}
      ${field("Sampling", JSON.stringify(receipt.prompt.sampling_parameters))}
    </dl></section>
    <section aria-labelledby="usage-title"><h3 id="usage-title">Usage and execution</h3><dl class="trace-grid">
      ${field("Tokens", `${formatCount(receipt.usage.prompt_tokens)} prompt · ${formatCount(receipt.usage.completion_tokens)} completion`)}
      ${field("Media units", formatCount(receipt.usage.media_units))}
      ${field("Latency", `${formatCount(receipt.usage.latency_us)} µs`)}
      ${field("Cost", `${formatCount(receipt.usage.cost_microusd)} µUSD`)}
      ${field("Cache", receipt.usage.cache_status)}
      ${field("Safety filters", JSON.stringify(receipt.safety_filters))}
    </dl></section>
    <section aria-labelledby="receipt-title"><h3 id="receipt-title">Immutable receipt</h3><dl class="trace-grid">
      ${field("Model-run Event", receipt.run.event_id, "digest-field")}
      ${field("Actor", receipt.run.source_actor_id, "digest-field")}
      ${field("Observed", `${receipt.run.observed_at_ns} ns`)}
      ${field("Recorded", `${receipt.run.recorded_at_ns} ns`)}
      ${field("Trace ID", receipt.run.trace_id, "digest-field")}
      ${digestField("Event content BLAKE3-256", receipt.run.content_blake3)}
      ${digestField("Input SHA-256", receipt.run.input_sha256)}
      ${digestField("Output SHA-256", receipt.output.sha256)}
      ${field("Domain policy epoch", receipt.policy.epoch)}
      ${digestField("Domain policy SHA-256", receipt.policy.sha256)}
      ${field("Truth token", receipt.truth_boundary.claim_materialization)}
    </dl></section>
  </article>`;
}

function setStatus(element, message, kind = "") {
  element.textContent = message;
  element.dataset.kind = kind;
}

export function clearReceipt(element) {
  element.innerHTML = "";
}

function initialEventId() {
  const values = new URLSearchParams(window.location.search).getAll("event_id");
  if (values.length > 1 || (values.length === 1 && !UUID_V7.test(values[0]))) {
    throw new Error("event_id query must be one canonical UUIDv7.");
  }
  return values[0] ?? "";
}

function init() {
  const form = document.querySelector("#model-proposal-form");
  if (!form) return;
  const apiBase = document.querySelector("#api-base");
  const capability = document.querySelector("#memory-capability");
  const eventId = document.querySelector("#model-event-id");
  const status = document.querySelector("#model-proposal-status");
  const results = document.querySelector("#model-proposal-results");
  const view = document.body.dataset.modelProposalView;
  try {
    eventId.value = initialEventId();
  } catch (error) {
    setStatus(status, error.message, "error");
  }
  let requestSequence = 0;
  const clearStaleReceipt = () => {
    requestSequence += 1;
    clearReceipt(results);
    form.setAttribute("aria-busy", "false");
    results.setAttribute("aria-busy", "false");
  };
  for (const input of [apiBase, capability, eventId]) {
    input.addEventListener("input", clearStaleReceipt);
    input.addEventListener("change", clearStaleReceipt);
  }
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    clearReceipt(results);
    const current = ++requestSequence;
    form.setAttribute("aria-busy", "true");
    results.setAttribute("aria-busy", "true");
    setStatus(status, "Loading exact admitted model-run receipt…");
    try {
      const receipt = await loadModelProposal(
        apiBase.value,
        capability.value,
        eventId.value,
      );
      if (current !== requestSequence) return;
      results.innerHTML =
        view === "models" ? renderModelTrace(receipt) : renderProposal(receipt);
      setStatus(
        status,
        view === "models"
          ? "Exact model trace loaded."
          : "Proposal loaded with its truth boundary and Evidence target.",
        "success",
      );
      results.focus();
    } catch (error) {
      if (current !== requestSequence) return;
      results.innerHTML = `<div class="state-card error"><strong>Unable to load model run</strong><span>${escapeHtml(error.message)}</span></div>`;
      setStatus(status, error.message, "error");
    } finally {
      if (current === requestSequence) {
        form.setAttribute("aria-busy", "false");
        results.setAttribute("aria-busy", "false");
      }
    }
  });
}

if (typeof document !== "undefined") init();
