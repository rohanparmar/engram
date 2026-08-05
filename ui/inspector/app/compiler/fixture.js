const TASK_ID = "01920000-0000-7000-8000-000000000301";
const HOODIE_ID = "01920000-0000-7000-8000-000000000701";
const BOB_ID = "01920000-0000-7000-8000-000000000702";
const BASKET_ID = "01920000-0000-7000-8000-000000000704";
const OWNERSHIP_BELIEF_ID = "01920000-0000-7000-8000-000000000501";
const LOCATION_BELIEF_ID = "01920000-0000-7000-8000-000000000502";
const OWNERSHIP_CLAIM_ID = "01920000-0000-7000-8000-000000000601";
const CONTRADICTING_CLAIM_ID = "01920000-0000-7000-8000-000000000602";
const LOCATION_CLAIM_ID = "01920000-0000-7000-8000-000000000603";
const OWNERSHIP_EVIDENCE_ID = "01920000-0000-7000-8000-000000000901";
const LOCATION_EVIDENCE_ID = "01920000-0000-7000-8000-000000000903";

export const compilerFixtureInput = Object.freeze({
  taskId: TASK_ID,
  entityHints: [HOODIE_ID],
  predicates: ["owned_by", "located_in", "destination"],
  worldAt: "2026-08-05T12:34:56.123456789Z",
  maxItems: "12",
  maxTextBytes: "4096",
  formats: ["STRUCTURED", "PLANNER_TEXT", "BEHAVIOR_TREE_BLACKBOARD"],
});

const ownershipCitation = {
  claim_id: OWNERSHIP_CLAIM_ID,
  evidence_id: OWNERSHIP_EVIDENCE_ID,
  source: "transfer report",
};
const locationCitation = {
  claim_id: LOCATION_CLAIM_ID,
  evidence_id: LOCATION_EVIDENCE_ID,
  source: "basket camera",
};
const disputedActionability = {
  memory_actionable: false,
  verification_required: true,
  reason: "conflicting ownership evidence",
  recommended_verification: "ASK_OWNER",
  current_authority_still_required: true,
};
const corroboratedActionability = {
  memory_actionable: true,
  verification_required: false,
  reason: "current corroborated location",
  recommended_verification: "",
  current_authority_still_required: true,
};

export const compiledMemoryFixture = Object.freeze({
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
        entity_id: HOODIE_ID,
        entity_type: "OBJECT",
        display_name: "hoodie_17",
      },
      { entity_id: BOB_ID, entity_type: "PERSON", display_name: "bob" },
      {
        entity_id: BASKET_ID,
        entity_type: "CONTAINER",
        display_name: "basket_4",
      },
    ],
    beliefs: [
      {
        belief_id: OWNERSHIP_BELIEF_ID,
        subject_entity_id: HOODIE_ID,
        predicate: "owned_by",
        candidate_value: { type: "ENTITY", value: BOB_ID },
        alternative_values: [],
        probability_ppm: 620000,
        status: "DISPUTED",
        validity: { current: true, uncertainty: "DISPUTED" },
        actionability: disputedActionability,
        supporting_claim_ids: [OWNERSHIP_CLAIM_ID],
        contradicting_claim_ids: [CONTRADICTING_CLAIM_ID],
        citations: [ownershipCitation],
        projection_version: "ownership-projector-v0",
        adjudicator_version: "owned-by-starter-v0",
      },
      {
        belief_id: LOCATION_BELIEF_ID,
        subject_entity_id: HOODIE_ID,
        predicate: "located_in",
        candidate_value: { type: "ENTITY", value: BASKET_ID },
        alternative_values: [],
        probability_ppm: 930000,
        status: "CORROBORATED",
        validity: { current: true, uncertainty: "CORROBORATED" },
        actionability: corroboratedActionability,
        supporting_claim_ids: [LOCATION_CLAIM_ID],
        contradicting_claim_ids: [],
        citations: [locationCitation],
        projection_version: "location-projector-v0",
        adjudicator_version: "located-in-starter-v0",
      },
    ],
    conflicts: [
      {
        conflict_id: "01920000-0000-7000-8000-000000000801",
        belief_ids: [OWNERSHIP_BELIEF_ID],
        claim_ids: [OWNERSHIP_CLAIM_ID, CONTRADICTING_CLAIM_ID],
        summary: "candidate ownership conflicts with prior evidence",
        recommended_verification: "ASK_OWNER",
      },
    ],
    unknowns: [
      {
        subject_entity_id: HOODIE_ID,
        predicate: "destination",
        reason: "no current destination claim",
        recommended_verification: "INSPECT_DESTINATION",
      },
    ],
    citations: [ownershipCitation, locationCitation],
  },
  planner_text:
    "hoodie_17 may now be owned by bob, but ownership is DISPUTED. Ask the owner before sorting it. hoodie_17 is currently located in basket_4 with CORROBORATED evidence. Current authority is still required before any physical action.",
  blackboard: {
    entries: {
      [`memory.${HOODIE_ID}.located_in`]: {
        candidate_value: { type: "ENTITY", value: BASKET_ID },
        alternative_values: [],
        probability_ppm: 930000,
        status: "CORROBORATED",
        validity: { current: true, uncertainty: "CORROBORATED" },
        actionability: corroboratedActionability,
        belief_id: LOCATION_BELIEF_ID,
        claim_ids: [LOCATION_CLAIM_ID],
        evidence_ids: [LOCATION_EVIDENCE_ID],
      },
      [`memory.${HOODIE_ID}.owned_by`]: {
        candidate_value: { type: "ENTITY", value: BOB_ID },
        alternative_values: [],
        probability_ppm: 620000,
        status: "DISPUTED",
        validity: { current: true, uncertainty: "DISPUTED" },
        actionability: disputedActionability,
        belief_id: OWNERSHIP_BELIEF_ID,
        claim_ids: [OWNERSHIP_CLAIM_ID, CONTRADICTING_CLAIM_ID],
        evidence_ids: [OWNERSHIP_EVIDENCE_ID],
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
});
