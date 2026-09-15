SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Preserve the generic owned_by/Authority branch and its exact validator.
-- The explicit image branch records actual local grants, never Authority.
ALTER TABLE engram.memory_correction_audit
    ADD COLUMN audit_contract_version smallint NOT NULL DEFAULT 1,
    ADD COLUMN image_root_claim_id uuid,
    ADD COLUMN controller_grant_id uuid,
    ALTER COLUMN authority_id DROP NOT NULL,
    ALTER COLUMN authority_epoch DROP NOT NULL,
    DROP CONSTRAINT memory_correction_audit_authority_id_check,
    ADD CONSTRAINT memory_correction_audit_authority_id_check CHECK (
        authority_id IS NULL OR uuid_extract_version(authority_id) IS NOT DISTINCT FROM 7),
    ADD CONSTRAINT memory_correction_audit_profile_check CHECK (
        (audit_contract_version = 1 AND authority_id IS NOT NULL AND authority_epoch IS NOT NULL
            AND image_root_claim_id IS NULL AND controller_grant_id IS NULL)
        OR (audit_contract_version = 2 AND authority_id IS NULL AND authority_epoch IS NULL
            AND image_root_claim_id IS NOT NULL AND controller_grant_id IS NOT NULL
            AND evidence_edge_id IS NOT NULL)),
    ADD CONSTRAINT memory_correction_audit_image_root_check CHECK (
        image_root_claim_id IS NULL OR uuid_extract_version(image_root_claim_id) IS NOT DISTINCT FROM 7),
    ADD CONSTRAINT memory_correction_audit_controller_check CHECK (
        controller_grant_id IS NULL OR uuid_extract_version(controller_grant_id) IS NOT DISTINCT FROM 7),
    ADD CONSTRAINT memory_correction_audit_image_root_fk FOREIGN KEY (tenant_id,site_id,image_root_claim_id)
        REFERENCES engram.homewalk_image_teachings(tenant_id,site_id,claim_id),
    ADD CONSTRAINT memory_correction_audit_controller_fk FOREIGN KEY (controller_grant_id)
        REFERENCES engram.homewalk_capability_grants(grant_id);
CREATE UNIQUE INDEX memory_correction_audit_image_successor
    ON engram.memory_correction_audit(tenant_id,site_id,target_claim_id)
    WHERE audit_contract_version=2;
CREATE INDEX memory_correction_audit_image_history
    ON engram.memory_correction_audit(tenant_id,site_id,image_root_claim_id,correction_event_id)
    WHERE audit_contract_version=2;

DROP TRIGGER guard_memory_correction_audit_parents ON engram.memory_correction_audit;
CREATE TRIGGER guard_memory_correction_audit_parents
    BEFORE INSERT ON engram.memory_correction_audit FOR EACH ROW
    WHEN (NEW.audit_contract_version=1)
    EXECUTE FUNCTION engram.guard_memory_correction_audit_parents();

-- No privileged row read or empty-result fallback. Unknown visibility refuses.
CREATE FUNCTION engram.require_image_correction_audit_visibility()
RETURNS void LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog AS $function$
DECLARE relation_name text; relation_id oid; policy_count bigint; policies_match boolean;
BEGIN
    FOREACH relation_name IN ARRAY ARRAY['memory_correction_audit','claims','claim_edges'] LOOP
    relation_id := to_regclass('engram.'||relation_name);
    IF current_user <> 'engram_app' OR NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles WHERE rolname=current_user
            AND NOT rolsuper AND NOT rolbypassrls AND NOT rolinherit)
        OR NOT has_table_privilege(current_user,relation_id,'SELECT')
        OR NOT row_security_active(relation_id)
        OR NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE oid=relation_id
            AND relrowsecurity AND relforcerowsecurity)
    THEN RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505'; END IF;
    SELECT count(*), bool_and(
        (polname='engram_context_guard' AND NOT polpermissive
            AND pg_get_expr(polqual,polrelid)='engram.context_matches(tenant_id, site_id, purpose_scope)')
        OR (polname='engram_app_operation' AND polpermissive AND pg_get_expr(polqual,polrelid)='true'))
    INTO policy_count,policies_match FROM pg_catalog.pg_policy
    WHERE polrelid=relation_id AND polcmd IN ('r','*') AND EXISTS (
        SELECT 1 FROM unnest(polroles) AS policy_role WHERE CASE WHEN policy_role=0 THEN true
            ELSE pg_has_role(current_user,policy_role,'USAGE') END);
    IF policy_count<>2 OR policies_match IS DISTINCT FROM true THEN
        RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505';
    END IF;
    END LOOP;
END
$function$;

-- ponytail: one exact-scope history latch; refine only after measured contention
-- and a new proof covering old readers, absent audits and insertion snapshots.
CREATE FUNCTION engram.lock_image_teaching_history(p_tenant uuid,p_site uuid,p_purpose text,p_exclusive boolean)
RETURNS void LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog AS $function$
DECLARE key bigint;
BEGIN
    IF p_exclusive IS NULL OR p_tenant IS DISTINCT FROM engram.current_tenant_id()
        OR p_site IS DISTINCT FROM engram.current_site_id()
        OR p_purpose IS DISTINCT FROM engram.current_purpose()
        OR engram.current_actor_id() IS NULL OR p_tenant IS NULL OR p_site IS NULL
        OR p_purpose IS NULL OR p_purpose='*'
        OR current_setting('transaction_isolation')<>'read committed'
    THEN RAISE EXCEPTION 'image teaching history unavailable' USING ERRCODE='P7505'; END IF;
    key := hashtextextended('engram.image-teaching-history/v1'||chr(31)||p_tenant::text||chr(31)||p_site::text||chr(31)||p_purpose,0);
    IF p_exclusive THEN PERFORM pg_advisory_xact_lock(key);
    ELSE PERFORM pg_advisory_xact_lock_shared(key); END IF;
END
$function$;

CREATE FUNCTION engram.require_image_teaching_history(p_tenant uuid,p_site uuid,p_purpose text)
RETURNS boolean LANGUAGE plpgsql VOLATILE SECURITY INVOKER SET search_path=pg_catalog AS $function$
BEGIN
    PERFORM engram.require_image_correction_audit_visibility();
    PERFORM engram.lock_image_teaching_history(p_tenant,p_site,p_purpose,false);
    -- RLS can run before the caller's name/ID predicate. Check protocol support
    -- only for selected roots in the reader, never for unrelated scanned rows.
    -- Frozen readers reject CORRECTS in their subsequent canonical lineage read;
    -- READ COMMITTED plus this shared latch orders it after a waiting correction.
    RETURN true;
END
$function$;
CREATE POLICY homewalk_image_history_contract ON engram.homewalk_image_teachings
    AS RESTRICTIVE FOR SELECT TO engram_app
    USING (engram.require_image_teaching_history(tenant_id,site_id,purpose));

CREATE FUNCTION engram.guard_image_memory_correction_audit()
RETURNS trigger LANGUAGE plpgsql SECURITY INVOKER SET search_path=pg_catalog AS $function$
DECLARE h engram.homewalk_image_teachings%ROWTYPE; root_claim engram.claims%ROWTYPE;
    target_claim engram.claims%ROWTYPE; correcting_claim engram.claims%ROWTYPE;
BEGIN
    IF NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
        OR NEW.actor_id IS DISTINCT FROM engram.current_actor_id()
        OR engram.context_matches(NEW.tenant_id,NEW.site_id,NEW.purpose_scope) IS DISTINCT FROM true
        OR current_setting('engram.image_history_contract',true) IS DISTINCT FROM 'engram.homewalk-image-teaching-history/v1'
    THEN RAISE EXCEPTION 'image correction prerequisites unavailable' USING ERRCODE='23514'; END IF;
    PERFORM engram.lock_image_teaching_history(NEW.tenant_id,NEW.site_id,NEW.purpose_scope[1],true);
    PERFORM engram.require_image_correction_audit_visibility();
    SELECT * INTO h FROM engram.homewalk_image_teachings
        WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.image_root_claim_id)
            AND purpose_scope=NEW.purpose_scope;
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction root unavailable' USING ERRCODE='23514'; END IF;
    SELECT e.content_hash INTO NEW.event_content_sha256
    FROM engram.events e JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id)
    JOIN engram.homewalk_source_admissions s USING(tenant_id,site_id,event_id)
    JOIN engram.homewalk_capability_grants g ON g.grant_id=s.grant_id
    JOIN engram.homewalk_capability_grants controller ON controller.grant_id=NEW.controller_grant_id
    JOIN engram.events original ON (original.tenant_id,original.site_id,original.event_id)=
        (h.tenant_id,h.site_id,h.assertion_event_id)
    JOIN engram.homewalk_imports i ON (i.tenant_id,i.site_id,i.import_id)=
        (h.tenant_id,h.site_id,h.source_import_id)
    WHERE (e.tenant_id,e.site_id,e.event_id)=(NEW.tenant_id,NEW.site_id,NEW.correction_event_id)
        AND e.event_type='engram.homewalk.human.image.teaching.corrected'
        AND e.schema_version='homewalk-human-image-correction-v1'
        AND a.payload_type_url='type.googleapis.com/engram.v1.HomewalkHumanImageCorrection'
        AND substring(a.schema_receipt FROM 98 FOR 32)=decode('74bd026b2ce85120c5167633f2b7dd0dfdb384bee45280a262dec90aafa431ca','hex')
        AND substring(a.schema_receipt FROM 130 FOR 32)=decode('c0ba2873c922596bce9c0ad3f70230f0a82029a35e2196f26b65442152772d2b','hex')
        AND a.purpose_scope=NEW.purpose_scope AND e.purpose_scope=NEW.purpose_scope
        AND e.trace_id IS NOT DISTINCT FROM NEW.trace_id AND e.privacy_class=original.privacy_class
        AND e.source_actor_id=NEW.actor_id AND original.source_actor_id=NEW.actor_id
        AND s.profile_sha256=h.profile_sha256 AND s.producer_namespace=h.producer_namespace
        AND s.purpose=h.purpose AND s.wire_sha256=public.digest(a.protobuf,'sha256')
        AND (g.tenant_id,g.site_id,g.purpose,g.profile_sha256,g.producer_namespace)=
            (h.tenant_id,h.site_id,h.purpose,h.profile_sha256,h.producer_namespace)
        AND g.actor_id=NEW.actor_id AND g.source_role='HUMAN' AND g.capability_kind='REVIEW'
        AND g.issued_at<=clock_timestamp() AND g.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations v WHERE v.grant_id=g.grant_id)
        AND (controller.tenant_id,controller.site_id,controller.purpose,controller.profile_sha256,controller.producer_namespace)=
            (h.tenant_id,h.site_id,h.purpose,h.profile_sha256,h.producer_namespace)
        AND controller.source_role IN ('HUMAN','BRIDGE') AND controller.capability_kind='IMPORT'
        AND controller.issued_at<=clock_timestamp() AND controller.expires_at>clock_timestamp()
        AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations v WHERE v.grant_id=controller.grant_id)
        AND i.contract_version='engram.homewalk-source-import/v2'
        AND i.purpose=h.purpose AND i.profile_sha256=h.profile_sha256 AND i.producer_namespace=h.producer_namespace
        AND i.request_sha256=h.source_import_request_sha256;
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction source unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO root_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,h.claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO target_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.target_claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    SELECT * INTO correcting_claim FROM engram.claims WHERE (tenant_id,site_id,claim_id)=(NEW.tenant_id,NEW.site_id,NEW.new_claim_id);
    IF NOT FOUND THEN RAISE EXCEPTION 'image correction Claim unavailable' USING ERRCODE='23514'; END IF;
    IF NEW.target_claim_id<>h.claim_id AND NOT EXISTS (
        SELECT 1 FROM engram.memory_correction_audit WHERE tenant_id=NEW.tenant_id AND site_id=NEW.site_id
            AND audit_contract_version=2 AND image_root_claim_id=h.claim_id AND new_claim_id=NEW.target_claim_id)
    THEN RAISE EXCEPTION 'image correction target unavailable' USING ERRCODE='23514'; END IF;
    IF root_claim.source_event_id<>h.assertion_event_id OR root_claim.subject_entity_id<>h.object_entity_id
        OR root_claim.object_entity_id<>h.place_entity_id OR root_claim.proposer_version<>'engram.human-image-normal-location-claim/v1'
        OR correcting_claim.proposer_version<>'engram.human-image-normal-location-correction/v1'
        OR correcting_claim.source_event_id<>NEW.correction_event_id
        OR correcting_claim.object_entity_id IS NOT DISTINCT FROM target_claim.object_entity_id
        OR correcting_claim.object_entity_id IS NULL OR correcting_claim.unit IS NOT NULL
        OR target_claim.object_entity_id IS NULL OR target_claim.unit IS NOT NULL
        OR root_claim.claim_contract_version<>1 OR root_claim.predicate<>'normal_location'
        OR root_claim.value_kind<>'ENTITY' OR root_claim.subject_entity_id<>h.object_entity_id
        OR root_claim.proposer_type<>'HUMAN' OR root_claim.status<>'PROPOSED' OR root_claim.proposed_by_actor_id<>NEW.actor_id
        OR root_claim.authority_id IS NOT NULL OR root_claim.authority_epoch IS NOT NULL
        OR target_claim.claim_contract_version<>1 OR target_claim.predicate<>'normal_location'
        OR target_claim.value_kind<>'ENTITY' OR target_claim.subject_entity_id<>h.object_entity_id
        OR target_claim.proposer_type<>'HUMAN' OR target_claim.status<>'PROPOSED' OR target_claim.proposed_by_actor_id<>NEW.actor_id
        OR target_claim.authority_id IS NOT NULL OR target_claim.authority_epoch IS NOT NULL
        OR correcting_claim.claim_contract_version<>1 OR correcting_claim.predicate<>'normal_location'
        OR correcting_claim.value_kind<>'ENTITY' OR correcting_claim.subject_entity_id<>h.object_entity_id
        OR correcting_claim.proposer_type<>'HUMAN' OR correcting_claim.status<>'PROPOSED' OR correcting_claim.proposed_by_actor_id<>NEW.actor_id
        OR correcting_claim.authority_id IS NOT NULL OR correcting_claim.authority_epoch IS NOT NULL
        OR target_claim.organization_scope_id IS DISTINCT FROM root_claim.organization_scope_id
        OR target_claim.household_scope_id IS DISTINCT FROM root_claim.household_scope_id
        OR target_claim.user_scope_id IS DISTINCT FROM root_claim.user_scope_id
        OR target_claim.robot_scope_id IS DISTINCT FROM root_claim.robot_scope_id
        OR target_claim.task_scope_id IS DISTINCT FROM root_claim.task_scope_id
        OR target_claim.purpose_scope IS DISTINCT FROM root_claim.purpose_scope
        OR target_claim.scope_time IS DISTINCT FROM root_claim.scope_time
        OR target_claim.scope_valid_from_seconds IS DISTINCT FROM root_claim.scope_valid_from_seconds
        OR target_claim.scope_valid_from_nanos IS DISTINCT FROM root_claim.scope_valid_from_nanos
        OR target_claim.scope_valid_until_seconds IS DISTINCT FROM root_claim.scope_valid_until_seconds
        OR target_claim.scope_valid_until_nanos IS DISTINCT FROM root_claim.scope_valid_until_nanos
        OR target_claim.visibility_groups IS DISTINCT FROM root_claim.visibility_groups
        OR target_claim.privacy_class IS DISTINCT FROM root_claim.privacy_class
        OR target_claim.valid_from_seconds IS DISTINCT FROM root_claim.valid_from_seconds
        OR target_claim.valid_from_nanos IS DISTINCT FROM root_claim.valid_from_nanos
        OR target_claim.valid_until_seconds IS DISTINCT FROM root_claim.valid_until_seconds
        OR target_claim.valid_until_nanos IS DISTINCT FROM root_claim.valid_until_nanos
        OR correcting_claim.organization_scope_id IS DISTINCT FROM root_claim.organization_scope_id
        OR correcting_claim.household_scope_id IS DISTINCT FROM root_claim.household_scope_id
        OR correcting_claim.user_scope_id IS DISTINCT FROM root_claim.user_scope_id
        OR correcting_claim.robot_scope_id IS DISTINCT FROM root_claim.robot_scope_id
        OR correcting_claim.task_scope_id IS DISTINCT FROM root_claim.task_scope_id
        OR correcting_claim.purpose_scope IS DISTINCT FROM root_claim.purpose_scope
        OR correcting_claim.scope_time IS DISTINCT FROM root_claim.scope_time
        OR correcting_claim.scope_valid_from_seconds IS DISTINCT FROM root_claim.scope_valid_from_seconds
        OR correcting_claim.scope_valid_from_nanos IS DISTINCT FROM root_claim.scope_valid_from_nanos
        OR correcting_claim.scope_valid_until_seconds IS DISTINCT FROM root_claim.scope_valid_until_seconds
        OR correcting_claim.scope_valid_until_nanos IS DISTINCT FROM root_claim.scope_valid_until_nanos
        OR correcting_claim.visibility_groups IS DISTINCT FROM root_claim.visibility_groups
        OR correcting_claim.privacy_class IS DISTINCT FROM root_claim.privacy_class
        OR correcting_claim.valid_from_seconds IS DISTINCT FROM root_claim.valid_from_seconds
        OR correcting_claim.valid_from_nanos IS DISTINCT FROM root_claim.valid_from_nanos
        OR correcting_claim.valid_until_seconds IS DISTINCT FROM root_claim.valid_until_seconds
        OR correcting_claim.valid_until_nanos IS DISTINCT FROM root_claim.valid_until_nanos
        OR root_claim.purpose_scope<>NEW.purpose_scope
    THEN RAISE EXCEPTION 'image correction Claim invariant violation' USING ERRCODE='23514'; END IF;
    IF NOT EXISTS (
        SELECT 1 FROM engram.entities o JOIN engram.entities p USING(tenant_id,site_id)
        WHERE (o.tenant_id,o.site_id,o.entity_id,p.entity_id)=
            (h.tenant_id,h.site_id,h.object_entity_id,correcting_claim.object_entity_id)
            AND o.entity_type='OBJECT_INSTANCE' AND p.entity_type='PLACE'
            AND o.status='ACTIVE' AND p.status='ACTIVE'
            AND o.merge_target_entity_id IS NULL AND p.merge_target_entity_id IS NULL
            AND o.purpose_scope=NEW.purpose_scope AND p.purpose_scope=NEW.purpose_scope
            AND o.privacy_scope=h.entity_privacy_scope AND p.privacy_scope=h.entity_privacy_scope)
        OR NOT EXISTS (SELECT 1 FROM engram.claim_edges edge
            WHERE (edge.tenant_id,edge.site_id,edge.edge_id)=(NEW.tenant_id,NEW.site_id,NEW.corrects_edge_id)
                AND edge.claim_edge_contract_version=1 AND edge.edge_kind='CORRECTS'
                AND edge.from_claim_id=NEW.new_claim_id AND edge.to_claim_id=NEW.target_claim_id
                AND edge.source_event_id=NEW.correction_event_id AND edge.proposed_by_actor_id=NEW.actor_id
                AND edge.purpose_scope=NEW.purpose_scope AND edge.authority_id IS NULL AND edge.authority_epoch IS NULL)
        OR NOT EXISTS (SELECT 1 FROM engram.claim_edges edge
            WHERE (edge.tenant_id,edge.site_id,edge.edge_id)=(NEW.tenant_id,NEW.site_id,NEW.evidence_edge_id)
                AND edge.claim_edge_contract_version=1 AND edge.edge_kind='DERIVED_FROM'
                AND edge.from_claim_id=NEW.new_claim_id AND edge.to_claim_id IS NULL
                AND edge.target_event_id=h.source_event_id AND edge.target_evidence_reference_ordinal=h.reference_ordinal
                AND edge.source_event_id=NEW.correction_event_id AND edge.proposed_by_actor_id=NEW.actor_id
                AND edge.purpose_scope=NEW.purpose_scope AND edge.authority_id IS NULL AND edge.authority_epoch IS NULL)
        OR NOT EXISTS (SELECT 1 FROM engram.homewalk_identity_evidence e
            WHERE (e.tenant_id,e.site_id,e.purpose,e.source_event_id,e.reference_ordinal,e.evidence_segment_id)=
                (h.tenant_id,h.site_id,h.purpose,h.source_event_id,h.reference_ordinal,h.evidence_segment_id))
    THEN RAISE EXCEPTION 'image correction lineage unavailable' USING ERRCODE='23514'; END IF;
    NEW.accepted_at := clock_timestamp();
    RETURN NEW;
END
$function$;
CREATE TRIGGER guard_image_memory_correction_audit BEFORE INSERT ON engram.memory_correction_audit
    FOR EACH ROW WHEN (NEW.audit_contract_version=2)
    EXECUTE FUNCTION engram.guard_image_memory_correction_audit();

CREATE FUNCTION engram.append_image_memory_correction_audit(
    p_event uuid,p_tenant uuid,p_site uuid,p_target uuid,p_new uuid,p_corrects uuid,
    p_evidence uuid,p_actor uuid,p_trace bytea,p_purposes text[],p_root uuid,p_controller uuid)
RETURNS TABLE (correction_event_id uuid) LANGUAGE sql SECURITY INVOKER SET search_path=pg_catalog AS $function$
    INSERT INTO engram.memory_correction_audit AS inserted (
        correction_event_id,tenant_id,site_id,target_claim_id,new_claim_id,corrects_edge_id,
        evidence_edge_id,actor_id,authority_id,authority_epoch,trace_id,purpose_scope,
        audit_contract_version,image_root_claim_id,controller_grant_id)
    SELECT p_event,p_tenant,p_site,p_target,p_new,p_corrects,p_evidence,p_actor,NULL,NULL,p_trace,p_purposes,2,p_root,p_controller
    WHERE engram.context_matches(p_tenant,p_site,p_purposes)
    ON CONFLICT DO NOTHING RETURNING inserted.correction_event_id
$function$;
REVOKE ALL ON FUNCTION engram.require_image_correction_audit_visibility() FROM PUBLIC,engram_readonly;
REVOKE ALL ON FUNCTION engram.lock_image_teaching_history(uuid,uuid,text,boolean) FROM PUBLIC,engram_readonly;
REVOKE ALL ON FUNCTION engram.require_image_teaching_history(uuid,uuid,text) FROM PUBLIC,engram_readonly;
REVOKE ALL ON FUNCTION engram.guard_image_memory_correction_audit() FROM PUBLIC,engram_app,engram_readonly;
REVOKE ALL ON FUNCTION engram.append_image_memory_correction_audit(uuid,uuid,uuid,uuid,uuid,uuid,uuid,uuid,bytea,text[],uuid,uuid)
    FROM PUBLIC,engram_readonly;
GRANT EXECUTE ON FUNCTION engram.require_image_correction_audit_visibility(),
    engram.lock_image_teaching_history(uuid,uuid,text,boolean),
    engram.require_image_teaching_history(uuid,uuid,text),
    engram.append_image_memory_correction_audit(uuid,uuid,uuid,uuid,uuid,uuid,uuid,uuid,bytea,text[],uuid,uuid) TO engram_app;
GRANT INSERT (audit_contract_version,image_root_claim_id,controller_grant_id) ON engram.memory_correction_audit TO engram_app;
