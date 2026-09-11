import assert from "node:assert/strict";
import test from "node:test";

import {
  compileMemory,
  createCompileRequest,
  effectiveActionability,
  renderCompiledMemory,
} from "../app/compiler/app.js";

const TASK_ID = "01920000-0000-7000-8000-000000000301";
const SUBJECT_ID = "01920000-0000-7000-8000-000000000701";
const OWNER_ID = "01920000-0000-7000-8000-000000000702";
const BELIEF_ID = "01920000-0000-7000-8000-000000000501";
const CLAIM_ID = "01920000-0000-7000-8000-000000000601";
const EVIDENCE_ID = "01920000-0000-7000-8000-000000000901";
const WORLD_AT = "2026-08-05T12:34:56.123456789Z";

function response(body, ok = true, status = 200) {
  return {
    ok,
    status,
    async json() {
      return body;
    },
  };
}

function request() {
  return {
    taskId: TASK_ID,
    entityHints: [SUBJECT_ID],
    predicates: ["owned_by", "located_in"],
    worldAt: WORLD_AT,
    maxItems: "12",
    maxTextBytes: "4096",
    formats: ["STRUCTURED", "PLANNER_TEXT", "BEHAVIOR_TREE_BLACKBOARD"],
  };
}

function compiledMemory() {
  const citation = {
    claim_id: CLAIM_ID,
    evidence_id: EVIDENCE_ID,
    source: "transfer report <signed>",
  };
  const actionability = {
    memory_actionable: true,
    verification_required: true,
    reason: "conflicting ownership evidence",
    recommended_verification: "ASK_OWNER",
    current_authority_still_required: true,
  };
  return {
    query_id: "01920000-0000-7000-8000-000000000100",
    snapshot_version: "snapshot-v1",
    expires_at: 2000000,
    compiler_version: "engram-compiler/prototype-v0",
    consumer_id: "planner-laundry-v2",
    consumer_version: "2",
    consumer_manifest_hash: "b".repeat(64),
    task_id: TASK_ID,
    task_description: "sort the hoodie safely",
    structured: {
      entities: [
        {
          entity_id: SUBJECT_ID,
          entity_type: "OBJECT",
          display_name: "hoodie_17",
        },
        {
          entity_id: OWNER_ID,
          entity_type: "PERSON",
          display_name: "bob",
        },
      ],
      beliefs: [
        {
          belief_id: BELIEF_ID,
          subject_entity_id: SUBJECT_ID,
          predicate: "owned_by",
          candidate_value: { type: "ENTITY", value: OWNER_ID },
          alternative_values: [],
          probability_ppm: 620000,
          status: "DISPUTED",
          validity: { current: true, uncertainty: "DISPUTED" },
          actionability,
          supporting_claim_ids: [CLAIM_ID],
          contradicting_claim_ids: ["01920000-0000-7000-8000-000000000602"],
          citations: [citation],
          projection_version: "ownership-projector-v0",
          adjudicator_version: "owned-by-starter-v0",
        },
      ],
      conflicts: [
        {
          conflict_id: "01920000-0000-7000-8000-000000000801",
          belief_ids: [BELIEF_ID],
          claim_ids: [CLAIM_ID],
          summary: "candidate ownership conflicts with prior evidence",
          recommended_verification: "ASK_OWNER",
        },
      ],
      unknowns: [
        {
          subject_entity_id: SUBJECT_ID,
          predicate: "destination",
          reason: "no current destination claim",
          recommended_verification: "INSPECT_DESTINATION",
        },
      ],
      citations: [citation],
    },
    planner_text:
      "hoodie_17 owned_by may be bob. Status DISPUTED. Do not act; verify via ASK_OWNER.",
    blackboard: {
      entries: {
        [`memory.${SUBJECT_ID}.owned_by`]: {
          candidate_value: { type: "ENTITY", value: OWNER_ID },
          alternative_values: [],
          probability_ppm: 620000,
          status: "DISPUTED",
          validity: { current: true, uncertainty: "DISPUTED" },
          actionability,
          belief_id: BELIEF_ID,
          claim_ids: [CLAIM_ID],
          evidence_ids: [EVIDENCE_ID],
        },
      },
    },
    omissions: [
      {
        belief_id: "01920000-0000-7000-8000-000000000503",
        predicate: "private_note",
        reason: "PREDICATE_NOT_ALLOWED",
      },
    ],
    recommended_verification: ["ASK_OWNER", "INSPECT_DESTINATION"],
  };
}

test("compiler Inspector sends the exact memory compile contract", async () => {
  const expectedRequest = {
    task_id: TASK_ID,
    entity_hints: [SUBJECT_ID],
    predicates: ["owned_by", "located_in"],
    world_at: WORLD_AT,
    max_items: 12,
    max_text_bytes: 4096,
    formats: ["STRUCTURED", "PLANNER_TEXT", "BEHAVIOR_TREE_BLACKBOARD"],
  };
  assert.deepEqual(createCompileRequest(request()), expectedRequest);

  const calls = [];
  const expectedResponse = compiledMemory();
  const result = await compileMemory(
    "http://127.0.0.1:8081/",
    request(),
    async (url, options) => {
      calls.push({ url, options });
      return response(expectedResponse);
    },
  );

  assert.deepEqual(result, {
    request: expectedRequest,
    compiled: expectedResponse,
  });
  assert.deepEqual(calls, [
    {
      url: "http://127.0.0.1:8081/v1/memory:compile",
      options: {
        method: "POST",
        headers: {
          Accept: "application/json",
          "Content-Type": "application/json",
        },
        body: JSON.stringify(expectedRequest),
      },
    },
  ]);
});

test("compiler Inspector rejects malformed request and response contracts", async () => {
  assert.throws(
    () => createCompileRequest({ ...request(), taskId: "task-301" }),
    /Task ID must be a canonical UUIDv7/,
  );
  assert.throws(
    () => createCompileRequest({ ...request(), worldAt: "now" }),
    /World at must be an RFC 3339 timestamp/,
  );
  assert.throws(
    () => createCompileRequest({ ...request(), formats: [] }),
    /output format/,
  );
  assert.throws(
    () => createCompileRequest({ ...request(), maxItems: "1.5" }),
    /Max items must be a positive integer/,
  );
  await assert.rejects(
    compileMemory("http://127.0.0.1:8081", request(), async () =>
      response(
        { error: { code: "BUNDLE_EXPIRED", message: "expired" } },
        false,
        409,
      ),
    ),
    /BUNDLE_EXPIRED: expired/,
  );
  await assert.rejects(
    compileMemory("http://127.0.0.1:8081", request(), async () =>
      response({ query_id: "missing-views" }),
    ),
    /structured, planner_text, and blackboard/,
  );
});

test("one tied snapshot exposes all views, masks, evidence, gaps, and versions", () => {
  const submitted = createCompileRequest(request());
  const html = renderCompiledMemory(compiledMemory(), submitted);

  for (const exact of [
    "ONE TIED SNAPSHOT",
    "Structured memory",
    "Planner text",
    "Behavior-tree blackboard",
    "snapshot-v1",
    "2000000",
    "engram-compiler/prototype-v0",
    "planner-laundry-v2",
    TASK_ID,
    WORLD_AT,
    SUBJECT_ID,
    BELIEF_ID,
    CLAIM_ID,
    EVIDENCE_ID,
    "DISPUTED",
    "UNKNOWN",
    "DISPLAY BLOCKED",
    "ASK_OWNER",
    "INSPECT_DESTINATION",
    "PREDICATE_NOT_ALLOWED",
    "ownership-projector-v0",
    "owned-by-starter-v0",
    "current_authority_still_required",
    "transfer report &lt;signed&gt;",
  ]) {
    assert.ok(html.includes(exact), `missing exact rendered value: ${exact}`);
  }
  assert.match(
    html,
    /Structured memory[\s\S]*Planner text[\s\S]*Behavior-tree blackboard/,
  );
  assert.doesNotMatch(html, /transfer report <signed>/);
});

test("disputed and unknown memory are never presented as actionable", () => {
  assert.deepEqual(
    effectiveActionability("DISPUTED", {
      memory_actionable: true,
      verification_required: false,
    }),
    {
      actionable: false,
      backendActionable: true,
      verificationRequired: true,
      forcedBlocked: true,
    },
  );
  assert.deepEqual(
    effectiveActionability("UNKNOWN", {
      memory_actionable: true,
      verification_required: false,
    }),
    {
      actionable: false,
      backendActionable: true,
      verificationRequired: true,
      forcedBlocked: true,
    },
  );
  assert.equal(
    effectiveActionability("CORROBORATED", {
      memory_actionable: true,
      verification_required: false,
    }).actionable,
    true,
  );
});

async function compilerPage(run) {
  const values = {
    "task-id": TASK_ID,
    "entity-hints": SUBJECT_ID,
    predicates: "owned_by",
    "world-at": WORLD_AT,
    "max-items": "12",
    "max-text-bytes": "4096",
    "api-base": "http://127.0.0.1:8080",
  };
  const elements = new Map();
  for (const id of [
    ...Object.keys(values),
    "compiler-form",
    "compile-memory",
    "compiler-status",
    "compiler-results",
  ]) {
    const listeners = {};
    elements.set(id, {
      value: values[id] ?? "",
      innerHTML: "",
      textContent: "",
      dataset: {},
      disabled: false,
      addEventListener(type, callback) {
        (listeners[type] ??= []).push(callback);
      },
      async fire(type) {
        await Promise.all(
          (listeners[type] ?? []).map((callback) =>
            callback({ preventDefault() {} }),
          ),
        );
      },
    });
  }
  const previous = {
    document: globalThis.document,
    location: globalThis.location,
    fetch: globalThis.fetch,
  };
  const requests = [];
  globalThis.document = {
    querySelector: (selector) => elements.get(selector.slice(1)),
    querySelectorAll: () => [{ value: "STRUCTURED" }],
  };
  globalThis.location = { href: "http://127.0.0.1/app/compiler/" };
  globalThis.fetch = (url, options) =>
    new Promise((resolve, reject) =>
      requests.push({ url, options, resolve, reject }),
    );
  try {
    await import(`../app/compiler/app.js?lifecycle=${compilerPage.sequence++}`);
    await run(elements, requests);
  } finally {
    for (const [key, value] of Object.entries(previous)) {
      if (value === undefined) delete globalThis[key];
      else globalThis[key] = value;
    }
  }
}
compilerPage.sequence = 0;

test("compiler clears displayed context when its submitted inputs change", async () => {
  await compilerPage(async (elements, requests) => {
    const submitted = elements.get("compiler-form").fire("submit");
    requests[0].resolve(response(compiledMemory()));
    await submitted;
    assert.match(elements.get("compiler-results").innerHTML, /snapshot-v1/);
    elements.get("task-id").value = "01920000-0000-7000-8000-000000000302";
    await elements.get("compiler-form").fire("input");
    assert.equal(elements.get("compiler-results").innerHTML, "");
    assert.equal(requests.length, 1);
  });
});

test("compiler ignores obsolete success and failure even when transport ignores abort", async () => {
  await compilerPage(async (elements, requests) => {
    const form = elements.get("compiler-form");
    const first = form.fire("submit");
    await elements.get("api-base").fire("input");
    assert.equal(requests[0].options.signal.aborted, true);
    assert.equal(elements.get("compile-memory").disabled, false);
    const second = form.fire("submit");
    requests[0].resolve(
      response({ ...compiledMemory(), snapshot_version: "obsolete" }),
    );
    await first;
    assert.equal(elements.get("compiler-results").innerHTML, "");
    assert.equal(elements.get("compile-memory").disabled, true);
    requests[1].resolve(
      response({ ...compiledMemory(), snapshot_version: "current" }),
    );
    await second;
    assert.match(elements.get("compiler-results").innerHTML, /current/);
    const third = form.fire("submit");
    assert.equal(elements.get("compiler-results").innerHTML, "");
    await form.fire("change");
    const fourth = form.fire("submit");
    requests[2].reject(new Error("obsolete failure"));
    await third;
    assert.doesNotMatch(
      elements.get("compiler-status").textContent,
      /obsolete failure/,
    );
    assert.equal(elements.get("compile-memory").disabled, true);
    requests[3].resolve(response(compiledMemory()));
    await fourth;
    assert.match(elements.get("compiler-results").innerHTML, /snapshot-v1/);
    await elements.get("api-base").fire("change");
    assert.equal(elements.get("compiler-results").innerHTML, "");
    assert.equal(requests.length, 4);
  });
});
