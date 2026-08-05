const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;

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

function requireEntityId(value) {
  const entityId = String(value).trim();
  if (!UUID_V7.test(entityId)) {
    throw new Error("Subject entity ID must be a canonical UUIDv7.");
  }
  return entityId;
}

function requireWorldTime(value) {
  const worldAt = String(value).trim();
  if (!RFC3339_EXACT.test(worldAt)) {
    throw new Error(
      "World time must be an RFC 3339 timestamp with an explicit offset.",
    );
  }
  return worldAt;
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

export async function projectOwnership(
  apiBase,
  { subjectEntityId, worldAt },
  fetcher = globalThis.fetch,
) {
  const subject_entity_id = requireEntityId(subjectEntityId);
  const world_at = requireWorldTime(worldAt);
  const url = apiUrl(apiBase, "/v1/ownership:project");
  return requestJson(fetcher, url.href, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify({ subject_entity_id, world_at }),
  });
}

export async function refreshOwnership(
  apiBase,
  subjectEntityId,
  fetcher = globalThis.fetch,
) {
  const entityId = requireEntityId(subjectEntityId);
  const url = apiUrl(apiBase, `/v1/ownership/${encodeURIComponent(entityId)}`);
  return requestJson(fetcher, url.href, {
    method: "GET",
    headers: { Accept: "application/json" },
  });
}

function words(value, fallback = "Unknown") {
  const text = String(value ?? "").trim();
  if (!text) return fallback;
  return text.replaceAll("_", " ");
}

function title(value, fallback = "Unknown") {
  const text = words(value, fallback).toLowerCase();
  return text.replace(/(^|\s)\S/g, (letter) => letter.toUpperCase());
}

function entityName(entity, fallback = "Unknown entity") {
  if (typeof entity === "string") return entity;
  return entity?.display_name || entity?.entity_id || fallback;
}

function entityId(entity) {
  return typeof entity === "string" ? entity : entity?.entity_id;
}

function exactTime(value, empty = "Open-ended") {
  return value ? `<code>${escapeHtml(value)}</code>` : `<span>${empty}</span>`;
}

function entityReference(entity, fallback) {
  return `<span class="entity-reference">
    <strong>${escapeHtml(entityName(entity, fallback))}</strong>
    ${entityId(entity) ? `<code>${escapeHtml(entityId(entity))}</code>` : ""}
  </span>`;
}

function renderAlternatives(alternatives) {
  if (!alternatives.length) {
    return '<span class="quiet">None returned</span>';
  }
  return `<ul class="entity-list">${alternatives
    .map((owner) => `<li>${entityReference(owner, "Unnamed owner")}</li>`)
    .join("")}</ul>`;
}

function renderClaimIds(ids, tone) {
  if (!ids.length) return '<span class="quiet">None</span>';
  return `<ul class="id-list ${escapeHtml(tone)}">${ids
    .map(
      (claimId) =>
        `<li><a href="#claim-${escapeHtml(claimId)}"><code>${escapeHtml(claimId)}</code></a></li>`,
    )
    .join("")}</ul>`;
}

function renderHistorySnapshot(snapshot, index) {
  const alternatives = Array.isArray(snapshot?.alternative_owners)
    ? snapshot.alternative_owners
    : [];
  const supporting = Array.isArray(snapshot?.supporting_claim_ids)
    ? snapshot.supporting_claim_ids
    : [];
  const contradicting = Array.isArray(snapshot?.contradicting_claim_ids)
    ? snapshot.contradicting_claim_ids
    : [];
  const disputed = snapshot?.status === "DISPUTED";
  const owner = snapshot?.selected_owner
    ? entityReference(snapshot.selected_owner, "Unnamed owner")
    : `<strong>${disputed ? "No single owner selected" : "No owner selected"}</strong>`;

  return `<li class="history-step">
    <article aria-labelledby="history-${index}">
      <header>
        <span class="step-number">${String(index + 1).padStart(2, "0")}</span>
        <div>
          <p class="eyebrow">WORLD-TIME SNAPSHOT</p>
          <h3 id="history-${index}">${owner}</h3>
        </div>
        <span class="status-chip status-${escapeHtml(String(snapshot?.status || "unknown").toLowerCase())}">${escapeHtml(title(snapshot?.status))}</span>
      </header>
      <dl class="snapshot-grid">
        <div><dt>Valid from</dt><dd>${exactTime(snapshot?.valid_from, "Not returned")}</dd></div>
        <div><dt>Valid to</dt><dd>${exactTime(snapshot?.valid_to)}</dd></div>
        <div><dt>Alternative owners</dt><dd>${renderAlternatives(alternatives)}</dd></div>
        <div><dt>Supporting claims</dt><dd>${renderClaimIds(supporting, "supports")}</dd></div>
        <div><dt>Contradicting claims</dt><dd>${renderClaimIds(contradicting, "contradicts")}</dd></div>
      </dl>
    </article>
  </li>`;
}

function renderReasonCodes(reasonCodes) {
  if (!reasonCodes.length) {
    return '<span class="quiet">No validator reasons returned</span>';
  }
  return `<ul class="reason-list">${reasonCodes
    .map((reason) => `<li>${escapeHtml(words(reason))}</li>`)
    .join("")}</ul>`;
}

function renderClaim(claim) {
  const claimId = String(claim?.claim_id || "unknown-claim");
  const eventId = String(claim?.source_event_id || "");
  const relationship = String(claim?.relationship || "UNKNOWN");
  const tone = relationship === "SUPPORTS" ? "supports" : "contradicts";
  const reasons = Array.isArray(claim?.reason_codes) ? claim.reason_codes : [];

  return `<li id="claim-${escapeHtml(claimId)}" class="claim-card ${tone}">
    <article aria-labelledby="claim-title-${escapeHtml(claimId)}">
      <nav class="lineage-flow" aria-label="Event to claim to belief lineage">
        <a class="flow-node" href="../events/?event_id=${encodeURIComponent(eventId)}">
          <span>EVENT</span>
          <code>${escapeHtml(eventId || "Not returned")}</code>
        </a>
        <span class="flow-arrow" aria-hidden="true">→</span>
        <a class="flow-node current" href="#claim-${escapeHtml(claimId)}">
          <span>CLAIM</span>
          <code>${escapeHtml(claimId)}</code>
        </a>
        <span class="flow-arrow" aria-hidden="true">→</span>
        <a class="flow-node" href="#belief-summary">
          <span>BELIEF</span>
          <code>current projection</code>
        </a>
      </nav>

      <header class="claim-header">
        <div>
          <p class="eyebrow">${escapeHtml(relationship)}</p>
          <h3 id="claim-title-${escapeHtml(claimId)}">${escapeHtml(entityName(claim?.owner, "Owner not returned"))}</h3>
          <code>${escapeHtml(claimId)}</code>
        </div>
        <span class="verdict verdict-${escapeHtml(String(claim?.verdict || "unknown").toLowerCase())}">${escapeHtml(words(claim?.verdict))}</span>
      </header>

      <dl class="claim-grid">
        <div><dt>Owner entity</dt><dd>${entityReference(claim?.owner, "Owner not returned")}</dd></div>
        <div><dt>Initial confidence</dt><dd><code>${escapeHtml(claim?.initial_confidence ?? "Not returned")}</code></dd></div>
        <div><dt>World-valid from</dt><dd>${exactTime(claim?.valid_from, "Not returned")}</dd></div>
        <div><dt>World-valid to</dt><dd>${exactTime(claim?.valid_to)}</dd></div>
        <div><dt>Recorded at</dt><dd>${exactTime(claim?.recorded_at, "Not returned")}</dd></div>
        <div><dt>Source event</dt><dd><a href="../events/?event_id=${encodeURIComponent(eventId)}"><code>${escapeHtml(eventId || "Not returned")}</code></a></dd></div>
        <div class="claim-reasons"><dt>Validator reasons</dt><dd>${renderReasonCodes(reasons)}</dd></div>
      </dl>
    </article>
  </li>`;
}

function validateResponse(result) {
  if (
    !result ||
    typeof result !== "object" ||
    !result.subject ||
    !result.belief
  ) {
    throw new Error(
      "Ownership response must contain subject and belief objects.",
    );
  }
  if (!Array.isArray(result.claims) || !Array.isArray(result.history)) {
    throw new Error(
      "Ownership response must contain claims and history arrays.",
    );
  }
}

export function renderOwnershipTrace(result) {
  validateResponse(result);
  const { subject, belief, claims, history } = result;
  const alternatives = Array.isArray(belief.alternative_owners)
    ? belief.alternative_owners
    : [];
  const disputed = belief.status === "DISPUTED";
  const selectedOwner = belief.selected_owner;
  const ownerTitle = selectedOwner
    ? entityName(selectedOwner, "Unnamed owner")
    : disputed
      ? "No single owner selected"
      : "No owner selected";

  return `<div class="ownership-trace">
    <section id="belief-summary" class="belief-summary" aria-labelledby="belief-question">
      <header>
        <div>
          <p class="eyebrow">CURRENT OWNERSHIP BELIEF</p>
          <h2 id="belief-question">Why does Engram believe this?</h2>
        </div>
        <div class="status-stack">
          <span class="status-chip status-${escapeHtml(String(belief.status || "unknown").toLowerCase())}">${escapeHtml(title(belief.status))}</span>
          <span class="outcome-chip">Outcome · ${escapeHtml(words(result.outcome))}</span>
        </div>
      </header>

      <div class="answer-grid">
        <div class="subject-block">
          <span>Subject</span>
          <strong>${escapeHtml(subject.display_name || "Unnamed subject")}</strong>
          <code>${escapeHtml(subject.entity_id || "Entity ID not returned")}</code>
          <small>Status · ${escapeHtml(title(subject.status))}</small>
        </div>
        <div class="ownership-arrow" aria-hidden="true">→</div>
        <div class="owner-block ${selectedOwner ? "selected" : disputed ? "disputed" : "unknown"}">
          <span>${selectedOwner ? "Selected owner" : disputed ? "Disputed ownership" : "Unknown ownership"}</span>
          <strong>${escapeHtml(ownerTitle)}</strong>
          ${selectedOwner && entityId(selectedOwner) ? `<code>${escapeHtml(entityId(selectedOwner))}</code>` : ""}
          <small>Predicate · ${escapeHtml(belief.predicate || "owned_by")}</small>
        </div>
      </div>

      <dl class="belief-metadata">
        <div><dt>Probability</dt><dd><code>${escapeHtml(belief.probability ?? "Not returned")}</code></dd></div>
        <div><dt>Valid from</dt><dd>${exactTime(belief.valid_from, "Not returned")}</dd></div>
        <div><dt>Valid to</dt><dd>${exactTime(belief.valid_to)}</dd></div>
        <div><dt>Computed at</dt><dd>${exactTime(belief.computed_at, "Not returned")}</dd></div>
        <div><dt>Alternative owners</dt><dd>${renderAlternatives(alternatives)}</dd></div>
        <div><dt>Belief ID</dt><dd><code>${escapeHtml(belief.belief_id || "Not returned")}</code></dd></div>
        <div><dt>Projection version</dt><dd><code>${escapeHtml(belief.projection_version || "Not returned")}</code></dd></div>
        <div><dt>Adjudicator version</dt><dd><code>${escapeHtml(belief.adjudicator_version || "Not returned")}</code></dd></div>
      </dl>
    </section>

    <section class="history-section" aria-labelledby="history-title">
      <div class="section-heading">
        <div><p class="kicker">WORLD-TIME HISTORY</p><h2 id="history-title">How ownership changed</h2></div>
        <p>Snapshots remain in response order; timestamps are shown exactly as returned.</p>
      </div>
      ${
        history.length
          ? `<ol class="ownership-history">${history.map(renderHistorySnapshot).join("")}</ol>`
          : '<div class="state-card"><strong>No ownership history</strong><span>The response contains no historical snapshots.</span></div>'
      }
    </section>

    <section class="claims-section" aria-labelledby="claims-title">
      <div class="section-heading">
        <div><p class="kicker">EVENT → CLAIM → BELIEF</p><h2 id="claims-title">Claim lineage</h2></div>
        <p>Relationships and validator reasons are rendered as returned; no evidence or certainty is inferred.</p>
      </div>
      ${
        claims.length
          ? `<ol class="claim-list">${claims.map(renderClaim).join("")}</ol>`
          : '<div class="state-card"><strong>No claims returned</strong><span>The response contains no ownership claims or source events.</span></div>'
      }
    </section>
  </div>`;
}

function stateCard(titleText, detail, tone = "") {
  return `<div class="state-card ${escapeHtml(tone)}"><strong>${escapeHtml(titleText)}</strong><span>${escapeHtml(detail)}</span></div>`;
}

function setupOwnershipInspector() {
  const form = document.querySelector("#ownership-query-form");
  const apiBase = document.querySelector("#api-base");
  const subjectEntityId = document.querySelector("#subject-entity-id");
  const worldAt = document.querySelector("#world-at");
  const projectButton = document.querySelector("#project-ownership");
  const refreshButton = document.querySelector("#refresh-ownership");
  const status = document.querySelector("#ownership-status");
  const results = document.querySelector("#ownership-results");

  function setBusy(busy) {
    projectButton.disabled = busy;
    refreshButton.disabled = busy;
  }

  function announce(message, tone = "") {
    status.textContent = message;
    status.dataset.tone = tone;
  }

  async function load(mode) {
    setBusy(true);
    announce(
      mode === "project"
        ? "Projecting ownership at the exact world time…"
        : "Refreshing the persisted ownership trace…",
    );
    results.innerHTML = stateCard(
      "Loading ownership trace",
      "Waiting for the localhost ownership endpoint.",
      "loading",
    );

    try {
      const payload =
        mode === "project"
          ? await projectOwnership(apiBase.value, {
              subjectEntityId: subjectEntityId.value,
              worldAt: worldAt.value,
            })
          : await refreshOwnership(apiBase.value, subjectEntityId.value);
      results.innerHTML = renderOwnershipTrace(payload);
      announce(
        mode === "project"
          ? `Projected ${payload.subject.display_name || payload.subject.entity_id} at ${worldAt.value.trim()} without timestamp conversion.`
          : `Loaded persisted ownership for ${payload.subject.display_name || payload.subject.entity_id}.`,
        "success",
      );
    } catch (error) {
      results.innerHTML = stateCard(
        "Ownership trace unavailable",
        error.message,
        "error",
      );
      announce(error.message, "error");
    } finally {
      setBusy(false);
    }
  }

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    void load("project");
  });
  refreshButton.addEventListener("click", () => void load("refresh"));
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#ownership-query-form")
) {
  setupOwnershipInspector();
}
