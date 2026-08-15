const UNSIGNED_DECIMAL = /^[0-9]+$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const CANONICAL_UUID =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const HEX_32_BYTES = /^[0-9a-f]{64}$/;
const LOCAL_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const TIMELINE_MODES = new Set(["observed", "record"]);
const REPLAY_PROFILE = "engram.event-replay/draft-m1-008-v1";
const TIMELINE_AUTHORIZATION_PROFILE =
  "engram.local-event-timeline-capability/v1";
const EVENT_DETAIL_CONTRACT = "engram.inspector-event-detail/draft-v1";
const RERUN_OPEN_CONTRACT = "engram.inspector-rerun-open/draft-v1";
const MEMORY_ACCESS_PROFILE = "engram.local-memory-inspector-capability/v1";
const RERUN_ACCESS_PROFILE = "engram.local-evidence-capability/v1";
const RERUN_VIEWER_PROFILE = "engram.rerun-native-loopback-ephemeral/v1";
const RERUN_EVIDENCE_PROFILE = "EXACT_SIGNED_MCAP_RAW_ONLY";
const MAX_TIMELINE_EVENTS = 64;
const MAX_CAUSAL_PARENTS = 256;
const MAX_EVENT_EVIDENCE_REFS = 256;
const MAX_PAGE_EVIDENCE_REFS = 4096;
const MAX_PAIR_DIAGNOSTICS = 2016;
const MIN_TIMESTAMP_NS = -62_135_596_800_000_000_000n;
const MAX_TIMESTAMP_NS = 253_402_300_799_999_999_999n;
const MAX_EVENT_TYPE_BYTES = 1024;
const MAX_CURSOR_BYTES = 8192;
const TIMELINE_CAPABILITY_HEADER = "X-Engram-Timeline-Capability";
const MEMORY_CAPABILITY_HEADER = "X-Engram-Memory-Capability";
const EVIDENCE_CAPABILITY_HEADER = "X-Engram-Evidence-Capability";
const EVIDENCE_SELECTOR_PROFILE = "mcap-log-time-channel-order-half-open-v0";
const EVIDENCE_PRIVACY_CLASSES = new Set([
  "PUBLIC",
  "SITE_INTERNAL",
  "PERSONAL",
  "SENSITIVE_PERSONAL",
  "RESTRICTED_OPERATIONAL",
  "SAFETY_CRITICAL",
]);
const EVENT_PRIVACY_CLASSES = new Set(
  [...EVIDENCE_PRIVACY_CLASSES].map((value) => `PRIVACY_CLASS_${value}`),
);
const EVENT_RETENTION_CLASSES = new Set([
  "RETENTION_CLASS_EPHEMERAL_RING",
  "RETENTION_CLASS_TASK_WINDOW",
  "RETENTION_CLASS_INCIDENT",
  "RETENTION_CLASS_TRAINING_OPT_IN",
  "RETENTION_CLASS_AUDIT_REQUIRED",
  "RETENTION_CLASS_LEGAL_HOLD",
  "RETENTION_CLASS_DELETE_ON_COMPLETION",
]);
const UINT32_MAX = 4_294_967_295n;
const UINT64_MAX = 18_446_744_073_709_551_615n;

function escapeHtml(value) {
  return String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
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

function requireUnsignedDecimal(value, label) {
  if (!UNSIGNED_DECIMAL.test(value)) {
    throw new Error(`${label} must be an exact unsigned decimal integer.`);
  }
}

function isOptionalUnsignedDecimal(value) {
  return (
    value == null || (typeof value === "string" && UNSIGNED_DECIMAL.test(value))
  );
}

function requireTimelineMode(value) {
  const mode = String(value ?? "");
  if (!TIMELINE_MODES.has(mode)) {
    throw new Error("Observed or record time mode must be selected.");
  }
  return mode;
}

function requireSignedDecimal(value, label) {
  if (!SIGNED_DECIMAL.test(value)) {
    throw new Error(`${label} must be a canonical signed decimal integer.`);
  }
  const timestamp = BigInt(value);
  if (timestamp < MIN_TIMESTAMP_NS || timestamp > MAX_TIMESTAMP_NS) {
    throw new Error(`${label} must be inside the Protobuf timestamp range.`);
  }
  return value;
}

function requireOpaqueCursor(value, label = "Page cursor") {
  if (
    typeof value !== "string" ||
    !value.length ||
    new TextEncoder().encode(value).byteLength > MAX_CURSOR_BYTES ||
    /[\r\n\0]/.test(value)
  ) {
    throw new Error(
      `${label} must be a non-empty opaque cursor of at most 8192 bytes without line breaks or NUL bytes.`,
    );
  }
  return value;
}

function requireCapability(value, label) {
  const token = String(value ?? "");
  if (!LOCAL_CAPABILITY.test(token)) {
    throw new Error(
      `${label} capability must be 32 to 256 printable ASCII characters without spaces.`,
    );
  }
  return token;
}

function requireBoundedUnsignedDecimal(value, maximum, label) {
  if (
    typeof value !== "string" ||
    !UNSIGNED_DECIMAL.test(value) ||
    (value.length > 1 && value.startsWith("0")) ||
    BigInt(value) > maximum
  ) {
    throw new Error(`${label} must be a canonical bounded unsigned decimal.`);
  }
  return value;
}

function requireBoundedText(value, label, maxBytes = 1024) {
  if (
    typeof value !== "string" ||
    !value ||
    /^[\u0009-\u000d\u0020]|[\u0009-\u000d\u0020]$/.test(value) ||
    new TextEncoder().encode(value).byteLength > maxBytes
  ) {
    throw new Error(
      `${label} must be non-empty text without surrounding ASCII whitespace and fit within ${maxBytes} UTF-8 bytes.`,
    );
  }
  return value;
}

export function buildEventsUrl(
  apiBase,
  {
    robotId,
    bootId,
    mode = "observed",
    eventType = "",
    fromNs = "",
    throughNs = "",
    pageCursor = "",
  },
) {
  const url = apiUrl(apiBase, "/v1/events");
  const canonicalRobotId = String(robotId ?? "").trim();
  const canonicalBootId = String(bootId ?? "").trim();
  const selectedMode = requireTimelineMode(mode);
  const selectedEventType = String(eventType ?? "");
  const selectedFromNs = String(fromNs ?? "");
  const selectedThroughNs = String(throughNs ?? "");

  if (!CANONICAL_UUID.test(canonicalRobotId)) {
    throw new Error("Robot ID must be a canonical UUIDv7.");
  }
  if (!CANONICAL_UUID.test(canonicalBootId)) {
    throw new Error("Boot ID must be a canonical UUIDv7.");
  }
  if (
    selectedEventType &&
    (/^[\u0009-\u000d\u0020]|[\u0009-\u000d\u0020]$/.test(selectedEventType) ||
      new TextEncoder().encode(selectedEventType).byteLength >
        MAX_EVENT_TYPE_BYTES)
  ) {
    throw new Error(
      "Event type must have no surrounding ASCII whitespace and fit within 1024 UTF-8 bytes.",
    );
  }
  if (selectedFromNs) {
    requireSignedDecimal(selectedFromNs, "From time");
  }
  if (selectedThroughNs) {
    requireSignedDecimal(selectedThroughNs, "Through time");
  }
  if (
    selectedFromNs &&
    selectedThroughNs &&
    BigInt(selectedFromNs) > BigInt(selectedThroughNs)
  ) {
    throw new Error("From time must not be later than through time.");
  }

  url.searchParams.set("robot_id", canonicalRobotId);
  url.searchParams.set("boot_id", canonicalBootId);
  url.searchParams.set("mode", selectedMode);
  if (selectedEventType) url.searchParams.set("event_type", selectedEventType);
  if (selectedFromNs) url.searchParams.set("from_ns", selectedFromNs);
  if (selectedThroughNs) url.searchParams.set("through_ns", selectedThroughNs);
  if (pageCursor !== "") {
    url.searchParams.set("page_cursor", requireOpaqueCursor(pageCursor));
  }
  return url.href;
}

export function parseExactEventTarget(search) {
  const parameters = new URLSearchParams(String(search ?? ""));
  const eventIds = parameters.getAll("event_id");
  const evidenceOrdinals = parameters.getAll("evidence_ordinal");
  if (!eventIds.length && !evidenceOrdinals.length) return null;
  if (
    eventIds.length !== 1 ||
    evidenceOrdinals.length > 1 ||
    !CANONICAL_UUID.test(eventIds[0]) ||
    (evidenceOrdinals.length === 1 &&
      (!/^(?:0|[1-9][0-9]{0,2})$/.test(evidenceOrdinals[0]) ||
        Number(evidenceOrdinals[0]) > 255))
  ) {
    throw new Error(
      "Exact Event target must contain one canonical UUIDv7 event_id and at most one evidence_ordinal from 0 to 255.",
    );
  }
  return Object.freeze({
    eventId: eventIds[0],
    evidenceOrdinal: evidenceOrdinals[0] ?? null,
  });
}

export function buildExactEventUrl(apiBase, eventId) {
  const canonicalEventId = String(eventId ?? "");
  if (!CANONICAL_UUID.test(canonicalEventId)) {
    throw new Error("Event ID must be a canonical UUIDv7.");
  }
  return apiUrl(apiBase, `/v1/events/${canonicalEventId}`).href;
}

export function buildEventEvidenceUrl(apiBase, eventId, referenceOrdinal) {
  const canonicalEventId = String(eventId).trim();
  const ordinal = String(referenceOrdinal).trim();
  if (!CANONICAL_UUID.test(canonicalEventId)) {
    throw new Error("Event ID must be a canonical UUIDv7.");
  }
  if (!/^(?:0|[1-9][0-9]{0,2})$/.test(ordinal) || Number(ordinal) > 255) {
    throw new Error(
      "Evidence reference ordinal must be an integer from 0 to 255.",
    );
  }

  const url = apiUrl(
    apiBase,
    `/v1/events/${canonicalEventId}/evidence/${ordinal}`,
  );
  return url.href;
}

export function buildRerunOpenUrl(apiBase, eventId, referenceOrdinal) {
  const canonicalEventId = String(eventId).trim();
  const ordinal = String(referenceOrdinal).trim();
  if (!CANONICAL_UUID.test(canonicalEventId)) {
    throw new Error("Event ID must be a canonical UUIDv7.");
  }
  if (!/^(?:0|[1-9][0-9]{0,2})$/.test(ordinal) || Number(ordinal) > 255) {
    throw new Error(
      "Signed Evidence ordinal must be an integer from 0 to 255.",
    );
  }
  return apiUrl(
    apiBase,
    `/v1/events/${canonicalEventId}/evidence/${ordinal}:open-rerun`,
  ).href;
}

function enumLabel(value, prefix) {
  const raw = String(value ?? "UNKNOWN");
  return raw.startsWith(prefix)
    ? raw.slice(prefix.length).replaceAll("_", " ")
    : raw.replaceAll("_", " ");
}

function humanLabel(value) {
  const words = String(value ?? "UNKNOWN")
    .toLowerCase()
    .split("_")
    .map((word) => ({ hlc: "HLC", id: "ID" })[word] || word);
  const label = words.join(" ");
  return `${label.charAt(0).toUpperCase()}${label.slice(1)}`;
}

function field(label, value, extraClass = "") {
  return `<div class="datum ${extraClass}" aria-label="${escapeHtml(`${label} ${value}`)}"><dt>${escapeHtml(label)}</dt><dd>${escapeHtml(value)}</dd></div>`;
}

function codeField(label, status, value) {
  return `<div class="datum datum-wide"><dt>${escapeHtml(label)}</dt><dd><span class="integrity-status">${escapeHtml(status)}</span><code>${escapeHtml(value || "—")}</code></dd></div>`;
}

function renderEvidenceReference(
  eventId,
  reference,
  referenceOrdinal,
  isExactTarget = false,
  isActionable = true,
  showRerunAction = false,
) {
  const evidenceId =
    reference?.evidence_id || `reference-${referenceOrdinal + 1}`;
  const startTime = reference?.start_time_ns ?? "";
  const window =
    startTime || reference?.end_time_ns
      ? `${startTime || "—"} → ${reference?.end_time_ns || "—"} ns`
      : "No time window";
  const frames =
    reference?.frame_start || reference?.frame_end
      ? `Frames ${reference?.frame_start || "—"} → ${reference?.frame_end || "—"}`
      : "No frame range";
  const content = `
      <span class="evidence-ref-title">Evidence ${escapeHtml(evidenceId)}</span>
      <span>${escapeHtml(reference?.channel_or_topic || "Topic not recorded")}</span>
      <span>${escapeHtml(window)} · ${escapeHtml(frames)}</span>
      ${reference?.coordinate_frame ? `<span>Frame: ${escapeHtml(reference.coordinate_frame)}</span>` : ""}`;

  if (!isActionable) {
    return `<li>
      <div
        class="evidence-ref evidence-ref-unavailable"
        role="note"
        aria-label="Signed evidence reference ${referenceOrdinal + 1} for event ${escapeHtml(eventId)}; exact MCAP unavailable"
      >
        <span class="unavailable-badge">Exact MCAP unavailable</span>
        ${content}
      </div>
    </li>`;
  }

  return `<li${isExactTarget ? ' class="exact-evidence-target"' : ""}>
    <button
      class="evidence-ref${isExactTarget ? " exact-evidence-target-control" : ""}"
      type="button"
      data-event-id="${escapeHtml(eventId)}"
      data-reference-ordinal="${referenceOrdinal}"
      data-evidence-id="${escapeHtml(evidenceId)}"
      ${isExactTarget ? 'data-exact-target="true" aria-current="true"' : ""}
      aria-label="Resolve evidence reference ${referenceOrdinal + 1} for event ${escapeHtml(eventId)}"
    >
      ${isExactTarget ? '<span class="exact-target-badge">Requested signed Evidence reference</span>' : ""}
      ${content}
    </button>
    ${
      showRerunAction
        ? `<button
      class="rerun-ref"
      type="button"
      data-event-id="${escapeHtml(eventId)}"
      data-reference-ordinal="${referenceOrdinal}"
      aria-label="Open exact signed Evidence reference ${referenceOrdinal + 1} for event ${escapeHtml(eventId)} in Rerun"
    >Open exact selection in Rerun</button>`
        : ""
    }
  </li>`;
}

function renderCausalParents(parentIds) {
  if (!parentIds.length) {
    return '<p class="inline-empty">This event declares no causal parents.</p>';
  }
  return `<ul class="causal-parent-list">${parentIds
    .map((parentId) => `<li><code>${escapeHtml(parentId)}</code></li>`)
    .join("")}</ul>`;
}

function renderEvent(
  event,
  index,
  targetEvidenceOrdinal = null,
  exactEventDetail = false,
  rerunAvailable = false,
) {
  const sequence = event?.source_sequence ?? "—";
  const signature = event?.signature;
  const signatureStatus = signature
    ? `Signature present · ${signature.algorithm || "algorithm unknown"} · not locally verified`
    : "Signature absent";
  const evidenceReferences = Array.isArray(event?.evidence_refs)
    ? event.evidence_refs
    : [];
  const causalParentIds = Array.isArray(event?.causal_parent_ids)
    ? event.causal_parent_ids
    : [];
  const headingId = `event-${index}-${String(event?.event_id || "unknown").replace(/[^a-zA-Z0-9_-]/g, "")}`;

  return `<li class="timeline-item">
    <article class="event-card" aria-labelledby="${escapeHtml(headingId)}">
      <header class="event-header">
        <div>
          <p class="sequence">Sequence ${escapeHtml(sequence)}</p>
          <h3 id="${escapeHtml(headingId)}">${escapeHtml(event?.event_type || "Unknown event")}</h3>
          <p class="event-id">${escapeHtml(event?.event_id || "Event ID unavailable")}</p>
        </div>
        <span class="schema-badge">Schema ${escapeHtml(event?.schema_version || "unknown")}</span>
      </header>

      <dl class="event-grid">
        ${field("Observed", `${event?.observed_at_ns ?? "—"} ns`)}
        ${field("Recorded", `${event?.recorded_at_ns ?? "—"} ns`)}
        ${field("Clock uncertainty", `${event?.clock_uncertainty_ms ?? "—"} ms`)}
        ${field("Privacy", enumLabel(event?.privacy_class, "PRIVACY_CLASS_"))}
        ${field("Retention", enumLabel(event?.retention_class, "RETENTION_CLASS_"))}
        ${codeField("Trace ID", event?.trace_id ? "Trace identity" : "Trace unavailable", event?.trace_id)}
        ${codeField("Content integrity", event?.content_hash ? "Hash present" : "Hash absent", event?.content_hash)}
        ${codeField("Source integrity", signatureStatus, signature?.value)}
        ${codeField("Signature key", signature ? "Key ID" : "Key unavailable", signature?.key_id)}
        ${field("Signature time", signature?.signed_at_ns ? `${signature.signed_at_ns} ns` : "—")}
      </dl>

      <section class="event-parents" aria-label="Causal parents">
        <div class="subheading">
          <h4>Causal parents</h4>
          <span>${causalParentIds.length}</span>
        </div>
        ${renderCausalParents(causalParentIds)}
      </section>

      <section class="event-evidence" aria-label="Evidence references">
        <div class="subheading">
          <h4>Evidence references</h4>
          <span>${evidenceReferences.length}</span>
        </div>
        ${
          evidenceReferences.length
            ? `<ul class="evidence-list">${evidenceReferences
                .map((reference, ordinal) => {
                  const signedOrdinal =
                    reference?.reference_ordinal == null
                      ? ordinal
                      : Number(reference.reference_ordinal);
                  return renderEvidenceReference(
                    event?.event_id,
                    reference,
                    signedOrdinal,
                    targetEvidenceOrdinal !== null &&
                      String(signedOrdinal) === targetEvidenceOrdinal,
                    !exactEventDetail || reference.exact_mcap_available,
                    exactEventDetail &&
                      rerunAvailable &&
                      reference.exact_mcap_available,
                  );
                })
                .join("")}</ul>`
            : '<p class="inline-empty">This event has no evidence references.</p>'
        }
      </section>
    </article>
  </li>`;
}

function requireCanonicalId(value, path) {
  if (typeof value !== "string" || !CANONICAL_UUID.test(value)) {
    throw new Error(`${path} must be a canonical UUIDv7.`);
  }
}

function validateTimelinePage(page, requestedMode = null) {
  if (!page || typeof page !== "object" || Array.isArray(page)) {
    throw new Error("Timeline response must be an object.");
  }
  if (page.profile !== REPLAY_PROFILE) {
    throw new Error("Timeline response uses an unsupported replay profile.");
  }
  if (page.authorization_profile !== TIMELINE_AUTHORIZATION_PROFILE) {
    throw new Error(
      "Timeline response authorization_profile is unsupported or missing.",
    );
  }
  const mode = requireTimelineMode(page.mode);
  if (requestedMode !== null && mode !== requireTimelineMode(requestedMode)) {
    throw new Error(
      `Timeline response does not match requested ${requestedMode} time mode.`,
    );
  }
  if (page.authority_evaluated !== false) {
    throw new Error(
      "Timeline response must explicitly state that authority was not evaluated.",
    );
  }
  if (!HEX_32_BYTES.test(page.scope_configuration_id || "")) {
    throw new Error(
      "Timeline response scope_configuration_id must be 64 lowercase hexadecimal characters.",
    );
  }
  if (!Array.isArray(page.events) || page.events.length > MAX_TIMELINE_EVENTS) {
    throw new Error("Timeline response must contain at most 64 events.");
  }
  if (
    !Array.isArray(page.ambiguities) ||
    page.ambiguities.length > MAX_PAIR_DIAGNOSTICS
  ) {
    throw new Error("Timeline response must contain at most 2016 ambiguities.");
  }
  if (
    !Array.isArray(page.causal_time_conflicts) ||
    page.causal_time_conflicts.length > MAX_PAIR_DIAGNOSTICS
  ) {
    throw new Error(
      "Timeline response must contain at most 2016 causal/time conflicts.",
    );
  }
  if (page.next_page_cursor !== null) {
    requireOpaqueCursor(page.next_page_cursor, "next_page_cursor");
  }

  let evidenceReferenceCount = 0;
  page.events.forEach((event, eventIndex) => {
    requireCanonicalId(event?.event_id, `events[${eventIndex}].event_id`);
    if (
      !Array.isArray(event?.causal_parent_ids) ||
      event.causal_parent_ids.length > MAX_CAUSAL_PARENTS
    ) {
      throw new Error(
        `events[${eventIndex}].causal_parent_ids must contain at most 256 identities.`,
      );
    }
    event.causal_parent_ids.forEach((parentId, parentIndex) =>
      requireCanonicalId(
        parentId,
        `events[${eventIndex}].causal_parent_ids[${parentIndex}]`,
      ),
    );
    if (
      !Array.isArray(event?.evidence_refs) ||
      event.evidence_refs.length > MAX_EVENT_EVIDENCE_REFS
    ) {
      throw new Error(
        `events[${eventIndex}].evidence_refs must contain at most 256 references.`,
      );
    }
    evidenceReferenceCount += event.evidence_refs.length;
  });
  if (evidenceReferenceCount > MAX_PAGE_EVIDENCE_REFS) {
    throw new Error(
      "Timeline response must contain at most 4096 evidence references per page.",
    );
  }
  page.ambiguities.forEach((ambiguity, index) => {
    requireCanonicalId(
      ambiguity?.first_event_id,
      `ambiguities[${index}].first_event_id`,
    );
    requireCanonicalId(
      ambiguity?.second_event_id,
      `ambiguities[${index}].second_event_id`,
    );
    requireCanonicalId(
      ambiguity?.emitted_first_event_id,
      `ambiguities[${index}].emitted_first_event_id`,
    );
    if (
      ambiguity?.mode !== mode ||
      typeof ambiguity?.reason !== "string" ||
      !ambiguity.reason ||
      typeof ambiguity?.tie_breaker !== "string" ||
      !ambiguity.tie_breaker
    ) {
      if (ambiguity?.mode !== mode) {
        throw new Error(
          `ambiguities[${index}] has a mismatched diagnostic mode.`,
        );
      }
      throw new Error(`ambiguities[${index}] is incomplete.`);
    }
  });
  page.causal_time_conflicts.forEach((conflict, index) => {
    requireCanonicalId(
      conflict?.ancestor_event_id,
      `causal_time_conflicts[${index}].ancestor_event_id`,
    );
    requireCanonicalId(
      conflict?.descendant_event_id,
      `causal_time_conflicts[${index}].descendant_event_id`,
    );
    if (conflict?.mode !== mode) {
      throw new Error(
        `causal_time_conflicts[${index}] has a mismatched diagnostic mode.`,
      );
    }
  });
  return page;
}

function validateExactEventEnvelope(
  envelope,
  expectedEventId,
  targetEvidenceOrdinal = null,
) {
  const canonicalEventId = String(expectedEventId ?? "");
  requireCanonicalId(canonicalEventId, "Exact Event ID");
  if (
    targetEvidenceOrdinal !== null &&
    (!/^(?:0|[1-9][0-9]{0,2})$/.test(targetEvidenceOrdinal) ||
      Number(targetEvidenceOrdinal) > 255)
  ) {
    throw new Error(
      "Exact Event target signed Evidence ordinal must be from 0 to 255.",
    );
  }
  if (!envelope || typeof envelope !== "object" || Array.isArray(envelope)) {
    throw new Error("Exact Event response must be an object.");
  }
  if (envelope.contract_version !== EVENT_DETAIL_CONTRACT) {
    throw new Error("Exact Event response contract_version is unsupported.");
  }
  if (envelope.access_profile !== MEMORY_ACCESS_PROFILE) {
    throw new Error("Exact Event response access_profile is unsupported.");
  }
  if (envelope.authority_evaluated !== false) {
    throw new Error(
      "Exact Event response must state that authority was not evaluated.",
    );
  }
  if (
    envelope.rerun_available !== undefined &&
    typeof envelope.rerun_available !== "boolean"
  ) {
    throw new Error("Exact Event response rerun_available must be boolean.");
  }
  const event = envelope.event;
  if (!event || typeof event !== "object" || Array.isArray(event)) {
    throw new Error("Exact Event response must contain an Event.");
  }
  requireCanonicalId(event.event_id, "Exact Event response event_id");
  if (event.event_id !== canonicalEventId) {
    throw new Error("Exact Event response does not match the requested Event.");
  }
  if (event.admission_scope !== "local-development-only") {
    throw new Error("Exact Event response admission_scope is unsupported.");
  }
  if (!/^[0-9a-f]{32}$/.test(event.trace_id || "")) {
    throw new Error(
      "Exact Event response trace_id must be 32 lowercase hexadecimal characters.",
    );
  }
  if (/^0{32}$/.test(event.trace_id)) {
    throw new Error("Exact Event response trace_id must be non-zero.");
  }
  for (const [field, value] of [
    ["tenant_id", event.tenant_id],
    ["site_id", event.site_id],
    ["source_actor_id", event.source_actor_id],
  ]) {
    requireCanonicalId(value, `Exact Event response ${field}`);
  }
  const robotTuple = [
    event.robot_id,
    event.robot_boot_id,
    event.source_sequence,
  ];
  if (robotTuple.every((value) => value === null)) {
    // A non-robot source carries no robot identity tuple.
  } else if (robotTuple.every((value) => value !== null)) {
    requireCanonicalId(event.robot_id, "Exact Event response robot_id");
    requireCanonicalId(
      event.robot_boot_id,
      "Exact Event response robot_boot_id",
    );
    requireBoundedUnsignedDecimal(
      event.source_sequence,
      UINT64_MAX,
      "Exact Event response source_sequence",
    );
  } else {
    throw new Error(
      "Exact Event response robot identity and source sequence must be all present or all null.",
    );
  }
  requireBoundedText(event.event_type, "Exact Event response event_type");
  requireBoundedText(
    event.schema_version,
    "Exact Event response schema_version",
  );
  if (typeof event.observed_at_ns !== "string") {
    throw new Error("Exact Event response observed_at_ns must be text.");
  }
  if (typeof event.recorded_at_ns !== "string") {
    throw new Error("Exact Event response recorded_at_ns must be text.");
  }
  requireSignedDecimal(
    event.observed_at_ns,
    "Exact Event response observed_at_ns",
  );
  requireSignedDecimal(
    event.recorded_at_ns,
    "Exact Event response recorded_at_ns",
  );
  requireBoundedUnsignedDecimal(
    event.clock_uncertainty_ms,
    UINT32_MAX,
    "Exact Event response clock_uncertainty_ms",
  );
  if (!HEX_32_BYTES.test(event.content_hash || "")) {
    throw new Error(
      "Exact Event response content_hash must be a lowercase BLAKE3-256 digest.",
    );
  }
  if (!EVENT_PRIVACY_CLASSES.has(event.privacy_class)) {
    throw new Error("Exact Event response privacy_class is unknown.");
  }
  if (!EVENT_RETENTION_CLASSES.has(event.retention_class)) {
    throw new Error("Exact Event response retention_class is unknown.");
  }
  if (event.signature !== null) {
    if (
      !event.signature ||
      typeof event.signature !== "object" ||
      Array.isArray(event.signature) ||
      event.signature.algorithm !== "Ed25519" ||
      !/^[0-9a-f]{32}$/.test(event.signature.key_id || "") ||
      !/^[0-9a-f]{128}$/.test(event.signature.value || "") ||
      typeof event.signature.signed_at_ns !== "string"
    ) {
      throw new Error("Exact Event response signature shape is unsupported.");
    }
    requireSignedDecimal(
      event.signature.signed_at_ns,
      "Exact Event response signature.signed_at_ns",
    );
    if (event.signature.signed_at_ns !== event.recorded_at_ns) {
      throw new Error(
        "Exact Event response signature time must equal its recorded time.",
      );
    }
  }
  if (
    !Array.isArray(event.causal_parent_ids) ||
    event.causal_parent_ids.length > MAX_CAUSAL_PARENTS
  ) {
    throw new Error(
      "Exact Event causal_parent_ids must contain at most 256 identities.",
    );
  }
  event.causal_parent_ids.forEach((parentId, index) => {
    requireCanonicalId(parentId, `Exact Event causal_parent_ids[${index}]`);
    if (parentId === event.event_id) {
      throw new Error("Exact Event must not list itself as a causal parent.");
    }
    if (index > 0 && event.causal_parent_ids[index - 1] >= parentId) {
      throw new Error(
        "Exact Event causal_parent_ids must be strictly ordered without duplicates.",
      );
    }
  });
  if (
    !Array.isArray(event.evidence_refs) ||
    event.evidence_refs.length > MAX_EVENT_EVIDENCE_REFS
  ) {
    throw new Error(
      "Exact Event evidence_refs must contain at most 256 references.",
    );
  }
  event.evidence_refs.forEach((reference, index) => {
    const ordinal = reference?.reference_ordinal;
    if (
      !Number.isInteger(ordinal) ||
      ordinal < 0 ||
      ordinal > 255 ||
      ordinal !== index
    ) {
      throw new Error(
        `Exact Event evidence_refs[${index}] must have a signed Evidence ordinal equal to its array index.`,
      );
    }
    requireCanonicalId(
      reference?.evidence_id,
      `Exact Event evidence_refs[${index}].evidence_id`,
    );
    if (typeof reference?.exact_mcap_available !== "boolean") {
      throw new Error(
        `Exact Event evidence_refs[${index}].exact_mcap_available must be boolean.`,
      );
    }
    for (const [field, value] of [
      ["start_time_ns", reference.start_time_ns],
      ["end_time_ns", reference.end_time_ns],
    ]) {
      if (value !== null) {
        if (typeof value !== "string") {
          throw new Error(
            `Exact Event evidence_refs[${index}].${field} must be text or null.`,
          );
        }
        requireSignedDecimal(
          value,
          `Exact Event evidence_refs[${index}].${field}`,
        );
      }
    }
    if (reference.end_time_ns !== null && reference.start_time_ns === null) {
      throw new Error(
        `Exact Event evidence_refs[${index}] has an end time without a start time.`,
      );
    }
    if (
      reference.start_time_ns !== null &&
      reference.end_time_ns !== null &&
      BigInt(reference.end_time_ns) < BigInt(reference.start_time_ns)
    ) {
      throw new Error(
        `Exact Event evidence_refs[${index}] has an end time before its start time.`,
      );
    }
    for (const [field, value] of [
      ["frame_start", reference.frame_start],
      ["frame_end", reference.frame_end],
    ]) {
      if (value !== null) {
        requireBoundedUnsignedDecimal(
          value,
          UINT64_MAX,
          `Exact Event evidence_refs[${index}].${field}`,
        );
      }
    }
    if (reference.frame_end !== null && reference.frame_start === null) {
      throw new Error(
        `Exact Event evidence_refs[${index}] has an end frame without a start frame.`,
      );
    }
    if (
      reference.frame_start !== null &&
      reference.frame_end !== null &&
      BigInt(reference.frame_end) < BigInt(reference.frame_start)
    ) {
      throw new Error(
        `Exact Event evidence_refs[${index}] has an end frame before its start frame.`,
      );
    }
    for (const field of [
      "coordinate_frame",
      "channel_or_topic",
      "transcript_span",
    ]) {
      if (typeof reference[field] !== "string") {
        throw new Error(
          `Exact Event evidence_refs[${index}].${field} must be text.`,
        );
      }
    }
    if (
      /^[\u0009-\u000d\u0020]|[\u0009-\u000d\u0020]$/.test(
        reference.coordinate_frame,
      )
    ) {
      throw new Error(
        `Exact Event evidence_refs[${index}].coordinate_frame has surrounding ASCII whitespace.`,
      );
    }
  });
  if (
    targetEvidenceOrdinal !== null &&
    !event.evidence_refs.some(
      (reference) =>
        String(reference.reference_ordinal) === targetEvidenceOrdinal &&
        reference.exact_mcap_available,
    )
  ) {
    throw new Error(
      "Exact Event response is missing an available requested signed Evidence ordinal.",
    );
  }
  return {
    ...envelope,
    rerun_available: envelope.rerun_available === true,
  };
}

function countLabel(count, singular, plural = `${singular}s`) {
  return `${count} ${count === 1 ? singular : plural}`;
}

function renderAmbiguity(ambiguity) {
  return `<li class="diagnostic-card ambiguity-card">
    <strong>${escapeHtml(humanLabel(ambiguity.reason))}</strong>
    <code>${escapeHtml(ambiguity.first_event_id)} ↔ ${escapeHtml(ambiguity.second_event_id)}</code>
    <span>Emitted first: ${escapeHtml(ambiguity.emitted_first_event_id)}</span>
    <span>Stable tie-breaker: ${escapeHtml(humanLabel(ambiguity.tie_breaker))}</span>
  </li>`;
}

function renderCausalTimeConflict(conflict) {
  return `<li class="diagnostic-card conflict-card">
    <strong>Causal ancestor remains before descendant</strong>
    <span>Ancestor: <code>${escapeHtml(conflict.ancestor_event_id)}</code></span>
    <span>Descendant: <code>${escapeHtml(conflict.descendant_event_id)}</code></span>
    <span>The selected time domain conflicts with this causal order.</span>
  </li>`;
}

function renderTimelineDiagnostics(ambiguities, conflicts) {
  const receipts = [
    ...ambiguities.map(renderAmbiguity),
    ...conflicts.map(renderCausalTimeConflict),
  ];
  return `<section class="timeline-diagnostics" aria-labelledby="timeline-diagnostics-title">
    <header>
      <div>
        <p class="kicker">COMPLETE FIXED SNAPSHOT</p>
        <h3 id="timeline-diagnostics-title">Complete-snapshot diagnostics</h3>
      </div>
      <div class="diagnostic-summary" aria-label="Replay diagnostic counts">
        <span>${countLabel(ambiguities.length, "ambiguous pair")}</span>
        <span>${countLabel(conflicts.length, "causal/time conflict")}</span>
      </div>
    </header>
    <p>These receipts describe the complete fixed snapshot before presentation filtering and paging.</p>
    ${
      receipts.length
        ? `<ul class="diagnostic-list">${receipts.join("")}</ul>`
        : '<p class="inline-empty">No unresolved ambiguity or causal/time conflicts were returned for this snapshot.</p>'
    }
  </section>`;
}

export function renderEventTimeline(page, requestedMode = null) {
  const validated = validateTimelinePage(page, requestedMode);
  const mode = validated.mode === "record" ? "Record time" : "Observed time";
  const eventContent = validated.events.length
    ? `<ol class="timeline" aria-label="Events in ${escapeHtml(mode.toLowerCase())} order">${validated.events
        .map((event, index) => renderEvent(event, index))
        .join("")}</ol>`
    : '<div class="state-card"><strong>No events found</strong><span>Adjust the presentation filters or start a new fixed-snapshot query.</span></div>';

  return `<div class="timeline-page">
    <aside class="authority-notice" role="note">
      <strong>LOCAL DEVELOPMENT ONLY</strong>
      <span>Privacy and retention authority was not evaluated. Displayed labels are metadata, not authorization decisions.</span>
      <span><b>Local scope configuration</b> <code>${escapeHtml(validated.scope_configuration_id)}</code> · Configuration fingerprint, not authorization.</span>
    </aside>
    <section class="timeline-context" aria-label="Timeline replay context">
      <div>
        <p class="kicker">BOUNDED REPLAY VIEW</p>
        <h3>${escapeHtml(mode)} order</h3>
      </div>
      <p>Deterministic fixed snapshot of up to 64 events · replay <code>${escapeHtml(validated.profile)}</code> · local gate <code>${escapeHtml(validated.authorization_profile)}</code></p>
    </section>
    ${renderTimelineDiagnostics(
      validated.ambiguities,
      validated.causal_time_conflicts,
    )}
    ${eventContent}
  </div>`;
}

export function renderExactEvent(
  envelope,
  expectedEventId,
  targetEvidenceOrdinal = null,
) {
  const validated = validateExactEventEnvelope(
    envelope,
    expectedEventId,
    targetEvidenceOrdinal,
  );
  const targetNote =
    targetEvidenceOrdinal === null
      ? "No Evidence reference was requested."
      : `Signed Evidence reference ${Number(targetEvidenceOrdinal) + 1} is the only targeted control.`;
  return `<div class="exact-event-page">
    <aside class="authority-notice" role="note">
      <strong>LOCAL DEVELOPMENT ONLY</strong>
      <span>Privacy and retention authority was not evaluated. Displayed labels are metadata, not authorization decisions.</span>
      <span>Memory access profile <code>${escapeHtml(validated.access_profile)}</code>.</span>
    </aside>
    <section class="exact-event-context" aria-labelledby="exact-event-title">
      <div>
        <p class="kicker">EXACT EVENT DETAIL</p>
        <h3 id="exact-event-title">Exact immutable Event</h3>
      </div>
      <p>${escapeHtml(targetNote)}</p>
    </section>
    <ol class="timeline exact-event-list" aria-label="Exact immutable Event">
      ${renderEvent(
        validated.event,
        0,
        targetEvidenceOrdinal,
        true,
        validated.rerun_available,
      )}
    </ol>
  </div>`;
}

function renderMessage(message) {
  return `<li class="message-card">
    <div>
      <strong>Message ordinal ${escapeHtml(message?.message_ordinal ?? "—")}</strong>
      <span>Channel ${escapeHtml(message?.channel_id ?? "—")} · Channel ordinal ${escapeHtml(message?.channel_message_ordinal ?? "—")}</span>
    </div>
    <dl>
      ${field("Log time", `${message?.log_time_ns ?? "—"} ns`)}
      ${field("Publish time", `${message?.publish_time_ns ?? "—"} ns`)}
    </dl>
  </li>`;
}

export function renderEvidenceResult(result) {
  const messages = Array.isArray(result?.messages) ? result.messages : [];
  if (!result?.content_sha256 || result?.file_bytes == null || !result?.topic) {
    throw new Error(
      "Evidence response must contain verified catalog identity.",
    );
  }

  return `<article class="evidence-result">
    <header>
      <div>
        <p class="kicker">EVENT-LINKED MCAP</p>
        <h3>${escapeHtml(result.topic)}</h3>
      </div>
      <span class="match-count">${messages.length} exact ${messages.length === 1 ? "match" : "matches"}</span>
    </header>
    <dl class="file-receipt">
      ${field("Event", result.event_id)}
      ${field("Reference ordinal", result.reference_ordinal)}
      ${codeField("Evidence ID", "Signed identity", result.evidence_id)}
      ${field("Selector profile", result.selector_profile)}
      ${field("Privacy", result.privacy_class)}
      ${field("Start time", result.selection?.start_time_ns == null ? "All" : `${result.selection.start_time_ns} ns`)}
      ${field("End time (exclusive)", result.selection?.end_time_exclusive_ns == null ? "—" : `${result.selection.end_time_exclusive_ns} ns`)}
      ${field("Frame start", result.selection?.frame_start ?? "All")}
      ${field("Frame end (exclusive)", result.selection?.frame_end_exclusive ?? "—")}
      ${field("Size", `${result.file_bytes} bytes`)}
      ${codeField("Content SHA-256", "Verified catalog", result.content_sha256)}
    </dl>
    ${
      messages.length
        ? `<ol class="message-list">${messages.map(renderMessage).join("")}</ol>`
        : '<div class="state-card"><strong>No exact messages</strong><span>The API returned an empty exact-match set.</span></div>'
    }
  </article>`;
}

function validateRerunOpenReceipt(receipt) {
  const expectedFields = [
    "access_profile",
    "authority_evaluated",
    "contract_version",
    "evidence_profile",
    "semantic_media_decoded",
    "status",
    "viewer_profile",
  ];
  if (
    !receipt ||
    typeof receipt !== "object" ||
    Array.isArray(receipt) ||
    Object.keys(receipt).sort().join("\0") !== expectedFields.join("\0") ||
    receipt.contract_version !== RERUN_OPEN_CONTRACT ||
    receipt.authority_evaluated !== false ||
    receipt.access_profile !== RERUN_ACCESS_PROFILE ||
    receipt.status !== "LAUNCHED" ||
    receipt.viewer_profile !== RERUN_VIEWER_PROFILE ||
    receipt.evidence_profile !== RERUN_EVIDENCE_PROFILE ||
    receipt.semantic_media_decoded !== false
  ) {
    throw new Error("Rerun open receipt is unsupported or malformed.");
  }
  return receipt;
}

export function renderRerunOpenReceipt(receipt) {
  const validated = validateRerunOpenReceipt(receipt);
  return `<article class="evidence-result">
    <header>
      <div>
        <p class="kicker">EPHEMERAL LOCAL VIEWER</p>
        <h3>Rerun launch accepted</h3>
      </div>
      <span class="match-count">Raw exact MCAP</span>
    </header>
    <div class="state-card">
      <strong>Exact derived selection only</strong>
      <span>The server spawned Rerun with an opaque local projection; readiness and rendering are not attested. This generic raw handoff does not claim decoded video, depth, point-cloud, or 3D semantics.</span>
      <span>Viewer persistence is disabled; closing the native viewer discards its session state.</span>
      <code>${escapeHtml(validated.viewer_profile)}</code>
    </div>
  </article>`;
}

async function requestJson(
  url,
  request = fetch,
  headers = { Accept: "application/json" },
  signal = null,
  method = "GET",
) {
  const options = { headers };
  if (method !== "GET") options.method = method;
  if (signal) options.signal = signal;
  const response = await request(url, options);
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

export function openTimelinePage(
  apiBase,
  query,
  capability,
  request = fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Timeline");
  const expectedMode = query?.mode ?? "observed";
  return requestJson(
    buildEventsUrl(apiBase, query),
    request,
    {
      Accept: "application/json",
      [TIMELINE_CAPABILITY_HEADER]: token,
    },
    signal,
  ).then((payload) => validateTimelinePage(payload, expectedMode));
}

export function openExactEvent(
  apiBase,
  eventId,
  targetEvidenceOrdinal,
  capability,
  request = fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Memory Inspector");
  const canonicalEventId = String(eventId ?? "");
  const canonicalOrdinal =
    targetEvidenceOrdinal == null ? null : String(targetEvidenceOrdinal);
  if (
    canonicalOrdinal !== null &&
    (!/^(?:0|[1-9][0-9]{0,2})$/.test(canonicalOrdinal) ||
      Number(canonicalOrdinal) > 255)
  ) {
    throw new Error(
      "Exact Event target signed Evidence ordinal must be from 0 to 255.",
    );
  }
  return requestJson(
    buildExactEventUrl(apiBase, canonicalEventId),
    request,
    {
      Accept: "application/json",
      [MEMORY_CAPABILITY_HEADER]: token,
    },
    signal,
  ).then((payload) =>
    validateExactEventEnvelope(payload, canonicalEventId, canonicalOrdinal),
  );
}

export function openEventEvidence(
  apiBase,
  eventId,
  referenceOrdinal,
  expectedEvidenceId,
  capability,
  request = fetch,
) {
  const token = requireCapability(capability, "Evidence");
  const canonicalEventId = String(eventId).trim();
  const canonicalOrdinal = String(referenceOrdinal).trim();
  const canonicalEvidenceId = String(expectedEvidenceId).trim();
  if (!CANONICAL_UUID.test(canonicalEvidenceId)) {
    throw new Error("Evidence ID must be a canonical UUIDv7.");
  }
  return requestJson(
    buildEventEvidenceUrl(apiBase, canonicalEventId, canonicalOrdinal),
    request,
    {
      Accept: "application/json",
      [EVIDENCE_CAPABILITY_HEADER]: token,
    },
  ).then((payload) => {
    if (
      payload?.event_id !== canonicalEventId ||
      payload?.reference_ordinal !== canonicalOrdinal ||
      payload?.evidence_id !== canonicalEvidenceId ||
      payload?.selector_profile !== EVIDENCE_SELECTOR_PROFILE ||
      !HEX_32_BYTES.test(payload?.content_sha256 || "") ||
      !UNSIGNED_DECIMAL.test(payload?.file_bytes || "") ||
      !EVIDENCE_PRIVACY_CLASSES.has(payload?.privacy_class) ||
      typeof payload?.topic !== "string" ||
      !payload.topic ||
      !payload?.selection ||
      !isOptionalUnsignedDecimal(payload.selection.start_time_ns) ||
      !isOptionalUnsignedDecimal(payload.selection.end_time_exclusive_ns) ||
      !isOptionalUnsignedDecimal(payload.selection.frame_start) ||
      !isOptionalUnsignedDecimal(payload.selection.frame_end_exclusive) ||
      !Array.isArray(payload?.messages) ||
      !payload.messages.every((message) =>
        [
          message?.message_ordinal,
          message?.channel_message_ordinal,
          message?.channel_id,
          message?.log_time_ns,
          message?.publish_time_ns,
        ].every(
          (value) => typeof value === "string" && UNSIGNED_DECIMAL.test(value),
        ),
      )
    ) {
      throw new Error(
        "Evidence response does not match the requested signed reference.",
      );
    }
    return payload;
  });
}

export function openEventInRerun(
  apiBase,
  eventId,
  referenceOrdinal,
  capability,
  request = fetch,
  signal = null,
) {
  const token = requireCapability(capability, "Evidence");
  return requestJson(
    buildRerunOpenUrl(apiBase, eventId, referenceOrdinal),
    request,
    {
      Accept: "application/json",
      [EVIDENCE_CAPABILITY_HEADER]: token,
    },
    signal,
    "POST",
  ).then(validateRerunOpenReceipt);
}

export function createLatestRequestGate() {
  let current = 0;
  return {
    next() {
      current += 1;
      return current;
    },
    isCurrent(candidate) {
      return candidate === current;
    },
  };
}

function stateCard(title, detail, tone = "") {
  return `<div class="state-card ${escapeHtml(tone)}"><strong>${escapeHtml(title)}</strong><span>${escapeHtml(detail)}</span></div>`;
}

function setupInspector() {
  const queryForm = document.querySelector("#event-query-form");
  const exactEventForm = document.querySelector("#exact-event-form");
  const exactApiBase = document.querySelector("#exact-api-base");
  const exactEventId = document.querySelector("#exact-event-id");
  const memoryCapability = document.querySelector("#memory-capability");
  const loadExactEventButton = document.querySelector("#load-exact-event");
  const apiBase = document.querySelector("#api-base");
  const robotId = document.querySelector("#robot-id");
  const bootId = document.querySelector("#boot-id");
  const timeMode = document.querySelector("#time-mode");
  const eventType = document.querySelector("#event-type");
  const fromNs = document.querySelector("#from-ns");
  const throughNs = document.querySelector("#through-ns");
  const timelineCapability = document.querySelector("#timeline-capability");
  const loadEventsButton = document.querySelector("#load-events");
  const loadNextButton = document.querySelector("#load-next");
  const timelineStatus = document.querySelector("#timeline-status");
  const timelineResults = document.querySelector("#timeline-results");
  const timelineTitle = document.querySelector("#timeline-title");
  const timelineQueryTitle = document.querySelector("#timeline-query-title");
  const timelineQueryNote = document.querySelector("#timeline-query-note");
  const queryKicker = document.querySelector("#query-kicker");
  const resultsKicker = document.querySelector("#results-kicker");
  const inspectorTitle = document.querySelector("#inspector-title");
  const inspectorLede = document.querySelector("#inspector-lede");
  const inspectorAuthorityText = document.querySelector(
    "#inspector-authority-text",
  );

  const evidenceStatus = document.querySelector("#evidence-status");
  const evidenceContext = document.querySelector("#evidence-context");
  const evidenceResults = document.querySelector("#evidence-results");
  const evidenceCapability = document.querySelector("#evidence-capability");

  let activeQuery = null;
  let nextPageCursor = null;
  let timelineAbortController = null;
  const timelineRequests = createLatestRequestGate();
  const evidenceSelectionRequests = createLatestRequestGate();
  let resolvedExactApiBase = null;
  let exactTarget = null;
  let exactTargetError = null;
  try {
    exactTarget = parseExactEventTarget(globalThis.location?.search ?? "");
  } catch (error) {
    exactTargetError = error;
  }

  function setStatus(element, message, tone = "") {
    element.textContent = message;
    element.dataset.tone = tone;
  }

  function resetEvidenceSelection() {
    evidenceContext.textContent =
      "Select an available evidence reference from the loaded immutable Event.";
    setStatus(
      evidenceStatus,
      "Evidence resolves by admitted event ID and signed reference ordinal.",
    );
    evidenceResults.innerHTML = stateCard(
      "No evidence selected",
      "Verified content identity and exact message coordinates will appear here.",
    );
  }

  function setTimelineBusy(busy) {
    queryForm.setAttribute("aria-busy", String(busy));
    timelineResults.setAttribute("aria-busy", String(busy));
    for (const control of queryForm.elements) {
      control.disabled = busy;
    }
    loadEventsButton.disabled = busy;
    loadNextButton.disabled = busy;
  }

  function setExactEventBusy(busy) {
    exactEventForm.setAttribute("aria-busy", String(busy));
    timelineResults.setAttribute("aria-busy", String(busy));
    for (const control of exactEventForm.elements) {
      control.disabled = busy;
    }
    loadExactEventButton.disabled = busy;
  }

  function readTimelineQuery() {
    return Object.freeze({
      robotId: robotId.value,
      bootId: bootId.value,
      mode: timeMode.value,
      eventType: eventType.value,
      fromNs: fromNs.value,
      throughNs: throughNs.value,
    });
  }

  function activeEvidenceApiBase() {
    if (!exactTarget) return apiBase.value;
    if (resolvedExactApiBase === null) {
      throw new Error(
        "Reload the exact Event before resolving its Evidence reference.",
      );
    }
    return resolvedExactApiBase;
  }

  async function loadEvents(query) {
    const requestSequence = timelineRequests.next();
    timelineAbortController?.abort();
    const controller = new AbortController();
    timelineAbortController = controller;
    evidenceSelectionRequests.next();
    setTimelineBusy(true);
    setStatus(timelineStatus, "Planning the bounded fixed snapshot…");
    timelineResults.innerHTML = stateCard(
      "Loading bounded replay",
      "Waiting for the localhost timeline API and complete-snapshot diagnostics.",
      "loading",
    );

    try {
      const payload = await openTimelinePage(
        apiBase.value,
        query,
        timelineCapability.value,
        fetch,
        controller.signal,
      );
      if (!timelineRequests.isCurrent(requestSequence)) return;
      timelineResults.innerHTML = renderEventTimeline(payload, query.mode);
      nextPageCursor = payload.next_page_cursor;
      loadNextButton.hidden = !nextPageCursor;
      const modeLabel =
        payload.mode === "record" ? "record time" : "observed time";
      const loadedEvents = countLabel(
        payload.events.length,
        "page event",
        "page events",
      );
      const ambiguities = countLabel(
        payload.ambiguities.length,
        "ambiguity",
        "ambiguities",
      );
      const conflicts = countLabel(
        payload.causal_time_conflicts.length,
        "causal/time conflict",
      );
      setStatus(
        timelineStatus,
        `${loadedEvents} loaded in ${modeLabel} order. Complete snapshot: ${ambiguities}, ${conflicts}.`,
        "success",
      );
    } catch (error) {
      if (
        !timelineRequests.isCurrent(requestSequence) ||
        error?.name === "AbortError"
      ) {
        return;
      }
      loadNextButton.hidden = !nextPageCursor;
      timelineResults.innerHTML = stateCard(
        "Timeline unavailable",
        error.message,
        "error",
      );
      setStatus(timelineStatus, error.message, "error");
    } finally {
      if (timelineRequests.isCurrent(requestSequence)) {
        setTimelineBusy(false);
        timelineAbortController = null;
      }
    }
  }

  async function loadExactEventTarget() {
    if (!exactTarget) return;
    const requestSequence = timelineRequests.next();
    timelineAbortController?.abort();
    const controller = new AbortController();
    timelineAbortController = controller;
    const requestApiBase = exactApiBase.value;
    resolvedExactApiBase = null;
    evidenceSelectionRequests.next();
    resetEvidenceSelection();
    setExactEventBusy(true);
    setStatus(timelineStatus, "Opening the exact immutable Event…");
    timelineResults.innerHTML = stateCard(
      "Loading exact Event",
      "Waiting for the localhost memory API.",
      "loading",
    );

    try {
      const payload = await openExactEvent(
        requestApiBase,
        exactTarget.eventId,
        exactTarget.evidenceOrdinal,
        memoryCapability.value,
        fetch,
        controller.signal,
      );
      if (!timelineRequests.isCurrent(requestSequence)) return;
      const rendered = renderExactEvent(
        payload,
        exactTarget.eventId,
        exactTarget.evidenceOrdinal,
      );
      resolvedExactApiBase = requestApiBase;
      timelineResults.innerHTML = rendered;
      setStatus(
        timelineStatus,
        exactTarget.evidenceOrdinal === null
          ? "Exact immutable Event loaded."
          : `Exact immutable Event loaded; signed Evidence reference ${Number(exactTarget.evidenceOrdinal) + 1} is targeted.`,
        "success",
      );
      const target = timelineResults.querySelector(
        '[data-exact-target="true"]',
      );
      if (target) {
        target.focus({ preventScroll: true });
        target.scrollIntoView({ behavior: "smooth", block: "center" });
      }
    } catch (error) {
      if (
        !timelineRequests.isCurrent(requestSequence) ||
        error?.name === "AbortError"
      ) {
        return;
      }
      timelineResults.innerHTML = stateCard(
        "Exact Event unavailable",
        error.message,
        "error",
      );
      setStatus(timelineStatus, error.message, "error");
    } finally {
      if (timelineRequests.isCurrent(requestSequence)) {
        setExactEventBusy(false);
        timelineAbortController = null;
      }
    }
  }

  async function loadEvidence(
    eventId,
    referenceOrdinal,
    expectedEvidenceId,
    referenceButton,
  ) {
    const requestSequence = evidenceSelectionRequests.next();
    referenceButton.disabled = true;
    setStatus(evidenceStatus, "Resolving exact MCAP messages…");
    evidenceResults.innerHTML = stateCard(
      "Reading evidence",
      "Resolving the signed event reference through the evidence catalog.",
      "loading",
    );

    try {
      const payload = await openEventEvidence(
        activeEvidenceApiBase(),
        eventId,
        referenceOrdinal,
        expectedEvidenceId,
        evidenceCapability.value,
      );
      if (!evidenceSelectionRequests.isCurrent(requestSequence)) return;
      evidenceResults.innerHTML = renderEvidenceResult(payload);
      setStatus(
        evidenceStatus,
        `${payload.messages.length} exact ${payload.messages.length === 1 ? "message" : "messages"} resolved from the admitted event reference.`,
        "success",
      );
    } catch (error) {
      if (!evidenceSelectionRequests.isCurrent(requestSequence)) return;
      evidenceResults.innerHTML = stateCard(
        "Evidence unavailable",
        error.message,
        "error",
      );
      setStatus(evidenceStatus, error.message, "error");
    } finally {
      referenceButton.disabled = false;
    }
  }

  async function loadRerun(eventId, referenceOrdinal, rerunButton) {
    const requestSequence = evidenceSelectionRequests.next();
    rerunButton.disabled = true;
    setStatus(
      evidenceStatus,
      "Opening an ephemeral exact projection in Rerun…",
    );
    evidenceResults.innerHTML = stateCard(
      "Opening Rerun",
      "The server is deriving the signed exact Evidence selection without exposing its source locator.",
      "loading",
    );

    try {
      const receipt = await openEventInRerun(
        activeEvidenceApiBase(),
        eventId,
        referenceOrdinal,
        evidenceCapability.value,
      );
      if (!evidenceSelectionRequests.isCurrent(requestSequence)) return;
      evidenceResults.innerHTML = renderRerunOpenReceipt(receipt);
      setStatus(
        evidenceStatus,
        "Ephemeral native Rerun was launched with the raw exact MCAP selection; readiness is not attested.",
        "success",
      );
    } catch (error) {
      if (!evidenceSelectionRequests.isCurrent(requestSequence)) return;
      evidenceResults.innerHTML = stateCard(
        "Rerun unavailable",
        error.message,
        "error",
      );
      setStatus(evidenceStatus, error.message, "error");
    } finally {
      rerunButton.disabled = false;
    }
  }

  queryForm.addEventListener("submit", (event) => {
    event.preventDefault();
    activeQuery = readTimelineQuery();
    nextPageCursor = null;
    loadNextButton.hidden = true;
    void loadEvents(activeQuery);
  });

  exactEventForm.addEventListener("submit", (event) => {
    event.preventDefault();
    void loadExactEventTarget();
  });

  loadNextButton.addEventListener("click", () => {
    if (!activeQuery || !nextPageCursor) return;
    void loadEvents(
      Object.freeze({
        ...activeQuery,
        pageCursor: nextPageCursor,
      }),
    );
  });

  queryForm.addEventListener("input", () => {
    timelineAbortController?.abort();
    timelineAbortController = null;
    timelineRequests.next();
    setTimelineBusy(false);
    if (!activeQuery) return;
    activeQuery = null;
    nextPageCursor = null;
    loadNextButton.hidden = true;
    setStatus(
      timelineStatus,
      "Query changed. Load a new fixed snapshot before paging.",
    );
  });

  timelineResults.addEventListener("click", (event) => {
    const rerun =
      event.target instanceof Element
        ? event.target.closest("button.rerun-ref")
        : null;
    if (rerun) {
      const eventId = rerun.dataset.eventId;
      const referenceOrdinal = rerun.dataset.referenceOrdinal;
      evidenceContext.textContent = `Event ${eventId} · signed Evidence reference ${Number(referenceOrdinal) + 1} · Rerun raw-only projection.`;
      void loadRerun(eventId, referenceOrdinal, rerun);
      document
        .querySelector("#evidence-title")
        .scrollIntoView({ behavior: "smooth", block: "start" });
      return;
    }
    const reference =
      event.target instanceof Element
        ? event.target.closest("button.evidence-ref")
        : null;
    if (!reference) return;

    const eventId = reference.dataset.eventId;
    const referenceOrdinal = reference.dataset.referenceOrdinal;
    const evidenceId = reference.dataset.evidenceId;
    evidenceContext.textContent = `Event ${eventId} · evidence reference ${Number(referenceOrdinal) + 1}.`;
    void loadEvidence(eventId, referenceOrdinal, evidenceId, reference);
    document
      .querySelector("#evidence-title")
      .scrollIntoView({ behavior: "smooth", block: "start" });
  });

  if (exactTarget || exactTargetError) {
    queryForm.hidden = true;
    exactEventForm.hidden = false;
    loadNextButton.hidden = true;
    inspectorTitle.textContent = "Exact immutable Event";
    inspectorLede.textContent =
      "Inspect one admitted Event, resolve its exact signed Evidence reference, or open its opaque raw-only projection in native Rerun.";
    inspectorAuthorityText.textContent =
      "Privacy and retention authority is not evaluated. The memory capability is a localhost mechanistic gate, not production authorization.";
    queryKicker.textContent = "01 / EXACT EVENT";
    timelineQueryTitle.textContent = "Open exact Event detail";
    timelineQueryNote.textContent =
      "The Event target comes only from this page's canonical URL parameters.";
    resultsKicker.textContent = "EXACT EVENT";
    timelineTitle.textContent = "Event detail";

    if (exactTargetError) {
      loadExactEventButton.disabled = true;
      timelineResults.innerHTML = stateCard(
        "Invalid exact Event target",
        exactTargetError.message,
        "error",
      );
      setStatus(timelineStatus, exactTargetError.message, "error");
    } else {
      exactEventId.value = exactTarget.eventId;
      setStatus(
        timelineStatus,
        exactTarget.evidenceOrdinal === null
          ? "Enter the memory capability to open this exact Event."
          : `Enter the memory capability to open this Event and target signed Evidence reference ${Number(exactTarget.evidenceOrdinal) + 1}.`,
      );
      timelineResults.innerHTML = stateCard(
        "Exact Event ready",
        "Submit the memory capability to request the immutable Event detail.",
      );
      memoryCapability.focus();
    }
  }
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#event-query-form")
) {
  setupInspector();
}
