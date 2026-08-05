const HASH = /^[0-9a-f]{64}$/;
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

function renderError(error) {
  return `<div class="state-card error"><strong>Procedure receipt unavailable</strong><span>${escapeHtml(error?.message || "The demo receipt could not be loaded.")}</span></div>`;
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
}
