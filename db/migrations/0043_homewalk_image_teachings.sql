SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Explicit HUMAN image decisions have no candidate/hypothesis identity row.
-- This append-only index binds the once-allocated canonical effects to their
-- original signed decision, source-only import and normalized evidence selector.
CREATE TABLE engram.homewalk_image_teachings (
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
    object_entity_id uuid NOT NULL,
    place_entity_id uuid NOT NULL CHECK (place_entity_id <> object_entity_id),
    object_alias_id uuid,
    place_alias_id uuid,
    claim_id uuid NOT NULL,
    entity_privacy_scope text[] NOT NULL CHECK (engram.bounded_unique_ascii_tokens(entity_privacy_scope,256,256)),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id,site_id,purpose,assertion_event_id),
    UNIQUE (tenant_id,site_id,claim_id),
    FOREIGN KEY (tenant_id,site_id,assertion_event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id),
    FOREIGN KEY (tenant_id,site_id,producer_namespace,purpose,source_import_id)
        REFERENCES engram.homewalk_imports(tenant_id,site_id,producer_namespace,purpose,import_id),
    FOREIGN KEY (tenant_id,site_id,purpose,source_event_id,reference_ordinal)
        REFERENCES engram.homewalk_identity_evidence(tenant_id,site_id,purpose,source_event_id,reference_ordinal),
    FOREIGN KEY (tenant_id,site_id,evidence_segment_id) REFERENCES engram.homewalk_identity_evidence(tenant_id,site_id,evidence_segment_id),
    FOREIGN KEY (tenant_id,site_id,object_entity_id) REFERENCES engram.entities(tenant_id,site_id,entity_id),
    FOREIGN KEY (tenant_id,site_id,place_entity_id) REFERENCES engram.entities(tenant_id,site_id,entity_id),
    FOREIGN KEY (tenant_id,site_id,object_alias_id) REFERENCES engram.entity_aliases(tenant_id,site_id,alias_id),
    FOREIGN KEY (tenant_id,site_id,place_alias_id) REFERENCES engram.entity_aliases(tenant_id,site_id,alias_id),
    FOREIGN KEY (tenant_id,site_id,claim_id) REFERENCES engram.claims(tenant_id,site_id,claim_id),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose],1,256) AND purpose <> '*'),
    CHECK (isfinite(recorded_at))
);
CREATE INDEX homewalk_image_teachings_object ON engram.homewalk_image_teachings
    (tenant_id,site_id,purpose,object_entity_id,assertion_event_id);

CREATE FUNCTION engram.check_homewalk_image_teaching()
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
          AND i.contract_version='engram.homewalk-source-import/v1'
          AND i.purpose=NEW.purpose AND i.profile_sha256=NEW.profile_sha256
          AND i.producer_namespace=NEW.producer_namespace
          AND i.request_sha256=NEW.source_import_request_sha256
          AND a.purpose=NEW.purpose AND a.profile_sha256=NEW.profile_sha256
          AND a.producer_namespace=NEW.producer_namespace AND a.wire_sha256=NEW.assertion_wire_sha256
          AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
          AND e.event_type='engram.homewalk.human.image.teaching.asserted'
          AND e.schema_version='homewalk-human-image-teaching-v1'
          AND e.source_actor_id=g.actor_id
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.homewalk_identity_evidence h
        WHERE (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id)=
            (NEW.tenant_id,NEW.site_id,NEW.purpose,NEW.source_event_id,NEW.reference_ordinal,NEW.evidence_segment_id)
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.entities o JOIN engram.entities p USING(tenant_id,site_id)
        WHERE (o.tenant_id,o.site_id,o.entity_id,p.entity_id)=
            (NEW.tenant_id,NEW.site_id,NEW.object_entity_id,NEW.place_entity_id)
          AND o.entity_type='OBJECT_INSTANCE' AND p.entity_type='PLACE'
          AND o.status='ACTIVE' AND p.status='ACTIVE'
          AND o.purpose_scope=NEW.purpose_scope AND p.purpose_scope=NEW.purpose_scope
          AND o.privacy_scope=NEW.entity_privacy_scope AND p.privacy_scope=NEW.entity_privacy_scope
    ) OR NOT EXISTS (
        SELECT 1 FROM engram.claims c WHERE (c.tenant_id,c.site_id,c.claim_id,c.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.claim_id,NEW.assertion_event_id)
          AND c.subject_entity_id=NEW.object_entity_id AND c.object_entity_id=NEW.place_entity_id
          AND c.predicate='normal_location' AND c.proposer_type='HUMAN' AND c.status='PROPOSED'
          AND c.proposer_version='engram.human-image-normal-location-claim/v1'
          AND c.purpose_scope=NEW.purpose_scope
    ) THEN
        RAISE EXCEPTION 'image teaching prerequisites unavailable' USING ERRCODE='23514';
    END IF;
    IF (NEW.object_alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.object_alias_id,NEW.object_entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    )) OR (NEW.place_alias_id IS NOT NULL AND NOT EXISTS (
        SELECT 1 FROM engram.entity_aliases a WHERE (a.tenant_id,a.site_id,a.alias_id,a.entity_id,a.source_event_id)=
            (NEW.tenant_id,NEW.site_id,NEW.place_alias_id,NEW.place_entity_id,NEW.assertion_event_id)
          AND a.alias_kind='NAME' AND a.version=1 AND a.purpose_scope=NEW.purpose_scope
    )) THEN
        RAISE EXCEPTION 'image teaching aliases unavailable' USING ERRCODE='23514';
    END IF;
    RETURN NEW;
END
$function$;
REVOKE ALL ON FUNCTION engram.check_homewalk_image_teaching() FROM PUBLIC;
CREATE TRIGGER check_homewalk_image_teaching BEFORE INSERT ON engram.homewalk_image_teachings
    FOR EACH ROW EXECUTE FUNCTION engram.check_homewalk_image_teaching();
CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.homewalk_image_teachings
    FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at();
CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.homewalk_image_teachings
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
ALTER TABLE engram.homewalk_image_teachings ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.homewalk_image_teachings FORCE ROW LEVEL SECURITY;
CREATE POLICY engram_context_guard ON engram.homewalk_image_teachings AS RESTRICTIVE FOR ALL
    TO engram_app,engram_readonly USING (engram.context_matches(tenant_id,site_id,purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id,site_id,purpose_scope));
CREATE POLICY engram_app_operation ON engram.homewalk_image_teachings AS PERMISSIVE FOR ALL
    TO engram_app USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.homewalk_image_teachings AS PERMISSIVE FOR SELECT
    TO engram_readonly USING (false);
REVOKE ALL ON engram.homewalk_image_teachings FROM PUBLIC,engram_readonly;
GRANT SELECT,INSERT ON engram.homewalk_image_teachings TO engram_app;
