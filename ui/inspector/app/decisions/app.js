const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const HASH = /^[0-9a-f]{64}$/;
const PROCEDURE_ACTION = "put_away_personal_item";
const PROCEDURE_ROBOTS = new Set(["robot_a", "robot_b"]);
const STAGES = [
  ["safety", "Safety"],
  ["policy", "Policy"],
  ["authority", "Authority"],
  ["memory", "Memory"],
  ["planner", "Planner"],
];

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

function requireEntityId(value, label) {
  const id = String(value).trim();
  if (!UUID_V7.test(id)) {
    throw new Error(`${label} must be a canonical UUIDv7.`);
  }
  return id;
}

function requireText(value, label) {
  const text = String(value).trim();
  if (!text) throw new Error(`${label} is required.`);
  return text;
}

function requireTimestamp(value, label) {
  const timestamp = String(value).trim();
  if (!RFC3339_EXACT.test(timestamp)) {
    throw new Error(
      `${label} must be an RFC 3339 timestamp with an explicit offset.`,
    );
  }
  return timestamp;
}

function requireBoolean(value, label) {
  if (typeof value !== "boolean") {
    throw new Error(`${label} must be true or false.`);
  }
  return value;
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

export async function evaluateAction(
  apiBase,
  { subjectEntityId, intendedRecipientId, action, robotId, repairs },
  fetcher = globalThis.fetch,
) {
  const requestedAction = requireText(action, "Action");
  const body = {
    subject_entity_id: requireEntityId(subjectEntityId, "Subject entity ID"),
    intended_recipient_id: requireEntityId(
      intendedRecipientId,
      "Intended recipient ID",
    ),
    action: requestedAction,
  };
  if (requestedAction === PROCEDURE_ACTION) {
    if (!PROCEDURE_ROBOTS.has(robotId)) {
      throw new Error("Robot ID must be robot_a or robot_b.");
    }
    body.robot_id = robotId;
  }
  body.repairs = {
    inspect: requireBoolean(repairs?.inspect, "Inspect repair"),
    ask_authorized_person: requireBoolean(
      repairs?.askAuthorizedPerson,
      "Authorized-person repair",
    ),
  };
  const url = apiUrl(apiBase, "/v1/action-proposals:evaluate");
  return requestJson(fetcher, url.href, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify(body),
  });
}

export async function commitActionOutcome(
  apiBase,
  { proposalId, decisionId, startedAt, endedAt, status, observedEffects },
  fetcher = globalThis.fetch,
) {
  const body = {
    proposal_id: requireEntityId(proposalId, "Proposal ID"),
    decision_id: requireEntityId(decisionId, "Decision ID"),
    started_at: requireTimestamp(startedAt, "Started at"),
    ended_at: requireTimestamp(endedAt, "Ended at"),
    status: requireText(status, "Outcome status"),
    observed_effects: observedEffects,
  };
  const url = apiUrl(apiBase, "/v1/action-outcomes:commit");
  return requestJson(fetcher, url.href, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify(body),
  });
}

function words(value, fallback = "Not returned") {
  const text = String(value ?? "").trim();
  return text ? text.replaceAll("_", " ") : fallback;
}

function exact(value, fallback = "Not returned") {
  return `<code>${escapeHtml(value ?? fallback)}</code>`;
}

function exactTime(value) {
  return value ? exact(value) : '<span class="quiet">Not returned</span>';
}

function list(values, empty = "None returned") {
  if (!Array.isArray(values) || values.length === 0) {
    return `<span class="quiet">${escapeHtml(empty)}</span>`;
  }
  return `<ul class="receipt-list">${values
    .map((value) => `<li>${exact(value)}</li>`)
    .join("")}</ul>`;
}

function validateDecisionResponse(result) {
  const proposal = result?.proposal;
  const decision = result?.decision;
  if (!proposal || !decision || !decision.stages || !decision.belief) {
    throw new Error(
      "Evaluate response must contain proposal, decision, stages, and belief objects.",
    );
  }
  if (
    !Array.isArray(decision.reason_codes) ||
    !Array.isArray(decision.belief.claim_ids)
  ) {
    throw new Error(
      "Evaluate response must contain reason_codes and claim_ids arrays.",
    );
  }
  for (const [key] of STAGES) {
    if (!(key in decision.stages)) {
      throw new Error(`Evaluate response is missing the ${key} stage.`);
    }
  }
  validateExecutionTarget(proposal);
}

function validateExecutionTarget(proposal) {
  const target = proposal.execution_target;
  if (proposal.action !== PROCEDURE_ACTION) {
    if (target !== null) {
      throw new Error("execution_target must be null for a generic action.");
    }
    return;
  }
  if (!target || typeof target !== "object") {
    throw new Error(
      "put_away_personal_item must return an execution_target receipt.",
    );
  }
  for (const field of [
    "procedure_id",
    "procedure_version",
    "robot_manifest_version",
    "adapter_id",
    "adapter_version",
  ]) {
    const value = target[field];
    if (typeof value !== "string" || !value || value !== value.trim()) {
      throw new Error(
        `execution_target.${field} must be exact non-empty text.`,
      );
    }
  }
  if (target.procedure_id !== proposal.action) {
    throw new Error(
      "execution_target procedure must match the proposal action.",
    );
  }
  if (!PROCEDURE_ROBOTS.has(target.robot_id)) {
    throw new Error("execution_target.robot_id must be robot_a or robot_b.");
  }
  for (const field of ["source_procedure_hash", "binding_hash"]) {
    if (!HASH.test(target[field])) {
      throw new Error(
        `execution_target.${field} must be a lowercase 64-character hex string.`,
      );
    }
  }
}

export function canCommitDecision(result) {
  return (
    result?.decision?.final_decision === "USE" &&
    result?.proposal?.execution_target == null
  );
}

function renderStages(stages) {
  const cards = STAGES.map(([key, label], index) => {
    const result = String(stages[key] ?? "NOT_EVALUATED");
    const unevaluated = result === "NOT_EVALUATED";
    return `<li class="stage-card ${unevaluated ? "not-evaluated" : ""}">
      <span class="stage-number">${String(index + 1).padStart(2, "0")}</span>
      <span class="stage-name">${label}</span>
      <strong>${escapeHtml(words(result).toUpperCase())}</strong>
    </li>`;
  }).join("");
  const stopped = STAGES.some(
    ([key]) => String(stages[key]) === "NOT_EVALUATED",
  );
  return `<div class="stage-flow">
    <ol>${cards}</ol>
    ${
      stopped
        ? '<p class="stage-stop">Higher-stage denial stopped evaluation. Lower stages did not run.</p>'
        : '<p class="stage-stop complete">Every stage returned a receipt in the fixed evaluation order.</p>'
    }
  </div>`;
}

function renderReasons(reasons) {
  if (!reasons.length) {
    return '<span class="quiet">No reason codes returned</span>';
  }
  return `<ul class="reason-code-list">${reasons
    .map((reason) => `<li>${escapeHtml(words(reason).toUpperCase())}</li>`)
    .join("")}</ul>`;
}

function renderExecutionTarget(proposal) {
  const target = proposal.execution_target;
  if (!target) return "";
  return `<article class="execution-target-receipt">
    <header><p class="eyebrow">PROCEDURE EXECUTION TARGET</p><h3>Authorized embodiment binding</h3></header>
    <dl>
      <div><dt>Procedure</dt><dd>${exact(target.procedure_id)}<strong>Procedure version ${escapeHtml(target.procedure_version)}</strong></dd></div>
      <div><dt>Source procedure hash</dt><dd>${exact(target.source_procedure_hash)}</dd></div>
      <div><dt>Robot manifest</dt><dd>${exact(target.robot_id)} ${exact(target.robot_manifest_version)}</dd></div>
      <div><dt>Binding hash</dt><dd>${exact(target.binding_hash)}</dd></div>
      <div><dt>Adapter</dt><dd>${exact(target.adapter_id)} ${exact(target.adapter_version)}</dd></div>
      <div><dt>Boundary</dt><dd>Evaluation bound this target; no execution occurred.</dd></div>
    </dl>
  </article>`;
}

export function renderDecisionTrace(result) {
  validateDecisionResponse(result);
  const { proposal, decision } = result;
  const belief = decision.belief;
  const finalDecision = String(decision.final_decision || "UNKNOWN");
  const executable = canCommitDecision(result);
  const targetedProcedure = proposal.execution_target != null;
  const targetedExecutable = targetedProcedure && finalDecision === "USE";
  const decisionTone = finalDecision.toLowerCase();

  return `<div class="decision-trace">
    <section class="decision-summary decision-${escapeHtml(decisionTone)}" aria-labelledby="decision-question">
      <header>
        <div>
          <p class="eyebrow">ACTION DECISION</p>
          <h2 id="decision-question">Should this robot act on this memory now?</h2>
        </div>
        <span class="decision-chip">${escapeHtml(finalDecision)}</span>
      </header>
      <div class="decision-answer">
        <div>
          <span>Proposed action</span>
          <strong>${escapeHtml(proposal.action || "Not returned")}</strong>
          <code>${escapeHtml(proposal.proposal_id || "Proposal ID not returned")}</code>
        </div>
        <div>
          <span>Decision</span>
          <strong>${escapeHtml(finalDecision)}</strong>
          <code>${escapeHtml(decision.decision_id || "Decision ID not returned")}</code>
        </div>
      </div>
      <p class="execution-guidance ${executable || targetedExecutable ? "available" : "unavailable"}">
        ${
          targetedExecutable
            ? "Execute through the Procedure Inspector at /v1/procedure-runs:execute. Evaluation bound this target but did not execute it."
            : executable
              ? "Commit is available for this USE decision. Evaluation alone did not execute the action."
              : `Execution unavailable for ${escapeHtml(finalDecision)}. No commit or physical effect is implied.`
        }
      </p>
    </section>

    <section class="stage-section" aria-labelledby="stage-title">
      <div class="section-heading">
        <div><p class="kicker">FIXED ORDER</p><h2 id="stage-title">Safety → Policy → Authority → Memory → Planner</h2></div>
        <p>A lower stage cannot override a higher one. Unevaluated stages remain explicit.</p>
      </div>
      ${renderStages(decision.stages)}
    </section>

    <section class="receipt-section" aria-labelledby="receipt-title">
      <div class="section-heading">
        <div><p class="kicker">LINEAGE</p><h2 id="receipt-title">Proposal → Belief → Decision → Outcome</h2></div>
        <p>Each record keeps its own identity. An Outcome appears only after a successful commit.</p>
      </div>
      <div class="lineage-chain" aria-label="Action decision lineage">
        <div class="lineage-node proposal-node">
          <span>ACTION PROPOSAL</span>
          <strong>${escapeHtml(proposal.action || "Not returned")}</strong>
          ${exact(proposal.proposal_id)}
        </div>
        <span class="chain-arrow" aria-hidden="true">→</span>
        <div class="lineage-node belief-node">
          <span>BELIEF</span>
          <strong>${escapeHtml(words(belief.status))}</strong>
          ${exact(belief.belief_id)}
        </div>
        <span class="chain-arrow" aria-hidden="true">→</span>
        <div class="lineage-node decision-node">
          <span>DECISION</span>
          <strong>${escapeHtml(finalDecision)}</strong>
          ${exact(decision.decision_id)}
        </div>
        <span class="chain-arrow" aria-hidden="true">→</span>
        <div class="lineage-node outcome-node pending">
          <span>OUTCOME</span>
          <strong>Not recorded</strong>
          <small>No execution receipt yet</small>
        </div>
      </div>

      <div class="receipt-grid">
        <article>
          <header><p class="eyebrow">ACTION PROPOSAL</p><h3>Requested physical effect</h3></header>
          <dl>
            <div><dt>Proposal ID</dt><dd>${exact(proposal.proposal_id)}</dd></div>
            <div><dt>Action</dt><dd>${exact(proposal.action)}</dd></div>
            <div><dt>Subject entity</dt><dd>${exact(proposal.subject_entity_id)}</dd></div>
            <div><dt>Intended recipient</dt><dd>${exact(proposal.intended_recipient_id)}</dd></div>
            <div><dt>Created at</dt><dd>${exactTime(proposal.created_at)}</dd></div>
          </dl>
        </article>

        <article>
          <header><p class="eyebrow">BELIEF INPUT</p><h3>Defeasible memory snapshot</h3></header>
          <dl>
            <div><dt>Belief ID</dt><dd>${exact(belief.belief_id)}</dd></div>
            <div><dt>Belief history ID</dt><dd>${exact(belief.belief_history_id)}</dd></div>
            <div><dt>Status</dt><dd>${exact(belief.status)}</dd></div>
            <div><dt>Selected owner</dt><dd>${exact(belief.selected_owner, "No owner selected")}</dd></div>
            <div><dt>Claim IDs</dt><dd>${list(belief.claim_ids)}</dd></div>
            <div><dt>Projection version</dt><dd>${exact(belief.projection_version)}</dd></div>
            <div><dt>Adjudicator version</dt><dd>${exact(belief.adjudicator_version)}</dd></div>
          </dl>
        </article>

        <article>
          <header><p class="eyebrow">DECISION RECEIPT</p><h3>Recorded evaluation</h3></header>
          <dl>
            <div><dt>Decision ID</dt><dd>${exact(decision.decision_id)}</dd></div>
            <div><dt>Final decision</dt><dd>${exact(finalDecision)}</dd></div>
            <div><dt>Expires at</dt><dd>${exactTime(decision.expires_at)}</dd></div>
            <div><dt>Input snapshot hash</dt><dd>${exact(decision.input_snapshot_hash)}</dd></div>
            <div><dt>Policy version</dt><dd>${exact(decision.policy_version)}</dd></div>
            <div><dt>Authority epoch receipt</dt><dd>${exact(decision.authority_epoch)}</dd></div>
            <div><dt>Reason codes</dt><dd>${renderReasons(decision.reason_codes)}</dd></div>
          </dl>
        </article>

        ${renderExecutionTarget(proposal)}

        <aside class="evidence-boundary">
          <strong>Record boundaries stay intact.</strong>
          <span>Claims support a Belief. A Belief informs a Decision. A USE Decision can be committed. Only a successful commit returns Execution and Outcome records.</span>
          <small>No Authority grant, risk probability, Event, Evidence, or execution is inferred when the response does not contain it.</small>
        </aside>
      </div>
    </section>
  </div>`;
}

function validateOutcomeResponse(result, decisionResult) {
  const execution = result?.execution;
  const outcome = result?.outcome;
  if (!execution || !outcome) {
    throw new Error(
      "Commit response must contain execution and outcome objects.",
    );
  }
  if (
    execution.proposal_id !== decisionResult?.proposal?.proposal_id ||
    execution.decision_id !== decisionResult?.decision?.decision_id ||
    execution.input_snapshot_hash !==
      decisionResult?.decision?.input_snapshot_hash
  ) {
    throw new Error(
      "Commit response does not match the evaluated proposal, decision, and snapshot.",
    );
  }
}

function renderObservedEffects(observedEffects) {
  if (!Array.isArray(observedEffects) || observedEffects.length === 0) {
    return '<span class="quiet">No observed effects returned</span>';
  }
  return `<ol class="effect-list">${observedEffects
    .map(
      (effect) => `<li><code>${escapeHtml(JSON.stringify(effect))}</code></li>`,
    )
    .join("")}</ol>`;
}

export function renderOutcomeTrace(result, decisionResult) {
  validateOutcomeResponse(result, decisionResult);
  const { execution, outcome } = result;
  return `<section class="outcome-trace" aria-labelledby="outcome-title">
    <header>
      <div><p class="eyebrow">TIED OUTCOME</p><h2 id="outcome-title">Execution and observed result</h2></div>
      <span class="outcome-status">${escapeHtml(words(outcome.status).toUpperCase())}</span>
    </header>
    <div class="outcome-tie">
      <span>PROPOSAL</span> ${exact(execution.proposal_id)}
      <span>→ DECISION</span> ${exact(execution.decision_id)}
      <span>→ EXECUTION</span> ${exact(execution.execution_id)}
      <span>→ OUTCOME</span> ${exact(outcome.outcome_id)}
    </div>
    <dl class="outcome-grid">
      <div><dt>Execution ID</dt><dd>${exact(execution.execution_id)}</dd></div>
      <div><dt>Outcome ID</dt><dd>${exact(outcome.outcome_id)}</dd></div>
      <div><dt>Committed at</dt><dd>${exactTime(execution.committed_at)}</dd></div>
      <div><dt>Input snapshot hash</dt><dd>${exact(execution.input_snapshot_hash)}</dd></div>
      <div><dt>Started at</dt><dd>${exactTime(outcome.started_at)}</dd></div>
      <div><dt>Ended at</dt><dd>${exactTime(outcome.ended_at)}</dd></div>
      <div><dt>Status</dt><dd>${exact(outcome.status)}</dd></div>
      <div class="effects"><dt>Observed effects</dt><dd>${renderObservedEffects(outcome.observed_effects)}</dd></div>
    </dl>
  </section>`;
}

function stateCard(title, detail, tone = "") {
  return `<div class="state-card ${escapeHtml(tone)}"><strong>${escapeHtml(title)}</strong><span>${escapeHtml(detail)}</span></div>`;
}

export function renderCommitError(error) {
  return stateCard(
    "Commit rejected",
    `${error?.message || "The commit failed."} No execution or outcome was recorded by this view.`,
    "error",
  );
}

function setupDecisionInspector() {
  const evaluateForm = document.querySelector("#action-evaluate-form");
  const commitForm = document.querySelector("#outcome-commit-form");
  const commitFieldset = document.querySelector("#commit-fields");
  const apiBase = document.querySelector("#api-base");
  const decisionStatus = document.querySelector("#decision-status");
  const decisionResults = document.querySelector("#decision-results");
  const commitStatus = document.querySelector("#commit-status");
  const commitAvailability = document.querySelector("#commit-availability");
  const outcomeResults = document.querySelector("#outcome-results");
  const evaluateButton = document.querySelector("#evaluate-action");
  const commitButton = document.querySelector("#commit-outcome");
  let currentDecision = null;

  function announce(target, message, tone = "") {
    target.textContent = message;
    target.dataset.tone = tone;
  }

  function configureCommit(result) {
    const executable = canCommitDecision(result);
    const targetedProcedure = result.proposal.execution_target != null;
    const targetedExecutable =
      targetedProcedure && result.decision.final_decision === "USE";
    commitFieldset.disabled = !executable;
    commitButton.disabled = !executable;
    commitForm.dataset.executable = String(executable);
    commitAvailability.textContent = targetedExecutable
      ? `USE receipt ${result.decision.decision_id} is bound to ${result.proposal.execution_target.robot_id}. Execute it through the Procedure Inspector; generic outcome commit is unavailable.`
      : executable
        ? `USE receipt ${result.decision.decision_id} is eligible for commit. No execution has occurred yet.`
        : `${result.decision.final_decision} is not executable. Commit controls remain unavailable.`;
    commitAvailability.dataset.tone = executable ? "success" : "locked";
  }

  evaluateForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    evaluateButton.disabled = true;
    commitFieldset.disabled = true;
    commitButton.disabled = true;
    currentDecision = null;
    outcomeResults.innerHTML = stateCard(
      "No outcome recorded",
      "Evaluate a USE decision, then commit an observed result.",
    );
    announce(decisionStatus, "Evaluating the fixed decision order…");
    decisionResults.innerHTML = stateCard(
      "Evaluating action",
      "Waiting for the localhost decision endpoint.",
      "loading",
    );

    try {
      const payload = await evaluateAction(apiBase.value, {
        subjectEntityId: document.querySelector("#subject-entity-id").value,
        intendedRecipientId: document.querySelector("#recipient-entity-id")
          .value,
        action: document.querySelector("#action-name").value,
        robotId: document.querySelector("#procedure-robot-id").value,
        repairs: {
          inspect: document.querySelector("#repair-inspect").checked,
          askAuthorizedPerson: document.querySelector("#repair-ask").checked,
        },
      });
      decisionResults.innerHTML = renderDecisionTrace(payload);
      currentDecision = payload;
      configureCommit(payload);
      announce(
        decisionStatus,
        `Decision ${payload.decision.decision_id} returned ${payload.decision.final_decision}.`,
        "success",
      );
    } catch (error) {
      decisionResults.innerHTML = stateCard(
        "Decision unavailable",
        error.message,
        "error",
      );
      commitAvailability.textContent =
        "No executable decision receipt is loaded.";
      commitAvailability.dataset.tone = "locked";
      announce(decisionStatus, error.message, "error");
    } finally {
      evaluateButton.disabled = false;
    }
  });

  commitForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!canCommitDecision(currentDecision)) {
      announce(
        commitStatus,
        "Commit is unavailable without a current USE decision.",
        "error",
      );
      return;
    }

    let observedEffects;
    try {
      observedEffects = JSON.parse(
        document.querySelector("#observed-effects").value,
      );
    } catch {
      announce(commitStatus, "Observed effects must be valid JSON.", "error");
      return;
    }

    commitButton.disabled = true;
    announce(commitStatus, "Committing the tied execution and outcome…");
    outcomeResults.innerHTML = stateCard(
      "Commit in progress",
      "No execution or outcome receipt has returned yet.",
      "loading",
    );

    try {
      const payload = await commitActionOutcome(apiBase.value, {
        proposalId: currentDecision.proposal.proposal_id,
        decisionId: currentDecision.decision.decision_id,
        startedAt: document.querySelector("#started-at").value,
        endedAt: document.querySelector("#ended-at").value,
        status: document.querySelector("#outcome-status").value,
        observedEffects,
      });
      outcomeResults.innerHTML = renderOutcomeTrace(payload, currentDecision);
      commitFieldset.disabled = true;
      announce(
        commitStatus,
        `Outcome ${payload.outcome.outcome_id} is tied to decision ${payload.execution.decision_id}.`,
        "success",
      );
    } catch (error) {
      outcomeResults.innerHTML = renderCommitError(error);
      commitButton.disabled = false;
      announce(commitStatus, error.message, "error");
    }
  });
}

if (
  typeof document !== "undefined" &&
  document.querySelector("#action-evaluate-form")
) {
  setupDecisionInspector();
}
