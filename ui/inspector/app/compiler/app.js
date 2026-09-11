import { createLatestRequestGate } from "../identity-workflow.js";
import { compiledMemoryFixture, compilerFixtureInput } from "./fixture.js";

const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const POSITIVE_INTEGER = /^[1-9][0-9]*$/;
const FORMATS = new Set([
  "STRUCTURED",
  "PLANNER_TEXT",
  "BEHAVIOR_TREE_BLACKBOARD",
]);
const FORCE_BLOCKED_STATUSES = new Set([
  "DISPUTED",
  "UNKNOWN",
  "STALE",
  "SUPERSEDED",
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

function requireUuid(value, label) {
  const id = String(value ?? "").trim();
  if (!UUID_V7.test(id)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return id.toLowerCase();
}

function requireTimestamp(value, label) {
  const timestamp = String(value ?? "").trim();
  if (!RFC3339_EXACT.test(timestamp)) {
    throw new Error(
      `${label} must be an RFC 3339 timestamp with an explicit offset.`,
    );
  }
  return timestamp;
}

function requirePositiveInteger(value, label) {
  const exact = String(value ?? "").trim();
  if (!POSITIVE_INTEGER.test(exact)) {
    throw new Error(`${label} must be a positive integer.`);
  }
  const parsed = Number(exact);
  if (!Number.isSafeInteger(parsed)) {
    throw new Error(`${label} must be a safe positive integer.`);
  }
  return parsed;
}

function requireList(values, label, itemNormalizer = String) {
  if (!Array.isArray(values)) {
    throw new Error(`${label} must be an array.`);
  }
  const normalized = values.map((value) => itemNormalizer(value, label));
  return [...new Set(normalized)];
}

function requirePredicate(value) {
  const predicate = String(value ?? "").trim();
  if (!predicate) throw new Error("Predicates cannot contain empty values.");
  return predicate;
}

function requireFormat(value) {
  const format = String(value ?? "").trim();
  if (!FORMATS.has(format)) {
    throw new Error(`Unsupported output format: ${format || "empty"}.`);
  }
  return format;
}

function apiUrl(apiBase, path) {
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
  url.pathname = `${url.pathname.replace(/\/+$/, "")}${path}`;
  url.search = "";
  url.hash = "";
  return url;
}

export function splitList(value) {
  return String(value ?? "")
    .split(/[\n,]/)
    .map((item) => item.trim())
    .filter(Boolean);
}

export function createCompileRequest(input) {
  const formats = requireList(input?.formats, "Formats", requireFormat);
  if (!formats.length) {
    throw new Error("Select at least one output format.");
  }
  return {
    task_id: requireUuid(input?.taskId, "Task ID"),
    entity_hints: requireList(input?.entityHints, "Entity hints", (value) =>
      requireUuid(value, "Entity hint"),
    ),
    predicates: requireList(input?.predicates, "Predicates", requirePredicate),
    world_at: requireTimestamp(input?.worldAt, "World at"),
    max_items: requirePositiveInteger(input?.maxItems, "Max items"),
    max_text_bytes: requirePositiveInteger(
      input?.maxTextBytes,
      "Max text bytes",
    ),
    formats,
  };
}

function validateCompiledMemory(compiled) {
  if (
    !compiled ||
    typeof compiled !== "object" ||
    !compiled.structured ||
    typeof compiled.planner_text !== "string" ||
    !compiled.blackboard ||
    !compiled.blackboard.entries ||
    typeof compiled.blackboard.entries !== "object" ||
    Array.isArray(compiled.blackboard.entries)
  ) {
    throw new Error(
      "Compile response must contain structured, planner_text, and blackboard views.",
    );
  }
  for (const [name, value] of [
    ["structured.entities", compiled.structured.entities],
    ["structured.beliefs", compiled.structured.beliefs],
    ["structured.conflicts", compiled.structured.conflicts],
    ["structured.unknowns", compiled.structured.unknowns],
    ["structured.citations", compiled.structured.citations],
    ["omissions", compiled.omissions],
    ["recommended_verification", compiled.recommended_verification],
  ]) {
    if (!Array.isArray(value)) {
      throw new Error(`Compile response ${name} must be an array.`);
    }
  }
  return compiled;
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

export async function compileMemory(
  apiBase,
  input,
  fetcher = globalThis.fetch,
  signal,
) {
  const request = createCompileRequest(input);
  const url = apiUrl(apiBase, "/v1/memory:compile");
  const compiled = validateCompiledMemory(
    await requestJson(fetcher, url.href, {
      ...(signal ? { signal } : {}),
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
      },
      body: JSON.stringify(request),
    }),
  );
  return { request, compiled };
}

export function effectiveActionability(status, mask, current = true) {
  const normalizedStatus = String(status ?? "UNKNOWN").toUpperCase();
  const backendActionable = mask?.memory_actionable === true;
  const forcedBlocked =
    FORCE_BLOCKED_STATUSES.has(normalizedStatus) || current === false;
  return {
    actionable: backendActionable && !forcedBlocked,
    backendActionable,
    verificationRequired: mask?.verification_required === true || forcedBlocked,
    forcedBlocked,
  };
}

function exact(value, fallback = "Not returned") {
  return `<code>${escapeHtml(value ?? fallback)}</code>`;
}

function exactList(values, empty = "None returned") {
  if (!Array.isArray(values) || !values.length) {
    return `<span class="quiet">${escapeHtml(empty)}</span>`;
  }
  return `<ul class="exact-list">${values
    .map((value) => `<li>${exact(value)}</li>`)
    .join("")}</ul>`;
}

function receipt(label, value, wide = false) {
  return `<div class="receipt ${wide ? "wide" : ""}"><dt>${escapeHtml(label)}</dt><dd>${exact(value)}</dd></div>`;
}

function memoryValue(value) {
  if (value === null || value === undefined) {
    return '<span class="quiet">No candidate returned</span>';
  }
  if (typeof value !== "object") return exact(value);
  return `<span class="memory-value"><strong>${escapeHtml(value.type ?? "UNKNOWN")}</strong>${exact(value.value)}</span>`;
}

function memoryValueList(values) {
  if (!Array.isArray(values) || !values.length) {
    return '<span class="quiet">None returned</span>';
  }
  return `<ul class="value-list">${values
    .map((value) => `<li>${memoryValue(value)}</li>`)
    .join("")}</ul>`;
}

function actionabilityPanel(status, mask, validity) {
  const effective = effectiveActionability(
    status,
    mask,
    validity?.current !== false,
  );
  const display = effective.actionable
    ? "DISPLAY ACTIONABLE"
    : "DISPLAY BLOCKED";
  const mismatch = effective.forcedBlocked && effective.backendActionable;
  return `<section class="mask actionability-mask ${effective.actionable ? "actionable" : "blocked"}" data-effective-actionable="${effective.actionable}">
    <div class="mask-heading">
      <span>Actionability mask</span>
      <strong>${display}</strong>
    </div>
    ${
      mismatch
        ? `<p class="mask-warning">Backend memory_actionable=true is preserved below, but ${escapeHtml(status)} memory is blocked from actionable presentation.</p>`
        : ""
    }
    <dl class="mask-fields">
      ${receipt("memory_actionable", String(mask?.memory_actionable ?? false))}
      ${receipt("verification_required", String(effective.verificationRequired))}
      ${receipt(
        "current_authority_still_required",
        String(mask?.current_authority_still_required ?? false),
      )}
      ${receipt("reason", mask?.reason ?? "Not returned", true)}
      ${receipt(
        "recommended_verification",
        mask?.recommended_verification || "Not returned",
        true,
      )}
    </dl>
  </section>`;
}

function validityPanel(validity) {
  return `<section class="mask validity-mask">
    <div class="mask-heading"><span>Validity mask</span><strong>${escapeHtml(validity?.uncertainty ?? "UNKNOWN")}</strong></div>
    <dl class="mask-fields">
      ${receipt("current", String(validity?.current ?? false))}
      ${receipt("uncertainty", validity?.uncertainty ?? "UNKNOWN")}
    </dl>
  </section>`;
}

function citations(values) {
  if (!Array.isArray(values) || !values.length) {
    return '<span class="quiet">No citations returned</span>';
  }
  return `<ol class="citation-list">${values
    .map(
      (citation) => `<li>
        <strong>${escapeHtml(citation?.source ?? "Source not returned")}</strong>
        <span>Claim ${exact(citation?.claim_id)}</span>
        <span>Evidence ${exact(citation?.evidence_id)}</span>
      </li>`,
    )
    .join("")}</ol>`;
}

function renderBelief(belief, index) {
  const status = String(belief?.status ?? "UNKNOWN");
  const effective = effectiveActionability(
    status,
    belief?.actionability,
    belief?.validity?.current !== false,
  );
  return `<article class="belief-card ${effective.actionable ? "actionable" : "blocked"}">
    <header>
      <div><p>BELIEF ${String(index + 1).padStart(2, "0")}</p><h4>${escapeHtml(belief?.predicate ?? "Predicate not returned")}</h4></div>
      <span class="status-chip status-${escapeHtml(status.toLowerCase())}">${escapeHtml(status)}</span>
    </header>
    <div class="belief-answer">
      <div><span>Candidate</span>${memoryValue(belief?.candidate_value)}</div>
      <div><span>Alternatives</span>${memoryValueList(belief?.alternative_values)}</div>
      <div><span>Probability</span>${exact(`${belief?.probability_ppm ?? "Not returned"} ppm`)}</div>
    </div>
    <dl class="receipt-grid belief-identity">
      ${receipt("belief_id", belief?.belief_id)}
      ${receipt("subject_entity_id", belief?.subject_entity_id)}
      ${receipt("projection_version", belief?.projection_version)}
      ${receipt("adjudicator_version", belief?.adjudicator_version)}
    </dl>
    <div class="masks">${validityPanel(belief?.validity)}${actionabilityPanel(status, belief?.actionability, belief?.validity)}</div>
    <div class="lineage-grid">
      <section><h5>Supporting Claims</h5>${exactList(belief?.supporting_claim_ids)}</section>
      <section><h5>Contradicting Claims</h5>${exactList(belief?.contradicting_claim_ids)}</section>
      <section class="lineage-citations"><h5>Citations</h5>${citations(belief?.citations)}</section>
    </div>
  </article>`;
}

function renderEntities(entities) {
  if (!entities.length) {
    return '<div class="empty-inline">No entities returned.</div>';
  }
  return `<ul class="entity-grid">${entities
    .map(
      (entity) =>
        `<li><span>${escapeHtml(entity?.entity_type ?? "UNKNOWN")}</span><strong>${escapeHtml(entity?.display_name ?? "Unnamed entity")}</strong>${exact(entity?.entity_id)}</li>`,
    )
    .join("")}</ul>`;
}

function renderConflicts(conflicts) {
  if (!conflicts.length) {
    return '<div class="empty-inline">No conflicts returned.</div>';
  }
  return `<ol class="gap-list conflict-list">${conflicts
    .map(
      (conflict) => `<li>
        <div><span>CONFLICT</span><strong>${escapeHtml(conflict?.summary ?? "Conflict summary not returned")}</strong>${exact(conflict?.conflict_id)}</div>
        <dl><div><dt>Beliefs</dt><dd>${exactList(conflict?.belief_ids)}</dd></div><div><dt>Claims</dt><dd>${exactList(conflict?.claim_ids)}</dd></div></dl>
        <p>Verify via ${exact(conflict?.recommended_verification)}</p>
      </li>`,
    )
    .join("")}</ol>`;
}

function renderUnknowns(unknowns) {
  if (!unknowns.length) {
    return '<div class="empty-inline">No unknowns returned.</div>';
  }
  return `<ol class="gap-list unknown-list">${unknowns
    .map(
      (unknown) => `<li data-effective-actionable="false">
        <div><span>UNKNOWN · DISPLAY BLOCKED</span><strong>${escapeHtml(unknown?.predicate ?? "Predicate not returned")}</strong>${exact(unknown?.subject_entity_id)}</div>
        <p>${escapeHtml(unknown?.reason ?? "Reason not returned")}</p>
        <p>Verify via ${exact(unknown?.recommended_verification)}</p>
      </li>`,
    )
    .join("")}</ol>`;
}

function renderBlackboardEntry([key, entry]) {
  const status = String(entry?.status ?? "UNKNOWN");
  const effective = effectiveActionability(
    status,
    entry?.actionability,
    entry?.validity?.current !== false,
  );
  return `<li class="blackboard-entry ${effective.actionable ? "actionable" : "blocked"}">
    <header><code>${escapeHtml(key)}</code><span class="status-chip status-${escapeHtml(status.toLowerCase())}">${escapeHtml(status)}</span></header>
    <div class="blackboard-value"><span>Candidate</span>${memoryValue(entry?.candidate_value)}</div>
    <dl class="receipt-grid">
      ${receipt("belief_id", entry?.belief_id)}
      ${receipt("probability_ppm", entry?.probability_ppm)}
      ${receipt("claim_ids", Array.isArray(entry?.claim_ids) ? entry.claim_ids.join(", ") : "Not returned")}
      ${receipt("evidence_ids", Array.isArray(entry?.evidence_ids) ? entry.evidence_ids.join(", ") : "Not returned")}
    </dl>
    <div class="masks">${validityPanel(entry?.validity)}${actionabilityPanel(status, entry?.actionability, entry?.validity)}</div>
  </li>`;
}

function renderOmissions(omissions) {
  if (!omissions.length) {
    return '<div class="empty-inline">No omissions returned.</div>';
  }
  return `<ol class="omission-list">${omissions
    .map(
      (omission) =>
        `<li><span>${exact(omission?.reason)}</span><strong>${escapeHtml(omission?.predicate ?? "Predicate not returned")}</strong>${exact(omission?.belief_id)}</li>`,
    )
    .join("")}</ol>`;
}

function scopeReceipt(request) {
  return `<section class="scope-receipt" aria-labelledby="scope-title">
    <div class="section-heading compact"><div><p>SUBMITTED REQUEST</p><h3 id="scope-title">Exact compile scope</h3></div><p>The current pure CompiledMemory does not echo tenant, site, or principal scope. This receipt shows only the submitted HTTP fields.</p></div>
    <dl class="receipt-grid scope-grid">
      ${receipt("task_id", request?.task_id)}
      ${receipt("world_at", request?.world_at)}
      ${receipt("entity_hints", Array.isArray(request?.entity_hints) ? request.entity_hints.join(", ") : "Not returned", true)}
      ${receipt("predicates", Array.isArray(request?.predicates) ? request.predicates.join(", ") : "Not returned", true)}
      ${receipt("max_items", request?.max_items)}
      ${receipt("max_text_bytes", request?.max_text_bytes)}
      ${receipt("formats", Array.isArray(request?.formats) ? request.formats.join(", ") : "Not returned", true)}
    </dl>
  </section>`;
}

export function renderCompiledMemory(compiledInput, request) {
  const compiled = validateCompiledMemory(compiledInput);
  const structured = compiled.structured;
  const blackboardEntries = Object.entries(compiled.blackboard.entries);
  return `<div class="compiled-memory">
    <section class="snapshot-receipt" aria-labelledby="snapshot-title">
      <header><div><p>ONE TIED SNAPSHOT</p><h2 id="snapshot-title">${escapeHtml(compiled.task_description ?? "Compiled memory")}</h2></div><span>${escapeHtml(compiled.snapshot_version ?? "Snapshot not returned")}</span></header>
      <p class="snapshot-rule">Structured memory, planner text, and behavior-tree blackboard below are one response tied to this exact receipt.</p>
      <dl class="receipt-grid snapshot-grid">
        ${receipt("query_id", compiled.query_id)}
        ${receipt("snapshot_version", compiled.snapshot_version)}
        ${receipt("expires_at", compiled.expires_at)}
        ${receipt("compiler_version", compiled.compiler_version)}
        ${receipt("consumer_id", compiled.consumer_id)}
        ${receipt("consumer_version", compiled.consumer_version)}
        ${receipt("consumer_manifest_hash", compiled.consumer_manifest_hash, true)}
        ${receipt("task_id", compiled.task_id)}
      </dl>
    </section>

    ${scopeReceipt(request)}

    <section class="compiled-view structured-view" aria-labelledby="structured-title">
      <div class="view-heading"><div><span>VIEW 01 / STRUCTURED</span><h3 id="structured-title">Structured memory</h3></div><p>${structured.beliefs.length} beliefs · ${structured.conflicts.length} conflicts · ${structured.unknowns.length} unknowns</p></div>
      <section class="view-section"><h4>Selected entities</h4>${renderEntities(structured.entities)}</section>
      <section class="view-section"><h4>Selected beliefs</h4><div class="belief-list">${structured.beliefs.length ? structured.beliefs.map(renderBelief).join("") : '<div class="empty-inline">No beliefs returned.</div>'}</div></section>
      <div class="gap-grid"><section class="view-section"><h4>Conflicts</h4>${renderConflicts(structured.conflicts)}</section><section class="view-section"><h4>Unknowns</h4>${renderUnknowns(structured.unknowns)}</section></div>
      <section class="view-section"><h4>Snapshot citations</h4>${citations(structured.citations)}</section>
    </section>

    <section class="compiled-view planner-view" aria-labelledby="planner-title">
      <div class="view-heading"><div><span>VIEW 02 / GROUNDED TEXT</span><h3 id="planner-title">Planner text</h3></div><p>Tied to ${exact(compiled.snapshot_version)}</p></div>
      <pre>${escapeHtml(compiled.planner_text)}</pre>
    </section>

    <section class="compiled-view blackboard-view" aria-labelledby="blackboard-title">
      <div class="view-heading"><div><span>VIEW 03 / BEHAVIOR TREE</span><h3 id="blackboard-title">Behavior-tree blackboard</h3></div><p>${blackboardEntries.length} entries · tied to ${exact(compiled.snapshot_version)}</p></div>
      ${blackboardEntries.length ? `<ol class="blackboard-list">${blackboardEntries.map(renderBlackboardEntry).join("")}</ol>` : '<div class="empty-inline">No blackboard entries returned.</div>'}
    </section>

    <section class="completion-gaps" aria-labelledby="gaps-title">
      <div class="view-heading"><div><span>SELECTION RECEIPT</span><h3 id="gaps-title">Omissions and verification</h3></div><p>Absent items are explained without reconstructing hidden memory.</p></div>
      <div class="gap-grid"><section class="view-section"><h4>Omissions</h4>${renderOmissions(compiled.omissions)}</section><section class="view-section"><h4>Recommended verification</h4>${exactList(compiled.recommended_verification)}</section></div>
    </section>
  </div>`;
}

function setInput(selector, value) {
  const element = document.querySelector(selector);
  if (element) element.value = value;
}

function formInput() {
  return {
    taskId: document.querySelector("#task-id")?.value,
    entityHints: splitList(document.querySelector("#entity-hints")?.value),
    predicates: splitList(document.querySelector("#predicates")?.value),
    worldAt: document.querySelector("#world-at")?.value,
    maxItems: document.querySelector("#max-items")?.value,
    maxTextBytes: document.querySelector("#max-text-bytes")?.value,
    formats: [
      ...document.querySelectorAll('input[name="formats"]:checked'),
    ].map((input) => input.value),
  };
}

function setupCompilerInspector() {
  const form = document.querySelector("#compiler-form");
  const apiBase = document.querySelector("#api-base");
  const submit = document.querySelector("#compile-memory");
  const status = document.querySelector("#compiler-status");
  const results = document.querySelector("#compiler-results");
  if (!form || !apiBase || !submit || !status || !results) return;

  function announce(message, tone = "") {
    status.textContent = message;
    status.dataset.tone = tone;
  }

  function setBusy(busy) {
    submit.disabled = busy;
    submit.textContent = busy ? "Compiling…" : "Compile memory";
  }

  const requests = createLatestRequestGate();
  let controller;
  function invalidate() {
    requests.next();
    controller?.abort();
    results.innerHTML = "";
    setBusy(false);
    announce("Inputs changed. Compile to load a matching snapshot.");
  }
  form.addEventListener("input", invalidate);
  form.addEventListener("change", invalidate);
  apiBase.addEventListener("input", invalidate);
  apiBase.addEventListener("change", invalidate);

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    controller?.abort();
    controller = new AbortController();
    const sequence = requests.next();
    results.innerHTML = "";
    setBusy(true);
    announce("Compiling one consumer-bounded memory snapshot…");
    try {
      const result = await compileMemory(
        apiBase.value,
        formInput(),
        globalThis.fetch,
        controller.signal,
      );
      if (!requests.isCurrent(sequence)) return;
      results.innerHTML = renderCompiledMemory(result.compiled, result.request);
      announce(
        `Loaded snapshot ${result.compiled.snapshot_version} without flattening uncertainty.`,
        "success",
      );
    } catch (error) {
      if (!requests.isCurrent(sequence)) return;
      const message =
        error instanceof Error ? error.message : "Memory compilation failed.";
      results.innerHTML = `<div class="state-card error"><strong>Compiled memory unavailable</strong><span>${escapeHtml(message)}</span></div>`;
      announce(message, "error");
    } finally {
      if (requests.isCurrent(sequence)) setBusy(false);
    }
  });

  if (new URL(globalThis.location.href).searchParams.has("fixture")) {
    setInput("#task-id", compilerFixtureInput.taskId);
    setInput("#entity-hints", compilerFixtureInput.entityHints.join("\n"));
    setInput("#predicates", compilerFixtureInput.predicates.join("\n"));
    setInput("#world-at", compilerFixtureInput.worldAt);
    setInput("#max-items", compilerFixtureInput.maxItems);
    setInput("#max-text-bytes", compilerFixtureInput.maxTextBytes);
    for (const input of document.querySelectorAll('input[name="formats"]')) {
      input.checked = compilerFixtureInput.formats.includes(input.value);
    }
    const request = createCompileRequest(compilerFixtureInput);
    results.innerHTML = renderCompiledMemory(compiledMemoryFixture, request);
    announce(
      "Deterministic fixture loaded. Submit to replace it with the localhost API response.",
      "fixture",
    );
  }
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#compiler-form")
) {
  setupCompilerInspector();
}
