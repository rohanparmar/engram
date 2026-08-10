const UNSIGNED_DECIMAL = /^[0-9]+$/;
const CANONICAL_UUID =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SHA256_HEX = /^[0-9a-f]{64}$/;
const LOCAL_EVIDENCE_CAPABILITY = /^[\x21-\x7e]{32,256}$/;
const EVIDENCE_CAPABILITY_HEADER = "X-Engram-Evidence-Capability";
const EVIDENCE_SELECTOR_PROFILE =
  "mcap-log-time-channel-order-half-open-v0";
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
  return value == null || (typeof value === "string" && UNSIGNED_DECIMAL.test(value));
}

export function buildEventsUrl(
  apiBase,
  { robotId, bootId, afterSequence = "" },
) {
  const url = apiUrl(apiBase, "/v1/events");
  url.searchParams.set("robot_id", robotId.trim());
  url.searchParams.set("boot_id", bootId.trim());
  if (afterSequence.trim()) {
    requireUnsignedDecimal(afterSequence.trim(), "After sequence");
    url.searchParams.set("after_sequence", afterSequence.trim());
  }
  return url.href;
}

export function buildEventEvidenceUrl(apiBase, eventId, referenceOrdinal) {
  const canonicalEventId = String(eventId).trim();
  const ordinal = String(referenceOrdinal).trim();
  if (!CANONICAL_UUID.test(canonicalEventId)) {
    throw new Error("Event ID must be a canonical UUID.");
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

function renderEvent(event, index) {
  const sequence = event?.source_sequence ?? "—";
  const signature = event?.signature;
  const signatureStatus = signature
    ? `Signature present · ${signature.algorithm || "algorithm unknown"} · not locally verified`
    : "Signature absent";
  const evidenceReferences = Array.isArray(event?.evidence_refs)
    ? event.evidence_refs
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
        ${codeField("Content integrity", event?.content_hash ? "Hash present" : "Hash absent", event?.content_hash)}
        ${codeField("Source integrity", signatureStatus, signature?.value)}
        ${codeField("Signature key", signature ? "Key ID" : "Key unavailable", signature?.key_id)}
        ${field("Signature time", signature?.signed_at_ns ? `${signature.signed_at_ns} ns` : "—")}
      </dl>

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

export function renderEventTimeline(events) {
  if (!Array.isArray(events)) {
    throw new Error("Events response must contain an events array.");
  }
  if (!events.length) {
    return '<div class="state-card"><strong>No events found</strong><span>Try another robot, boot, or sequence cursor.</span></div>';
  }
  return `<ol class="timeline" aria-label="Events in ascending source sequence">${events
    .map(renderEvent)
    .join("")}</ol>`;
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
    throw new Error("Evidence response must contain verified catalog identity.");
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
) {
  const response = await request(url, {
    headers,
  });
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

export function openEventEvidence(
  apiBase,
  eventId,
  referenceOrdinal,
  expectedEvidenceId,
  capability,
  request = fetch,
) {
  const token = String(capability);
  const canonicalEventId = String(eventId).trim();
  const canonicalOrdinal = String(referenceOrdinal).trim();
  const canonicalEvidenceId = String(expectedEvidenceId).trim();
  if (!CANONICAL_UUID.test(canonicalEvidenceId)) {
    throw new Error("Evidence ID must be a canonical UUID.");
  }
  if (!LOCAL_EVIDENCE_CAPABILITY.test(token)) {
    throw new Error(
      "Evidence capability must be 32 to 256 printable ASCII characters without spaces.",
    );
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
      throw new Error("Evidence response does not match the requested signed reference.");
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
  const afterSequence = document.querySelector("#after-sequence");
  const loadEventsButton = document.querySelector("#load-events");
  const loadNextButton = document.querySelector("#load-next");
  const timelineStatus = document.querySelector("#timeline-status");
  const timelineResults = document.querySelector("#timeline-results");

  const evidenceStatus = document.querySelector("#evidence-status");
  const evidenceContext = document.querySelector("#evidence-context");
  const evidenceResults = document.querySelector("#evidence-results");
  const evidenceCapability = document.querySelector("#evidence-capability");

  let nextAfterSequence = null;
  const evidenceRequests = createLatestRequestGate();

  function setStatus(element, message, tone = "") {
    element.textContent = message;
    element.dataset.tone = tone;
  }

  async function loadEvents() {
    evidenceRequests.next();
    loadEventsButton.disabled = true;
    loadNextButton.disabled = true;
    setStatus(timelineStatus, "Loading immutable events…");
    timelineResults.innerHTML = stateCard(
      "Loading timeline",
      "Waiting for the localhost Event API.",
      "loading",
    );

    try {
      const url = buildEventsUrl(apiBase.value, {
        robotId: robotId.value,
        bootId: bootId.value,
        afterSequence: afterSequence.value,
      });
      const payload = await requestJson(url);
      timelineResults.innerHTML = renderEventTimeline(payload.events);
      nextAfterSequence = payload.next_after_sequence;
      loadNextButton.hidden = !nextAfterSequence;
      setStatus(
        timelineStatus,
        `${payload.events.length} ${payload.events.length === 1 ? "event" : "events"} loaded in ascending source sequence.`,
        "success",
      );
    } catch (error) {
      nextAfterSequence = null;
      loadNextButton.hidden = true;
      timelineResults.innerHTML = stateCard(
        "Timeline unavailable",
        error.message,
        "error",
      );
      setStatus(timelineStatus, error.message, "error");
    } finally {
      loadEventsButton.disabled = false;
      loadNextButton.disabled = false;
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
    void loadEvents();
  });

  loadNextButton.addEventListener("click", () => {
    if (!nextAfterSequence) return;
    afterSequence.value = nextAfterSequence;
    void loadEvents();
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

if (typeof document !== "undefined") {
  setupInspector();
}
