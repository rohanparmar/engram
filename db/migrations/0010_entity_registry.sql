SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- The merge target is a rebuildable current projection. Historical merge and
-- split records below remain the source of truth. Legacy MERGED rows may lack
-- a target; any populated target must be same-site, non-self, and MERGED.
ALTER TABLE engram.entities
    ADD COLUMN merge_target_entity_id uuid,
    ADD CONSTRAINT entities_merge_target_entity_fk
        FOREIGN KEY (tenant_id, site_id, merge_target_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    ADD CONSTRAINT entities_merge_target_status_check
        CHECK (
            merge_target_entity_id IS NULL
            OR (
                status = 'MERGED'
                AND merge_target_entity_id <> entity_id
            )
        );

-- Claims predate the entity-registry write guards. Validate the complete
-- legacy population while the NOLOGIN owner can see through RLS; the locks
-- prevent a concurrent write from entering between validation and restoring
-- FORCE. Any violation aborts this migration and rolls every ALTER back.
LOCK TABLE engram.claims, engram.entities IN ACCESS EXCLUSIVE MODE;
ALTER TABLE engram.claims NO FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entities NO FORCE ROW LEVEL SECURITY;

DO $validation$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM engram.claims AS claim
        WHERE NOT EXISTS (
            SELECT 1
            FROM engram.entities AS entity
            WHERE entity.tenant_id = claim.tenant_id
              AND entity.site_id = claim.site_id
              AND entity.entity_id = claim.subject_entity_id
              AND (
                  '*' = ANY (entity.purpose_scope)
                  OR claim.purpose_scope <@ entity.purpose_scope
              )
        )
        OR (
            claim.object_entity_id IS NOT NULL
            AND NOT EXISTS (
                SELECT 1
                FROM engram.entities AS entity
                WHERE entity.tenant_id = claim.tenant_id
                  AND entity.site_id = claim.site_id
                  AND entity.entity_id = claim.object_entity_id
                  AND (
                      '*' = ANY (entity.purpose_scope)
                      OR claim.purpose_scope <@ entity.purpose_scope
                  )
            )
        )
    ) THEN
        RAISE EXCEPTION
            'pre-existing Claim purpose exceeds referenced Entity purpose'
            USING ERRCODE = '23514';
    END IF;
END
$validation$;

ALTER TABLE engram.claims FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entities FORCE ROW LEVEL SECURITY;

CREATE TABLE engram.identity_hypotheses (
    hypothesis_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    observed_entity_id uuid NOT NULL,
    observation_event_id uuid NOT NULL,
    proposed_by_actor_id uuid NOT NULL,
    status text NOT NULL CHECK (btrim(status) <> ''),
    probability_tolerance double precision NOT NULL,
    automatic_merge_threshold double precision NOT NULL,
    automatic_merge_tolerance double precision NOT NULL,
    expected_candidate_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, hypothesis_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, observed_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, observation_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, proposed_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(hypothesis_id) IS NOT DISTINCT FROM 7),
    CHECK (
        probability_tolerance NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND probability_tolerance >= 0.0
        AND probability_tolerance <= 0.000001
    ),
    CHECK (
        automatic_merge_threshold NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND automatic_merge_threshold > 0.0
        AND automatic_merge_threshold <= 1.0
    ),
    CHECK (
        automatic_merge_tolerance NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND automatic_merge_tolerance >= 0.0
        AND automatic_merge_tolerance <= 0.000001
    ),
    CHECK (expected_candidate_count BETWEEN 1 AND 256),
    CHECK (expected_evidence_segment_count BETWEEN 1 AND 256),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Status remains an open, non-empty protocol projection until the draft EMP
-- enum is accepted. A candidate is either one known entity or NEW_ENTITY.
CREATE TABLE engram.identity_hypothesis_candidates (
    candidate_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    candidate_entity_id uuid,
    new_entity boolean NOT NULL DEFAULT false,
    probability double precision NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, candidate_id),
    FOREIGN KEY (tenant_id, site_id, hypothesis_id)
        REFERENCES engram.identity_hypotheses (
            tenant_id,
            site_id,
            hypothesis_id
        ),
    FOREIGN KEY (tenant_id, site_id, candidate_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    CHECK (uuid_extract_version(candidate_id) IS NOT DISTINCT FROM 7),
    CHECK (
        num_nonnulls(candidate_entity_id, NULLIF(new_entity, false)) = 1
    ),
    CHECK (
        probability NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND probability >= 0.0 AND probability <= 1.0
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE UNIQUE INDEX identity_hypothesis_candidates_one_new_entity
    ON engram.identity_hypothesis_candidates (tenant_id, site_id, hypothesis_id)
    WHERE new_entity;
CREATE UNIQUE INDEX identity_hypothesis_candidates_known_entity_unique
    ON engram.identity_hypothesis_candidates (
        tenant_id,
        site_id,
        hypothesis_id,
        candidate_entity_id
    )
    WHERE candidate_entity_id IS NOT NULL;

CREATE TABLE engram.identity_hypothesis_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, hypothesis_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, hypothesis_id)
        REFERENCES engram.identity_hypotheses (
            tenant_id,
            site_id,
            hypothesis_id
        ),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_merges (
    merge_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_hypothesis_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    source_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    confidence double precision NOT NULL,
    merge_threshold double precision NOT NULL,
    automatic_merge_tolerance double precision NOT NULL,
    expected_source_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    expected_affected_claim_count integer NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, merge_id),
    UNIQUE (tenant_id, site_id, merge_id, target_entity_id),
    UNIQUE (tenant_id, site_id, source_hypothesis_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, source_hypothesis_id)
        REFERENCES engram.identity_hypotheses (
            tenant_id,
            site_id,
            hypothesis_id
        ),
    FOREIGN KEY (tenant_id, site_id, target_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(merge_id) IS NOT DISTINCT FROM 7),
    CHECK (
        confidence NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND confidence >= 0.0 AND confidence <= 1.0
    ),
    CHECK (
        merge_threshold NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND merge_threshold > 0.0 AND merge_threshold <= 1.0
    ),
    CHECK (
        automatic_merge_tolerance NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND automatic_merge_tolerance >= 0.0
        AND automatic_merge_tolerance <= 0.000001
    ),
    CHECK (confidence >= merge_threshold),
    CHECK (expected_source_count = 1),
    CHECK (expected_evidence_segment_count BETWEEN 1 AND 256),
    CHECK (expected_affected_claim_count BETWEEN 1 AND 256),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_merge_sources (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    prior_status engram.entity_status NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, merge_id, source_entity_id),
    FOREIGN KEY (tenant_id, site_id, merge_id, target_entity_id)
        REFERENCES engram.entity_merges (
            tenant_id,
            site_id,
            merge_id,
            target_entity_id
        ),
    FOREIGN KEY (tenant_id, site_id, source_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    CHECK (source_entity_id <> target_entity_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_merge_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, merge_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, merge_id)
        REFERENCES engram.entity_merges (tenant_id, site_id, merge_id),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_merge_affected_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    merge_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, merge_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, merge_id)
        REFERENCES engram.entity_merges (tenant_id, site_id, merge_id),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_splits (
    split_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    compensates_merge_id uuid NOT NULL,
    source_event_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    confidence double precision NOT NULL,
    expected_target_count integer NOT NULL,
    expected_evidence_segment_count integer NOT NULL,
    expected_affected_claim_count integer NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, split_id),
    UNIQUE (tenant_id, site_id, split_id, source_entity_id),
    CONSTRAINT entity_splits_one_compensation
        UNIQUE (tenant_id, site_id, compensates_merge_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, source_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        compensates_merge_id,
        source_entity_id
    ) REFERENCES engram.entity_merges (
        tenant_id,
        site_id,
        merge_id,
        target_entity_id
    ),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(split_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(compensates_merge_id) IS NOT DISTINCT FROM 7),
    CHECK (
        confidence NOT IN (
            'NaN'::double precision,
            'Infinity'::double precision,
            '-Infinity'::double precision
        )
        AND confidence >= 0.0 AND confidence <= 1.0
    ),
    CHECK (expected_target_count BETWEEN 1 AND 256),
    CHECK (expected_evidence_segment_count BETWEEN 1 AND 256),
    CHECK (expected_affected_claim_count BETWEEN 1 AND 256),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_split_targets (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    source_entity_id uuid NOT NULL,
    target_entity_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, split_id, target_entity_id),
    FOREIGN KEY (tenant_id, site_id, split_id, source_entity_id)
        REFERENCES engram.entity_splits (
            tenant_id,
            site_id,
            split_id,
            source_entity_id
        ),
    FOREIGN KEY (tenant_id, site_id, target_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    CHECK (source_entity_id <> target_entity_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_split_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, split_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, split_id)
        REFERENCES engram.entity_splits (tenant_id, site_id, split_id),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entity_split_affected_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    split_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, split_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, split_id)
        REFERENCES engram.entity_splits (tenant_id, site_id, split_id),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Raw Entity creation is intentionally retained for the application role,
-- but it may create only a fresh current projection in the exact active
-- request scope. Historical states require the durable workflows below.
CREATE FUNCTION engram.guard_entity_insert()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    site_purpose_scope text[];
BEGIN
    SELECT site.purpose_scope
    INTO site_purpose_scope
    FROM engram.sites AS site
    WHERE site.tenant_id = NEW.tenant_id
      AND site.site_id = NEW.site_id;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.status NOT IN ('ACTIVE', 'UNRESOLVED')
        OR NEW.merge_target_entity_id IS NOT NULL
        OR NEW.retired_at IS NOT NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR site_purpose_scope IS NULL
        OR NOT (
            '*' = ANY (site_purpose_scope)
            OR NEW.purpose_scope <@ site_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'entity insert invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

-- Alias foreign keys prove existence, not caller visibility. Require the
-- Entity and source Event to be visible to this invoker and purpose-compatible
-- before recording an exact single-purpose alias.
CREATE FUNCTION engram.guard_entity_alias_insert()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    entity_purpose_scope text[];
    event_purpose_scope text[];
BEGIN
    SELECT entity.purpose_scope
    INTO entity_purpose_scope
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.entity_id;
    SELECT event.purpose_scope
    INTO event_purpose_scope
    FROM engram.events AS event
    WHERE event.tenant_id = NEW.tenant_id
      AND event.site_id = NEW.site_id
      AND event.event_id = NEW.source_event_id;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
        OR entity_purpose_scope IS NULL
        OR event_purpose_scope IS NULL
        OR NOT (
            '*' = ANY (entity_purpose_scope)
            OR NEW.purpose_scope <@ entity_purpose_scope
        )
        OR NOT (
            '*' = ANY (event_purpose_scope)
            OR NEW.purpose_scope <@ event_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'entity alias invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

-- Header/reference guards run with the caller's RLS visibility. Foreign-key
-- checks are not an authorization boundary, so every linked row is also
-- required to be visible and purpose-compatible before durable lineage is
-- accepted.
CREATE FUNCTION engram.guard_entity_registry_header_insert()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    entity_status text;
    entity_merge_target_id uuid;
    entity_purpose_scope text[];
    event_purpose_scope text[];
    actor_purpose_scope text[];
    parent_purpose_scope text[];
BEGIN
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]
    THEN
        RAISE EXCEPTION 'entity registry header scope violation'
            USING ERRCODE = '23514';
    END IF;
    IF TG_TABLE_NAME = 'identity_hypotheses' THEN
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.observed_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.observation_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.proposed_by_actor_id;
        IF entity_status IS DISTINCT FROM 'UNRESOLVED'
            OR entity_merge_target_id IS NOT NULL
            OR NEW.purpose_scope IS DISTINCT FROM entity_purpose_scope
            OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME = 'entity_merges' THEN
        SELECT hypothesis.purpose_scope
        INTO parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.source_hypothesis_id;
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.target_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.actor_id;
        IF NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
            OR entity_status IS DISTINCT FROM 'ACTIVE'
            OR entity_merge_target_id IS NOT NULL
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR NEW.purpose_scope <@ entity_purpose_scope
            )
            OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME = 'entity_splits' THEN
        SELECT merge.purpose_scope
        INTO parent_purpose_scope
        FROM engram.entity_merges AS merge
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.merge_id = NEW.compensates_merge_id
          AND merge.target_entity_id = NEW.source_entity_id;
        SELECT entity.status::text, entity.merge_target_entity_id, entity.purpose_scope
        INTO entity_status, entity_merge_target_id, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.source_entity_id;
        SELECT event.purpose_scope
        INTO event_purpose_scope
        FROM engram.events AS event
        WHERE event.tenant_id = NEW.tenant_id
          AND event.site_id = NEW.site_id
          AND event.event_id = NEW.source_event_id;
        SELECT actor.purpose_scope
        INTO actor_purpose_scope
        FROM engram.actors AS actor
        WHERE actor.tenant_id = NEW.tenant_id
          AND actor.site_id = NEW.site_id
          AND actor.actor_id = NEW.actor_id;
        IF NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
            OR entity_status IS DISTINCT FROM 'ACTIVE'
            OR entity_merge_target_id IS NOT NULL
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR NEW.purpose_scope <@ entity_purpose_scope
            )
            OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
            OR event_purpose_scope IS NULL
            OR actor_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (event_purpose_scope)
                OR NEW.purpose_scope <@ event_purpose_scope
            )
            OR NOT (
                '*' = ANY (actor_purpose_scope)
                OR NEW.purpose_scope <@ actor_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE FUNCTION engram.guard_entity_registry_reference_insert()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    parent_observed_entity_id uuid;
    entity_status text;
    entity_purpose_scope text[];
    reference_purpose_scope text[];
BEGIN
    IF TG_TABLE_NAME = 'identity_hypothesis_candidates' THEN
        SELECT hypothesis.observed_entity_id
        INTO parent_observed_entity_id
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id;
        IF NEW.candidate_entity_id IS NOT NULL THEN
            SELECT entity.status::text, entity.purpose_scope
            INTO entity_status, entity_purpose_scope
            FROM engram.entities AS entity
            WHERE entity.tenant_id = NEW.tenant_id
              AND entity.site_id = NEW.site_id
              AND entity.entity_id = NEW.candidate_entity_id;
            IF NEW.candidate_entity_id = parent_observed_entity_id
                OR entity_status IS NULL
                OR NOT (
                    '*' = ANY (entity_purpose_scope)
                    OR NEW.purpose_scope <@ entity_purpose_scope
                )
            THEN
                RAISE EXCEPTION 'entity registry invariant violation'
                    USING ERRCODE = '23514';
            END IF;
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'identity_hypothesis_evidence_segments',
        'entity_merge_evidence_segments',
        'entity_split_evidence_segments'
    ) THEN
        SELECT evidence.purpose_scope
        INTO reference_purpose_scope
        FROM engram.evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.evidence_segment_id = NEW.evidence_segment_id;
        IF reference_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (reference_purpose_scope)
                OR NEW.purpose_scope <@ reference_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME IN ('entity_merge_sources', 'entity_split_targets') THEN
        SELECT entity.status::text, entity.purpose_scope
        INTO entity_status, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = CASE
              WHEN TG_TABLE_NAME = 'entity_merge_sources'
                  THEN NEW.source_entity_id
              ELSE NEW.target_entity_id
          END;
        IF entity_status IS NULL
            OR NEW.purpose_scope IS DISTINCT FROM entity_purpose_scope
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'entity_merge_affected_claims',
        'entity_split_affected_claims'
    ) THEN
        SELECT claim.purpose_scope
        INTO reference_purpose_scope
        FROM engram.claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.claim_id = NEW.claim_id;
        IF reference_purpose_scope IS NULL
            OR NOT (
                '*' = ANY (reference_purpose_scope)
                OR NEW.purpose_scope <@ reference_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'entity registry invariant violation'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

-- Transaction advisory locks serialize member appends without expanding the
-- owner role's RLS access. Exact parent scope makes every valid member visible
-- to the same scoped caller before the capacity count is evaluated.
CREATE FUNCTION engram.guard_identity_hypothesis_member_append()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-hypothesis|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.hypothesis_id::text,
            0
        )
    );
    IF TG_TABLE_NAME = 'identity_hypothesis_candidates' THEN
        SELECT hypothesis.expected_candidate_count, hypothesis.purpose_scope
        INTO expected_member_count, parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id
          AND engram.context_matches(
              hypothesis.tenant_id,
              hypothesis.site_id,
              hypothesis.purpose_scope
          );
        SELECT count(*)
        INTO existing_member_count
        FROM engram.identity_hypothesis_candidates AS candidate
        WHERE candidate.tenant_id = NEW.tenant_id
          AND candidate.site_id = NEW.site_id
          AND candidate.hypothesis_id = NEW.hypothesis_id;
    ELSE
        SELECT hypothesis.expected_evidence_segment_count, hypothesis.purpose_scope
        INTO expected_member_count, parent_purpose_scope
        FROM engram.identity_hypotheses AS hypothesis
        WHERE hypothesis.tenant_id = NEW.tenant_id
          AND hypothesis.site_id = NEW.site_id
          AND hypothesis.hypothesis_id = NEW.hypothesis_id
          AND engram.context_matches(
              hypothesis.tenant_id,
              hypothesis.site_id,
              hypothesis.purpose_scope
          );
        SELECT count(*)
        INTO existing_member_count
        FROM engram.identity_hypothesis_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.hypothesis_id = NEW.hypothesis_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE FUNCTION engram.guard_entity_merge_member_append()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-merge|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.merge_id::text,
            0
        )
    );
    SELECT CASE TG_TABLE_NAME
        WHEN 'entity_merge_sources' THEN merge.expected_source_count
        WHEN 'entity_merge_evidence_segments'
            THEN merge.expected_evidence_segment_count
        ELSE merge.expected_affected_claim_count
    END,
    merge.purpose_scope
    INTO expected_member_count, parent_purpose_scope
    FROM engram.entity_merges AS merge
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.merge_id
      AND engram.context_matches(
          merge.tenant_id,
          merge.site_id,
          merge.purpose_scope
      );
    IF TG_TABLE_NAME = 'entity_merge_sources' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_sources AS source
        WHERE source.tenant_id = NEW.tenant_id
          AND source.site_id = NEW.site_id
          AND source.merge_id = NEW.merge_id;
    ELSIF TG_TABLE_NAME = 'entity_merge_evidence_segments' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.merge_id = NEW.merge_id;
    ELSE
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_merge_affected_claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.merge_id = NEW.merge_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE FUNCTION engram.guard_entity_split_member_append()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    expected_member_count integer;
    existing_member_count bigint;
    parent_purpose_scope text[];
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            'entity-split|'
                || NEW.tenant_id::text || '|'
                || NEW.site_id::text || '|'
                || NEW.split_id::text,
            0
        )
    );
    SELECT CASE TG_TABLE_NAME
        WHEN 'entity_split_targets' THEN split.expected_target_count
        WHEN 'entity_split_evidence_segments'
            THEN split.expected_evidence_segment_count
        ELSE split.expected_affected_claim_count
    END,
    split.purpose_scope
    INTO expected_member_count, parent_purpose_scope
    FROM engram.entity_splits AS split
    WHERE split.tenant_id = NEW.tenant_id
      AND split.site_id = NEW.site_id
      AND split.split_id = NEW.split_id
      AND engram.context_matches(
          split.tenant_id,
          split.site_id,
          split.purpose_scope
      );
    IF TG_TABLE_NAME = 'entity_split_targets' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_targets AS target
        WHERE target.tenant_id = NEW.tenant_id
          AND target.site_id = NEW.site_id
          AND target.split_id = NEW.split_id;
    ELSIF TG_TABLE_NAME = 'entity_split_evidence_segments' THEN
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_evidence_segments AS evidence
        WHERE evidence.tenant_id = NEW.tenant_id
          AND evidence.site_id = NEW.site_id
          AND evidence.split_id = NEW.split_id;
    ELSE
        SELECT count(*) INTO existing_member_count
        FROM engram.entity_split_affected_claims AS claim
        WHERE claim.tenant_id = NEW.tenant_id
          AND claim.site_id = NEW.site_id
          AND claim.split_id = NEW.split_id;
    END IF;
    IF NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR engram.current_purpose() IS NULL
        OR NOT (
            '*' = ANY (parent_purpose_scope)
            OR engram.current_purpose() = ANY (parent_purpose_scope)
        )
        OR NEW.purpose_scope IS DISTINCT FROM parent_purpose_scope
        OR expected_member_count IS NULL
        OR existing_member_count >= expected_member_count
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE FUNCTION engram.guard_entity_projection_transition()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    matching_history_count bigint;
BEGIN
    IF NEW.status IS NOT DISTINCT FROM OLD.status
        AND NEW.merge_target_entity_id IS NOT DISTINCT FROM OLD.merge_target_entity_id
    THEN
        RETURN NEW;
    END IF;
    IF OLD.status = 'MERGED' AND OLD.merge_target_entity_id IS NULL THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    IF OLD.status <> 'MERGED'
        AND NEW.status <> 'MERGED'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NULL
    THEN
        RETURN NEW;
    END IF;
    IF NEW.status = 'MERGED'
        AND OLD.status = 'UNRESOLVED'
        AND OLD.merge_target_entity_id IS NULL
        AND NEW.merge_target_entity_id IS NOT NULL
    THEN
        SELECT count(*)
        INTO matching_history_count
        FROM engram.entity_merges AS merge
        JOIN engram.entity_merge_sources AS source
          ON source.tenant_id = merge.tenant_id
         AND source.site_id = merge.site_id
         AND source.merge_id = merge.merge_id
        WHERE merge.tenant_id = NEW.tenant_id
          AND merge.site_id = NEW.site_id
          AND merge.target_entity_id = NEW.merge_target_entity_id
          AND merge.purpose_scope = NEW.purpose_scope
          AND source.source_entity_id = NEW.entity_id
          AND source.prior_status = OLD.status
          AND source.purpose_scope = NEW.purpose_scope
          AND NOT EXISTS (
              SELECT 1
              FROM engram.entity_splits AS split
              WHERE split.tenant_id = merge.tenant_id
                AND split.site_id = merge.site_id
                AND split.compensates_merge_id = merge.merge_id
          );
    ELSIF OLD.status = 'MERGED'
        AND OLD.merge_target_entity_id IS NOT NULL
        AND NEW.status = 'UNRESOLVED'
        AND NEW.merge_target_entity_id IS NULL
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
          AND split.source_entity_id = OLD.merge_target_entity_id
          AND split.purpose_scope = NEW.purpose_scope
          AND merge.target_entity_id = OLD.merge_target_entity_id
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

CREATE FUNCTION engram.guard_claim_entity_references()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    entity_status text;
    entity_purpose_scope text[];
    claim_purpose_scope text[] := NEW.purpose_scope;
BEGIN
    -- Lock the unique endpoint rows in UUID order before reading their current
    -- projection states. FOR SHARE safely collapses subject == object and
    -- conflicts with both Hub and direct-role projection updates.
    PERFORM 1
    FROM engram.entities AS endpoint
    WHERE endpoint.tenant_id = NEW.tenant_id
      AND endpoint.site_id = NEW.site_id
      AND (
          endpoint.entity_id = NEW.subject_entity_id
          OR endpoint.entity_id = NEW.object_entity_id
      )
    ORDER BY endpoint.entity_id
    FOR SHARE;

    -- Recheck each status and scope after the endpoint locks are held.
    SELECT entity.status::text, entity.purpose_scope
    INTO entity_status, entity_purpose_scope
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.subject_entity_id;
    IF entity_status IS NULL
        OR entity_status = 'MERGED'
        OR NOT (
            '*' = ANY (entity_purpose_scope)
            OR claim_purpose_scope <@ entity_purpose_scope
        )
    THEN
        RAISE EXCEPTION 'claim entity invariant violation'
            USING ERRCODE = '23514';
    END IF;
    IF NEW.object_entity_id IS NOT NULL THEN
        entity_status := NULL;
        entity_purpose_scope := NULL;
        SELECT entity.status::text, entity.purpose_scope
        INTO entity_status, entity_purpose_scope
        FROM engram.entities AS entity
        WHERE entity.tenant_id = NEW.tenant_id
          AND entity.site_id = NEW.site_id
          AND entity.entity_id = NEW.object_entity_id;
        IF entity_status IS NULL
            OR entity_status = 'MERGED'
            OR NOT (
                '*' = ANY (entity_purpose_scope)
                OR claim_purpose_scope <@ entity_purpose_scope
            )
        THEN
            RAISE EXCEPTION 'claim entity invariant violation'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_entity_insert
    BEFORE INSERT ON engram.entities
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_insert();
CREATE TRIGGER guard_entity_alias_insert
    BEFORE INSERT ON engram.entity_aliases
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_alias_insert();

CREATE TRIGGER guard_identity_hypothesis_header_insert
    BEFORE INSERT ON engram.identity_hypotheses
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();
CREATE TRIGGER guard_entity_merge_header_insert
    BEFORE INSERT ON engram.entity_merges
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();
CREATE TRIGGER guard_entity_split_header_insert
    BEFORE INSERT ON engram.entity_splits
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_header_insert();

CREATE TRIGGER guard_identity_hypothesis_candidate_reference
    BEFORE INSERT ON engram.identity_hypothesis_candidates
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_identity_hypothesis_evidence_reference
    BEFORE INSERT ON engram.identity_hypothesis_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_merge_source_reference
    BEFORE INSERT ON engram.entity_merge_sources
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_merge_evidence_reference
    BEFORE INSERT ON engram.entity_merge_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_merge_claim_reference
    BEFORE INSERT ON engram.entity_merge_affected_claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_split_target_reference
    BEFORE INSERT ON engram.entity_split_targets
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_split_evidence_reference
    BEFORE INSERT ON engram.entity_split_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();
CREATE TRIGGER guard_entity_split_claim_reference
    BEFORE INSERT ON engram.entity_split_affected_claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_registry_reference_insert();

CREATE TRIGGER guard_identity_hypothesis_candidate_append
    BEFORE INSERT ON engram.identity_hypothesis_candidates
    FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_hypothesis_member_append();
CREATE TRIGGER guard_identity_hypothesis_evidence_append
    BEFORE INSERT ON engram.identity_hypothesis_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_identity_hypothesis_member_append();
CREATE TRIGGER guard_entity_merge_source_append
    BEFORE INSERT ON engram.entity_merge_sources
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();
CREATE TRIGGER guard_entity_merge_evidence_append
    BEFORE INSERT ON engram.entity_merge_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();
CREATE TRIGGER guard_entity_merge_claim_append
    BEFORE INSERT ON engram.entity_merge_affected_claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_merge_member_append();
CREATE TRIGGER guard_entity_split_target_append
    BEFORE INSERT ON engram.entity_split_targets
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();
CREATE TRIGGER guard_entity_split_evidence_append
    BEFORE INSERT ON engram.entity_split_evidence_segments
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();
CREATE TRIGGER guard_entity_split_claim_append
    BEFORE INSERT ON engram.entity_split_affected_claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_split_member_append();

CREATE TRIGGER guard_entity_projection_transition
    BEFORE UPDATE OF status, merge_target_entity_id ON engram.entities
    FOR EACH ROW EXECUTE FUNCTION engram.guard_entity_projection_transition();
CREATE TRIGGER guard_claim_entity_references
    BEFORE INSERT ON engram.claims
    FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_entity_references();

-- Exact deferred checks allow the Hub to insert normalized members after the
-- header in one transaction while rejecting every incomplete or inconsistent
-- aggregate at commit.
CREATE FUNCTION engram.require_identity_hypothesis_candidates()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    candidate_count bigint;
    evidence_count bigint;
    new_entity_count bigint;
    self_candidate_count bigint;
    probability_mass double precision;
BEGIN
    SELECT
        count(*),
        count(*) FILTER (WHERE candidate.new_entity),
        count(*) FILTER (
            WHERE candidate.candidate_entity_id = NEW.observed_entity_id
        ),
        COALESCE(sum(candidate.probability), 0.0)
    INTO
        candidate_count,
        new_entity_count,
        self_candidate_count,
        probability_mass
    FROM engram.identity_hypothesis_candidates AS candidate
    WHERE candidate.tenant_id = NEW.tenant_id
      AND candidate.site_id = NEW.site_id
      AND candidate.hypothesis_id = NEW.hypothesis_id;
    SELECT count(*)
    INTO evidence_count
    FROM engram.identity_hypothesis_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.hypothesis_id = NEW.hypothesis_id;
    IF candidate_count <> NEW.expected_candidate_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR new_entity_count <> 1
        OR self_candidate_count <> 0
        OR abs(probability_mass - 1.0) > NEW.probability_tolerance
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER require_identity_hypothesis_candidates
    AFTER INSERT ON engram.identity_hypotheses
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.require_identity_hypothesis_candidates();

CREATE FUNCTION engram.require_entity_merge_members()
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
    target_projection_status text;
    target_projection_target_id uuid;
BEGIN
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
      AND (
          candidate.probability > winner_probability
          OR abs(candidate.probability - winner_probability)
              <= NEW.automatic_merge_tolerance
      );

    SELECT count(*)
    INTO source_count
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.merge_id;
    SELECT
        source.source_entity_id,
        source.target_entity_id,
        source.prior_status::text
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

    SELECT entity.status::text, entity.merge_target_entity_id
    INTO source_projection_status, source_projection_target_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = source_entity_id;
    SELECT entity.status::text, entity.merge_target_entity_id
    INTO target_projection_status, target_projection_target_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.target_entity_id;

    SELECT count(*)
    INTO current_claim_count
    FROM engram.claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND (
          claim.subject_entity_id = source_entity_id
          OR claim.object_entity_id = source_entity_id
      )
      AND engram.context_matches(
          claim.tenant_id,
          claim.site_id,
          claim.purpose_scope
      );
    SELECT count(*)
    INTO mismatched_claim_count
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

    IF source_count <> NEW.expected_source_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR affected_claim_count <> NEW.expected_affected_claim_count
        OR hypothesis_status <> 'UNRESOLVED'
        OR hypothesis_merge_threshold IS DISTINCT FROM NEW.merge_threshold
        OR hypothesis_merge_tolerance IS DISTINCT FROM NEW.automatic_merge_tolerance
        OR observation_event_id = NEW.source_event_id
        OR winner_candidate_count <> 1
        OR winner_probability < NEW.merge_threshold
        OR abs(NEW.confidence - winner_probability) > NEW.automatic_merge_tolerance
        OR competing_candidate_count <> 0
        OR source_entity_id IS DISTINCT FROM observed_entity_id
        OR source_target_entity_id IS DISTINCT FROM NEW.target_entity_id
        OR source_prior_status IS DISTINCT FROM 'UNRESOLVED'
        OR source_projection_status IS DISTINCT FROM 'MERGED'
        OR source_projection_target_id IS DISTINCT FROM NEW.target_entity_id
        OR target_projection_status IS DISTINCT FROM 'ACTIVE'
        OR target_projection_target_id IS NOT NULL
        OR current_claim_count <> NEW.expected_affected_claim_count
        OR mismatched_claim_count <> 0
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
    FOR EACH ROW EXECUTE FUNCTION engram.require_entity_merge_members();

CREATE FUNCTION engram.require_entity_split_members()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    target_count bigint;
    evidence_count bigint;
    affected_claim_count bigint;
    merge_source_count bigint;
    merge_claim_count bigint;
    current_claim_count bigint;
    mismatched_target_count bigint;
    mismatched_claim_count bigint;
    projection_mismatch_count bigint;
    merge_target_entity_id uuid;
    merge_source_entity_id uuid;
    merge_source_event_id uuid;
    observation_event_id uuid;
    split_source_event_id uuid := NEW.source_event_id;
    source_projection_status text;
    source_projection_target_id uuid;
BEGIN
    SELECT
        merge.target_entity_id,
        merge.source_event_id,
        hypothesis.observation_event_id
    INTO merge_target_entity_id, merge_source_event_id, observation_event_id
    FROM engram.entity_merges AS merge
    JOIN engram.identity_hypotheses AS hypothesis
      ON hypothesis.tenant_id = merge.tenant_id
     AND hypothesis.site_id = merge.site_id
     AND hypothesis.hypothesis_id = merge.source_hypothesis_id
    WHERE merge.tenant_id = NEW.tenant_id
      AND merge.site_id = NEW.site_id
      AND merge.merge_id = NEW.compensates_merge_id;

    SELECT count(*) INTO target_count
    FROM engram.entity_split_targets AS target
    WHERE target.tenant_id = NEW.tenant_id
      AND target.site_id = NEW.site_id
      AND target.split_id = NEW.split_id;
    SELECT count(*) INTO evidence_count
    FROM engram.entity_split_evidence_segments AS evidence
    WHERE evidence.tenant_id = NEW.tenant_id
      AND evidence.site_id = NEW.site_id
      AND evidence.split_id = NEW.split_id;
    SELECT count(*) INTO affected_claim_count
    FROM engram.entity_split_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.split_id = NEW.split_id;
    SELECT count(*) INTO merge_source_count
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id;
    SELECT source.source_entity_id INTO merge_source_entity_id
    FROM engram.entity_merge_sources AS source
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id
    ORDER BY source.source_entity_id
    LIMIT 1;
    SELECT count(*) INTO merge_claim_count
    FROM engram.entity_merge_affected_claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND claim.merge_id = NEW.compensates_merge_id;

    SELECT count(*) INTO mismatched_target_count
    FROM engram.entity_split_targets AS target
    LEFT JOIN engram.entity_merge_sources AS source
      ON source.tenant_id = target.tenant_id
     AND source.site_id = target.site_id
     AND source.merge_id = NEW.compensates_merge_id
     AND source.source_entity_id = target.target_entity_id
    WHERE target.tenant_id = NEW.tenant_id
      AND target.site_id = NEW.site_id
      AND target.split_id = NEW.split_id
      AND source.source_entity_id IS NULL;
    SELECT count(*) INTO mismatched_claim_count
    FROM engram.entity_split_affected_claims AS split_claim
    LEFT JOIN engram.entity_merge_affected_claims AS merge_claim
      ON merge_claim.tenant_id = split_claim.tenant_id
     AND merge_claim.site_id = split_claim.site_id
     AND merge_claim.merge_id = NEW.compensates_merge_id
     AND merge_claim.claim_id = split_claim.claim_id
    WHERE split_claim.tenant_id = NEW.tenant_id
      AND split_claim.site_id = NEW.site_id
      AND split_claim.split_id = NEW.split_id
      AND merge_claim.claim_id IS NULL;

    SELECT count(*) INTO projection_mismatch_count
    FROM engram.entity_merge_sources AS source
    LEFT JOIN engram.entities AS entity
      ON entity.tenant_id = source.tenant_id
     AND entity.site_id = source.site_id
     AND entity.entity_id = source.source_entity_id
    WHERE source.tenant_id = NEW.tenant_id
      AND source.site_id = NEW.site_id
      AND source.merge_id = NEW.compensates_merge_id
      AND (
          entity.status IS DISTINCT FROM source.prior_status
          OR entity.merge_target_entity_id IS NOT NULL
      );
    SELECT entity.status::text, entity.merge_target_entity_id
    INTO source_projection_status, source_projection_target_id
    FROM engram.entities AS entity
    WHERE entity.tenant_id = NEW.tenant_id
      AND entity.site_id = NEW.site_id
      AND entity.entity_id = NEW.source_entity_id;

    SELECT count(*) INTO current_claim_count
    FROM engram.claims AS claim
    WHERE claim.tenant_id = NEW.tenant_id
      AND claim.site_id = NEW.site_id
      AND (
          claim.subject_entity_id = merge_source_entity_id
          OR claim.object_entity_id = merge_source_entity_id
      )
      AND engram.context_matches(
          claim.tenant_id,
          claim.site_id,
          claim.purpose_scope
      );

    IF target_count <> NEW.expected_target_count
        OR evidence_count <> NEW.expected_evidence_segment_count
        OR affected_claim_count <> NEW.expected_affected_claim_count
        OR merge_source_count <> NEW.expected_target_count
        OR merge_claim_count <> NEW.expected_affected_claim_count
        OR current_claim_count <> NEW.expected_affected_claim_count
        OR mismatched_target_count <> 0
        OR mismatched_claim_count <> 0
        OR projection_mismatch_count <> 0
        OR NEW.source_entity_id IS DISTINCT FROM merge_target_entity_id
        OR source_projection_status IS DISTINCT FROM 'ACTIVE'
        OR source_projection_target_id IS NOT NULL
        OR split_source_event_id = merge_source_event_id
        OR split_source_event_id = observation_event_id
    THEN
        RAISE EXCEPTION 'entity registry invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER require_entity_split_members
    AFTER INSERT ON engram.entity_splits
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.require_entity_split_members();

ALTER TABLE engram.identity_hypotheses ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_hypotheses FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_hypothesis_candidates ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_hypothesis_candidates FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_hypothesis_evidence_segments ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.identity_hypothesis_evidence_segments FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merges ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merges FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_sources ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_sources FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_evidence_segments ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_evidence_segments FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_affected_claims ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_merge_affected_claims FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_splits ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_splits FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_targets ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_targets FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_evidence_segments ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_evidence_segments FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_affected_claims ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.entity_split_affected_claims FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'identity_hypotheses',
        'identity_hypothesis_candidates',
        'identity_hypothesis_evidence_segments',
        'entity_merges',
        'entity_merge_sources',
        'entity_merge_evidence_segments',
        'entity_merge_affected_claims',
        'entity_splits',
        'entity_split_targets',
        'entity_split_evidence_segments',
        'entity_split_affected_claims'
    ]
    LOOP
        EXECUTE format(
            'CREATE POLICY engram_context_guard ON engram.%1$I '
            'AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly '
            'USING (engram.context_matches(tenant_id, site_id, purpose_scope)) '
            'WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope))',
            table_name
        );
        EXECUTE format(
            'CREATE POLICY engram_app_operation ON engram.%1$I '
            'AS PERMISSIVE FOR ALL TO engram_app '
            'USING (true) WITH CHECK (true)',
            table_name
        );
        EXECUTE format(
            'CREATE POLICY engram_readonly_operation ON engram.%1$I '
            'AS PERMISSIVE FOR SELECT TO engram_readonly USING (true)',
            table_name
        );
    END LOOP;
END
$rls$;

DO $guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'identity_hypotheses',
        'identity_hypothesis_candidates',
        'identity_hypothesis_evidence_segments',
        'entity_merges',
        'entity_merge_sources',
        'entity_merge_evidence_segments',
        'entity_merge_affected_claims',
        'entity_splits',
        'entity_split_targets',
        'entity_split_evidence_segments',
        'entity_split_affected_claims'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER reject_immutable_mutation '
            'BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',
            table_name
        );
    END LOOP;
END
$guards$;

REVOKE ALL ON engram.identity_hypotheses FROM PUBLIC;
REVOKE ALL ON engram.identity_hypothesis_candidates FROM PUBLIC;
REVOKE ALL ON engram.identity_hypothesis_evidence_segments FROM PUBLIC;
REVOKE ALL ON engram.entity_merges FROM PUBLIC;
REVOKE ALL ON engram.entity_merge_sources FROM PUBLIC;
REVOKE ALL ON engram.entity_merge_evidence_segments FROM PUBLIC;
REVOKE ALL ON engram.entity_merge_affected_claims FROM PUBLIC;
REVOKE ALL ON engram.entity_splits FROM PUBLIC;
REVOKE ALL ON engram.entity_split_targets FROM PUBLIC;
REVOKE ALL ON engram.entity_split_evidence_segments FROM PUBLIC;
REVOKE ALL ON engram.entity_split_affected_claims FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_insert() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_alias_insert() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_registry_header_insert() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_registry_reference_insert() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_identity_hypothesis_member_append() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_merge_member_append() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_split_member_append() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_projection_transition() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_claim_entity_references() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_identity_hypothesis_candidates() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_entity_merge_members() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_entity_split_members() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_entity_insert()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_alias_insert()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_registry_header_insert()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_registry_reference_insert()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_identity_hypothesis_member_append()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_merge_member_append()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_split_member_append()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_entity_projection_transition()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_claim_entity_references()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.require_identity_hypothesis_candidates()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.require_entity_merge_members()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.require_entity_split_members()
    FROM engram_app, engram_readonly;

GRANT UPDATE (merge_target_entity_id) ON engram.entities TO engram_app;
GRANT SELECT, INSERT ON engram.identity_hypotheses TO engram_app;
GRANT SELECT, INSERT ON engram.identity_hypothesis_candidates TO engram_app;
GRANT SELECT, INSERT ON engram.identity_hypothesis_evidence_segments TO engram_app;
GRANT SELECT, INSERT ON engram.entity_merges TO engram_app;
GRANT SELECT, INSERT ON engram.entity_merge_sources TO engram_app;
GRANT SELECT, INSERT ON engram.entity_merge_evidence_segments TO engram_app;
GRANT SELECT, INSERT ON engram.entity_merge_affected_claims TO engram_app;
GRANT SELECT, INSERT ON engram.entity_splits TO engram_app;
GRANT SELECT, INSERT ON engram.entity_split_targets TO engram_app;
GRANT SELECT, INSERT ON engram.entity_split_evidence_segments TO engram_app;
GRANT SELECT, INSERT ON engram.entity_split_affected_claims TO engram_app;
GRANT SELECT ON engram.identity_hypotheses TO engram_readonly;
GRANT SELECT ON engram.identity_hypothesis_candidates TO engram_readonly;
GRANT SELECT ON engram.identity_hypothesis_evidence_segments TO engram_readonly;
GRANT SELECT ON engram.entity_merges TO engram_readonly;
GRANT SELECT ON engram.entity_merge_sources TO engram_readonly;
GRANT SELECT ON engram.entity_merge_evidence_segments TO engram_readonly;
GRANT SELECT ON engram.entity_merge_affected_claims TO engram_readonly;
GRANT SELECT ON engram.entity_splits TO engram_readonly;
GRANT SELECT ON engram.entity_split_targets TO engram_readonly;
GRANT SELECT ON engram.entity_split_evidence_segments TO engram_readonly;
GRANT SELECT ON engram.entity_split_affected_claims TO engram_readonly;
