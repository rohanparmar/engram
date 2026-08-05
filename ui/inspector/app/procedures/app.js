const HASH = /^[0-9a-f]{64}$/;
const UUID_V7 =
  /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
const RFC3339_EXACT =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d{1,9})?(?:Z|[+-]\d{2}:\d{2})$/;
const PILOT_CAPABILITIES = new Set([
  "DETERMINISTIC_SIMULATED_TWO_EMBODIMENT_PILOT",
  "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT",
]);
const PROCESS_FIXTURE_ADAPTER_ID = "engram-sim/process-fixture";
const PROCESS_FIXTURE_ADAPTER_VERSION = "v0";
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

function requireExactText(value, path) {
  const text = String(value ?? "");
  if (!text || text !== text.trim()) {
    throw new Error(`${path} must be exact non-empty text.`);
  }
  return text;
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

function pilotApiUrl(apiBase) {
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
  url.pathname = `${url.pathname.replace(/\/+$/, "")}/v1/procedure-runs:execute`;
  url.search = "";
  url.hash = "";
  return url;
}

function validateProcedureRun(run) {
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
    "status",
  ]) {
    requireExactText(run[field], field);
  }
  if (
    run.capability === "OUT_OF_PROCESS_SIMULATED_TWO_EMBODIMENT_PILOT" &&
    (run.adapter_id !== PROCESS_FIXTURE_ADAPTER_ID ||
      run.adapter_version !== PROCESS_FIXTURE_ADAPTER_VERSION)
  ) {
    throw new Error(
      "out-of-process pilot must use the bundled software fixture engram-sim/process-fixture@v0.",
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
      "status",
      "expected_effect",
    ]) {
      requireExactText(step?.[field], `steps[${index}].${field}`);
    }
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
  requireExactText(run.outcome.status, "outcome.status");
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
    const expectedEvidenceRefs = run.steps.map((step) => {
      const attempt =
        step.status === "RECOVERED" ? step.recovery.attempt + 1 : 1;
      return `fixture://${run.execution_id}/${run.robot_id}/${step.slot}/${attempt}`;
    });
    if (
      run.outcome.evidence_refs.length !== expectedEvidenceRefs.length ||
      run.outcome.evidence_refs.some(
        (reference, index) => reference !== expectedEvidenceRefs[index],
      )
    ) {
      throw new Error(
        "outcome.evidence_refs must exactly match this Execution, robot, ordered slots, and successful attempts for the bundled software fixture.",
      );
    }
  }
  return run;
}

async function requestPilotJson(fetcher, url, options) {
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
    throw new Error(
      `${error?.code || `HTTP_${response.status}`}: ${error?.message || "Procedure execution failed."}`,
    );
  }
  return validateProcedureRun(body);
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
  return requestPilotJson(fetcher, pilotApiUrl(apiBase).href, {
    method: "POST",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify(body),
  });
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

export function renderProcedureRun(run) {
  validateProcedureRun(run);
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

    <section class="run-outcome" aria-label="Procedure outcome">
      <div><span>OUTCOME ID</span>${exact(run.outcome.outcome_id)}</div>
      <div><span>FINAL STATUS</span><strong>${escapeHtml(label(run.outcome.status))}</strong></div>
      <div><span>STARTED / ENDED</span>${exact(run.outcome.started_at)}${exact(run.outcome.ended_at)}</div>
      <div><span>OBSERVED EFFECTS</span>${renderRunEffects(run.outcome.observed_effects)}</div>
      <div><span>SYNTHETIC EVIDENCE REFERENCES</span>${renderRunEffects(run.outcome.evidence_refs, "None returned by the in-process simulator")}</div>
    </section>
  </article>`;
}

function renderError(error) {
  return `<div class="state-card error"><strong>Procedure receipt unavailable</strong><span>${escapeHtml(error?.message || "The demo receipt could not be loaded.")}</span></div>`;
}

function renderRunError(error) {
  return `<div class="state-card error"><strong>Procedure run unavailable</strong><span>${escapeHtml(error?.message || "The procedure run could not be executed.")}</span></div>`;
}

function setupLiveProcedureRuns() {
  const form = document.querySelector("#procedure-run-form");
  const status = document.querySelector("#procedure-run-status");
  const result = document.querySelector("#procedure-run-result");
  if (!form || !status || !result) return;

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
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
      result.innerHTML = renderProcedureRun(run);
      status.dataset.tone = "success";
      status.textContent = run.replayed
        ? "Loaded the prior durable run; no second Outcome was created."
        : run.runtime_replayed
          ? "Recovered the robot-local software-fixture receipt and recorded its central Outcome; no second fixture dispatch occurred."
          : `Recorded one ${run.robot_id} software-only procedure run through ${run.adapter_id}.`;
    } catch (error) {
      result.innerHTML = renderRunError(error);
      status.dataset.tone = "error";
      status.textContent = error.message;
    } finally {
      submit.disabled = false;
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
