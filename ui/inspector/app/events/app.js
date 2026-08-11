const UNSIGNED_DECIMAL = /^[0-9]+$/;
const SIGNED_DECIMAL = /^(?:0|-?[1-9][0-9]*)$/;
const CANONICAL_UUID =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SHA256_HEX = /^[0-9a-f]{64}$/;
const LOCAL_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const LOOPBACK_HOSTNAMES = new Set(["127.0.0.1", "[::1]", "localhost"]);
const TIMELINE_MODES = new Set(["observed", "record"]);
const REPLAY_PROFILE = "engram.event-replay/draft-m1-008-v1";
const TIMELINE_AUTHORIZATION_PROFILE =
  "engram.local-event-timeline-capability/v1";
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

function renderEvidenceReference(eventId, reference, referenceOrdinal) {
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

  return `<li>
    <button
      class="evidence-ref"
      type="button"
      data-event-id="${escapeHtml(eventId)}"
      data-reference-ordinal="${referenceOrdinal}"
      data-evidence-id="${escapeHtml(evidenceId)}"
      aria-label="Open evidence reference ${referenceOrdinal + 1} for event ${escapeHtml(eventId)}"
    >
      <span class="evidence-ref-title">Evidence ${escapeHtml(evidenceId)}</span>
      <span>${escapeHtml(reference?.channel_or_topic || "Topic not recorded")}</span>
      <span>${escapeHtml(window)} · ${escapeHtml(frames)}</span>
      ${reference?.coordinate_frame ? `<span>Frame: ${escapeHtml(reference.coordinate_frame)}</span>` : ""}
    </button>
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

function renderEvent(event, index) {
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
                .map((reference, ordinal) =>
                  renderEvidenceReference(event?.event_id, reference, ordinal),
                )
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
  if (!SHA256_HEX.test(page.scope_configuration_id || "")) {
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
        .map(renderEvent)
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

async function requestJson(
  url,
  request = fetch,
  headers = { Accept: "application/json" },
  signal = null,
) {
  const options = { headers };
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
      !SHA256_HEX.test(payload?.content_sha256 || "") ||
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

  const evidenceStatus = document.querySelector("#evidence-status");
  const evidenceContext = document.querySelector("#evidence-context");
  const evidenceResults = document.querySelector("#evidence-results");
  const evidenceCapability = document.querySelector("#evidence-capability");

  let activeQuery = null;
  let nextPageCursor = null;
  let timelineAbortController = null;
  const timelineRequests = createLatestRequestGate();
  const evidenceRequests = createLatestRequestGate();

  function setStatus(element, message, tone = "") {
    element.textContent = message;
    element.dataset.tone = tone;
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

  async function loadEvents(query) {
    const requestSequence = timelineRequests.next();
    timelineAbortController?.abort();
    const controller = new AbortController();
    timelineAbortController = controller;
    evidenceRequests.next();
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

  async function loadEvidence(
    eventId,
    referenceOrdinal,
    expectedEvidenceId,
    referenceButton,
  ) {
    const requestSequence = evidenceRequests.next();
    referenceButton.disabled = true;
    setStatus(evidenceStatus, "Resolving exact MCAP messages…");
    evidenceResults.innerHTML = stateCard(
      "Reading evidence",
      "Resolving the signed event reference through the evidence catalog.",
      "loading",
    );

    try {
      const payload = await openEventEvidence(
        apiBase.value,
        eventId,
        referenceOrdinal,
        expectedEvidenceId,
        evidenceCapability.value,
      );
      if (!evidenceRequests.isCurrent(requestSequence)) return;
      evidenceResults.innerHTML = renderEvidenceResult(payload);
      setStatus(
        evidenceStatus,
        `${payload.messages.length} exact ${payload.messages.length === 1 ? "message" : "messages"} resolved from the admitted event reference.`,
        "success",
      );
    } catch (error) {
      if (!evidenceRequests.isCurrent(requestSequence)) return;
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

  queryForm.addEventListener("submit", (event) => {
    event.preventDefault();
    activeQuery = readTimelineQuery();
    nextPageCursor = null;
    loadNextButton.hidden = true;
    void loadEvents(activeQuery);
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
    const reference =
      event.target instanceof Element
        ? event.target.closest(".evidence-ref")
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
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#event-query-form")
) {
  setupInspector();
}
