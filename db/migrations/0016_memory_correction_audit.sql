SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- One immutable audit identity per accepted correction Event. This avoids
-- misusing decision_kind (memory-use decisions) as an Authority ALLOW receipt.
CREATE TABLE engram.memory_correction_audit (
    correction_event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    target_claim_id uuid NOT NULL,
    new_claim_id uuid NOT NULL,
    corrects_edge_id uuid NOT NULL,
    evidence_edge_id uuid,
    actor_id uuid NOT NULL,
    authority_id uuid NOT NULL,
    authority_epoch numeric(20, 0) NOT NULL,
    event_content_sha256 bytea NOT NULL,
    trace_id bytea,
    accepted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, correction_event_id),
    UNIQUE (tenant_id, site_id, new_claim_id),
    UNIQUE (tenant_id, site_id, corrects_edge_id),
    FOREIGN KEY (tenant_id, site_id, correction_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, target_claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, new_claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(correction_event_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(target_claim_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(new_claim_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(corrects_edge_id) IS NOT DISTINCT FROM 7),
    CHECK (
        evidence_edge_id IS NULL
        OR uuid_extract_version(evidence_edge_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (uuid_extract_version(actor_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(authority_id) IS NOT DISTINCT FROM 7),
    CHECK (authority_epoch BETWEEN 0 AND 18446744073709551615),
    CHECK (target_claim_id <> new_claim_id),
    CHECK (evidence_edge_id IS NULL OR evidence_edge_id <> corrects_edge_id),
    CHECK (octet_length(event_content_sha256) = 32),
    CHECK (trace_id IS NULL OR octet_length(trace_id) = 16),
    CHECK (engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256))
);

CREATE INDEX memory_correction_audit_scope_time_idx
    ON engram.memory_correction_audit (
        tenant_id,
        site_id,
        accepted_at,
        correction_event_id
    );

CREATE FUNCTION engram.guard_memory_correction_audit_parents()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    SELECT correction_event.content_hash
    INTO NEW.event_content_sha256
    FROM engram.events AS correction_event
    JOIN engram.event_admission_records AS correction_admission
      ON correction_admission.tenant_id = correction_event.tenant_id
     AND correction_admission.site_id = correction_event.site_id
     AND correction_admission.event_id = correction_event.event_id
    WHERE correction_event.tenant_id = NEW.tenant_id
      AND correction_event.site_id = NEW.site_id
      AND correction_event.event_id = NEW.correction_event_id
      AND correction_event.event_type = 'engram.memory.correction.recorded'
      AND correction_event.schema_version = 'draft-0001'
      AND correction_admission.payload_type_url =
          'type.googleapis.com/engram.v1.CorrectMemoryRequest'
      AND substring(correction_admission.schema_receipt FROM 98 FOR 32) =
          decode(
              '03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416',
              'hex'
          )
      AND substring(correction_admission.schema_receipt FROM 130 FOR 32) =
          decode(
              'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3',
              'hex'
          )
      AND correction_admission.purpose_scope = NEW.purpose_scope;

    IF NOT EXISTS (
        SELECT 1
        FROM engram.claim_edges AS correction_edge
        JOIN engram.claims AS correcting_claim
          ON correcting_claim.tenant_id = correction_edge.tenant_id
         AND correcting_claim.site_id = correction_edge.site_id
         AND correcting_claim.claim_id = correction_edge.from_claim_id
        JOIN engram.claims AS target_claim
          ON target_claim.tenant_id = correction_edge.tenant_id
         AND target_claim.site_id = correction_edge.site_id
         AND target_claim.claim_id = correction_edge.to_claim_id
        JOIN engram.events AS correction_event
          ON correction_event.tenant_id = correction_edge.tenant_id
         AND correction_event.site_id = correction_edge.site_id
         AND correction_event.event_id = correction_edge.source_event_id
        JOIN engram.event_admission_records AS correction_admission
          ON correction_admission.tenant_id = correction_event.tenant_id
         AND correction_admission.site_id = correction_event.site_id
         AND correction_admission.event_id = correction_event.event_id
        WHERE correction_edge.tenant_id = NEW.tenant_id
          AND correction_edge.site_id = NEW.site_id
          AND correction_edge.claim_edge_contract_version = 1
          AND correction_edge.edge_id = NEW.corrects_edge_id
          AND correction_edge.from_claim_id = NEW.new_claim_id
          AND correction_edge.to_claim_id = NEW.target_claim_id
          AND correction_edge.edge_kind = 'CORRECTS'
          AND correction_edge.source_event_id = NEW.correction_event_id
          AND correction_edge.proposed_by_actor_id = NEW.actor_id
          AND correction_edge.purpose_scope = NEW.purpose_scope
          AND correction_edge.authority_id = NEW.authority_id
          AND correction_edge.authority_epoch = NEW.authority_epoch
          AND correcting_claim.claim_contract_version = 1
          AND target_claim.claim_contract_version = 1
          AND correcting_claim.claim_id = NEW.new_claim_id
          AND correcting_claim.predicate = 'owned_by'
          AND correcting_claim.predicate = target_claim.predicate
          AND correcting_claim.subject_entity_id = target_claim.subject_entity_id
          AND correcting_claim.value_kind = 'ENTITY'
          AND target_claim.value_kind = 'ENTITY'
          AND correcting_claim.object_entity_id IS NOT NULL
          AND target_claim.object_entity_id IS NOT NULL
          AND correcting_claim.object_entity_id <> target_claim.object_entity_id
          AND correcting_claim.unit IS NULL
          AND target_claim.unit IS NULL
          AND correcting_claim.organization_scope_id IS NOT DISTINCT FROM
              target_claim.organization_scope_id
          AND correcting_claim.household_scope_id IS NOT DISTINCT FROM
              target_claim.household_scope_id
          AND correcting_claim.user_scope_id IS NOT DISTINCT FROM
              target_claim.user_scope_id
          AND correcting_claim.robot_scope_id IS NOT DISTINCT FROM
              target_claim.robot_scope_id
          AND correcting_claim.task_scope_id IS NOT DISTINCT FROM
              target_claim.task_scope_id
          AND correcting_claim.purpose_scope = target_claim.purpose_scope
          AND correcting_claim.scope_time IS NOT DISTINCT FROM
              target_claim.scope_time
          AND correcting_claim.scope_valid_from_seconds IS NOT DISTINCT FROM
              target_claim.scope_valid_from_seconds
          AND correcting_claim.scope_valid_from_nanos IS NOT DISTINCT FROM
              target_claim.scope_valid_from_nanos
          AND correcting_claim.scope_valid_until_seconds IS NOT DISTINCT FROM
              target_claim.scope_valid_until_seconds
          AND correcting_claim.scope_valid_until_nanos IS NOT DISTINCT FROM
              target_claim.scope_valid_until_nanos
          AND correcting_claim.visibility_groups = target_claim.visibility_groups
          AND correcting_claim.privacy_class = target_claim.privacy_class
          AND (
              correcting_claim.valid_until_seconds IS NULL
              OR (
                  correcting_claim.valid_until_seconds,
                  correcting_claim.valid_until_nanos
              ) > (
                  target_claim.valid_from_seconds,
                  target_claim.valid_from_nanos
              )
          )
          AND (
              target_claim.valid_until_seconds IS NULL
              OR (
                  target_claim.valid_until_seconds,
                  target_claim.valid_until_nanos
              ) > (
                  correcting_claim.valid_from_seconds,
                  correcting_claim.valid_from_nanos
              )
          )
          AND correcting_claim.source_event_id = NEW.correction_event_id
          AND correcting_claim.proposed_by_actor_id = NEW.actor_id
          AND correcting_claim.purpose_scope = NEW.purpose_scope
          AND correcting_claim.authority_id = NEW.authority_id
          AND correcting_claim.authority_epoch = NEW.authority_epoch
          AND correction_event.source_actor_id = NEW.actor_id
          AND correction_event.event_type = 'engram.memory.correction.recorded'
          AND correction_event.schema_version = 'draft-0001'
          AND correction_event.content_hash = NEW.event_content_sha256
          AND correction_event.trace_id IS NOT DISTINCT FROM NEW.trace_id
          AND correction_event.purpose_scope = NEW.purpose_scope
          AND correction_admission.payload_type_url =
              'type.googleapis.com/engram.v1.CorrectMemoryRequest'
          AND substring(correction_admission.schema_receipt FROM 98 FOR 32) =
              decode(
                  '03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416',
                  'hex'
              )
          AND substring(correction_admission.schema_receipt FROM 130 FOR 32) =
              decode(
                  'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3',
                  'hex'
              )
          AND correction_admission.purpose_scope = NEW.purpose_scope
    ) OR (
        NEW.evidence_edge_id IS NOT NULL
        AND NOT EXISTS (
            SELECT 1
            FROM engram.claim_edges AS evidence_edge
            WHERE evidence_edge.tenant_id = NEW.tenant_id
              AND evidence_edge.site_id = NEW.site_id
              AND evidence_edge.claim_edge_contract_version = 1
              AND evidence_edge.edge_id = NEW.evidence_edge_id
              AND evidence_edge.from_claim_id = NEW.new_claim_id
              AND evidence_edge.to_claim_id IS NULL
              AND evidence_edge.target_event_id IS NOT NULL
              AND evidence_edge.edge_kind = 'SUPPORTS'
              AND evidence_edge.source_event_id = NEW.correction_event_id
              AND evidence_edge.proposed_by_actor_id = NEW.actor_id
              AND evidence_edge.purpose_scope = NEW.purpose_scope
              AND evidence_edge.authority_id = NEW.authority_id
              AND evidence_edge.authority_epoch = NEW.authority_epoch
        )
    ) THEN
        RAISE EXCEPTION 'memory correction audit parent invariant violation'
            USING ERRCODE = '23514';
    END IF;
    NEW.accepted_at := clock_timestamp();
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_memory_correction_audit_parents
    BEFORE INSERT ON engram.memory_correction_audit
    FOR EACH ROW EXECUTE FUNCTION engram.guard_memory_correction_audit_parents();

-- The application role cannot manufacture audit timestamps or digests. This
-- narrow entry point derives Event identity from immutable admitted history;
-- exact retry identity is re-derived from immutable parent fingerprints by the
-- Hub instead of trusting an application-supplied audit digest.
CREATE FUNCTION engram.append_memory_correction_audit(
    p_correction_event_id uuid,
    p_tenant_id uuid,
    p_site_id uuid,
    p_target_claim_id uuid,
    p_new_claim_id uuid,
    p_corrects_edge_id uuid,
    p_evidence_edge_id uuid,
    p_actor_id uuid,
    p_authority_id uuid,
    p_authority_epoch numeric,
    p_trace_id bytea,
    p_purpose_scope text[]
)
RETURNS TABLE (correction_event_id uuid)
LANGUAGE sql
SECURITY INVOKER
SET search_path = pg_catalog
AS $function$
    INSERT INTO engram.memory_correction_audit AS inserted (
        correction_event_id, tenant_id, site_id, target_claim_id,
        new_claim_id, corrects_edge_id, evidence_edge_id, actor_id,
        authority_id, authority_epoch, trace_id, purpose_scope
    )
    SELECT
        p_correction_event_id, p_tenant_id, p_site_id, p_target_claim_id,
        p_new_claim_id, p_corrects_edge_id, p_evidence_edge_id, p_actor_id,
        p_authority_id, p_authority_epoch, p_trace_id, p_purpose_scope
    WHERE engram.context_matches(
          p_tenant_id,
          p_site_id,
          p_purpose_scope
      )
    ON CONFLICT DO NOTHING
    RETURNING inserted.correction_event_id
$function$;

ALTER TABLE engram.memory_correction_audit ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.memory_correction_audit FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard
    ON engram.memory_correction_audit
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation
    ON engram.memory_correction_audit
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation
    ON engram.memory_correction_audit
    AS PERMISSIVE FOR SELECT TO engram_readonly
    USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.memory_correction_audit
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.memory_correction_audit FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_memory_correction_audit_parents() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_memory_correction_audit_parents()
    FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.append_memory_correction_audit(
    uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, numeric, bytea,
    text[]
) FROM PUBLIC, engram_readonly;

GRANT SELECT ON engram.memory_correction_audit TO engram_app;
GRANT SELECT ON engram.memory_correction_audit TO engram_readonly;
GRANT INSERT (
    correction_event_id, tenant_id, site_id, target_claim_id, new_claim_id,
    corrects_edge_id, evidence_edge_id, actor_id, authority_id,
    authority_epoch, trace_id, purpose_scope
) ON engram.memory_correction_audit TO engram_app;
GRANT EXECUTE ON FUNCTION engram.append_memory_correction_audit(
    uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, uuid, numeric, bytea,
    text[]
) TO engram_app;
