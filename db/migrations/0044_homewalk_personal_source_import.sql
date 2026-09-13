SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Explicit approved personal source-import/v2. Previous participant requirements
-- and hash domains remain intact. This allowlist grants no current source access.
ALTER TABLE engram.homewalk_imports
    DROP CONSTRAINT homewalk_imports_contract_version_check,
    ADD CONSTRAINT homewalk_imports_contract_version_check CHECK (contract_version IN (
        'engram.homewalk-import/v1', 'engram.homewalk-import/v2',
        'engram.homewalk-source-import/v1', 'engram.homewalk-source-import/v2')),
    DROP CONSTRAINT homewalk_imports_request_digest_check,
    ADD CONSTRAINT homewalk_imports_request_digest_check CHECK (
        request_sha256 = public.digest(
            decode(CASE contract_version
                WHEN 'engram.homewalk-import/v1' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563100'
                WHEN 'engram.homewalk-import/v2' THEN '454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563200'
                WHEN 'engram.homewalk-source-import/v1' THEN '454e4752414d00484f4d4557414c4b5f534f555243455f494d504f52545f5245515545535400563100'
                WHEN 'engram.homewalk-source-import/v2' THEN '454e4752414d00484f4d4557414c4b5f534f555243455f494d504f52545f5245515545535400563200'
            END, 'hex') || request_wire, 'sha256'));

-- Preserve every HUMAN, source/evidence, Entity and PROPOSED Claim prerequisite.
CREATE OR REPLACE FUNCTION engram.check_homewalk_image_teaching()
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
          AND i.contract_version IN ('engram.homewalk-source-import/v1', 'engram.homewalk-source-import/v2')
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
