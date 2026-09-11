import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  changesEntityIndexScope,
  createLatestRequestGate,
  applyHistoricalCut,
  historicalCutValues,
  openEntityIndex,
  openLineageEvidence,
  openInspectorResource,
  renderNativeIdentityReport,
  openNativeIdentityReport,
  renderBeliefInspector,
  renderClaimInspector,
  renderEntityIndex,
  renderEntityInspector,
} from "../app/memory-inspector.js";

const ENTITY_ID = "01950000-0000-7000-8000-000000000601";
const ALICE_ID = "01950000-0000-7000-8000-000000000602";
const BOB_ID = "01950000-0000-7000-8000-000000000603";
const CLAIM_ID = "01950000-0000-7000-8000-000000000701";
const OLD_CLAIM_ID = "01950000-0000-7000-8000-000000000702";
const BELIEF_ID = "01950000-0000-7000-8000-000000000801";
const EVENT_ID = "01950000-0000-7000-8000-000000000901";
const EVIDENCE_ID = "01950000-0000-7000-8000-000000000902";
const TENANT_ID = "01950000-0000-7000-8000-000000000501";
const SITE_ID = "01950000-0000-7000-8000-000000000502";
const ACTOR_ID = "01950000-0000-7000-8000-000000000605";
const CAPABILITY = "local-memory-inspector-capability-0123456789";
const WORLD_AT = "2026-08-05T12:34:56.123456789Z";
const RECORDED_AS_OF = "2026-08-06T01:02:03.000000004Z";

const RFC3339_BY_TIME = new Map([
  ["1785542400:0", "2026-08-01T00:00:00.000000000Z"],
  ["1785542401:0", "2026-08-01T00:00:01.000000000Z"],
  ["1785542402:0", "2026-08-01T00:00:02.000000000Z"],
  ["1785933296:123456789", WORLD_AT],
  ["1785978123:4", RECORDED_AS_OF],
]);

const exactTime = (
  seconds,
  nanos,
  rfc3339 = RFC3339_BY_TIME.get(`${seconds}:${nanos}`),
) => {
  assert.ok(
    rfc3339,
    `test fixture needs exact RFC3339 for ${seconds}:${nanos}`,
  );
  return { seconds, nanos, rfc3339 };
};

const scope = () => ({
  tenant_id: TENANT_ID,
  site_id: SITE_ID,
  organization_scope_id: null,
  household_scope_id: null,
  user_scope_id: null,
  robot_scope_id: null,
  task_scope_id: null,
  purpose: "household",
  visibility_groups: ["family"],
});

function fixture(
  focusKind = "BELIEF",
  focusId = BELIEF_ID,
  recordedAsOf = RECORDED_AS_OF,
) {
  return {
    contract_version: "engram.inspector-lineage/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    record_time_basis: "DATABASE_PRE_COMMIT_RECORDER_STAMP",
    focus: { kind: focusKind, id: focusId },
    query: {
      world_at: exactTime("1785933296", 123456789, WORLD_AT),
      recorded_as_of: recordedAsOf
        ? exactTime("1785978123", 4, recordedAsOf)
        : null,
    },
    entity: {
      entity_id: ENTITY_ID,
      projection_record_time_evaluated: recordedAsOf == null,
      entity_type: recordedAsOf == null ? "OBJECT_INSTANCE" : null,
      status: recordedAsOf == null ? "UNRESOLVED" : null,
      canonical_name: recordedAsOf == null ? "blue_mug" : null,
      display_name: recordedAsOf == null ? "Blue mug <north>" : null,
      created_at: exactTime("1785542400", 0),
      retired_at: null,
      privacy_scope: recordedAsOf == null ? ["HOUSEHOLD"] : [],
      purpose_scope: recordedAsOf == null ? ["household"] : [],
      privacy_class: recordedAsOf == null ? "PERSONAL" : null,
      aliases:
        recordedAsOf == null
          ? [
              {
                alias_id: "01950000-0000-7000-8000-000000000606",
                kind: "RFID",
                value: "mug-17",
                valid_from: exactTime("1785542400", 0),
                valid_until: null,
                source_event_id: EVENT_ID,
                version: 1,
              },
            ]
          : [],
      identity_hypotheses: [
        {
          hypothesis_id: "01950000-0000-7000-8000-000000000604",
          status: "UNRESOLVED",
          recorded_at: exactTime("1785542401", 0),
          candidates: [
            { kind: "ENTITY", entity_id: ENTITY_ID, probability: 0.61 },
            { kind: "NEW_ENTITY", probability: 0.39 },
          ],
          evidence_refs: [
            {
              evidence_id: EVIDENCE_ID,
              event_id: EVENT_ID,
              reference_ordinal: 0,
              label: "Camera crop",
            },
          ],
        },
      ],
      merge_split_lineage: [
        {
          kind: "SPLIT",
          operation_id: "01950000-0000-7000-8000-000000000607",
          event_id: EVENT_ID,
          recorded_at: exactTime("1785978123", 4),
          related_entity_ids: [BOB_ID],
        },
      ],
    },
    claims: [
      {
        claim_id: CLAIM_ID,
        subject_entity_id: ENTITY_ID,
        predicate: "owned_by",
        object: { kind: "ENTITY", entity_id: BOB_ID, display: "Bob" },
        valid_time: {
          start: exactTime("1785933296", 123456789),
          end: null,
        },
        recorded_at: exactTime("1785978123", 4),
        source_event_id: EVENT_ID,
        proposed_by_actor_id: ACTOR_ID,
        initial_confidence: 0.55,
        status: "DISPUTED",
        relationship_to_belief: "CONTRADICTS",
        scope: scope(),
        privacy_class: "PERSONAL",
        versions: { contract: "1", proposer: "human/v1" },
        edges: [
          {
            edge_id: "01950000-0000-7000-8000-000000000703",
            edge_type: "CORRECTS",
            direction: "OUTGOING",
            related_claim_id: OLD_CLAIM_ID,
          },
        ],
        evidence_refs: [
          {
            evidence_id: EVIDENCE_ID,
            event_id: EVENT_ID,
            reference_ordinal: 0,
            label: "Signed statement",
          },
        ],
        validator_runs: [
          {
            validator_kind: "SCHEMA",
            validation_target_kind: "CLAIM",
            contract_version: 0,
            validator_version: "claim-schema/v1",
            verdict: "SUPPORT",
            reason_codes: ["CLAIM_SCHEMA_VALID"],
            evaluated_at: exactTime("1785978123", 4),
            other_target_claim_id: null,
            relation_edge_id: null,
          },
          {
            validator_kind: "EXACT_CONTRADICTION",
            validation_target_kind: "CLAIM_PAIR",
            contract_version: 0,
            validator_version: "exact-contradiction/v1",
            verdict: "CONTRADICT",
            reason_codes: ["EXACT_CONTRADICTION_FOUND"],
            evaluated_at: exactTime("1785978123", 4),
            other_target_claim_id: OLD_CLAIM_ID,
            relation_edge_id: "01950000-0000-7000-8000-000000000703",
          },
        ],
        affected_belief_ids: [BELIEF_ID],
      },
      {
        claim_id: OLD_CLAIM_ID,
        subject_entity_id: ENTITY_ID,
        predicate: "owned_by",
        object: { kind: "ENTITY", entity_id: ALICE_ID, display: "Alice" },
        valid_time: { start: exactTime("1785542400", 0), end: null },
        recorded_at: exactTime("1785542401", 0),
        source_event_id: EVENT_ID,
        proposed_by_actor_id: ACTOR_ID,
        initial_confidence: 0.9,
        status: "PROVISIONAL",
        relationship_to_belief: "UNRESOLVED",
        scope: scope(),
        privacy_class: "PERSONAL",
        versions: { contract: "1", proposer: "robot/v1" },
        edges: [],
        evidence_refs: [],
        validator_runs: [],
        affected_belief_ids: [BELIEF_ID],
      },
    ],
    belief: {
      belief_id: BELIEF_ID,
      projection_revision: "2",
      subject_entity_id: ENTITY_ID,
      predicate: "owned_by",
      selected_value: null,
      alternative_values: [
        {
          kind: "ENTITY",
          entity_id: ALICE_ID,
          display: "Alice",
          probability: 0.5,
        },
        { kind: "ENTITY", entity_id: BOB_ID, display: "Bob", probability: 0.5 },
      ],
      probability: 0.5,
      status: "DISPUTED",
      valid_time: {
        start: exactTime("1785933296", 123456789),
        end: null,
      },
      evaluated_at: exactTime("1785933296", 123456789),
      computed_at: exactTime("1785978123", 4),
      versions: { projection: "engram-state/v1", adjudicator: "owned-by/v1" },
      scope: scope(),
      privacy_class: "PERSONAL",
      supporting_claim_ids: [CLAIM_ID],
      contradicting_claim_ids: [OLD_CLAIM_ID],
      unresolved_claim_ids: [OLD_CLAIM_ID],
      claim_edge_ids: ["01950000-0000-7000-8000-000000000703"],
      independent_evidence_count: 1,
      dominant_evidence_roots: [EVENT_ID],
      evidence_refs: [
        {
          evidence_id: EVIDENCE_ID,
          event_id: EVENT_ID,
          reference_ordinal: 0,
          label: "Camera crop",
        },
      ],
    },
    belief_history: [
      {
        belief_history_id: "01950000-0000-7000-8000-000000000802",
        projection_revision: "1",
        selected_value: {
          kind: "ENTITY",
          entity_id: ALICE_ID,
          display: "Alice",
        },
        alternative_values: [],
        probability: 0.9,
        status: "PROVISIONAL",
        valid_time: { start: exactTime("1785542400", 0), end: null },
        evaluated_at: exactTime("1785542400", 0),
        computed_at: exactTime("1785542401", 0),
        recorded_at: exactTime("1785542402", 0),
        versions: { projection: "engram-state/v1", adjudicator: "owned-by/v1" },
        supporting_claim_ids: [OLD_CLAIM_ID],
        contradicting_claim_ids: [],
        unresolved_claim_ids: [],
        validator_runs: [
          {
            validator_kind: "SCHEMA",
            contract_version: 0,
            validator_version: "claim-schema/v1",
            verdict: "SUPPORT",
            reason_codes: ["CLAIM_SCHEMA_VALID"],
            validation_target_sha256: "a".repeat(64),
            canonical_result_sha256: "b".repeat(64),
            validator_input_sha256: "c".repeat(64),
          },
        ],
        change_reason_codes: ["INITIAL_PROJECTION"],
      },
      {
        belief_history_id: "01950000-0000-7000-8000-000000000803",
        projection_revision: "2",
        selected_value: null,
        alternative_values: [
          { kind: "ENTITY", entity_id: ALICE_ID, display: "Alice" },
          { kind: "ENTITY", entity_id: BOB_ID, display: "Bob" },
        ],
        probability: 0.5,
        status: "DISPUTED",
        valid_time: { start: exactTime("1785933296", 123456789), end: null },
        evaluated_at: exactTime("1785933296", 123456789),
        computed_at: exactTime("1785978123", 4),
        recorded_at: exactTime("1785978123", 4),
        versions: { projection: "engram-state/v1", adjudicator: "owned-by/v1" },
        supporting_claim_ids: [CLAIM_ID],
        contradicting_claim_ids: [OLD_CLAIM_ID],
        unresolved_claim_ids: [OLD_CLAIM_ID],
        validator_runs: [],
        change_reason_codes: ["CONFLICTING_ACTIVE_OWNERSHIP"],
      },
    ],
    conflicts: [
      {
        belief_id: BELIEF_ID,
        status: "UNRESOLVED",
        summary: "Two active ownership claims remain unresolved.",
        alternative_values: [
          { kind: "ENTITY", entity_id: ALICE_ID, display: "Alice" },
          { kind: "ENTITY", entity_id: BOB_ID, display: "Bob" },
        ],
        contradicting_claim_ids: [OLD_CLAIM_ID],
        unresolved_claim_ids: [CLAIM_ID, OLD_CLAIM_ID],
      },
    ],
    corrections: [
      {
        correction_event_id: EVENT_ID,
        target_claim_id: OLD_CLAIM_ID,
        new_claim_id: CLAIM_ID,
        corrects_edge_id: "01950000-0000-7000-8000-000000000703",
        evidence_edge_id: null,
        actor_id: ACTOR_ID,
        accepted_at: exactTime("1785978123", 4),
        propagation_state: "ACCEPTED_PENDING_PROJECTION",
      },
    ],
  };
}

test("Inspector request keeps exact independent cuts and the capability out of the URL", async () => {
  const calls = [];
  const payload = fixture("ENTITY", ENTITY_ID);
  const result = await openInspectorResource(
    "http://127.0.0.1:8081",
    "entities",
    ENTITY_ID,
    { worldAt: WORLD_AT, recordedAsOf: RECORDED_AS_OF },
    CAPABILITY,
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return payload;
        },
      };
    },
  );

  assert.deepEqual(result, payload);
  assert.equal(
    calls[0].url,
    `http://127.0.0.1:8081/v1/entities/${ENTITY_ID}?world_at=2026-08-05T12%3A34%3A56.123456789Z&recorded_as_of=2026-08-06T01%3A02%3A03.000000004Z`,
  );
  assert.deepEqual(calls[0].options.headers, {
    Accept: "application/json",
    "X-Engram-Memory-Capability": CAPABILITY,
  });
  assert.doesNotMatch(calls[0].url, /capability/i);

  let called = false;
  await assert.rejects(
    openInspectorResource(
      "http://127.0.0.1:8081",
      "entities",
      "not-an-id",
      { worldAt: "not-a-time", recordedAsOf: "" },
      "short",
      async () => {
        called = true;
      },
    ),
    /capability must be 32 to 256 printable ASCII bytes/i,
  );
  assert.equal(called, false);
});

test("Entity index uses the capability-only registry route and opens exact Entity views", async () => {
  const calls = [];
  const payload = {
    contract_version: "engram.inspector-entity-index/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    entities: [
      {
        entity_id: ENTITY_ID,
        entity_type: "OBJECT_INSTANCE",
        status: "UNRESOLVED",
        merge_target_entity_id: null,
        privacy_scope: ["HOUSEHOLD"],
      },
      {
        entity_id: BOB_ID,
        entity_type: "PERSON",
        status: "MERGED",
        merge_target_entity_id: ALICE_ID,
        privacy_scope: ["HOUSEHOLD"],
      },
    ],
  };
  const result = await openEntityIndex(
    "http://127.0.0.1:8081",
    CAPABILITY,
    async (url, options) => {
      calls.push({ url, options });
      return {
        ok: true,
        status: 200,
        async json() {
          return payload;
        },
      };
    },
  );

  assert.deepEqual(result, payload);
  assert.equal(calls[0].url, "http://127.0.0.1:8081/v1/entities");
  assert.deepEqual(calls[0].options.headers, {
    Accept: "application/json",
    "X-Engram-Memory-Capability": CAPABILITY,
  });
  assert.doesNotMatch(calls[0].url, /capability/i);

  const rendered = renderEntityIndex(payload);
  assert.match(rendered, new RegExp(`entities/\\?id=${ENTITY_ID}`));
  assert.match(rendered, /UNRESOLVED/);
  assert.match(rendered, new RegExp(ALICE_ID));
  assert.doesNotMatch(rendered, /undefined/);
});

test("Entity index rejects reordered, invalid-domain, or self-merged hostile projections", async () => {
  const base = {
    contract_version: "engram.inspector-entity-index/draft-v1",
    authority_evaluated: false,
    access_profile: "engram.local-memory-inspector-capability/v1",
    entities: [
      {
        entity_id: BOB_ID,
        entity_type: "PERSON",
        status: "MERGED",
        merge_target_entity_id: ALICE_ID,
        privacy_scope: ["HOUSEHOLD"],
      },
      {
        entity_id: ENTITY_ID,
        entity_type: "OBJECT_INSTANCE",
        status: "ACTIVE",
        merge_target_entity_id: null,
        privacy_scope: ["HOUSEHOLD"],
      },
    ],
  };
  await assert.rejects(
    openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
      ok: true,
      status: 200,
      async json() {
        return structuredClone(base);
      },
    })),
    /strict UUID order/i,
  );

  base.entities = [
    {
      entity_id: ENTITY_ID,
      entity_type: "NOT_AN_ENTITY_TYPE",
      status: "TRUST_ME",
      merge_target_entity_id: null,
      privacy_scope: ["HOUSEHOLD", "HOUSEHOLD"],
    },
  ];
  await assert.rejects(
    openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
      ok: true,
      status: 200,
      async json() {
        return structuredClone(base);
      },
    })),
    /entity_type is unsupported/i,
  );

  base.entities[0].entity_type = "OBJECT_INSTANCE";
  await assert.rejects(
    openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
      ok: true,
      status: 200,
      async json() {
        return structuredClone(base);
      },
    })),
    /status is unsupported/i,
  );

  base.entities[0].status = "ACTIVE";
  await assert.rejects(
    openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
      ok: true,
      status: 200,
      async json() {
        return structuredClone(base);
      },
    })),
    /unique bounded ASCII-graphic/i,
  );

  for (const privacyScope of [
    ["HOUSE HOLD"],
    ["x".repeat(257)],
    Array.from({ length: 257 }, (_, index) => `scope-${index}`),
  ]) {
    base.entities[0].privacy_scope = privacyScope;
    await assert.rejects(
      openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
        ok: true,
        status: 200,
        async json() {
          return structuredClone(base);
        },
      })),
      /privacy_scope/i,
    );
  }

  base.entities = [
    {
      entity_id: ENTITY_ID,
      entity_type: "OBJECT_INSTANCE",
      status: "MERGED",
      merge_target_entity_id: ENTITY_ID,
      privacy_scope: ["HOUSEHOLD"],
    },
  ];
  await assert.rejects(
    openEntityIndex("http://127.0.0.1:8081", CAPABILITY, async () => ({
      ok: true,
      status: 200,
      async json() {
        return structuredClone(base);
      },
    })),
    /merge target/i,
  );
});

test("Entity view keeps unresolved identity, evidence, privacy, and merge/split lineage visible", () => {
  const rendered = renderEntityInspector(fixture("ENTITY", ENTITY_ID, null));

  assert.match(rendered, /Blue mug &lt;north&gt;/);
  assert.match(rendered, /UNRESOLVED/);
  assert.match(rendered, /mug-17/);
  assert.match(rendered, /NEW ENTITY/);
  assert.match(rendered, /0\.61/);
  assert.match(rendered, /PERSONAL/);
  assert.match(rendered, /HOUSEHOLD/);
  assert.match(rendered, /<li>household<\/li>/);
  assert.match(rendered, /SPLIT/);
  assert.match(rendered, /identity\/\?id=01950000-0000-7000-8000-000000000604/);
  assert.match(
    rendered,
    new RegExp(`events/\\?event_id=${EVENT_ID}&evidence_ordinal=0`),
  );
  assert.doesNotMatch(rendered, /<north>/);
});

test("historical Entity view labels the exact mutable-projection source gap without leaking current values", () => {
  const rendered = renderEntityInspector(fixture("ENTITY", ENTITY_ID));

  assert.match(rendered, /Historical Entity source gap/);
  assert.match(rendered, /no append-only record-time projection/i);
  assert.match(rendered, /Identity hypotheses/);
  assert.match(rendered, /Merge and split lineage/);
  assert.doesNotMatch(rendered, /Blue mug/);
  assert.doesNotMatch(rendered, /blue_mug/);
  assert.doesNotMatch(rendered, /OBJECT_INSTANCE/);
  assert.doesNotMatch(rendered, /HOUSEHOLD/);
  assert.doesNotMatch(rendered, /mug-17/);
});

test("Claim view shows immutable bitemporal fields, all edges, evidence, Beliefs, and preserved correction history", () => {
  const rendered = renderClaimInspector(fixture("CLAIM", CLAIM_ID));

  assert.match(rendered, /owned_by/);
  assert.match(rendered, /Bob/);
  assert.match(rendered, /1785933296/);
  assert.match(rendered, /123456789/);
  assert.match(rendered, /1785978123/);
  assert.match(rendered, /CORRECTS/);
  assert.match(rendered, new RegExp(OLD_CLAIM_ID));
  assert.match(rendered, /History preserved/);
  assert.match(rendered, /ACCEPTED PENDING PROJECTION/);
  assert.match(rendered, /SCHEMA/);
  assert.match(rendered, /claim-schema\/v1/);
  assert.match(rendered, /CLAIM SCHEMA VALID/);
  assert.match(rendered, /EXACT CONTRADICTION/);
  assert.match(rendered, /EXACT CONTRADICTION FOUND/);
  assert.match(rendered, /CONTRADICT/);
  assert.match(rendered, /Other target Claim/);
  assert.match(rendered, new RegExp(`beliefs/\\?id=${BELIEF_ID}`));
  assert.match(
    rendered,
    new RegExp(`events/\\?event_id=${EVENT_ID}&evidence_ordinal=0`),
  );
});

test("Belief view explains change without collapsing an unresolved conflict", () => {
  const rendered = renderBeliefInspector(fixture());

  assert.match(rendered, /Why does Engram believe this\?/);
  assert.match(rendered, /No single value selected/);
  assert.match(rendered, /Alice/);
  assert.match(rendered, /Bob/);
  assert.match(rendered, /Two active ownership claims remain unresolved/);
  assert.match(rendered, /CONFLICTING ACTIVE OWNERSHIP/);
  assert.match(rendered, /INITIAL PROJECTION/);
  assert.match(rendered, /engram-state\/v1/);
  assert.match(rendered, /DATABASE PRE COMMIT RECORDER STAMP/);
  assert.match(rendered, new RegExp(`claims/\\?id=${CLAIM_ID}`));
  assert.match(rendered, new RegExp(`claims/\\?id=${OLD_CLAIM_ID}`));
  assert.doesNotMatch(rendered, new RegExp(`<span>${CLAIM_ID}</span>`));
  assert.doesNotMatch(rendered, /Selected value[\s\S]*<strong>Alice/);
});

test("historical scrubbers preserve exact server cuts and change the two axes independently", () => {
  const payload = fixture();
  const cuts = historicalCutValues(payload.belief_history);

  assert.deepEqual(cuts, {
    world: ["2026-08-01T00:00:00.000000000Z", WORLD_AT],
    record: ["2026-08-01T00:00:02.000000000Z", RECORDED_AS_OF],
  });
  const earlierWorld = applyHistoricalCut(
    { worldAt: WORLD_AT, recordedAsOf: RECORDED_AS_OF },
    "world",
    payload.belief_history[0].evaluated_at,
  );
  assert.deepEqual(earlierWorld, {
    worldAt: "2026-08-01T00:00:00.000000000Z",
    recordedAsOf: RECORDED_AS_OF,
  });
  assert.deepEqual(
    applyHistoricalCut(
      earlierWorld,
      "record",
      payload.belief_history[0].recorded_at,
    ),
    {
      worldAt: "2026-08-01T00:00:00.000000000Z",
      recordedAsOf: "2026-08-01T00:00:02.000000000Z",
    },
  );
});

test("hostile lineage envelopes fail closed before an unresolved conflict can look settled", () => {
  const cases = [
    [
      "a selected value on a disputed Belief",
      (payload) => {
        payload.belief.selected_value = payload.belief.alternative_values[0];
      },
      /DISPUTED.*selected value/i,
    ],
    [
      "an out-of-range probability",
      (payload) => {
        payload.belief.probability = 1.2;
      },
      /probability/i,
    ],
    [
      "an invalid lineage ID",
      (payload) => {
        payload.belief.supporting_claim_ids = ["not-a-claim"];
      },
      /UUIDv7/i,
    ],
    [
      "a missing record clock",
      (payload) => {
        payload.belief_history[0].recorded_at = null;
      },
      /recorded_at.*exact/i,
    ],
    [
      "a non-array merge or split lineage",
      (payload) => {
        payload.entity.merge_split_lineage = null;
      },
      /merge_split_lineage.*array/i,
    ],
    [
      "a current mutable Entity value leaked into a historical source gap",
      (payload) => {
        payload.entity.entity_type = "OBJECT_INSTANCE";
      },
      /source gap.*entity_type/i,
    ],
    [
      "a Claim validator run without its exact evaluation time",
      (payload) => {
        payload.claims[0].validator_runs[0].evaluated_at = null;
      },
      /validator_runs.*evaluated_at.*exact/i,
    ],
    [
      "a Belief validator run with a malformed durable hash",
      (payload) => {
        payload.belief_history[0].validator_runs[0].validation_target_sha256 =
          "not-a-hash";
      },
      /validation_target_sha256.*SHA-256/i,
    ],
  ];

  for (const [label, mutate, expected] of cases) {
    const payload = fixture();
    mutate(payload);
    assert.throws(() => renderBeliefInspector(payload), expected, label);
  }
});

test("lineage evidence action reaches the existing exact evidence route", async () => {
  const requests = [];
  const resolved = {
    event_id: EVENT_ID,
    reference_ordinal: "0",
    evidence_id: EVIDENCE_ID,
    selector_profile: "mcap-log-time-channel-order-half-open-v0",
    content_sha256:
      "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
    file_bytes: "857",
    privacy_class: "PERSONAL",
    topic: "/camera/image",
    selection: {
      start_time_ns: "1700000000000000101",
      end_time_exclusive_ns: null,
      frame_start: null,
      frame_end_exclusive: null,
    },
    messages: [],
  };

  assert.deepEqual(
    await openLineageEvidence(
      "http://127.0.0.1:8081",
      {
        evidence_id: EVIDENCE_ID,
        event_id: EVENT_ID,
        reference_ordinal: 0,
      },
      "local-evidence-capability-01234567890123456789",
      async (url, options) => {
        requests.push({ url, options });
        return {
          ok: true,
          status: 200,
          async json() {
            return resolved;
          },
        };
      },
    ),
    resolved,
  );
  assert.deepEqual(requests, [
    {
      url: `http://127.0.0.1:8081/v1/events/${EVENT_ID}/evidence/0`,
      options: {
        headers: {
          Accept: "application/json",
          "X-Engram-Evidence-Capability":
            "local-evidence-capability-01234567890123456789",
        },
      },
    },
  ]);
});

test("latest-request gate suppresses an earlier response", () => {
  const gate = createLatestRequestGate();
  const earlier = gate.next();
  const latest = gate.next();
  assert.equal(gate.isCurrent(earlier), false);
  assert.equal(gate.isCurrent(latest), true);
});

test("Entity index scope is invalidated only by its API base or memory capability", () => {
  assert.equal(changesEntityIndexScope({ id: "api-base" }), true);
  assert.equal(changesEntityIndexScope({ id: "memory-capability" }), true);
  assert.equal(changesEntityIndexScope({ id: "resource-id" }), false);
  assert.equal(changesEntityIndexScope({ id: "world-at" }), false);

  const source = readFileSync(
    new URL("../app/memory-inspector.js", import.meta.url),
    "utf8",
  );
  assert.match(
    source,
    /if \(changesEntityIndexScope\(event\.target\)\) invalidateEntityIndex\(\);/,
  );
  assert.match(source, /indexAbortController\?\.abort\(\);/);
  assert.match(source, /indexRequests\.next\(\);/);
  assert.match(source, /Entity registry cleared/);
});

test("three semantic pages expose the shared accessible query seam", () => {
  for (const kind of ["entities", "claims", "beliefs"]) {
    const document = readFileSync(
      new URL(`../app/${kind}/index.html`, import.meta.url),
      "utf8",
    );
    assert.match(document, /<main/);
    assert.match(document, /<h1/);
    assert.match(document, /id="inspector-query-form"/);
    assert.match(document, /id="memory-capability"[^>]*type="password"/);
    assert.match(document, /id="world-at"[^>]*type="text"/);
    assert.match(document, /id="recorded-as-of"[^>]*type="text"/);
    assert.match(document, /id="inspector-status"[^>]*role="status"/);
    assert.match(document, /id="inspector-results"[^>]*aria-live="polite"/);
    assert.match(document, /\.\.\/memory-inspector\.js/);
  }
});

test("selected native import keeps lookalike candidates unresolved without inventing an Entity association", async () => {
  const importId = "01950000-0000-7000-8000-000000000990";
  const payload = {
    contract_version: "engram.native-identity-explanation/draft-v1",
    import_id: importId,
    checked_at: exactTime("1785542400", 0),
    canonical_observations_available: false,
    identity_checks: [
      {
        candidate_id: "mug-left",
        external_identity_id: "cup <one>",
        status: "UNRESOLVED",
        observed_entity_id: null,
        resolved_entity_id: null,
        hypothesis_id: null,
        review_hypothesis_id: ALICE_ID,
      },
      {
        candidate_id: "mug-right",
        external_identity_id: "cup <two>",
        status: "REJECTED",
        observed_entity_id: null,
        resolved_entity_id: null,
        hypothesis_id: null,
        review_hypothesis_id: BOB_ID,
      },
    ],
  };
  let call;
  const result = await openNativeIdentityReport(
    "http://127.0.0.1:8081",
    importId,
    CAPABILITY,
    async (url, options) => {
      call = { url, options };
      return new Response(JSON.stringify(payload));
    },
  );
  assert.equal(
    call.url,
    `http://127.0.0.1:8081/v1/homewalk/imports/${importId}/identity`,
  );
  assert.equal(call.options.headers["X-Engram-Memory-Capability"], CAPABILITY);
  const html = renderNativeIdentityReport(result);
  assert.match(html, /UNRESOLVED/);
  assert.match(html, /REJECTED/);
  assert.match(html, /mug-left/);
  assert.match(html, /mug-right/);
  assert.match(html, /cup &lt;one&gt;/);
  assert.match(html, /No current identity selected/);
  assert.doesNotMatch(html, /href="\.\.\/entities\/\?id=/);
  assert.match(html, /selected import/);
  assert.match(html, /Review alternatives/);
  assert.ok(html.includes(`../identity/?id=${ALICE_ID}`));
  assert.ok(html.includes(`../identity/?id=${BOB_ID}`));
  assert.throws(
    () =>
      renderNativeIdentityReport({
        ...payload,
        identity_checks: [
          { ...payload.identity_checks[0], candidate_id: "bad\u0085" },
        ],
      }),
    /bounded/,
  );
  assert.throws(
    () =>
      renderNativeIdentityReport({
        ...payload,
        identity_checks: [
          { ...payload.identity_checks[0], resolved_entity_id: ENTITY_ID },
        ],
      }),
    /current identity/,
  );
});

test("native identity transport bounds bodies and never reflects a server error secret", async () => {
  const id = "01950000-0000-7000-8000-000000000990";
  await assert.rejects(
    openNativeIdentityReport(
      "http://127.0.0.1:8081",
      id,
      CAPABILITY,
      async () =>
        new Response(
          JSON.stringify({
            error: { message: CAPABILITY, suggested_recovery: CAPABILITY },
          }),
          { status: 403 },
        ),
    ),
    (error) =>
      !error.message.includes(CAPABILITY) && /unavailable/.test(error.message),
  );
  await assert.rejects(
    openNativeIdentityReport(
      "http://127.0.0.1:8081",
      id,
      CAPABILITY,
      async () => new Response('"' + "x".repeat(1_048_576) + '"'),
    ),
    /bounded/,
  );
});

test("native identity accepts the complete 256-candidate current report without truncation", async () => {
  const id = "01950000-0000-7000-8000-000000000990";
  const payload = {
    contract_version: "engram.native-identity-explanation/draft-v1",
    import_id: id,
    checked_at: exactTime("1785542400", 0),
    canonical_observations_available: false,
    identity_checks: Array.from({ length: 256 }, (_, i) => ({
      candidate_id: `${i}`.padEnd(256, '"'),
      external_identity_id: "x".repeat(256),
      status: "CURRENT",
      observed_entity_id: ENTITY_ID,
      resolved_entity_id: ALICE_ID,
      hypothesis_id: BOB_ID,
      review_hypothesis_id: BOB_ID,
    })),
  };
  assert.ok(new TextEncoder().encode(JSON.stringify(payload)).length > 65_536);
  const result = await openNativeIdentityReport(
    "http://127.0.0.1:8081",
    id,
    CAPABILITY,
    async () => new Response(JSON.stringify(payload)),
  );
  assert.equal(result.identity_checks.length, 256);
  assert.throws(
    () =>
      renderNativeIdentityReport({
        ...payload,
        identity_checks: [
          {
            ...payload.identity_checks[0],
            review_hypothesis_id: ALICE_ID,
          },
        ],
      }),
    /review hypothesis/,
  );
  assert.equal(
    (renderNativeIdentityReport(result).match(/Open identity workflow/g) || [])
      .length,
    256,
  );
});
