# Database foundation and schema map

M0-007 creates a forward-only PostgreSQL 18 migration path and a relational
foundation for Engram's durable nouns. The SQL was reconstructed explicitly
from `Engram_Product_Spec_v1.0.md` and reviewed against the M0-004
`DRAFT_NOT_RELEASED` Protobuf bootstrap. No prior machine-readable schema was
available; this is an explicit prose-derived reconstruction and is not a
published stable-v1 database contract.

The protocol prose remains authoritative. Later task-owned fields below require
new append-only migrations; their absence must not be interpreted as a product
semantic decision.

## M1-004 site event ledger candidate

Migration `0008_site_event_ledger.sql` adds an append-only, lossless admission
sidecar without rewriting the M0-007 event projection. A canonical event
accepted by this candidate is the pair of one `events` row and one
`event_admission_records` row. An `events` row without the sidecar is a legacy,
unverified projection; its presence alone is not proof of schema admission,
signature verification, source-policy freshness, or exact-wire retention.

| Relation | Candidate contract |
|---|---|
| `event_admission_records` | Stores the exact signed `EventEnvelope` wire bytes, payload type URL, exact observed/recorded seconds and nanoseconds, all three admission receipts, their profile names, and the matching local policy digest/epoch. Receipt sizes, format bytes, exact-wire digest, timestamp domains, and local admission scope are checked. |
| `event_projection_outbox` | Contains exactly one immutable enqueue row per admitted event. An `AFTER INSERT` trigger on the admission sidecar creates it in the same transaction; `engram_app` has no direct insert or sequence privilege. Projection consumers must keep processing cursors or delivery receipts separately rather than mutate or delete this table. |
| `event_quarantine` | Retains the exact wire and its SHA-256 for a same-scope, decodable envelope whose schema is not registered. It carries a stable reason, `local-development-only` scope, and separately named untrusted source/privacy/retention claims without a canonical actor foreign key. Authoritative quarantine labels are fixed at `SAFETY_CRITICAL` and `AUDIT_REQUIRED`; the row creates no canonical event, outbox row, or durable source acknowledgement. |
| `site_event_local_policy` | Holds one append-once candidate policy per tenant/site, including exact policy bytes, digest, epoch, purpose scope, and the mandatory `local-development-only` marker. Admission rows have a foreign key to that exact identity. This table is a development seam, not an authenticated production activation authority. |

Database `CHECK` constraints enforce both authoritative quarantine labels even
for direct runtime-role inserts; the Rust constants are not the sole guard.

The ordinary `events.observed_at` and `events.recorded_at` values remain
microsecond query projections. Exact Protobuf seconds/nanoseconds live in the
admission sidecar, and `protobuf` remains the authoritative representation for
unknown fields and repeated-field order. The current normalized
`event_causal_parents` and `event_evidence_segments` tables still omit
repeated-field ordinals; code must not use those projections to reconstruct or
re-sign an envelope.

All four new relations are immutable, tenant/site/purpose scoped, and use
`ENABLE ROW LEVEL SECURITY` plus `FORCE ROW LEVEL SECURITY`. `engram_app` may
read and insert local-policy, admission, and quarantine rows, but may only read
the outbox. `engram_readonly` may read admission and outbox rows, not raw
quarantine bytes or local policy. `PUBLIC` receives no relation, sequence, or
trigger-function capability. A deferred trigger requires each new event
inserted while acting as `engram_app` to gain its admission sidecar before
commit; the sidecar trigger then creates the outbox row. A database error rolls
back the event, sidecar, quarantine, and outbox effects together.

The M1 site-event-ledger candidate connects with `NoTls` and therefore rejects
every database URL that is not loopback, `localhost`, or a Unix socket. M2-001's
Entity registry is stricter and accepts no hostname at all, as recorded in the
security boundary below. Production connectivity requires authenticated TLS
rather than widening either exception.

Migration `0008` deliberately does not backfill any existing event, fabricate
receipts, or enqueue historical projections. The typed Hub candidate treats a
collision with a sidecar-less legacy row as an identity conflict, never as an
exact duplicate. Operators must preserve that distinction during import,
repair, and replay.

### Production blockers

The candidate remains fail-closed for production because:

- no authenticated, signed source-policy package issuance, distribution,
  activation, retirement, rollback, or emergency-disable authority exists;
- the executable schema registry is limited to statically supplied
  registrations and has no authenticated registry package, activation state,
  compatibility/default rules, or general projection-handler registry;
- the receipt byte encodings are candidate storage encodings rather than an
  accepted cross-node release contract;
- accepted [EMP-RFC 0003](rfcs/0003-event-envelope-admission.md) assigns
  quarantine promotion/governance and durable projection work to M1-004, which
  remains incomplete; and
- production Hub authentication, login-role provisioning, and external policy
  authority integration are not implemented.

`SiteEventLedger::open` therefore keeps production append unavailable. Only the
explicit `open_local_candidate` path can write these rows, and every result and
durable candidate row carries `local-development-only` scope.

### Rollback and repair

Database migrations are forward-only. If `0008` has a recorded migration
receipt, do not edit its SQL or checksum, drop its relations, delete outbox
rows, or synthesize sidecars for legacy events. Stop candidate writers first,
then restore a compatible Hub binary or append a reviewed corrective migration.
An interrupted migration is transactional: if no receipt exists, no partial
`0008` schema should be treated as durable.

Rolling back only the Hub binary does not make the JSON prototype safe. Its
event-only insert cannot satisfy the deferred admission constraint. The local
policy row is also immutable and one-per-site; changing candidate identity in
development requires a fresh disposable database or a future reviewed
migration, not an in-place update.

## Implemented durable fields

Every scoped table adds `tenant_id`, `site_id`, and `purpose_scope` where needed
for relational integrity and default-deny RLS. UUID public/durable identifiers
use PostgreSQL 18 `uuidv7()` defaults where the database allocates them and
version checks where callers supply them.

| Durable noun | Normative field | Relational mapping and current invariant |
|---|---|---|
| Tenant | identity, status, name, creation | `tenants.tenant_id`, `status`, `display_name`, `created_at`; UUIDv7 and non-empty name. This is an internal tenancy root required by every scoped foreign key. |
| Site | identity, tenant, name, purpose, lifecycle | `sites.site_id`, `tenant_id`, `display_name`, `purpose_scope`, `created_at`, `retired_at`; composite tenant/site key prevents cross-tenant references. |
| Actor | identity, tenant/site, type, name, purpose, metadata | `actors.actor_id`, `tenant_id`, `site_id`, `actor_type`, `display_name`, `purpose_scope`, `metadata`, `created_at`; composite site ownership is enforced. Identity, tenant/site ownership, creation time, and actor type are immutable because reclassifying a historical HUMAN/ROBOT/SERVICE actor in place would corrupt attribution. |
| Event | `event_id` | `events.event_id`; primary key, UUIDv7 check, immutable trigger. |
| Event | `tenant_id`, `site_id`, `source_actor_id` | Same-named columns and composite site/actor foreign keys. |
| Event | `robot_id`, `robot_boot_id`, `source_sequence` | Same-named columns; all three are present or absent together. Sequence is exact unsigned-64 `numeric(20,0)` in `[0, 2^64-1]`. A partial unique index enforces `(tenant_id, site_id, robot_id, robot_boot_id, source_sequence)`. |
| Event | `observed_at`, `recorded_at`, `clock_uncertainty_ms` | Timestamp columns are a PostgreSQL microsecond-precision relational projection; uncertainty preserves the draft unsigned-32 domain in `[0, 2^32-1]`. For M1-004 candidate admissions, exact Protobuf seconds/nanoseconds are retained in `event_admission_records`. |
| Event | `hlc` | `hlc_physical_ms` preserves the signed-64 physical value, `hlc_logical` preserves unsigned-32 `[0, 2^32-1]`, `hlc_node_id` stores non-empty opaque bytes, and `hlc_source_clock_uncertainty_ms` preserves the HLC's separate unsigned-32 uncertainty rather than conflating it with the envelope field. |
| Event | `event_type`, `schema_version`, `payload` | Version is a non-empty string exactly as in the draft contract, while general registered-type activation remains M1-001. `payload` is the non-empty opaque serialized bytes of the complete `google.protobuf.Any` submessage, not merely its embedded value bytes; candidate admissions also retain its type URL and the exact outer envelope. |
| Event | `causal_parent_ids` | `event_causal_parents`; both ends are same-tenant/site event foreign keys, self-cycles are rejected, and rows are immutable. The normalized bootstrap does not retain repeated-field ordinals. General cycle detection is M1-008. |
| Event | `evidence_refs` | `event_evidence_segments`; same-tenant/site event and evidence-segment foreign keys, immutable. The normalized bootstrap does not retain repeated-field ordinals. |
| Event | `trace_id`, `content_hash`, `signature` | Trace is exactly 16 bytes and hash exactly 32 when present. `signature` is the opaque serialized bytes of the complete draft `Signature` submessage. The M0-007 row alone cannot replay the canonical signature, while an M1-004 candidate admission sidecar retains the exact envelope and integrity receipt. |
| Event | `privacy_class`, `retention_class` | Enums on same-named columns with every prose value. |
| Evidence object | `evidence_id`, `site_id`, `kind` | `evidence_objects` plus tenant scope; UUIDv7, site FK, and complete evidence-kind enum. |
| Evidence object | `uri`, `mime_type`, `byte_size`, `sha256` | Same-named columns; non-empty address/type, exact unsigned-64 `numeric(20,0)` size, and exact 32-byte SHA-256. A trusted-external-ID alternative is not yet modeled. |
| Evidence object | `created_at`, `encrypted`, `key_reference` | Same-named columns; key references are opaque bytes and encrypted rows require a non-null, non-empty reference. |
| Evidence object | `retention_class`, `privacy_class`, `source_actor_id` | Same-named columns and same-tenant/site actor FK. The M0-004 draft's object-level `metadata` field is deferred to M1-005. |
| Evidence segment | segment identity and `evidence_id` | `evidence_segments.evidence_segment_id` and `evidence_id`; UUIDv7 plus same-site evidence FK. |
| Evidence segment | `start_time`, `end_time` | Same-named microsecond-precision timestamp-with-time-zone projections; end cannot precede start when both are present. They do not preserve arbitrary Protobuf nanoseconds. |
| Evidence segment | `frame_start`, `frame_end` | Same-named exact unsigned-64 `numeric(20,0)` columns; end cannot precede start. |
| Evidence segment | `region_2d`, `region_3d` | PostGIS geometry columns with GiST indexes. Typed coordinate-frame semantics are explicitly deferred below. |
| Evidence segment | `coordinate_frame`, `channel_or_topic`, `transcript_span`, `metadata` | Same-named columns; the draft's opaque transcript-span string is preserved as non-empty text when present, and metadata must be a JSON object. |
| Entity | `entity_id`, `entity_type`, `site_id` | `entities` plus tenant scope; UUIDv7, non-empty open type, and composite site FK. M2-001 owns the final protocol-enum reconciliation. |
| Entity | `canonical_name`, `display_name`, `status`, merge target | Same-named columns and complete entity-status enum. New app-role rows are restricted to an unretired `ACTIVE` or `UNRESOLVED` exact-current-purpose projection with no merge target. `merge_target_entity_id` and `current_merge_id` are nullable same-site current projections that jointly identify a targetful `MERGED` state; immutable merge/split history is authoritative. Pre-migration targetless `MERGED` rows remain preserved and transition-locked rather than receiving invented history. |
| Entity | `created_at`, `retired_at`, `metadata` | Same-named columns; retirement cannot precede creation and metadata must be an object. |
| Entity | `privacy_scope` | `privacy_scope` non-empty text array plus `purpose_scope`. The richer typed Scope, visibility groups, and entity-level privacy class in the draft contract are M2-001 work. |
| Entity alias | names, phrases, barcodes, RFID, serial/device/external/track IDs | `entity_aliases.alias_kind` and `alias_value` remain open non-empty values so all listed kinds fit without prematurely freezing an enum. |
| Entity alias | scoped, versioned, valid interval, source | `tenant_id`, `site_id`, `purpose_scope`, `version`, `valid_time`, and `source_event_id`; same-site entity/event FKs and immutable rows. An insert guard independently requires exact current-purpose scope and visible, purpose-compatible Entity and source-Event parents. The interval must have a finite inclusive start and a finite exclusive end or no end, matching `[start,end)`. |
| Identity hypothesis | observed entity, observation, candidates, evidence, actor, status | `identity_hypotheses`, `identity_hypothesis_candidates`, and `identity_hypothesis_evidence_segments` preserve same-site observation-to-candidate lineage. The header persists the exact probability-normalization tolerance, a separate automatic-merge policy threshold/tie tolerance snapshot, and expected candidate/Evidence cardinalities. Capacity guards serialize and seal child appends at those counts; a deferred semantic check requires the exact counts, exactly one `NEW_ENTITY`, no self-candidate, and probability mass within the normalization tolerance. Status remains open non-empty text until the draft EMP enum is accepted. |
| Identity resolution | exact hypothesis, admitted Event, human actor, outcome, selected candidate/probability, reason, merge, record time | `identity_resolution_outcomes` is append-only, purpose-scoped, and unique per hypothesis and resolution Event. `REMAIN_UNRESOLVED`, `CONFIRM_NEW_ENTITY`, and `MERGE_EXISTING_ENTITY` have disjoint shapes. Deferred validation binds the selected probability to the immutable hypothesis, binds any human merge to the exact resolution, and requires the resulting unresolved/active/merged projection. The reason is trimmed, non-empty, NUL-free, and at most 256 UTF-8 bytes. |
| Entity merge | source hypothesis/entities, target, evidence, actor, confidence, claims | `entity_merges` is append-only and uniquely consumes one recorded hypothesis; normalized source, evidence-segment, and affected-claim members preserve same-site lineage. `decision_basis` separates `AUTOMATIC` from `HUMAN`: automatic rows retain the finite threshold/tie-policy snapshot and unique-winner check, while human rows omit those policy fields, require one exact resolution, and retain the selected hypothesis probability without calling it human confidence. Capacity guards and deferred validation require exact source/Evidence/Claim sets, current Claim closure, and the resulting source/target projection. Each source records its prior status for exact compensation. |
| Entity split | compensated merge, source/targets, evidence, actor, confidence, claims | `entity_splits` is an append-only compensating event with an exact-one scoped link to the merge it reverses. Its header records exact expected target/Evidence/Claim counts; capacity guards seal those child sets and deferred validation requires exact equality with the compensated merge's sources and Claims, distinct history Events, restored source projections, and an unchanged active merge target. |
| Claim | identity and append contract | `claims` retains tenant/Site, UUIDv7 `claim_id`, current subject Entity, non-empty predicate, and immutable history. Migration `0011` preserves existing rows as explicit legacy contract version zero; every later insert defaults to lossless contract version one and cannot opt back into the legacy writer. New Claims take ordered `FOR SHARE` locks on distinct subject/object Entity rows and require visible, purpose-compatible, non-`MERGED` endpoints, serializing admission against Entity merge projection changes. |
| Claim | all eleven `ScalarValue` arms | `value_kind`, bounded canonical `value_protobuf`, and exact SHA-256 are authoritative for `ENTITY`, `STRING`, `INTEGER`, `FLOAT`, `BOOLEAN`, `TIMESTAMP`, `DURATION`, `SPATIAL_POSE`, `JSON`, `BYTES`, and `GEOMETRY`. The older entity/scalar/PostGIS/JSON columns are checked query projections; SpatialPose deliberately has no lossy relational projection. Typed reads recompute and compare both forms rather than inferring missing precision. |
| Claim | world-valid, Scope-valid, and record time | Exact Protobuf seconds/nanoseconds sidecars accompany the microsecond `valid_time`, `scope_time`, and `recorded_at` query projections. Intervals are finite-start half-open ranges; a sub-microsecond exclusive upper endpoint rounds upward only in the relational projection. A before-insert trigger overwrites version-one record time from one database clock sample. |
| Claim | source Event, Event admission, and proposer | Same-Site Event and Actor foreign keys remain, while the version-one invoker guard additionally requires a visible Site, source Event, matching Event-admission sidecar, authenticated proposer Actor, and exact current purpose. Missing, hidden, cross-Site, and wrong-purpose parents collapse to one invariant error. |
| Claim | human/robot/service/external/model provenance | `proposer_type` is closed for version one. `MODEL` requires non-empty model ID/version plus exact 32-byte model-content, input, and prompt hashes and may enter only as `PROPOSED`; non-model Claims must omit those model fields. The Core aggregate binds the complete model artifact receipt into append identity and keeps diagnostics redacted. |
| Claim | Scope, privacy, embodiment, and Authority receipt | Existing decomposed Scope and privacy columns are joined by bounded ordered visibility groups, bounded ordered canonical Skill-IR-shaped embodiment requirement wires/hashes, and an optional exact pair of UUIDv7 `authority_id` plus unsigned-64 `authority_epoch`. Empty embodiment requirements mean portable semantics; Entity-valued min/max bounds are rejected. An Authority receipt records historical context and is not an action grant. |
| Claim | confidence, retry, and access | Initial confidence must be finite and remains within the existing probability constraint. `append_request_sha256` classifies exact retries under a Claim-scoped advisory lock; mismatched Claim-ID reuse conflicts. The concrete Hub exposes scoped append plus explicitly named `get_canonical_claim`/`list_canonical_claims` v1 seams and Claim-ID keyset pages of at most 16. Canonical get rejects a legacy/corrupt row; canonical list omits version zero. A separate compatibility reader is required for complete mixed-version history. Raw `engram_app` INSERT remains a trusted internal seam, not a public API. |
| Claim query | independent world and recorder time | M2-004 adds canonical-v1 subject/predicate queries with `ANY`, exact point containment, half-open interval overlap, inclusive recorder-time cutoff, and `(from,to]` recorder-time diff semantics. Partial GiST/B-tree indexes select relational candidates, while exact seconds/nanoseconds sidecars decide inclusion. The Hub requires the Claim, focal historical Entity, and every Entity-valued object to remain RLS-visible, rehydrates the canonical Claim, returns at most 16 rows with the explicit `DatabasePreCommitRecorderStamp` basis, and does not call recorder time a durable-knowledge watermark. |
| Claim edge | support/contradiction/supersession/correction/derivation/dependency/equivalence/scope narrowing plus exact Event-evidence references | M2-003 upgrades `claim_edges` in place. Legacy rows remain explicit v0; new v1 rows bind a UUIDv7 Edge ID, one focal Claim, one target Claim or exact admitted `(EventId, reference_ordinal)`, complete generator provenance, one purpose, metadata wire/hash, internal canonical envelope/hash, append digest, optional Authority receipt, and DB-owned exact record time. Self-loops and non-canonical symmetric order are rejected. Replacement, dependency, support, and scope families use a scope/family advisory lock plus recursive cycle guard. Existing immutability, RLS, and grants remain attached. |
| Belief | `belief_id`, `site_id`, `subject_entity_id`, `predicate` | `beliefs_current` plus tenant scope and same-site Entity FK. Migration `0015` preserves bootstrap and retained Inspector writes as explicit v0, while the exact projector explicitly writes v1 with one collision-safe stable-key byte string plus SHA-256 over exact subject, predicate, Scope, and projection profile. The key excludes evaluation time. Logical identity and its relational key projections cannot be rewritten; current value fields remain a rebuildable projection advanced through immutable revisions. The shared-table v0 default is a trusted temporary compatibility seam, not permission to treat lossy rows as canonical. |
| Belief | `selected_value`, `alternative_values` | Relational JSON remains a query projection. V1 retains every exact Draft `ScalarValue` Protobuf byte string and SHA-256 beside it. `UNKNOWN` has no selected value or alternatives, `DISPUTED` has no selected value and at least one exact ordered alternative, and other admitted statuses require one selected exact value. |
| Belief | `probability`, `status`, `valid_time`, `computed_at` | Same-named query fields plus exact seconds/nanoseconds sidecars for world-valid, optional Scope-valid, explicit evaluation, and database-sampled computation time. Probability is finite `[0,1]`; v1 starter output is `UNKNOWN`, `PROVISIONAL`, or `DISPUTED`, with half-open exact world intervals authoritative over microsecond relational ranges. Evaluation time is immutable in history, equal between current and its named revision, and nondecreasing for application updates; an older as-of request cannot replace current. |
| Belief | projection and adjudicator artifacts plus replay hashes | Existing version strings are joined by exact EMP-compatible artifact names and 32-byte content hashes. V1 retains stable-key bytes/hash, exposed canonical projection bytes/hash, and an output SHA-256 equal to the canonical output digest. Immutable history additionally stores the complete canonical projection-input bytes once, bounded to 4 MiB and digest-bound to `projection_input_sha256`, plus the complete decomposed projection target, exact `OWNED_BY_V1` profile, and Scope. Authoritative immutable replay membership is relational: every canonical unique supplied Claim and Edge is bound by native foreign key to its exact v1 source version and purpose Scope, every replay Claim must match the revision's subject/predicate/full Scope/privacy and Entity-value/no-unit starter shape, and Edge endpoints must be replay Claims. Every supplied validator binding retains exact typed targets, evaluation time, contract/version/verdict/reasons, canonical result, and binding hash; same-revision FKs, closed kind/target shapes, canonical pair order, evaluation-time equality, and relation-kind/endpoint checks prevent unrelated target substitution. Declared Claim/Edge/validator counts are reconciled at deferred constraint time. The parseable JSON manifest is a query projection only and cannot satisfy those counts. Current names the exact history revision instead of duplicating the payload. No artifact UUID is invented. |
| Belief | supporting, contradicting, and unresolved Claim lineage | Existing `belief_current_claims`/`belief_history_claims` normalize exact support and contradiction. V1 adds separate unresolved-Claim tables rather than overloading Claim-edge kinds, plus current/history direct Edge tables and immutable per-target validator snapshots. These rows describe the current world segment; the separate `belief_history_replay_*` tables describe the complete supplied input. Every source Claim/Edge must be canonical v1; declared zero-capable current-segment counts, exact parent purpose scopes, deferred current/history set equality, and exact revision FKs prevent partial lineage from committing. The service records a lineage manifest hash, but this migration does not recompute that hash from relational rows; typed replay counts and bidirectional current/history set checks are the independent database evidence. |
| Belief | `independent_evidence_count`, `dominant_evidence_roots` | Starter v1 freezes the count at zero in both current and immutable history because evidence independence is not yet adjudicated. The denormalized root UUID array is deliberately omitted rather than implying lineage; M5-009 owns versioned normalized roots and a nonzero count. |
| Belief | `scope`, `privacy_class`, `actionability_summary` | Same decomposed scope columns as claims and the core privacy enum. Starter v1 freezes actionability to `{}` in current and immutable history; no Belief projection grants action permission. |
| Belief history and projection outbox | replay revisions, full world timeline, and atomic publication | Each changed v1 projection appends one UUIDv7 history revision with the complete parseable target/current/world-history snapshot, typed immutable relational replay membership for every canonical unique supplied Claim/Edge/validator binding, authoritative canonical input/output bytes and hashes, exact artifact/evaluation/current-value/time fields, normalized current lineage, and database-owned exact record time. Future or unconsumed inputs remain in the replay tables even when normalized lineage for the current segment is empty; the matching JSON manifest is non-authoritative query material. The same insert emits one immutable scoped outbox row through an owner trigger; an exact output-hash replay writes neither history nor outbox, and an older evaluation is rejected before any write. `beliefs_current.latest_belief_history_id` and revision bind the rebuildable row to that exact immutable snapshot. Full validator-run authenticity and the general dependency DAG remain M5 work. |
| Action proposal | `action_proposal_id`, `robot_id`, `task_id`, `skill` | Same-named columns plus tenant/site; UUIDv7 and same-site robot actor FK. |
| Action proposal | `parameters`, `expected_effects`, `planner_version`, `created_at` | Same-named object/array/version/time columns with shape checks. Typed SkillInvocation/effect fields and artifact hash are M8-010/M10-002 work. |
| Action proposal | `supporting_belief_ids`, `supporting_claim_ids` | Normalized immutable links use same-site foreign keys. Every belief input includes both its logical `belief_id` and an exact immutable `belief_history_id`, so a proposal does not pin or silently reread a mutable current projection; claim inputs point to immutable claims. |
| Authorization decision | domain-model fields | `authorization_decisions` stores decision ID, exact proposal FK, distinct policy/authority/MemTrust evaluation results (`ALLOW`, inspection/human requirements, abstain, deny, or error), a separate final memory-use decision, reason codes, exact draft risk-group enum, risk budget/upper bound, array-shaped validity estimates, repair options, expiry, policy version, exact unsigned-64 authority epoch, array-shaped model versions, decision time, and purpose scope; probabilities and JSON container shapes are checked. Product-spec section 17's conceptual policy/MemTrust decisions map to the higher-priority EMP `*_result` fields; duplicate lossy decision columns are not created. |
| Authorization decision | full replay record | Request snapshot, direct supporting evidence, validity/outcome/risk-profile artifact hashes, utilities, selected-action detail, repair action, and trace ID are not fabricated. M8-007 through M8-012 own an append migration for the complete section-06/draft-contract decision record. |
| Action outcome | `action_outcome_id`, proposal, decision | `action_outcomes` plus tenant/site; a composite FK requires the decision to belong to that exact proposal, preventing proposal/decision substitution. Rows are insert-only and fully immutable, including status/effects/correction, so prior execution state cannot be overwritten. |
| Action outcome | `started_at`, `ended_at`, `status` | Same-named columns; end cannot precede start and the draft-aligned enum is `STARTED`, `SUCCEEDED`, `FAILED`, `CANCELLED`, or explicit `OUTCOME_UNKNOWN`. |
| Action outcome | `observed_effects`, `failure_codes`, `human_correction` | Same-named array/object/text columns. Typed physical effects are M8-010 work. |
| Action outcome | `postcondition_evidence`, `robot_telemetry_ref` | `action_outcome_evidence.evidence_segment_id` normalizes each EvidenceReference and optional `robot_telemetry_evidence_segment_id` points to a same-site segment. An all-object reference uses a segment with omitted bounds; object-only links that discard selection metadata are not used. |
| Commitment | all normative fields | `commitments` maps `commitment_id`, `requested_by`, `assigned_to`, `beneficiary`, `purpose`, `requested_effect`, `deadline`, unsigned-32 priority, `status`, creation/completion/cancel event IDs, decomposed scope, and `created_at`; actor, beneficiary-entity, and event FKs apply and terminal complete/cancel states require their event. Identity and request/origin fields cannot be rewritten; lifecycle fields have narrow update grants. |
| Procedure version | identity/version/goal | `procedures.procedure_id`, non-empty string `version`, and `goal`; composite version key and immutable rows preserve the draft string domain. |
| Procedure version | parameters, preconditions, desired effects, constraints, skill slots, checkpoints, recovery, embodiment, statistics, validity | Every repeated draft field is constrained to a JSON array; `success_statistics`/Struct is constrained to an object. The row also carries `source_event_id`, `created_at`, and purpose scope. Typed element validation belongs to M10-001/M10-002. |
| Procedure version | `demonstration_refs`, `source_outcomes` | `procedure_demonstrations.evidence_segment_id` normalizes each EvidenceReference with an exact procedure-version and same-site segment FK; source outcomes use same-site outcome FKs. An all-object demonstration uses a segment with omitted bounds. Supersession ID and content hash are M10-002 work. |
| Audit reference | actor/action/resource/purpose/decision/reasons/time/trace/hash | `audit_events` supplies append-only tenant/site-scoped audit references with generated UUIDv7 identity, actor FK, optional resource ID, exact trace/hash lengths, and purpose scope. It is not a deletion tombstone, a full authorization replay record, or the control-specific authorization fact. |
| Sync-control audit event | authorized command identity and exact Scope | M3-011E migration `0026_sync_control_requests.sql` adds `sync_control_audit_events`, a separate immutable control-audit relation. It records exact tenant/site/robot/registered robot boot/head, `EVIDENCE` lane, `PAUSE_EVIDENCE_UPLOAD` command, authenticated actor, one non-zero 16-byte distributed trace ID, bounded reason, whole-millisecond request/expiry, local authorization profile, `AUTHORIZED` result, purpose, and purpose scope. `canonical_request_hash` is a stored generated column from the complete v1 command identity, including the trace ID; callers cannot choose the digest. A trigger requires the current actor, a `ROBOT` target actor, and exact head purpose before admission. Migration `0027_sync_control_admission.sql` keeps direct INSERT and hash-helper access revoked while granting `engram_app` only the atomic `admit_sync_pause` function. |
| Sync-control request | audit-before-dispatch command identity | The same migration adds `sync_control_requests` with the generated canonical hash and a composite foreign key to the matching `sync_control_audit_events` row. It requires the exact registered robot boot/head and trace ID, `EVIDENCE` lane, non-wildcard purpose, UUIDv7 command ID, and a lifetime greater than zero and no more than ten minutes. The request is not dispatchable until its audit fact and request commit together. |
| Sync-control outcome | dispatch and primary terminal facts | `sync_control_outcomes` remains append-only, exact-session scoped, and trace-bound to its request. A request has at most one `DISPATCHED` fact and at most one primary terminal fact (`APPLIED`, `REJECTED`, `SUPERSEDED`, `EXPIRED`, or `UNSUPPORTED`); `CONFLICT` is a non-terminal diagnostic fact and does not rewrite or consume the primary terminal slot. `SUPERSEDED` preserves the existing protocol acknowledgement without relabeling. Dispatch must precede acknowledgement and occur before expiry; expiry and acknowledgement timestamps are checked against the request deadline and exact dispatch. Migration `0028_sync_control_outcome_writer.sql` grants `engram_app` only the narrow `dispatch_sync_pause` and `record_sync_pause_ack` functions while direct outcome INSERT remains revoked. |
| Migration receipt | version/name/checksum/applier/server/time | `engram_meta.schema_migrations`; its positive integer `version` is an internal migration sequence, not a public durable-object identifier. History validation is contiguous and each receipt is atomic with its migration. |

## M3-011E audited synchronization-control foundation

Forward-only migration `0026_sync_control_requests.sql` is the current
source-level foundation for the Draft M3-011 control path after migrations
`0001` through `0025`. It deliberately has no HTTP writer, Inspector mutation,
Hub dispatcher, Edge command application, or production Authority. The
foundation remains append-only: `engram_app` may inspect scoped facts but
cannot directly insert any of the three facts or execute
`engram.sync_control_request_hash`. Migration `0027_sync_control_admission.sql`
adds the first narrow local-development admission function and Inspector HTTP
adapter described below; it does not add Hub dispatch, Edge application, or
production Authority. The generic `audit_events`
relation remains useful for ordinary memory/action audit facts, but it cannot
satisfy the control admission contract: control authorization is recorded in
the dedicated `sync_control_audit_events` relation with the closed result
`AUTHORIZED`.

The database-generated `engram.sync_control_request_hash` covers the v1
domain tag, UUIDv7 command identity, tenant/site/robot/boot Scope, requesting
actor, non-zero 16-byte trace ID, `EVIDENCE` lane, command type, bounded reason, whole-millisecond request
and expiry times, authorization profile, audit-event ID, and purpose. The
purpose scope, registered `hub_sync_heads` row, `ROBOT` actor type, current
authenticated actor, and `AUTHORIZED` result are independently constrained.
The request's composite foreign key repeats the audit fact's exact target,
purpose, audit ID, and generated hash, so a different target or changed field
cannot reuse the authorization fact.

Both control-audit and request rows use `FORCE ROW LEVEL SECURITY` with a
restrictive tenant/site/purpose context policy. `engram_app` has only `SELECT`
on them and cannot execute the hash helper; `engram_readonly` has only
`SELECT`; `PUBLIC` has no relation or trigger-function privilege. Statement
triggers reject update, delete, and truncate. Outcome rows have the same RLS
and append-only boundary. The PostgreSQL behavior fixture temporarily grants
the future writer narrow `INSERT` privileges on all three fact tables and
`EXECUTE` on the hash helper only after the committed ACL matrix verifies the
production denials, then revokes those grants before its remaining isolation
assertions. That fixture capability is not a deployed writer.
An outcome transition takes a transaction advisory lock for the command,
requires the exact request and exact-purpose session for any delivered fact,
rejects dispatch at or after `expires_at`, requires pre-dispatch `EXPIRED` at
or after the deadline, and rejects acknowledgements earlier than their exact
dispatch. An acknowledgement may be observed after expiry only when that
dispatch was recorded before expiry. The partial unique indexes and transition
guard enforce one dispatch and one primary terminal outcome while retaining
conflicting replay as a diagnostic fact.

The migration source and the deterministic schema snapshot/manifest are
separate release artifacts. Before publication, regenerate the snapshot and
refresh the migration receipt from the final migration bytes; this document
makes no test or publication claim for an unreconciled artifact set. After a
receipt is published, stop control writers and dispatchers before rollback,
retain all audit/request/outcome rows, and use only a reviewed forward
correction. Never edit the published migration, drop its relations, delete
retained facts, or reinterpret a prior authorization or outcome.

## M3-011F local Pause admission

Forward-only migration `0027_sync_control_admission.sql` exposes one
`SECURITY DEFINER` function,
`engram.admit_sync_pause(control_request_id, robot_id, robot_boot_id, reason,
lifetime_milliseconds)`, to `engram_app`. Trusted tenant, site, actor, and
purpose come only from the scoped transaction. The function validates the
exact robot boot/head and purpose, serializes a caller-minted UUIDv7 command
ID, and atomically appends the `AUTHORIZED` audit fact and request. Exact
replay returns the original identities and latest non-diagnostic outcome;
changed same-scope reuse returns `IDEMPOTENCY_CONFLICT`; hidden or cross-scope
targets return the same non-disclosing `NOT_FOUND` shape.

The function is the only application write seam. Direct INSERT on audit and
request relations and EXECUTE on the canonical hash helper remain revoked.
`PENDING_EDGE_CONTACT` means only durable admission: there is no delivery,
dispatch, Edge receipt, or application fact yet. The local Inspector endpoint
uses a separate high-entropy sync-control capability and never accepts the
memory-read capability as control authorization. Production use remains
blocked on the Draft RFC's human acceptance and production Authority work.

## M3-011G local Hub outcome writer

Forward-only migration `0028_sync_control_outcome_writer.sql` adds two
`SECURITY DEFINER` functions owned by `engram_owner` and executable only by
`engram_app`. `dispatch_sync_pause` requires the complete audited request, the
current exact-purpose Hub session/head, and the immutable negotiated protocol
version. It rejects fixed-snapshot isolation, takes the same exact Scope/head
locks as session rollover, and accepts only a request committed by an earlier
transaction. Its first call appends `DISPATCHED` but returns no delivery fields;
only an exact second call after that transaction commits returns the UUIDv7
directive identity needed to construct wire bytes. A same-transaction replay
returns `PENDING_COMMIT` without delivery authority. At the request deadline it
instead appends a delivery-free `EXPIRED` fact. A terminal command or a
dispatch from another session returns `ALREADY_RECORDED` with no delivery
identity, so old session-bound bytes cannot be emitted on a reconnect. The
accepted Draft controller emits only revision 1 and therefore permits at
most one distinct dispatch per session. A later unexpired request returns
`SESSION_LIMIT` without an outcome or delivery fields and remains pending for
a later session; a unique partial index enforces the same invariant below the
writer. Direct `engram_app` SELECT is withheld from delivery and acknowledgement columns so an
uncommitted row cannot bypass the two-call boundary; only non-delivery status
projection columns remain readable.

`record_sync_pause_ack` accepts only `APPLIED`, `REJECTED`, `SUPERSEDED`, or
`EXPIRED` for the exact stored session, directive ID, and revision. It binds the
UUIDv7 acknowledgement message ID and 32-byte operation digest, returns the
original terminal identity only after commit, and reports changed or
cross-request identity reuse as a bounded idempotency conflict without
appending another primary terminal fact or exposing a foreign outcome.
`REJECTED` receives the bounded database-owned reason code `EDGE_REJECTED`;
the other three statuses carry no reason code. Direct INSERT on
`sync_control_outcomes` remains revoked from both runtime roles, and
`engram_readonly` cannot execute either function.

This migration is the durable writer primitive. The M3-011H local stream
adapter now consumes that primitive as described below. No UI control,
production Authority, Retry path, or M3-011 completion is claimed by the
database slice itself.

For this slice, an exact negotiated version/capability that does not support
Pause takes the RFC compatibility branch: the authorized request remains
derived `PENDING_EDGE_CONTACT` through pre-dispatch expiry, and the stream must
never call `dispatch_sync_pause` for that unsupported version. This migration
does not emit an `UNSUPPORTED` fact. A separate narrow `UNSUPPORTED` writer may
be added by a later accepted slice; until then this outcome/expiry behavior is
an explicit Draft-RFC source gap, not evidence of dispatch or delivery.

## M3-011H authenticated local Pause stream adapter

The local Hub polls the oldest committed audited Pause request only after
workload mTLS authenticated the exact tenant/site/robot/boot Scope, an
Evidence lane was configured, and Hello selected the explicit
`1.0.0-draft.2` operator-Pause capability. This feature predicate is distinct
from runtime-observation compatibility. A legacy `1.0.0-draft.1` stream never
calls `dispatch_sync_pause`; the request remains pending toward pre-dispatch
expiry and no delivery identity is exposed.

For a supported stream, the PostgreSQL adapter selects without taking a head
row lock, calls `dispatch_sync_pause` in one scoped `READ COMMITTED`
transaction, commits, then calls it again in a fresh transaction. Only
`EXACT_REPLAY` from that second committed call becomes a wire directive.
`NOT_FOUND`, `PENDING_COMMIT`, `SESSION_LIMIT`, pre-dispatch `EXPIRED`, and
terminal history are delivery-free. The Hub emits the exact stored trace,
reason, deadline, session, UUIDv7 directive ID, and revision 1 as
`PAUSE_EVIDENCE_UPLOAD` on `EVIDENCE`; it does not derive command identity from
the triggering Heartbeat or Event batch.

After the Edge validates and applies or expires the directive, the Hub checks
the complete Ack envelope and persists its UUIDv7 message ID, exact 32-byte
operation digest, status, session, directive ID, and revision before caching
the acknowledgement in stream memory. Exact Ack replay therefore converges on
the original terminal outcome, while changed reuse remains a database-owned
idempotency conflict. A reconnect never selects a request with committed
dispatch or terminal history, so old session-bound bytes are not reissued.

## Named deferrals for durable nouns

These surfaces are intentionally absent rather than hidden in untyped catch-all
rows.

| Normative durable area | Current boundary | Owning future task and required migration |
|---|---|---|
| Canonical EMP envelope and time replay | M1-004 candidate admissions retain exact envelope bytes and observed/recorded seconds/nanoseconds beside the microsecond relational projection. Legacy events have no sidecar, normalized causal/evidence tables still omit order, and other timestamp/duration projections remain lossy. | Complete M1-001 implementation against accepted EMP-RFC 0003 and the ordered causal/evidence projection contract before claiming general relational round-trip or released cross-node replay compatibility. |
| Accepted identity-resolution Event and public wire | M2-010 adds immutable local human outcomes plus exact human merge/split compensation without forcing a winner. The caller must supply already-admitted human Event identities; the private Draft HTTP envelope does not define, sign, or admit a public resolution/compensation Event payload. | Accept the Event and API contract, add required canonical Protobuf/OpenAPI fields and generated bindings, then validate the full live PostgreSQL and release path before claiming interoperability. |
| General/manual entity merge and split | M2-010 supports only one explicit known candidate from an immutable identity hypothesis and exact compensation of that human merge. It does not invent arbitrary Entity coalescing, multi-source manual merges, or generic split semantics. | A later accepted protocol decision and additive migration if broader merge/split operations are required. |
| Accepted public Claim semantics | M2-002 retains version-one exact values/time, proposer/model provenance, embodiment applicability, and historical Authority receipt in internal typed seams. The draft EMP Claim cannot yet express all of them, and predicate/pose/frame/embodiment evaluation semantics are not frozen. | Accept or revise `docs/rfcs/proposed-claim-contract.md`, update canonical Protobuf additively, and regenerate every binding before claiming EMP interoperability. |
| Mixed-version Claim history reader | Migration `0011` preserves legacy version-zero Claims without inventing exact wires or nanoseconds. `get_canonical_claim` rejects them and `list_canonical_claims` pages only version one, so neither is a complete historical export. Version-one source provenance also requires an Event admission sidecar that legacy Events may lack. | Add an explicit compatibility/history representation and authorized export/query surface; never fabricate v1 fields or silently relabel legacy rows. M2-004 owns bitemporal query semantics. |
| Commit-ordered durable knowledge time | M2-004 can query exact immutable recorder stamps, but the current before-insert trigger stamps before commit. A long transaction can therefore become visible later under an earlier cutoff; Claim-ID cursors are bounded order, not snapshot watermarks. | Accept a bitemporal RFC that defines a commit-ordered watermark or conservative post-commit admission receipt, persist/index it, return it with pages, and bind it into scoped continuation tokens before claiming wall-clock durable-knowledge history. |
| Validator manifests | No validator registry is created; IDs, versions, implementation type, predicates/modalities, inputs, latency/cost/hardware/privacy/calibration/failure/license, hash, and signature are absent. | M2-005 and M5-001: immutable signed manifest registry and activation rules. |
| Validator runs and verdicts | M2-006 canonical Belief revisions snapshot the exact validation target, candidate contract/version/kind, verdict, reasons, canonical result bytes/hash, and projection-bound input hash that the projector consumed. They are not validator-run records: execution timing/status/trace/resource use, probabilistic verdicts, evidence/dependencies, recommendations, calibration, signature, and authenticated durable run identity remain absent. | M5-002 and M5-011: signed run/verdict/workflow tables with replay and exact version pins. |
| Evidence-dependency graph | Claim edges and belief-claim links preserve some lineage; the draft `dominant_evidence_roots` hint is omitted because an array cannot represent derived features, model outputs, validator verdicts, correlated groups, or cycles. | M5-009: typed dependency nodes/edges, normalized UUIDv7 root links, cycle rejection, and independent-root computation. |
| Accepted public Claim-lineage wire | M2-003 uses a versioned, domain-separated internal envelope because the Draft EMP edge lacks `CORRECTS`, exact evidence targets, full provenance, scope, and Authority receipt. No public field numbers or generated bindings are changed. | RFC acceptance followed by canonical Protobuf changes and regenerated bindings. |
| Mixed legacy/canonical Claim-edge history | Existing tuple-keyed rows remain v0 without invented Edge IDs, provenance, record precision, or bytes. Canonical Hub reads return only validated v1 rows. | A compatibility reader that labels v0 explicitly without pretending it is canonical v1. |
| Legacy ownership writers | The old `entity-claims` SQL prototype and action/ownership fixtures insert pre-v1 Claim/edge shapes and cannot truthfully construct Core canonical envelopes. The v1 guard remains fail closed. | Refactor Claim append into a transaction-local helper and move the executable/demo fixtures to atomic typed Claim plus Edge writes before running their full DB gates. |
| Action-outcome transitions | M0-007 stores immutable final or point-in-time outcome snapshots and evidence links; it does not mutate a `STARTED` row into success/failure or invent a lifecycle-history protocol. | M8-010 with M9/M10 integration: append/event-sourced execution, effect, evidence, correction, and terminal transition records. |
| Replay-complete proposal belief inputs | Proposal links no longer pin `beliefs_current`: each records logical belief plus an immutable history-row identity. Canonical v1 projector revisions now retain a parseable complete world timeline, exact projection bytes/input/output hashes, artifact receipts, normalized current Claim/Edge/unresolved lineage, validator snapshots, and atomic outbox emission. Existing proposal writers do not yet require that v1 contract, validator snapshots are trusted candidate inputs rather than signed run receipts, and the general dependency DAG is absent. | M5-009, M5-011, and M8-007: require canonical revision inputs at the decision seam, persist authenticated validator/dependency runs, and bind the replay-complete decision request. |
| Coordinate frames, transforms, poses, tracks, and uncertainty | Evidence segments and claim geometry use PostGIS, but no frame/transform version/evidence, pose distribution, covariance, topology, or time-indexed scene tables exist. | M5-005 and M6-003: spatial-frame and transform lineage before cross-frame combination. |
| Current authority grants | Decisions store the epoch they evaluated, but no current grant, principal/on-behalf-of, action/resource/purpose/time, issuer/revoker, conditions, source claim/event, or revocation state exists. Historical claims never become authority through this schema. | M7-001, M7-004, and M7-005: typed grants, current epoch materialization, freshness, and nondisclosure tests. |
| Robot manifests | M3-007A adds immutable retained Draft manifest versions, append-only activation history, and one atomic active head with monotonic generation and server-owned actor/time provenance. M3-007B adds one bounded Scope-filtered history reader and Inspector drill-down with never-activated rows plus adjacent compatibility classifications recomputed from retained validated bytes. The local storage SHA-256 remains distinct from the unverified declared content hash/signature; history is not activation approval or runtime proof. Offline capability semantics, canonical signing, arbitrary pair/field-level comparison, production activation approval, full binder/compiler consumption, and authenticated onboarding remain absent. | Formal M3-007 plus an accepted manifest-integrity/offline-capability contract and completion of M2-001/M3-004. |
| Model manifests | Model-derived claims must carry model/input/prompt provenance, but provider/capabilities/modalities/context/latency/cost/protocol/output/privacy/calibration/license/weights/allowed-role registry is absent. | M4-001: immutable manifest registry with proposal-only trust flags and no `belief_writer` role. |
| Deletion requests and tombstones | Retention/privacy classes and append-only audit rows exist. All durable tables reject hard delete/truncate except the two explicitly rebuildable current-belief projection tables, but target/scope/mode/legal hold, authorization, affected artifacts, replica status, completion state, deletion time/authority/reason, and content-free tombstone are absent. | M13-003: controlled terminal deletion workflow, payload/key destruction receipts, propagation manifest, projection rebuild, and tombstones. |
| Fully typed procedure/Skill IR semantics | Procedure JSON is durable but only shape-checked; it cannot enforce parameter, condition, effect, slot, checkpoint, recovery, embodiment, supersession, or content-hash semantics. | M10-001 and M10-002: typed validation, immutable supersession, and content-addressed versions. |
| Schema registry | Candidate admission stores the payload type URL and exact schema receipt, but validation uses statically supplied in-process registrations. There is no authenticated registry package/activation state, compatibility/default policy, or general projection-handler registry. | Complete M1-001 against accepted EMP-RFC 0003: authenticated registry snapshots, deterministic validators, compatibility rules, activation/rollback, and handler provenance. |
| Structured signatures | Event signature is opaque bytes; evidence/claim/model/validator/robot signature algorithms, key IDs, signed times, and verification state are not modeled. A checksum is not a signature. | M1-002 plus M0-011/M12-006: canonical signing, key provenance, verification, SBOM/provenance, and release signatures. |
| Complete action-decision replay | Proposal/decision/outcome coherence is enforced, but the complete section-06 decision request snapshot, artifact versions/hashes, utilities, evidence, trace, and commit-time reauthorization receipt are not present. | M7-006, M8-007 through M8-012: commit-time authorization and replay-complete append migrations. |
| Polymorphic task/resource references | `action_proposals.task_id` and `audit_events.resource_id` preserve UUIDv7 syntax but cannot reference a single concrete table in this bootstrap. | M2/M8: add the authoritative task/resource registries and typed composite foreign keys; do not infer referents from UUID shape. |

## Edge SQLite v3 local sync journal candidate

Forward-only Edge migration `db/edge/0003_sync_durability.sql` adds the
`LOCAL_DEVELOPMENT_ONLY` M3-005A Event-sync journal to the same WAL-backed
SQLite database as the append-only Event ledger and upload queues. Immutable
`edge_sync_event_operations_v1` and `edge_sync_operation_events_v1` rows stage
the exact pending batch identity, prior cursor, canonical Event-batch body, and
ordered exact-wire hashes before send. Immutable `edge_sync_event_acks_v1` and
`edge_sync_event_results_v1` retain the validated local Ack header, canonical
typed Ack/receipt encodings, and ordered item outcomes. The mutable
`edge_sync_heads_v1` row binds one configured peer and tenant/site/robot/boot
Scope to its current cursor and at most one pending operation. Those canonical
typed encodings are not exact inbound wire evidence because the generated
Tonic client decodes the response before validation.

Schema checks and triggers preserve UUID/size/status/authority bounds, forbid
updates or deletes of journal history, and permit only stage-pending,
apply-Ack-and-cursor, or exact no-op head transitions. The store stages before
network I/O and later appends Ack/results/local receipts, updates any eligible
outbox local-only acknowledgement facts, advances the cursor, and clears the
pending pointer in one `BEGIN IMMEDIATE` transaction. No database transaction
is held across an async network wait. A crash therefore leaves either the old
cursor plus an exactly replayable pending operation or the fully applied Ack
and cursor. Local receipts never become production Hub authority and never
authorize Event reclaim; databases opened at v3 must be corrected forward
rather than downgraded or stripped of journal history.

## Local Evidence transfer candidate

Edge migration `db/edge/0004_evidence_sync_descriptor.sql` replaces the
prototype Evidence queue shape with a complete local-only transfer descriptor:
the canonical manifest fields, exact SHA-256 and byte size, source time/actor,
privacy/retention classes, and one private traversal-safe locator. Opening v4
fails closed if the legacy queue or retention table contains rows; the migration
does not invent fields or silently reinterpret prior facts. Upload completion
and Hub durability are distinct monotonic milestones, and only the latter
removes an item from sync eligibility. Neither milestone is production
admission, retention authority, or reclaim permission.

Edge migration `db/edge/0005_evidence_upload_attempts.sql` adds an append-only,
Scope-bound ticket-attempt journal. It stores the peer ID, domain-separated
capability digest, expected numeric-loopback upload origin, canonical ticket-ID
URI, expiry, ticket ID, and allocated completion message/trace IDs before the
first HTTP PUT; the URI is private retry routing, not Evidence identity. Peer,
credential, origin, or ticket-path drift fails closed before replay. A
reconnect within ticket lifetime retries the same ticket and may issue another
HTTP request, while Hub observation remains idempotent for that ticket. Only
after a successful exact PUT does a trigger permit the matching v4 upload
completion milestone. Expired, unconfirmed attempts remain immutable and a new
attempt may be appended; this can add a ticket/observation after an ambiguous
long outage but never changes the exact object bytes. A v4 database containing
pre-v5 upload milestones fails closed because URI, expiry, and Scope cannot be
reconstructed without inventing facts; descriptor/Ack/retention-only v4 state
upgrades in place.

Hub migration `0022_hub_evidence_upload_lifecycle.sql` adds append-only local
ticket, verified-upload observation, and unsigned durability-receipt tables.
Every ticket requires an existing exact `evidence_objects` parent; manifest
transfer cannot author or change Evidence provenance. The local Hub Event
admission path now creates that exact parent atomically for the registered
EvidenceObject Event triple, and exact duplicate replay can repair a missing
parent. A conflicting stored parent fails closed without overwrite. The
projection normalizes protobuf nanoseconds to PostgreSQL microseconds; the
admitted Event wire remains the exact higher-precision source fact. The shared loopback
capability is stored only as a domain-separated SHA-256 digest. The HTTP
adapter writes a ticket-selected MCAP beneath an already-opened root only after
exact size, digest, and bounded MCAP validation; the later sync completion is
acknowledged only after that observation exists. Exact replays return the same
ticket or receipt, while identity reuse with changed facts fails closed.

Hub migration `0023_hub_sync_event_error_inspector.sql` adds a partial
covering index for the bounded exact-boot Inspector read of rejected and
quarantined Event results. It validates the Hub writer's existing invariant
that each result carries one bounded, non-null token in a canonical
one-dimensional one-based array, then keys tenant/site/purpose/
robot/boot before persisted time, message identity, and input index. The query
reads at most 65 rows for the exact purpose and 65 wildcard rows before its
final 65-row merge, so unrelated RLS-hidden purpose histories are not scanned
and the latest 64-result window remains deterministic.

Hub migration `0024_hub_sync_inspector_history_bounds.sql` validates the same
canonical one-dimensional, one-based singleton-purpose writer invariant for
the active RobotManifest pointer, sync heads, sessions, checkpoints,
operations, and the three Evidence transfer tables. Purpose-aware btree
indexes let the fleet Inspector cap active manifests first and seek by exact
robot/boot/purpose before reading retained history. The read uses a 16,385-row
sentinel for each of six history domains and returns the existing resource-
limit error above 16,384 instead of scanning an unbounded history or publishing
partial counts.

Hub migration `0025_hub_sync_runtime_observations.sql` adds the append-only
source ledger for accepted Edge heartbeats and explicit clean Goodbyes. Each
row is bound to the exact tenant/site/robot/boot, active Hub session and epoch,
producer revision, message identity and operation digest. The Hub stores the
validated canonical body wire together with the Edge observation timestamp and
a server-stamped `recorded_at`; it does not reconstruct the runtime snapshot
from nullable projection columns. The server derives transport provenance as
either `LOCAL_DEVELOPMENT_ONLY` or `WORKLOAD_MTLS` from the authenticated
stream context. A client field cannot promote that provenance. At stream
admission, runtime observations require one concrete purpose; wildcard Sync
sessions remain valid for other lanes but cannot append runtime rows. The Hub
rejects that capture before database access, and the unpublished migration's
singleton-purpose constraint independently rejects a direct wildcard insert.
The insert trigger resolves the referenced session and requires its purpose to
be concrete and exactly equal to the row purpose, preventing a concrete row
from borrowing a wildcard or different-purpose session identity.
Live mTLS authentication at stream admission remains enforced by the workload-identity
wrapper; this does not make the persisted row independently cryptographically
attested. The Inspector/API maps the stored `WORKLOAD_MTLS` value to
`authentication: HUB_RECORDED_WORKLOAD_MTLS_UNATTESTED` rather than the stale
`WORKLOAD_MTLS_AUTHENTICATED` label. The explicitly unattested label is
deliberately truthful because `engram_app` is SQL-capable with scoped `SELECT, INSERT`
privileges: RLS, foreign keys, canonical digests, constraints, and immutable
triggers enforce database consistency, but do not prove row origin with a
signature or key lifecycle.

The writer serializes capacity checks under the same exact robot-boot advisory
lock as lifecycle ordering. One visible-purpose boot may retain at most 16,384
runtime observations and 16 MiB of aggregate canonical bodies across all of its
sessions. Exact message replay is resolved before the capacity check and remains
available at the boundary; the next new Hub write returns terminal, non-retryable
sync backpressure. The database trigger enforces the same bounds for direct
application-role inserts. A new robot boot starts a new bounded history; future
retention or summary policy must be forward-only and must not rewrite these
append-only observations.

The runtime writer validates the retained canonical body and every duplicated
column before returning an exact replay; a matching digest alone cannot turn
hostile stored bytes into `Replayed`. The close invariant has a partial unique
index over `(tenant_id, site_id, robot_id, robot_boot_id, session_id,
session_epoch)` for `observation_kind = 'GOODBYE'`. The trigger and Hub writer
use the same transaction-scoped Scope advisory lock and lock order, preserving
the stronger no-heartbeat-after-close rule under concurrent app-role writes.
This is consistency protection, not independent attestation.

Independent attestation is deferred until an accepted downstream contract
requires a retained observation to be verified outside the live stream as
cryptographic evidence, especially before it can influence a protected
action. That change requires accepted M3-006/M0-011 key issuance, rotation,
revocation, and verification semantics plus signer/key identity, a signature
over the canonical digest, and a verification receipt/status. Existing rows
must remain recorded-profile rows and cannot be reinterpreted as attested.

Message replay with the same scoped identity and digest returns the retained
row only after canonical-body and duplicated-column validation. Message/digest
conflict, revision reuse, a non-increasing revision, a stale lease, or any
append after a persisted Goodbye fails closed. The
application role may select rows for replay and insert through the scoped
writer, but forced RLS and singleton-purpose constraints keep every operation
inside the installed transaction context. Mutation triggers reject update,
delete, and truncate. Purpose/session/revision indexes support the bounded
Inspector reader; they are access paths, not a mutable current-state table.
Transport loss creates no row, and neither `recorded_at` nor an old heartbeat
is an inferred present-tense liveness fact.

Before applying migration `0024` to a database that may contain privileged or
pre-candidate writes, run this read-only preflight with the same bounded
superuser migration connection. Zero returned rows is the required result:

```sql
WITH candidate_scopes(relation_name, purpose_scope) AS (
    SELECT 'robot_manifest_active', purpose_scope FROM engram.robot_manifest_active
    UNION ALL
    SELECT 'hub_sync_heads', purpose_scope FROM engram.hub_sync_heads
    UNION ALL
    SELECT 'hub_sync_sessions', purpose_scope FROM engram.hub_sync_sessions
    UNION ALL
    SELECT 'hub_sync_checkpoints', purpose_scope FROM engram.hub_sync_checkpoints
    UNION ALL
    SELECT 'hub_sync_operations', purpose_scope FROM engram.hub_sync_operations
    UNION ALL
    SELECT 'hub_evidence_upload_tickets', purpose_scope
      FROM engram.hub_evidence_upload_tickets
    UNION ALL
    SELECT 'hub_evidence_upload_observations', purpose_scope
      FROM engram.hub_evidence_upload_observations
    UNION ALL
    SELECT 'hub_evidence_durability_receipts', purpose_scope
      FROM engram.hub_evidence_durability_receipts
)
SELECT relation_name, count(*) AS noncanonical_rows
  FROM candidate_scopes
 WHERE NOT (
     cardinality(purpose_scope) = 1
     AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
     AND array_ndims(purpose_scope) = 1
     AND array_lower(purpose_scope, 1) = 1
     AND array_upper(purpose_scope, 1) = 1
     AND purpose_scope[1] IS NOT NULL
 )
 GROUP BY relation_name
 ORDER BY relation_name;
```

If the preflight returns a row, stop before `db-up`. A disposable local
candidate may be rebuilt from canonical writer inputs. Persisted multi-purpose
rows require an accepted scope-normalization migration or RFC that preserves
their full meaning; never update them to `purpose_scope[1]`, truncate tokens,
or bypass validation merely to make migration `0024` apply. The constraint name
in the migration failure identifies any table that changed after preflight.

The Edge local adapter now projects the matching unencrypted MCAP
EvidenceObject Event into the Event row, trigger-created outbox row, and v4
descriptor in one `BEGIN IMMEDIATE` transaction. The server owns the private
locator convention `objects/<canonical-lowercase-evidence-uuid>.mcap` beneath
the configured root; it never derives a path from `EvidenceObject.uri`. Exact
sync Scope, size, digest, and bounded MCAP structure are verified before the
transaction. Exact replay is idempotent and any Event/descriptor conflict or
verification failure leaves the attempted durable state unchanged.

This is explicitly `LOCAL_DEVELOPMENT_ONLY`: receipts are unsigned, the
transient ticket URI is not durable Evidence identity, and no row authorizes
physical deletion. Production object storage, authenticated ticket authority,
bandwidth/fairness policy, capture-side file placement, authenticated
projection receipts, and accepted locator authority remain later work.

## Security and operational boundary

RLS uses a restrictive context policy plus explicit permissive operation
policies on every scoped table. The accepted snapshot tests cover absent,
partial, empty, malformed, wrong-tenant, same-tenant/wrong-site, wrong-purpose,
valid, post-error, and transaction-pool-reset contexts for both app and readonly
roles. They also prove PUBLIC/schema/DDL/REFERENCES/TRUNCATE restrictions,
expected table-set equality, scoped ownership, owner default denial,
column-level mutation capabilities, and append-only/immutable-lineage triggers.

The trusted internal `engram_app` role deliberately retains raw `SELECT, INSERT`
on the 11 normalized identity-history tables and only the narrow
`status`/`merge_target_entity_id`/`current_merge_id` updates on the Entity
projection. This is not
a grant to PUBLIC or an untrusted client, but it is also not a
production-hardened policy authority: a direct role user still supplies the
single-purpose scope and automatic-policy snapshot. Database guards validate
their shape, visibility, parent closure, and internal consistency; they do not
authenticate that policy snapshot against a separately managed active-policy
authority.

Migration `0017` additionally serializes human resolution and automatic merge
validation on the same hypothesis under explicit `READ COMMITTED`, so a waiter
refreshes its snapshot and one exact hypothesis cannot acquire both histories.
The SQL guards reject fixed-snapshot isolation. New human split headers require
an admitted Event sourced by the current human actor and reject Event reuse.
This guard is conditional rather than a new global unique constraint: valid
M2-001 automatic split rows that shared a source Event remain
upgrade-compatible. Existing automatic merge and split history remains
queryable through the M2-010 read model.

The typed Hub path first performs ordinary, RLS-scoped reads of every referenced
Site, Entity, Event, Actor, Evidence Segment, and Claim; batched references must
have exact requested/visible set equality before any foreign-key-bearing insert.
SQL insert guards independently restrict new Entities to unretired
`ACTIVE`/`UNRESOLVED`, targetless, exact-current-purpose rows; require EntityAlias
parents and registry headers to close over that same single purpose; and preserve
pre-migration targetless `MERGED` rows without permitting a transition. Header
guards also enforce current actor and compatible parents. Transaction advisory
locks and persisted expected cardinalities serialize every child append, reject
capacity overflow after sealing, and deferred triggers reject incomplete or
semantically inconsistent aggregates at commit. These trigger functions run in
the invoker's RLS context with fixed `search_path`; direct function execution is
revoked from PUBLIC and both runtime roles.

`entities.status`/`merge_target_entity_id`/`current_merge_id` transitions are
accepted only when the exact current merge or its compensating split already
exists. Migration `0017` derives this rebuildable merge pointer for existing
targetful `MERGED` projections under an owner-only locked backfill and aborts
on missing or ambiguous history. Binding the projection to a merge identity,
not merely a source/target pair, keeps repeated merge/split cycles to the same
target valid without letting stale history authorize a new transition.
Claim inserts first take ordered share locks on the distinct endpoints, then
reject purpose-incompatible or `MERGED` Entity references. Those locks conflict
with both the Hub's ordered `FOR UPDATE` locks and permitted direct-role
status/merge-target updates, closing the validation/update race that could
otherwise invalidate the exact affected-Claim set required for compensation.
The Hub locks every merge or compensation Entity set in unique UUID order.
Historical compensation validates the immutable merge policy snapshot against
the source hypothesis but deliberately does not require today's configured
policy, so later policy rotation cannot strand reversible history. These guards
remain source/static evidence until the attended PostgreSQL 18 hostile and
concurrency harness runs.

Before installing that Claim guard, `0010` locks `claims` and `entities`, uses a
transaction-local `engram_owner` boundary to temporarily remove `FORCE ROW LEVEL
SECURITY`, validates every pre-existing subject/object purpose relationship, and
restores `FORCE` before proceeding. Any violation aborts and rolls back the
migration; there is no retained runtime owner-bypass mode.

The no-TLS development opener is likewise narrow: it accepts only numeric IPv4
or IPv6 loopback hosts and Unix sockets. DNS names including `localhost`,
implicit/DNS-lookalike hosts, remote or mixed hosts, and `hostaddr` loopback
bypasses are rejected before connection.

The `engram.*` GUCs are trusted context, not identity proof. Authentication and
authorization must happen before a trusted service sets them with `SET LOCAL`.
The typed registry collapses missing and RLS-hidden parent preflight failures;
other raw internal DML can still receive foreign-key or unique-constraint errors,
so public service APIs must normalize those errors.

Purpose is checked independently on each row. M2-001's registry tables add
explicit parent/reference closure guards, but foreign keys elsewhere prove only
tenant/site coherence and do not generally prove transitive purpose-scope
closure. Until M6/M7 adds normalized scope inheritance and enforcement, trusted
writers must never assign other child/link rows a broader purpose than every
referenced parent.

`FORCE ROW LEVEL SECURITY` applies to `engram_owner`, so future data migrations
cannot assume object-owner bypass. A reviewed, auditable migration boundary is
required.

## Snapshot and release evidence

The deterministic `db/schema.sql` snapshot reflects migrations `0001` through
`0027`. Migration `0018_schema_snapshot_normalization.sql` re-declares three
semantically identical check constraints with PostgreSQL's stored expanded
comparisons so a schema-only dump is byte-identical after restore. It changes no
accepted bound or runtime permission. Migration `0019_hub_sync_sessions.sql`
adds the local-development Hub sync session, checkpoint, operation, and Event
result state used by the bounded M3-004A candidate. Migration
`0020_robot_manifests.sql` adds the local-development manifest registry;
`0021_robot_manifest_snapshot_normalization.sql` re-declares its bounded
manifest-version check in the same stable expanded form without changing its
predicate. Migration `0022_hub_evidence_upload_lifecycle.sql` adds the bounded
local transfer lifecycle described above without changing the authoritative
Evidence parent. Migration `0023_hub_sync_event_error_inspector.sql` adds the
partial covering index for the bounded rejected/quarantined Event-result reason
projection and validates its canonical one-dimensional single-purpose writer
  invariant. Migration `0024_hub_sync_inspector_history_bounds.sql` extends that
  canonical writer invariant to the active manifest and fleet-history
  relations and adds the purpose-aware access paths described above. Migration
  `0025_hub_sync_runtime_observations.sql` adds the immutable, scoped runtime
  observation source and its bounded Inspector access paths without adding a
  liveness-expiry policy or physical-action authority. It includes the
  one-Goodbye partial unique index and shared advisory-lock ordering described
  above. Migration `0026_sync_control_requests.sql` adds the intentionally
  inert, immutable, RLS-scoped sync-control authorization, request, and outcome
  facts described above; production roles retain scoped read access only.
  Migration `0027_sync_control_admission.sql` adds the narrow atomic
  local-development admission function without granting direct table writes
  or dispatching a command. Both digests are recorded in
  `db/migrations/manifest.sha256`, and the canonical snapshot was regenerated
  through the complete migration path. After
  publication, any change requires a forward-only migration; retained rows
  must never be deleted or silently repaired.

The checked-in snapshot is regenerated from migrations and restored to a
separate empty database within the same PostgreSQL cluster. Roles are
cluster-global and migration-owned, so that comparison deliberately reuses the
roles created by the migration path. `schema.sql` alone is not a fresh-cluster
bootstrap artifact.

Local runtime acceptance currently proves only native `linux/arm64`. Both
upstream base-child digests are locked, but there is no published Engram image
or released multiarchitecture digest. Exact PGDG versions and direct package
hash receipts improve auditability but rolling repositories can remove them;
the build is not offline-hermetic. See the
[container provenance boundary](https://github.com/generalrobotics/engram/blob/main/db/container/README.md)
and the future
M0-011/M12-006 supply-chain and signed-release gates.
