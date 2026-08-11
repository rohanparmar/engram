SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Existing tuple-keyed Claim edges become explicit contract-v0 rows. Every
-- added field is nullable so no Edge ID, record time, evidence identity,
-- generator provenance, metadata wire, or retry receipt is invented for them.
ALTER TABLE engram.claim_edges
    DROP CONSTRAINT claim_edges_pkey,
    ALTER COLUMN to_claim_id DROP NOT NULL,
    ADD COLUMN claim_edge_contract_version smallint NOT NULL DEFAULT 0,
    ADD COLUMN edge_id uuid,
    ADD COLUMN target_event_id uuid,
    ADD COLUMN target_evidence_reference_ordinal integer,
    ADD COLUMN proposed_by_actor_id uuid,
    ADD COLUMN proposer_type text,
    ADD COLUMN proposer_version text,
    ADD COLUMN model_id uuid,
    ADD COLUMN model_content_hash bytea,
    ADD COLUMN input_hash bytea,
    ADD COLUMN prompt_hash bytea,
    ADD COLUMN authority_id uuid,
    ADD COLUMN authority_epoch numeric(20, 0),
    ADD COLUMN metadata jsonb,
    ADD COLUMN metadata_protobuf bytea,
    ADD COLUMN metadata_sha256 bytea,
    ADD COLUMN canonical_v1_bytes bytea,
    ADD COLUMN canonical_v1_sha256 bytea,
    ADD COLUMN append_request_sha256 bytea,
    ADD COLUMN recorded_at timestamptz,
    ADD COLUMN recorded_at_seconds bigint,
    ADD COLUMN recorded_at_nanos integer,
    ADD CONSTRAINT claim_edges_v1_evidence_reference_fkey FOREIGN KEY (
        tenant_id,
        site_id,
        target_event_id,
        target_evidence_reference_ordinal
    ) REFERENCES engram.event_mcap_evidence_references (
        tenant_id,
        site_id,
        event_id,
        reference_ordinal
    ) MATCH SIMPLE,
    ADD CONSTRAINT claim_edges_v1_proposer_fkey FOREIGN KEY (
        tenant_id,
        site_id,
        proposed_by_actor_id
    ) REFERENCES engram.actors (tenant_id, site_id, actor_id);

-- Future inserts default to v1. The invoker guard below rejects explicit v0,
-- while old rows remain readable through the unchanged table and RLS policy.
ALTER TABLE engram.claim_edges
    ALTER COLUMN claim_edge_contract_version SET DEFAULT 1,
    ADD CONSTRAINT claim_edges_versioned_contract_check CHECK (
        (
            claim_edge_contract_version = 0
            AND to_claim_id IS NOT NULL
            AND edge_id IS NULL
            AND target_event_id IS NULL
            AND target_evidence_reference_ordinal IS NULL
            AND proposed_by_actor_id IS NULL
            AND proposer_type IS NULL
            AND proposer_version IS NULL
            AND model_id IS NULL
            AND model_content_hash IS NULL
            AND input_hash IS NULL
            AND prompt_hash IS NULL
            AND authority_id IS NULL
            AND authority_epoch IS NULL
            AND metadata IS NULL
            AND metadata_protobuf IS NULL
            AND metadata_sha256 IS NULL
            AND canonical_v1_bytes IS NULL
            AND canonical_v1_sha256 IS NULL
            AND append_request_sha256 IS NULL
            AND recorded_at IS NULL
            AND recorded_at_seconds IS NULL
            AND recorded_at_nanos IS NULL
        ) OR (
            claim_edge_contract_version = 1
            AND edge_id IS NOT NULL
            AND proposed_by_actor_id IS NOT NULL
            AND proposer_type IS NOT NULL
            AND proposer_version IS NOT NULL
            AND metadata IS NOT NULL
            AND metadata_protobuf IS NOT NULL
            AND metadata_sha256 IS NOT NULL
            AND canonical_v1_bytes IS NOT NULL
            AND canonical_v1_sha256 IS NOT NULL
            AND append_request_sha256 IS NOT NULL
            AND recorded_at IS NOT NULL
            AND recorded_at_seconds IS NOT NULL
            AND recorded_at_nanos IS NOT NULL
        )
    ),
    ADD CONSTRAINT claim_edges_v1_identity_check CHECK (
        claim_edge_contract_version = 0
        OR uuid_extract_version(edge_id) IS NOT DISTINCT FROM 7
    ),
    ADD CONSTRAINT claim_edges_v1_one_target_check CHECK (
        claim_edge_contract_version = 0
        OR (
            (
                to_claim_id IS NOT NULL
                AND target_event_id IS NULL
                AND target_evidence_reference_ordinal IS NULL
            ) OR (
                to_claim_id IS NULL
                AND target_event_id IS NOT NULL
                AND target_evidence_reference_ordinal IS NOT NULL
            )
        )
    ),
    ADD CONSTRAINT claim_edges_v1_evidence_kind_check CHECK (
        claim_edge_contract_version = 0
        OR to_claim_id IS NOT NULL
        OR edge_kind IN (
            'SUPPORTS',
            'CONTRADICTS',
            'DERIVED_FROM',
            'DEPENDS_ON'
        )
    ),
    ADD CONSTRAINT claim_edges_v1_evidence_ordinal_check CHECK (
        claim_edge_contract_version = 0
        OR target_evidence_reference_ordinal IS NULL
        OR target_evidence_reference_ordinal BETWEEN 0 AND 255
    ),
    ADD CONSTRAINT claim_edges_v1_no_self_loop_check CHECK (
        claim_edge_contract_version = 0
        OR to_claim_id IS NULL
        OR from_claim_id <> to_claim_id
    ),
    ADD CONSTRAINT claim_edges_v1_symmetric_order_check CHECK (
        claim_edge_contract_version = 0
        OR to_claim_id IS NULL
        OR edge_kind NOT IN ('CONTRADICTS', 'SAME_PROPOSITION_AS')
        OR from_claim_id < to_claim_id
    ),
    ADD CONSTRAINT claim_edges_v1_purpose_check CHECK (
        claim_edge_contract_version = 0
        OR engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
    ),
    ADD CONSTRAINT claim_edges_v1_model_provenance_check CHECK (
        claim_edge_contract_version = 0
        OR (
            proposer_type IN (
                'HUMAN',
                'ROBOT',
                'MODEL',
                'SERVICE',
                'EXTERNAL_SYSTEM'
            )
            AND NULLIF(btrim(proposer_version), '') IS NOT NULL
            AND octet_length(proposer_version) <= 256
            AND proposer_version COLLATE "C" ~ '^[!-~]+$'
            AND (
                (
                    proposer_type = 'MODEL'
                    AND model_id IS NOT NULL
                    AND uuid_extract_version(model_id) IS NOT DISTINCT FROM 7
                    AND model_content_hash IS NOT NULL
                    AND octet_length(model_content_hash) = 32
                    AND input_hash IS NOT NULL
                    AND octet_length(input_hash) = 32
                    AND prompt_hash IS NOT NULL
                    AND octet_length(prompt_hash) = 32
                ) OR (
                    proposer_type <> 'MODEL'
                    AND model_id IS NULL
                    AND model_content_hash IS NULL
                    AND input_hash IS NULL
                    AND prompt_hash IS NULL
                )
            )
        )
    ),
    ADD CONSTRAINT claim_edges_v1_metadata_check CHECK (
        claim_edge_contract_version = 0
        OR (
            jsonb_typeof(metadata) = 'object'
            AND pg_column_size(metadata) <= 2097152
            AND octet_length(metadata_protobuf) BETWEEN 0 AND 262144
            AND octet_length(metadata_sha256) = 32
            AND metadata_sha256 = public.digest(metadata_protobuf, 'sha256')
        )
    ),
    ADD CONSTRAINT claim_edges_v1_canonical_bytes_check CHECK (
        claim_edge_contract_version = 0
        OR (
            octet_length(canonical_v1_bytes) BETWEEN 1 AND 270336
            AND octet_length(canonical_v1_sha256) = 32
            AND canonical_v1_sha256
                = public.digest(canonical_v1_bytes, 'sha256')
            AND append_request_sha256 = canonical_v1_sha256
        )
    ),
    ADD CONSTRAINT claim_edges_v1_authority_check CHECK (
        claim_edge_contract_version = 0
        OR (authority_id IS NULL AND authority_epoch IS NULL)
        OR (
            authority_id IS NOT NULL
            AND authority_epoch IS NOT NULL
            AND uuid_extract_version(authority_id) IS NOT DISTINCT FROM 7
            AND authority_epoch BETWEEN 0 AND 18446744073709551615
        )
    ),
    ADD CONSTRAINT claim_edges_v1_record_time_check CHECK (
        claim_edge_contract_version = 0
        OR (
            recorded_at_seconds BETWEEN -62135596800 AND 253402300799
            AND recorded_at_nanos BETWEEN 0 AND 999999999
            AND recorded_at_nanos % 1000 = 0
            AND recorded_at = engram.protobuf_timestamp_projection(
                recorded_at_seconds,
                recorded_at_nanos
            )
        )
    );

CREATE UNIQUE INDEX claim_edges_v0_tuple_unique
    ON engram.claim_edges (
        tenant_id,
        site_id,
        from_claim_id,
        to_claim_id,
        edge_kind
    ) WHERE claim_edge_contract_version = 0;

CREATE UNIQUE INDEX claim_edges_v1_scope_edge_id_unique
    ON engram.claim_edges (tenant_id, site_id, edge_id)
    WHERE claim_edge_contract_version = 1;

CREATE INDEX claim_edges_v1_outgoing_idx
    ON engram.claim_edges (tenant_id, site_id, from_claim_id, edge_id)
    WHERE claim_edge_contract_version = 1;

CREATE INDEX claim_edges_v1_incoming_idx
    ON engram.claim_edges (tenant_id, site_id, to_claim_id, edge_id)
    WHERE claim_edge_contract_version = 1 AND to_claim_id IS NOT NULL;

CREATE INDEX claim_edges_v1_evidence_idx
    ON engram.claim_edges (
        tenant_id,
        site_id,
        target_event_id,
        target_evidence_reference_ordinal,
        edge_id
    ) WHERE claim_edge_contract_version = 1 AND target_event_id IS NOT NULL;

-- One database clock sample owns both the query projection and exact EMP
-- sidecars. PostgreSQL is microsecond-granular, so nanos are divisible by 1000.
CREATE FUNCTION engram.prepare_claim_edge_record_time()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    recorded_clock timestamptz;
    recorded_seconds numeric;
BEGIN
    IF NEW.claim_edge_contract_version = 1 THEN
        recorded_clock := clock_timestamp();
        recorded_seconds := floor(extract(epoch FROM recorded_clock));
        NEW.recorded_at := recorded_clock;
        NEW.recorded_at_seconds := recorded_seconds::bigint;
        NEW.recorded_at_nanos := (
            (extract(epoch FROM recorded_clock) - recorded_seconds)
            * 1000000000
        )::integer;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER prepare_claim_edge_record_time
    BEFORE INSERT ON engram.claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.prepare_claim_edge_record_time();

-- Foreign keys provide structural integrity, not authorization. This invoker
-- guard rejects every future v0 insert and collapses hidden, absent,
-- cross-scope, sidecarless, and legacy parents to one stable error.
CREATE FUNCTION engram.guard_claim_edge_v1_parents()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF NEW.claim_edge_contract_version <> 1
        OR engram.current_tenant_id() IS NULL
        OR engram.current_site_id() IS NULL
        OR engram.current_actor_id() IS NULL
        OR engram.current_purpose() IS NULL
        OR NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
    THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
            USING ERRCODE = '23514';
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM engram.sites AS site
        WHERE site.tenant_id = NEW.tenant_id
          AND site.site_id = NEW.site_id
          AND site.retired_at IS NULL
          AND (
              '*' = ANY (site.purpose_scope)
              OR NEW.purpose_scope <@ site.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.claims AS source_claim
        WHERE source_claim.tenant_id = NEW.tenant_id
          AND source_claim.site_id = NEW.site_id
          AND source_claim.claim_id = NEW.from_claim_id
          AND source_claim.claim_contract_version = 1
          AND (
              '*' = ANY (source_claim.purpose_scope)
              OR NEW.purpose_scope <@ source_claim.purpose_scope
          )
    ) OR (
        NEW.to_claim_id IS NOT NULL
        AND NOT EXISTS (
            SELECT 1
            FROM engram.claims AS target_claim
            WHERE target_claim.tenant_id = NEW.tenant_id
              AND target_claim.site_id = NEW.site_id
              AND target_claim.claim_id = NEW.to_claim_id
              AND target_claim.claim_contract_version = 1
              AND (
                  '*' = ANY (target_claim.purpose_scope)
                  OR NEW.purpose_scope <@ target_claim.purpose_scope
              )
        )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.events AS source_event
        WHERE source_event.tenant_id = NEW.tenant_id
          AND source_event.site_id = NEW.site_id
          AND source_event.event_id = NEW.source_event_id
          AND (
              '*' = ANY (source_event.purpose_scope)
              OR NEW.purpose_scope <@ source_event.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.event_admission_records AS source_admission
        WHERE source_admission.tenant_id = NEW.tenant_id
          AND source_admission.site_id = NEW.site_id
          AND source_admission.event_id = NEW.source_event_id
          AND (
              '*' = ANY (source_admission.purpose_scope)
              OR NEW.purpose_scope <@ source_admission.purpose_scope
          )
    ) OR NOT EXISTS (
        SELECT 1
        FROM engram.actors AS proposer
        WHERE proposer.tenant_id = NEW.tenant_id
          AND proposer.site_id = NEW.site_id
          AND proposer.actor_id = NEW.proposed_by_actor_id
          AND (
              '*' = ANY (proposer.purpose_scope)
              OR NEW.purpose_scope <@ proposer.purpose_scope
          )
    ) OR (
        NEW.target_event_id IS NOT NULL
        AND (
            NOT EXISTS (
                SELECT 1
                FROM engram.events AS evidence_event
                WHERE evidence_event.tenant_id = NEW.tenant_id
                  AND evidence_event.site_id = NEW.site_id
                  AND evidence_event.event_id = NEW.target_event_id
                  AND (
                      '*' = ANY (evidence_event.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_event.purpose_scope
                  )
            ) OR NOT EXISTS (
                SELECT 1
                FROM engram.event_admission_records AS evidence_admission
                WHERE evidence_admission.tenant_id = NEW.tenant_id
                  AND evidence_admission.site_id = NEW.site_id
                  AND evidence_admission.event_id = NEW.target_event_id
                  AND (
                      '*' = ANY (evidence_admission.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_admission.purpose_scope
                  )
            ) OR NOT EXISTS (
                SELECT 1
                FROM engram.event_mcap_evidence_references AS evidence_reference
                WHERE evidence_reference.tenant_id = NEW.tenant_id
                  AND evidence_reference.site_id = NEW.site_id
                  AND evidence_reference.event_id = NEW.target_event_id
                  AND evidence_reference.reference_ordinal
                      = NEW.target_evidence_reference_ordinal
                  AND (
                      '*' = ANY (evidence_reference.purpose_scope)
                      OR NEW.purpose_scope <@ evidence_reference.purpose_scope
                  )
            )
        )
    ) THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_claim_edge_v1_parents
    BEFORE INSERT ON engram.claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.guard_claim_edge_v1_parents();

CREATE FUNCTION engram.claim_edge_cycle_family(
    kind engram.claim_edge_kind
)
RETURNS text
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN CASE
    WHEN kind IN ('SUPERSEDES', 'CORRECTS') THEN 'REPLACEMENT'
    WHEN kind IN ('DERIVED_FROM', 'DEPENDS_ON') THEN 'DEPENDENCY'
    WHEN kind = 'SUPPORTS' THEN 'SUPPORT'
    WHEN kind = 'NARROWS_SCOPE_OF' THEN 'SCOPE'
    ELSE NULL
END;

CREATE INDEX claim_edges_v1_cycle_idx
    ON engram.claim_edges (
        tenant_id,
        site_id,
        purpose_scope,
        engram.claim_edge_cycle_family(edge_kind),
        from_claim_id,
        to_claim_id,
        edge_id
    ) WHERE claim_edge_contract_version = 1 AND to_claim_id IS NOT NULL;

-- The family-wide transaction lock serializes all possible cycle closers in
-- one authenticated scope. Recursive traversal includes compatible immutable
-- v0 edges without assigning them invented v1 identity or provenance.
CREATE FUNCTION engram.prevent_claim_edge_cycle()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    family text;
    closes_cycle boolean;
    separator text := chr(31);
BEGIN
    family := engram.claim_edge_cycle_family(NEW.edge_kind);
    IF NEW.claim_edge_contract_version <> 1
        OR NEW.to_claim_id IS NULL
        OR family IS NULL
    THEN
        RETURN NEW;
    END IF;

    -- The PL/pgSQL recursive SELECT refreshes its snapshot after the advisory
    -- wait only under READ COMMITTED. Refuse fixed-snapshot isolation rather
    -- than permit two concurrent cycle closers to miss one another.
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'claim edge cycle guard requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(
            NEW.tenant_id::text || separator
                || NEW.site_id::text || separator
                || NEW.purpose_scope[1] || separator
                || family,
            0
        )
    );

    WITH RECURSIVE family_edges(from_claim_id, to_claim_id) AS (
        SELECT existing.from_claim_id, existing.to_claim_id
        FROM engram.claim_edges AS existing
        WHERE existing.tenant_id = NEW.tenant_id
          AND existing.site_id = NEW.site_id
          AND existing.to_claim_id IS NOT NULL
          AND (
              (
                  existing.claim_edge_contract_version = 1
                  AND existing.purpose_scope = NEW.purpose_scope
              ) OR (
                  existing.claim_edge_contract_version = 0
                  AND (
                      '*' = ANY (existing.purpose_scope)
                      OR NEW.purpose_scope <@ existing.purpose_scope
                  )
              )
          )
          AND engram.claim_edge_cycle_family(existing.edge_kind) = family
    ), reachable(claim_id) AS (
        SELECT existing.to_claim_id
        FROM family_edges AS existing
        WHERE existing.from_claim_id = NEW.to_claim_id
        UNION
        SELECT existing.to_claim_id
        FROM family_edges AS existing
        JOIN reachable
          ON existing.from_claim_id = reachable.claim_id
    )
    SELECT EXISTS (
        SELECT 1
        FROM reachable
        WHERE reachable.claim_id = NEW.from_claim_id
    ) INTO closes_cycle;

    IF closes_cycle THEN
        RAISE EXCEPTION 'claim edge cycle invariant violation'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

-- PostgreSQL orders same-event triggers by name. The `lock_` prefix makes the
-- potentially blocking family check run before `prepare_` samples record time.
CREATE TRIGGER lock_and_prevent_claim_edge_cycle
    BEFORE INSERT ON engram.claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.prevent_claim_edge_cycle();

REVOKE ALL ON FUNCTION engram.prepare_claim_edge_record_time() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.prepare_claim_edge_record_time()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_claim_edge_v1_parents() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_claim_edge_v1_parents()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.claim_edge_cycle_family(engram.claim_edge_kind)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.claim_edge_cycle_family(engram.claim_edge_kind)
    TO engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.prevent_claim_edge_cycle() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.prevent_claim_edge_cycle()
    FROM engram_app, engram_readonly;
