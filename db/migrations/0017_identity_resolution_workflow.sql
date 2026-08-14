SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M2-001 stored automatic merges only. Preserve every existing row while
-- adding a disjoint human-resolution shape whose policy fields are absent.
DO $drop_automatic_checks$
DECLARE
    constraint_name text;
BEGIN
    FOR constraint_name IN
        SELECT candidate_constraint.conname
        FROM pg_catalog.pg_constraint AS candidate_constraint
        WHERE candidate_constraint.conrelid = 'engram.entity_merges'::regclass
          AND candidate_constraint.contype = 'c'
          AND (
              pg_catalog.pg_get_constraintdef(candidate_constraint.oid) LIKE '%merge_threshold%'
              OR pg_catalog.pg_get_constraintdef(candidate_constraint.oid)
                    LIKE '%automatic_merge_tolerance%'
          )
    LOOP
        EXECUTE pg_catalog.format(
            'ALTER TABLE engram.entity_merges DROP CONSTRAINT %I',
            constraint_name
        );
    END LOOP;
END
$drop_automatic_checks$;

ALTER TABLE engram.entity_merges
    ADD COLUMN decision_basis text NOT NULL DEFAULT 'AUTOMATIC',
    ADD COLUMN resolution_id uuid,
    ALTER COLUMN merge_threshold DROP NOT NULL,
    ALTER COLUMN automatic_merge_tolerance DROP NOT NULL,
    ADD CONSTRAINT entity_merges_decision_basis_check
        CHECK (decision_basis IN ('AUTOMATIC', 'HUMAN')),
    ADD CONSTRAINT entity_merges_decision_shape_check CHECK (
        (
            decision_basis = 'AUTOMATIC'
            AND resolution_id IS NULL
            AND merge_threshold IS NOT NULL
            AND automatic_merge_tolerance IS NOT NULL
            AND merge_threshold NOT IN (
                'NaN'::double precision,
                'Infinity'::double precision,
                '-Infinity'::double precision
            )
            AND merge_threshold > 0.0
            AND merge_threshold <= 1.0
            AND automatic_merge_tolerance NOT IN (
                'NaN'::double precision,
                'Infinity'::double precision,
                '-Infinity'::double precision
            )
            AND automatic_merge_tolerance >= 0.0
            AND automatic_merge_tolerance <= 0.000001
            AND confidence >= merge_threshold
        )
        OR (
            decision_basis = 'HUMAN'
            AND resolution_id IS NOT NULL
            AND merge_threshold IS NULL
            AND automatic_merge_tolerance IS NULL
        )
    ),
    ADD CONSTRAINT entity_merges_resolution_unique
        UNIQUE (tenant_id, site_id, resolution_id);

-- Bind the mutable Entity projection to the exact uncompensated merge it
-- represents. This remains rebuildable from immutable merge/split history,
-- but prevents an older same-target cycle from authorizing a later update.
ALTER TABLE engram.entities
    ADD COLUMN current_merge_id uuid;

LOCK TABLE engram.entities, engram.entity_merges,
    engram.entity_merge_sources, engram.entity_splits
    IN ACCESS EXCLUSIVE MODE;
ALTER TABLE engram.entities NO FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merges NO FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_sources NO FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_splits NO FORCE ROW LEVEL SECURITY;

DO $current_merge_backfill_validation$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM engram.entities AS entity
        WHERE entity.status = 'MERGED'
          AND entity.merge_target_entity_id IS NOT NULL
          AND (
              SELECT count(*)
              FROM engram.entity_merges AS merge
              JOIN engram.entity_merge_sources AS source
                ON source.tenant_id = merge.tenant_id
               AND source.site_id = merge.site_id
               AND source.merge_id = merge.merge_id
              WHERE merge.tenant_id = entity.tenant_id
                AND merge.site_id = entity.site_id
                AND merge.target_entity_id = entity.merge_target_entity_id
                AND source.source_entity_id = entity.entity_id
                AND NOT EXISTS (
                    SELECT 1
                    FROM engram.entity_splits AS split
                    WHERE split.tenant_id = merge.tenant_id
                      AND split.site_id = merge.site_id
                      AND split.compensates_merge_id = merge.merge_id
                )
          ) <> 1
    ) THEN
        RAISE EXCEPTION
            'cannot derive exact current merge for an existing Entity projection'
            USING ERRCODE = '23514';
    END IF;
END
$current_merge_backfill_validation$;

UPDATE engram.entities AS entity
SET current_merge_id = (
    SELECT merge.merge_id
    FROM engram.entity_merges AS merge
    JOIN engram.entity_merge_sources AS source
      ON source.tenant_id = merge.tenant_id
     AND source.site_id = merge.site_id
     AND source.merge_id = merge.merge_id
    WHERE merge.tenant_id = entity.tenant_id
      AND merge.site_id = entity.site_id
      AND merge.target_entity_id = entity.merge_target_entity_id
      AND source.source_entity_id = entity.entity_id
      AND NOT EXISTS (
          SELECT 1
          FROM engram.entity_splits AS split
          WHERE split.tenant_id = merge.tenant_id
            AND split.site_id = merge.site_id
            AND split.compensates_merge_id = merge.merge_id
      )
)
WHERE entity.status = 'MERGED'
  AND entity.merge_target_entity_id IS NOT NULL;

ALTER TABLE engram.entities FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merges FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_sources FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_splits FORCE ROW LEVEL SECURITY;

ALTER TABLE engram.entities
    ADD CONSTRAINT entities_current_merge_fk
        FOREIGN KEY (
            tenant_id,
            site_id,
            current_merge_id,
            merge_target_entity_id
        )
        REFERENCES engram.entity_merges (
            tenant_id,
            site_id,
            merge_id,
            target_entity_id
        )
        DEFERRABLE INITIALLY DEFERRED,
    ADD CONSTRAINT entities_current_merge_shape_check CHECK (
        (
            status = 'MERGED'
            AND (
                (
                    merge_target_entity_id IS NULL
                    AND current_merge_id IS NULL
                )
                OR (
                    merge_target_entity_id IS NOT NULL
                    AND current_merge_id IS NOT NULL
                )
            )
        )
        OR (
            status <> 'MERGED'
            AND merge_target_entity_id IS NULL
            AND current_merge_id IS NULL
        )
    );

CREATE TABLE engram.identity_resolution_outcomes (
    resolution_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    resolution_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    outcome text NOT NULL,
    selected_entity_id uuid,
    selected_probability double precision,
    merge_id uuid,
    reason text NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, resolution_id),
    UNIQUE (tenant_id, site_id, hypothesis_id),
    UNIQUE (tenant_id, site_id, resolution_event_id),
    UNIQUE (tenant_id, site_id, merge_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, hypothesis_id)
        REFERENCES engram.identity_hypotheses (
            tenant_id,
            site_id,
            hypothesis_id
        ),
    FOREIGN KEY (tenant_id, site_id, resolution_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, selected_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    CHECK (uuid_extract_version(resolution_id) IS NOT DISTINCT FROM 7),
    CHECK (
        outcome IN (
            'REMAIN_UNRESOLVED',
            'CONFIRM_NEW_ENTITY',
            'MERGE_EXISTING_ENTITY'
        )
    ),
    CHECK (
        selected_probability IS NULL
        OR (
            selected_probability NOT IN (
                'NaN'::double precision,
                'Infinity'::double precision,
                '-Infinity'::double precision
            )
            AND selected_probability >= 0.0
            AND selected_probability <= 1.0
        )
    ),
    CHECK (
        (
            outcome = 'REMAIN_UNRESOLVED'
            AND selected_entity_id IS NULL
            AND selected_probability IS NULL
            AND merge_id IS NULL
        )
        OR (
            outcome = 'CONFIRM_NEW_ENTITY'
            AND selected_entity_id IS NULL
            AND selected_probability IS NOT NULL
            AND merge_id IS NULL
        )
        OR (
            outcome = 'MERGE_EXISTING_ENTITY'
            AND selected_entity_id IS NOT NULL
            AND selected_probability IS NOT NULL
            AND merge_id IS NOT NULL
        )
    ),
    CHECK (
        octet_length(reason) BETWEEN 1 AND 256
        AND reason = btrim(reason)
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.identity_resolution_outcomes
    ADD CONSTRAINT identity_resolution_merge_fk
        FOREIGN KEY (tenant_id, site_id, merge_id)
        REFERENCES engram.entity_merges (tenant_id, site_id, merge_id)
        DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE engram.entity_merges
    ADD CONSTRAINT entity_merges_resolution_fk
        FOREIGN KEY (tenant_id, site_id, resolution_id)
        REFERENCES engram.identity_resolution_outcomes (
            tenant_id,
            site_id,
            resolution_id
        )
        DEFERRABLE INITIALLY DEFERRED;

-- Existing automatic split history allowed one Event to support multiple
-- splits. Preserve that valid history. Human compensations receive a scoped
-- admission/actor/idempotency guard below rather than a global unique key.

CREATE FUNCTION engram.guard_human_entity_split_event()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    merge_decision_basis text;
    event_actor_id uuid;
    actor_type text;
    admitted_event_id uuid;
    other_split_event_count bigint;
BEGIN
    SELECT merge.decision_basis
    INTO merge_decision_basis
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.compensates_merge_id;

    IF merge_decision_basis IS NULL THEN
        RAISE EXCEPTION 'entity split requires a visible compensated merge'
            USING ERRCODE = '23503';
    END IF;

    IF merge_decision_basis = 'HUMAN' THEN
        IF current_setting('transaction_isolation') <> 'read committed' THEN
            RAISE EXCEPTION
                'human entity split guard requires read committed isolation'
                USING ERRCODE = '25001';
        END IF;
        PERFORM pg_advisory_xact_lock(
            hashtextextended(NEW.source_event_id::text, 0)
        );

        SELECT event.source_actor_id, actor.actor_type, admission.event_id
        INTO event_actor_id, actor_type, admitted_event_id
        FROM engram.events AS event
        JOIN engram.actors AS actor
          ON actor.tenant_id = event.tenant_id
         AND actor.site_id = event.site_id
         AND actor.actor_id = event.source_actor_id
        JOIN engram.event_admission_records AS admission
          ON admission.tenant_id = event.tenant_id
         AND admission.site_id = event.site_id
         AND admission.event_id = event.event_id
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;

        SELECT count(*)
        INTO other_split_event_count
        FROM engram.entity_splits AS split
        WHERE split.tenant_id = NEW.tenant_id
          AND split.site_id = NEW.site_id
          AND split.source_event_id = NEW.source_event_id
          AND split.split_id <> NEW.split_id;

        IF event_actor_id IS DISTINCT FROM NEW.actor_id
            OR actor_type IS DISTINCT FROM 'HUMAN'
            OR admitted_event_id IS NULL
            OR other_split_event_count <> 0
        THEN
            RAISE EXCEPTION 'human entity split Event invariant violation'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_human_entity_split_event
    BEFORE INSERT ON engram.entity_splits
    FOR EACH ROW EXECUTE FUNCTION engram.guard_human_entity_split_event();

-- Immediate checks bind the durable human decision to the current actor and
-- an already-admitted, same-scope Event before any projection can change.
CREATE FUNCTION engram.guard_identity_resolution_outcome_insert()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    hypothesis_purpose_scope text[];
    hypothesis_status text;
    actor_type text;
    actor_purpose_scope text[];
    event_actor_id uuid;
    event_purpose_scope text[];
    admitted_event_id uuid;
BEGIN
    SELECT hypothesis.purpose_scope, hypothesis.status
    INTO hypothesis_purpose_scope, hypothesis_status
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.hypothesis_id;

    SELECT actor.actor_type, actor.purpose_scope
    INTO actor_type, actor_purpose_scope
    FROM engram.actors AS actor
    WHERE actor.tenant_id = NEW.tenant_id
      AND actor.site_id = NEW.site_id
      AND actor.actor_id = NEW.actor_id;

    SELECT event.source_actor_id, event.purpose_scope, admission.event_id
    INTO event_actor_id, event_purpose_scope, admitted_event_id
    FROM engram.events AS event
    JOIN engram.event_admission_records AS admission
      ON admission.tenant_id = event.tenant_id
     AND admission.site_id = event.site_id
     AND admission.event_id = event.event_id
    WHERE event.tenant_id = NEW.tenant_id
      AND event.site_id = NEW.site_id
      AND event.event_id = NEW.resolution_event_id;

    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR NEW.purpose_scope IS DISTINCT FROM hypothesis_purpose_scope
        OR hypothesis_status IS DISTINCT FROM 'UNRESOLVED'
        OR actor_type IS DISTINCT FROM 'HUMAN'
        OR event_actor_id IS DISTINCT FROM NEW.actor_id
        OR admitted_event_id IS NULL
        OR NOT (
            '*' = ANY (actor_purpose_scope)
            OR NEW.purpose_scope <@ actor_purpose_scope
        )
        OR NOT (
            '*' = ANY (event_purpose_scope)
            OR NEW.purpose_scope <@ event_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'identity resolution invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_identity_resolution_outcome_insert
    BEFORE INSERT ON engram.identity_resolution_outcomes
    FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_resolution_outcome_insert();

-- Deferred validation observes the final transaction state, so history and
-- its current projection either commit together or not at all.
CREATE FUNCTION engram.require_identity_resolution_outcome()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    observed_entity_id uuid;
    observation_event_id uuid;
    candidate_probability double precision;
    projection_status text;
    projection_target_id uuid;
    projection_merge_id uuid;
    merge_hypothesis_id uuid;
    merge_event_id uuid;
    merge_actor_id uuid;
    merge_target_id uuid;
    merge_resolution_id uuid;
    merge_decision_basis text;
    merge_confidence double precision;
    hypothesis_merge_count bigint;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'identity resolution guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;
    PERFORM pg_advisory_xact_lock(
        hashtextextended(NEW.hypothesis_id::text, 0)
    );

    SELECT hypothesis.observed_entity_id, hypothesis.observation_event_id
    INTO observed_entity_id, observation_event_id
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.hypothesis_id
      AND hypothesis.status = 'UNRESOLVED';

    IF NEW.outcome = 'CONFIRM_NEW_ENTITY' THEN
        SELECT candidate.probability
        INTO candidate_probability
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id
          AND candidate.new_entity
          AND candidate.candidate_entity_id IS NULL;
    ELSIF NEW.outcome = 'MERGE_EXISTING_ENTITY' THEN
        SELECT candidate.probability
        INTO candidate_probability
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id
          AND NOT candidate.new_entity
          AND candidate.candidate_entity_id = NEW.selected_entity_id;
    END IF;

    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO projection_status, projection_target_id, projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = observed_entity_id;

    SELECT count(*)
    INTO hypothesis_merge_count
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.source_hypothesis_id = NEW.hypothesis_id;

    IF NEW.merge_id IS NOT NULL THEN
        SELECT
            merge.source_hypothesis_id,
            merge.source_event_id,
            merge.actor_id,
            merge.target_entity_id,
            merge.resolution_id,
            merge.decision_basis,
            merge.confidence
        INTO
            merge_hypothesis_id,
            merge_event_id,
            merge_actor_id,
            merge_target_id,
            merge_resolution_id,
            merge_decision_basis,
            merge_confidence
        FROM engram.entity_merges AS merge
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.merge_id;
    END IF;

    IF observed_entity_id IS NULL
        OR NEW.resolution_event_id = observation_event_id
        OR (
            NEW.outcome IN ('REMAIN_UNRESOLVED', 'CONFIRM_NEW_ENTITY')
            AND hypothesis_merge_count <> 0
        )
        OR (
            NEW.outcome = 'REMAIN_UNRESOLVED'
            AND (
                projection_status IS DISTINCT FROM 'UNRESOLVED'
                OR projection_target_id IS NOT NULL
                OR projection_merge_id IS NOT NULL
            )
        )
        OR (
            NEW.outcome = 'CONFIRM_NEW_ENTITY'
            AND (
                candidate_probability IS NULL
                OR NEW.selected_probability IS DISTINCT FROM candidate_probability
                OR projection_status IS DISTINCT FROM 'ACTIVE'
                OR projection_target_id IS NOT NULL
                OR projection_merge_id IS NOT NULL
            )
        )
        OR (
            NEW.outcome = 'MERGE_EXISTING_ENTITY'
            AND (
                candidate_probability IS NULL
                OR NEW.selected_probability IS DISTINCT FROM candidate_probability
                OR projection_status IS DISTINCT FROM 'MERGED'
                OR projection_target_id IS DISTINCT FROM NEW.selected_entity_id
                OR projection_merge_id IS DISTINCT FROM NEW.merge_id
                OR merge_hypothesis_id IS DISTINCT FROM NEW.hypothesis_id
                OR merge_event_id IS DISTINCT FROM NEW.resolution_event_id
                OR merge_actor_id IS DISTINCT FROM NEW.actor_id
                OR merge_target_id IS DISTINCT FROM NEW.selected_entity_id
                OR merge_resolution_id IS DISTINCT FROM NEW.resolution_id
                OR merge_decision_basis IS DISTINCT FROM 'HUMAN'
                OR merge_confidence IS DISTINCT FROM NEW.selected_probability
            )
        )
    THEN
        RAISE EXCEPTION 'identity resolution invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER require_identity_resolution_outcome
    AFTER INSERT ON engram.identity_resolution_outcomes
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.require_identity_resolution_outcome();

DROP TRIGGER require_entity_merge_members ON engram.entity_merges;
DROP FUNCTION engram.require_entity_merge_members();

CREATE FUNCTION engram.require_entity_merge_members_v2()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    source_count bigint;
    evidence_count bigint;
    affected_claim_count bigint;
    current_claim_count bigint;
    mismatched_claim_count bigint;
    winner_candidate_count bigint;
    competing_candidate_count bigint;
    winner_probability double precision;
    hypothesis_status text;
    hypothesis_merge_threshold double precision;
    hypothesis_merge_tolerance double precision;
    observed_entity_id uuid;
    observation_event_id uuid;
    source_entity_id uuid;
    source_target_entity_id uuid;
    source_prior_status text;
    source_projection_status text;
    source_projection_target_id uuid;
    source_projection_merge_id uuid;
    target_projection_status text;
    target_projection_target_id uuid;
    target_projection_merge_id uuid;
    outcome_kind text;
    outcome_hypothesis_id uuid;
    outcome_event_id uuid;
    outcome_actor_id uuid;
    outcome_selected_entity_id uuid;
    outcome_selected_probability double precision;
    outcome_merge_id uuid;
    resolution_outcome_count bigint;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'entity merge guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;
    PERFORM pg_advisory_xact_lock(
        hashtextextended(NEW.source_hypothesis_id::text, 0)
    );

    SELECT
        hypothesis.status,
        hypothesis.automatic_merge_threshold,
        hypothesis.automatic_merge_tolerance,
        hypothesis.observed_entity_id,
        hypothesis.observation_event_id
    INTO
        hypothesis_status,
        hypothesis_merge_threshold,
        hypothesis_merge_tolerance,
        observed_entity_id,
        observation_event_id
    FROM engram.identity_hypotheses AS hypothesis
    WHERE hypothesis.tenant_id = NEW.tenant_id
      AND hypothesis.site_id = NEW.site_id
      AND hypothesis.hypothesis_id = NEW.source_hypothesis_id;

    SELECT count(*), max(candidate.probability)
    INTO winner_candidate_count, winner_probability
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.source_hypothesis_id
      AND candidate.candidate_entity_id = NEW.target_entity_id
      AND NOT candidate.new_entity;

    SELECT count(*)
    INTO competing_candidate_count
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.source_hypothesis_id
      AND (
          candidate.candidate_entity_id IS DISTINCT FROM NEW.target_entity_id
          OR candidate.new_entity
      )
      AND NEW.automatic_merge_tolerance IS NOT NULL
      AND (
          candidate.probability > winner_probability
          OR abs(candidate.probability - winner_probability)
                <= NEW.automatic_merge_tolerance
      );

    SELECT count(*) INTO source_count
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.merge_id;
    SELECT source.source_entity_id, source.target_entity_id, source.prior_status::text
    INTO source_entity_id, source_target_entity_id, source_prior_status
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.merge_id
    ORDER BY source.source_entity_id
    LIMIT 1;
    SELECT count(*) INTO evidence_count
    FROM engram.entity_merge_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.merge_id = NEW.merge_id;
    SELECT count(*) INTO affected_claim_count
    FROM engram.entity_merge_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.merge_id = NEW.merge_id;

    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO source_projection_status, source_projection_target_id, source_projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = source_entity_id;
    SELECT entity.status::text, entity.merge_target_entity_id, entity.current_merge_id
    INTO target_projection_status, target_projection_target_id, target_projection_merge_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.target_entity_id;

    SELECT count(*) INTO current_claim_count
    FROM engram.claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND (
          claim.subject_entity_id = source_entity_id
          OR claim.object_entity_id = source_entity_id
      )
      AND engram.context_matches(claim.tenant_id, claim.site_id, claim.purpose_scope);
    SELECT count(*) INTO mismatched_claim_count
    FROM engram.entity_merge_affected_claims AS affected
    JOIN engram.claims AS claim
      ON claim.tenant_id = affected.tenant_id
     AND claim.site_id = affected.site_id
     AND claim.claim_id = affected.claim_id
    WHERE affected.tenant_id = NEW.tenant_id
      AND affected.site_id = NEW.site_id
      AND affected.merge_id = NEW.merge_id
      AND claim.subject_entity_id <> source_entity_id
      AND claim.object_entity_id IS DISTINCT FROM source_entity_id;

    SELECT count(*)
    INTO resolution_outcome_count
    FROM engram.identity_resolution_outcomes AS outcome
    WHERE outcome.tenant_id = NEW.tenant_id
      AND outcome.site_id = NEW.site_id
      AND outcome.hypothesis_id = NEW.source_hypothesis_id;

    IF NEW.resolution_id IS NOT NULL THEN
        SELECT
            outcome.outcome,
            outcome.hypothesis_id,
            outcome.resolution_event_id,
            outcome.actor_id,
            outcome.selected_entity_id,
            outcome.selected_probability,
            outcome.merge_id
        INTO
            outcome_kind,
            outcome_hypothesis_id,
            outcome_event_id,
            outcome_actor_id,
            outcome_selected_entity_id,
            outcome_selected_probability,
            outcome_merge_id
        FROM engram.identity_resolution_outcomes AS outcome
        WHERE outcome.tenant_id = NEW.tenant_id
          AND outcome.site_id = NEW.site_id
          AND outcome.resolution_id = NEW.resolution_id;
    END IF;

    IF source_count <> NEW.expected_source_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR affected_claim_count <> NEW.expected_affected_claim_count
        OR hypothesis_status <> 'UNRESOLVED'
        OR observation_event_id = NEW.source_event_id
        OR winner_candidate_count <> 1
        OR source_entity_id IS DISTINCT FROM observed_entity_id
        OR source_target_entity_id IS DISTINCT FROM NEW.target_entity_id
        OR source_prior_status IS DISTINCT FROM 'UNRESOLVED'
        OR source_projection_status IS DISTINCT FROM 'MERGED'
        OR source_projection_target_id IS DISTINCT FROM NEW.target_entity_id
        OR source_projection_merge_id IS DISTINCT FROM NEW.merge_id
        OR target_projection_status IS DISTINCT FROM 'ACTIVE'
        OR target_projection_target_id IS NOT NULL
        OR target_projection_merge_id IS NOT NULL
        OR current_claim_count <> NEW.expected_affected_claim_count
        OR mismatched_claim_count <> 0
        OR (
            NEW.decision_basis = 'AUTOMATIC'
            AND (
                resolution_outcome_count <> 0
                OR hypothesis_merge_threshold IS DISTINCT FROM NEW.merge_threshold
                OR hypothesis_merge_tolerance
                    IS DISTINCT FROM NEW.automatic_merge_tolerance
                OR winner_probability < NEW.merge_threshold
                OR abs(NEW.confidence - winner_probability)
                    > NEW.automatic_merge_tolerance
                OR competing_candidate_count <> 0
            )
        )
        OR (
            NEW.decision_basis = 'HUMAN'
            AND (
                resolution_outcome_count <> 1
                OR outcome_kind IS DISTINCT FROM 'MERGE_EXISTING_ENTITY'
                OR outcome_hypothesis_id IS DISTINCT FROM NEW.source_hypothesis_id
                OR outcome_event_id IS DISTINCT FROM NEW.source_event_id
                OR outcome_actor_id IS DISTINCT FROM NEW.actor_id
                OR outcome_selected_entity_id IS DISTINCT FROM NEW.target_entity_id
                OR outcome_selected_probability IS DISTINCT FROM NEW.confidence
                OR outcome_merge_id IS DISTINCT FROM NEW.merge_id
            )
        )
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER require_entity_merge_members
    AFTER INSERT ON engram.entity_merges
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.require_entity_merge_members_v2();

DROP TRIGGER guard_entity_projection_transition ON engram.entities;
DROP FUNCTION engram.guard_entity_projection_transition();

CREATE FUNCTION engram.guard_entity_projection_transition_v2()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    matching_history_count bigint;
BEGIN
    IF NEW.status IS NOT DISTINCT FROM OLD.status
        AND NEW.merge_target_entity_id IS NOT DISTINCT FROM OLD.merge_target_entity_id
        AND NEW.current_merge_id IS NOT DISTINCT FROM OLD.current_merge_id
    THEN
        RETURN NEW;
    END IF;
    IF OLD.status = 'MERGED'
        AND OLD.merge_target_entity_id IS NULL
        AND OLD.current_merge_id IS NULL
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    IF OLD.status = 'UNRESOLVED'
        AND NEW.status = 'ACTIVE'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NULL
        AND OLD.current_merge_id IS NULL
        AND NEW.current_merge_id IS NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.identity_resolution_outcomes AS outcome
        JOIN engram.identity_hypotheses AS hypothesis
          ON hypothesis.tenant_id = outcome.tenant_id
         AND hypothesis.site_id = outcome.site_id
         AND hypothesis.hypothesis_id = outcome.hypothesis_id
        WHERE outcome.tenant_id = NEW.tenant_id
          AND outcome.site_id = NEW.site_id
          AND outcome.outcome = 'CONFIRM_NEW_ENTITY'
          AND hypothesis.observed_entity_id = NEW.entity_id
          AND outcome.purpose_scope = NEW.purpose_scope;
    ELSIF NEW.status = 'MERGED'
        AND OLD.status = 'UNRESOLVED'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NOT NULL
        AND OLD.current_merge_id IS NULL
        AND NEW.current_merge_id IS NOT NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.entity_merges AS merge
        JOIN engram.entity_merge_sources AS source
          ON source.tenant_id = merge.tenant_id
         AND source.site_id = merge.site_id
         AND source.merge_id = merge.merge_id
        LEFT JOIN engram.identity_resolution_outcomes AS outcome
          ON outcome.tenant_id = merge.tenant_id
         AND outcome.site_id = merge.site_id
         AND outcome.resolution_id = merge.resolution_id
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.current_merge_id
          AND merge.target_entity_id = NEW.merge_target_entity_id
          AND merge.purpose_scope = NEW.purpose_scope
          AND source.source_entity_id = NEW.entity_id
          AND source.prior_status = OLD.status
          AND source.purpose_scope = NEW.purpose_scope
          AND (
              merge.decision_basis = 'AUTOMATIC'
              OR (
                  merge.decision_basis = 'HUMAN'
                  AND outcome.outcome = 'MERGE_EXISTING_ENTITY'
                  AND outcome.resolution_event_id = merge.source_event_id
              )
          )
          AND NOT EXISTS (
              SELECT 1
              FROM engram.entity_splits AS split
              WHERE split.tenant_id = merge.tenant_id
                AND split.site_id = merge.site_id
                AND split.compensates_merge_id = merge.merge_id
          );
    ELSIF OLD.status = 'MERGED'
        AND OLD.merge_target_entity_id IS NOT NULL
        AND OLD.current_merge_id IS NOT NULL
        AND NEW.status = 'UNRESOLVED'
        AND NEW.merge_target_entity_id IS NULL
        AND NEW.current_merge_id IS NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.entity_splits AS split
        JOIN engram.entity_merges AS merge
          ON merge.tenant_id = split.tenant_id
         AND merge.site_id = split.site_id
         AND merge.merge_id = split.compensates_merge_id
        JOIN engram.entity_merge_sources AS source
          ON source.tenant_id = merge.tenant_id
         AND source.site_id = merge.site_id
         AND source.merge_id = merge.merge_id
        JOIN engram.entity_split_targets AS target
          ON target.tenant_id = split.tenant_id
         AND target.site_id = split.site_id
         AND target.split_id = split.split_id
        WHERE split.tenant_id = NEW.tenant_id
          AND split.site_id = NEW.site_id
          AND split.compensates_merge_id = OLD.current_merge_id
          AND split.source_entity_id = OLD.merge_target_entity_id
          AND split.purpose_scope = NEW.purpose_scope
          AND source.source_entity_id = NEW.entity_id
          AND source.prior_status = NEW.status
          AND target.target_entity_id = NEW.entity_id;
    ELSE
        matching_history_count := 0;
    END IF;
    IF matching_history_count <> 1 THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_entity_projection_transition
    BEFORE UPDATE OF status, merge_target_entity_id, current_merge_id ON engram.entities
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_projection_transition_v2();

ALTER TABLE engram.identity_resolution_outcomes ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_resolution_outcomes FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard
ON engram.identity_resolution_outcomes
AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
USING (engram.context_matches(tenant_id, site_id, purpose_scope))
WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY engram_app_operation
ON engram.identity_resolution_outcomes
AS PERMISSIVE FOR ALL TO engram_app
USING (true) WITH CHECK (true);

CREATE POLICY engram_readonly_operation
ON engram.identity_resolution_outcomes
AS PERMISSIVE FOR SELECT TO engram_readonly
USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.identity_resolution_outcomes
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.identity_resolution_outcomes FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_human_entity_split_event() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_identity_resolution_outcome_insert() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_identity_resolution_outcome() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_entity_merge_members_v2() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_projection_transition_v2() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_identity_resolution_outcome_insert()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_human_entity_split_event()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.require_identity_resolution_outcome()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.require_entity_merge_members_v2()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_projection_transition_v2()
    FROM engram_app, engram_readonly;

GRANT SELECT, INSERT ON engram.identity_resolution_outcomes TO engram_app;
GRANT SELECT ON engram.identity_resolution_outcomes TO engram_readonly;
GRANT UPDATE (current_merge_id) ON engram.entities TO engram_app;
