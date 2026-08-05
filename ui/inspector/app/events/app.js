const UNSIGNED_DECIMAL = /^[0-9]+$/;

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

export function buildEvidenceUrl(apiBase, file, logTimeNs) {
  const relativeFile = file.trim();
  if (
    !relativeFile ||
    relativeFile.startsWith("/") ||
    /^[A-Za-z]:[\\/]/.test(relativeFile)
  ) {
    throw new Error("Evidence file must be a relative path.");
  }
  requireUnsignedDecimal(logTimeNs.trim(), "Log time");

  const url = apiUrl(apiBase, "/v1/evidence/lookup");
  url.searchParams.set("file", relativeFile);
  url.searchParams.set("log_time_ns", logTimeNs.trim());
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

function renderEvidenceReference(reference, index) {
  const evidenceId = reference?.evidence_id || `reference-${index + 1}`;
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
      data-evidence-id="${escapeHtml(evidenceId)}"
      data-log-time-ns="${escapeHtml(startTime)}"
      aria-label="Open exact lookup for evidence ${escapeHtml(evidenceId)}"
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
                .map(renderEvidenceReference)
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
      <strong>Sequence ${escapeHtml(message?.sequence ?? "—")}</strong>
      <span>Channel ${escapeHtml(message?.channel_id ?? "—")} · message ${escapeHtml(message?.message_ordinal ?? "—")}</span>
    </div>
    <dl>
      ${field("Log time", `${message?.log_time_ns ?? "—"} ns`)}
      ${field("Publish time", `${message?.publish_time_ns ?? "—"} ns`)}
      ${field("Payload", `${message?.data_bytes ?? "—"} bytes`)}
      ${codeField("Payload SHA-256", "Exact bytes", message?.data_byte_sha256)}
    </dl>
  </li>`;
}

export function renderEvidenceResult(result) {
  const file = result?.file;
  const messages = Array.isArray(result?.messages) ? result.messages : [];
  if (!file) {
    throw new Error("Evidence response must contain file identity.");
  }

  return `<article class="evidence-result">
    <header>
      <div>
        <p class="kicker">EXACT FILE RECEIPT</p>
        <h3>${escapeHtml(file.relative_path || "Unknown file")}</h3>
      </div>
      <span class="match-count">${messages.length} exact ${messages.length === 1 ? "match" : "matches"}</span>
    </header>
    <dl class="file-receipt">
      ${field("Size", `${file.file_bytes ?? "—"} bytes`)}
      ${codeField("File SHA-256", "Exact bytes", file.byte_integrity_sha256)}
    </dl>
    ${
      messages.length
        ? `<ol class="message-list">${messages.map(renderMessage).join("")}</ol>`
        : '<div class="state-card"><strong>No exact messages</strong><span>The API returned an empty exact-match set.</span></div>'
    }
  </article>`;
}

async function requestJson(url) {
  const response = await fetch(url, {
    headers: { Accept: "application/json" },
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

  const evidenceForm = document.querySelector("#evidence-lookup-form");
  const evidenceFile = document.querySelector("#evidence-file");
  const evidenceLogTime = document.querySelector("#evidence-log-time");
  const evidenceButton = document.querySelector("#lookup-evidence");
  const evidenceStatus = document.querySelector("#evidence-status");
  const evidenceContext = document.querySelector("#evidence-context");
  const evidenceResults = document.querySelector("#evidence-results");

  let nextAfterSequence = null;

  function setStatus(element, message, tone = "") {
    element.textContent = message;
    element.dataset.tone = tone;
  }

  async function loadEvents() {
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

  async function loadEvidence() {
    evidenceButton.disabled = true;
    setStatus(evidenceStatus, "Resolving exact MCAP messages…");
    evidenceResults.innerHTML = stateCard(
      "Reading evidence",
      "Hashing the selected file and matching exact log time.",
      "loading",
    );

    try {
      const url = buildEvidenceUrl(
        apiBase.value,
        evidenceFile.value,
        evidenceLogTime.value,
      );
      const payload = await requestJson(url);
      evidenceResults.innerHTML = renderEvidenceResult(payload);
      setStatus(
        evidenceStatus,
        `${payload.messages.length} exact ${payload.messages.length === 1 ? "message" : "messages"} resolved without timestamp rounding.`,
        "success",
      );
    } catch (error) {
      evidenceResults.innerHTML = stateCard(
        "Evidence unavailable",
        error.message,
        "error",
      );
      setStatus(evidenceStatus, error.message, "error");
    } finally {
      evidenceButton.disabled = false;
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

  evidenceForm.addEventListener("submit", (event) => {
    event.preventDefault();
    void loadEvidence();
  });

  timelineResults.addEventListener("click", (event) => {
    const reference =
      event.target instanceof Element
        ? event.target.closest(".evidence-ref")
        : null;
    if (!reference) return;

    const evidenceId = reference.dataset.evidenceId;
    const logTime = reference.dataset.logTimeNs;
    evidenceContext.textContent = `Selected evidence ${evidenceId}.`;
    if (logTime && UNSIGNED_DECIMAL.test(logTime)) {
      evidenceLogTime.value = logTime;
    } else {
      evidenceLogTime.value = "";
    }

    if (evidenceFile.value.trim() && evidenceLogTime.value.trim()) {
      void loadEvidence();
      return;
    }

    setStatus(
      evidenceStatus,
      "Evidence reference selected. Enter its relative MCAP file to resolve the exact message.",
    );
    (evidenceFile.value.trim() ? evidenceLogTime : evidenceFile).focus();
    document
      .querySelector("#evidence-title")
      .scrollIntoView({ behavior: "smooth", block: "start" });
  });
}

if (typeof document !== "undefined") {
  setupInspector();
}
