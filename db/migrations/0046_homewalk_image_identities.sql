SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Correlate explicit HUMAN image identity decisions with canonical owners.
-- There is deliberately no Claim, relation, Belief or model hypothesis here.
CREATE TABLE engram.homewalk_image_identities (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope = ARRAY[purpose]),
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256)=32),
    producer_namespace text NOT NULL,
    assertion_event_id uuid NOT NULL,
    assertion_wire_sha256 bytea NOT NULL CHECK (octet_length(assertion_wire_sha256)=32),
    source_import_id uuid NOT NULL,
    source_import_request_sha256 bytea NOT NULL CHECK (octet_length(source_import_request_sha256)=32),
    source_event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL CHECK (reference_ordinal BETWEEN 0 AND 255),
    evidence_segment_id uuid NOT NULL,
    entity_id uuid NOT NULL,
    alias_id uuid,
    entity_type text NOT NULL CHECK (entity_type IN ('OBJECT_INSTANCE','PLACE')),
    entity_privacy_scope text[] NOT NULL CHECK (engram.bounded_unique_ascii_tokens(entity_privacy_scope,256,256)),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id,site_id,purpose,assertion_event_id),
    FOREIGN KEY (tenant_id,site_id,assertion_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,producer_namespace,purpose,source_import_id)
        REFERENCES engram.homewalk_imports(tenant_id,site_id,producer_namespace,purpose,import_id),
    FOREIGN KEY (tenant_id,site_id,purpose,source_event_id,reference_ordinal)
        REFERENCES engram.homewalk_identity_evidence(tenant_id,site_id,purpose,source_event_id,reference_ordinal),
    FOREIGN KEY (tenant_id,site_id,evidence_segment_id) REFERENCES engram.homewalk_identity_evidence(tenant_id,site_id,evidence_segment_id),
    FOREIGN KEY (tenant_id,site_id,entity_id) REFERENCES engram.entities(tenant_id,site_id,entity_id),
    FOREIGN KEY (tenant_id,site_id,alias_id) REFERENCES engram.entity_aliases(tenant_id,site_id,alias_id),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose],1,256) AND purpose <> '*'),
    CHECK (isfinite(recorded_at))
);

CREATE FUNCTION engram.check_homewalk_image_identity()
RETURNS trigger LANGUAGE plpgsql SET search_path=pg_catalog AS $function$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM engram.homewalk_imports i
        JOIN engram.homewalk_source_admissions a ON (a.tenant_id,a.site_id,a.event_id)=
            (i.tenant_id,i.site_id,NEW.assertion_event_id)
        JOIN engram.homewalk_capability_grants g ON (g.tenant_id,g.site_id,g.grant_id)=
            (a.tenant_id,a.site_id,a.grant_id)
        JOIN engram.events e ON (e.tenant_id,e.site_id,e.event_id)=
            (a.tenant_id,a.site_id,a.event_id)
        WHERE (i.tenant_id,i.site_id,i.import_id)=(NEW.tenant_id,NEW.site_id,NEW.source_import_id)
          AND i.contract_version='engram.homewalk-source-import/v2'
          AND i.purpose=NEW.purpose AND i.profile_sha256=NEW.profile_sha256
          AND i.producer_namespace=NEW.producer_namespace AND i.request_sha256=NEW.source_import_request_sha256
          AND a.purpose=NEW.purpose AND a.profile_sha256=NEW.profile_sha256
          AND a.producer_namespace=NEW.producer_namespace AND a.wire_sha256=NEW.assertion_wire_sha256
          AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
          AND e.event_type='engram.homewalk.human.image.identity.asserted'
          AND e.schema_version='homewalk-human-image-identity-v1' AND e.source_actor_id=g.actor_id
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.homewalk_identity_evidence h
        WHERE (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id)=
            (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.source_event_id,NEW.reference_ordinal,NEW.evidence_segment_id)
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.entities e
        WHERE (e.tenant_id,e.site_id,e.entity_id)=(NEW.tenant_id,NEW.site_id,NEW.entity_id)
          AND e.entity_type=NEW.entity_type AND e.status='ACTIVE' AND e.merge_target_entity_id IS NULL
          AND e.purpose_scope=NEW.purpose_scope AND e.privacy_scope=NEW.entity_privacy_scope
    ) THEN
        RAISE EXCEPTION 'image identity prerequisites unavailable' USING ERRCODE='23514';
    END IF;
    IF NEW.alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a
        WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.alias_id,NEW.entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    ) THEN
        RAISE EXCEPTION 'image identity alias unavailable' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$function$;
REVOKE ALL ON FUNCTION engram.check_homewalk_image_identity() FROM PUBLIC;
CREATE TRIGGER check_homewalk_image_identity BEFORE INSERT ON engram.homewalk_image_identities
    FOR EACH ROW EXECUTE FUNCTION engram.check_homewalk_image_identity();
CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_image_identities
    FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();
CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.homewalk_image_identities
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
ALTER TABLE engram.homewalk_image_identities ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.homewalk_image_identities FORCE ROW LEVEL SECURITY;
CREATE POLICY engram_context_guard ON engram.homewalk_image_identities AS RESTRICTIVE FOR ALL
    TO engram_app,engram_readonly USING (engram.context_matches(tenant_id,site_id,purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id,site_id,purpose_scope));
CREATE POLICY engram_app_operation ON engram.homewalk_image_identities AS PERMISSIVE FOR ALL
    TO engram_app USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.homewalk_image_identities AS PERMISSIVE FOR SELECT
    TO engram_readonly USING (false);
REVOKE ALL ON engram.homewalk_image_identities FROM PUBLIC,engram_readonly;
GRANT SELECT,INSERT ON engram.homewalk_image_identities TO engram_app;
