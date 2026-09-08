SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Refusal only: generic starter validator receipts never qualify Homewalk.
-- This does not grant a projection permit or change any validator/hash meaning.
-- Owner-only metadata access prevents a hidden ancestry row from becoming an
-- absent-row legacy fallback. Application SELECT policies are unchanged.
DO $policies$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['claims', 'claim_edges', 'events',
        'event_admission_records', 'event_projection_outbox', 'homewalk_source_admissions',
        'homewalk_capability_grants', 'site_event_local_policy']
    LOOP
        EXECUTE format('CREATE POLICY homewalk_projection_origin_owner ON engram.%I '
            'FOR SELECT TO engram_owner USING (tenant_id = engram.current_tenant_id() '
            'AND site_id = engram.current_site_id())', table_name);
    END LOOP;
END
$policies$;

-- Accepted canonical Claims/Edges have one exact purpose (0011/0013).
-- Under the accepted context-only SELECT policies all compatible lineage is
-- enumerable. An unknown policy cannot turn a hidden edge into absent ancestry.
-- Catalog text is deparsed with a pinned search path, not an OID-dependent hash.
CREATE FUNCTION engram.require_generic_projection_visibility()
RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog AS $function$
DECLARE table_name text; relation_id oid; policy_count bigint; policies_match boolean;
BEGIN
    IF current_user NOT IN ('engram_app','engram_readonly') OR NOT EXISTS (
        SELECT 1 FROM pg_catalog.pg_roles WHERE rolname = current_user
          AND NOT rolsuper AND NOT rolbypassrls AND NOT rolinherit
    ) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    FOREACH table_name IN ARRAY ARRAY['claims','claim_edges','events','event_admission_records',
        'event_projection_outbox','site_event_local_policy','homewalk_source_admissions',
        'homewalk_capability_grants','beliefs_current','belief_history','belief_history_claims',
        'belief_history_replay_claims','belief_history_replay_claim_edges','belief_history_replay_validators']
    LOOP
        relation_id := to_regclass(format('engram.%I',table_name));
        IF relation_id IS NULL OR NOT has_table_privilege(current_user,relation_id,'SELECT')
            OR NOT row_security_active(relation_id)
            OR NOT EXISTS (SELECT 1 FROM pg_catalog.pg_class WHERE oid = relation_id
                AND relrowsecurity AND relforcerowsecurity) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        SELECT count(*), bool_and(
            (policy.polname = 'engram_context_guard' AND NOT policy.polpermissive
                AND pg_get_expr(policy.polqual,policy.polrelid)
                    = 'engram.context_matches(tenant_id, site_id, purpose_scope)')
            OR (policy.polname = current_user || '_operation' AND policy.polpermissive
                AND pg_get_expr(policy.polqual,policy.polrelid) = 'true'))
        INTO policy_count, policies_match FROM pg_catalog.pg_policy AS policy
        WHERE policy.polrelid = relation_id AND policy.polcmd IN ('r','*')
          AND EXISTS (SELECT 1 FROM unnest(policy.polroles) AS policy_role
              WHERE CASE WHEN policy_role = 0 THEN true
                    ELSE pg_has_role(current_user,policy_role,'USAGE') END);
        IF policy_count <> 2 OR policies_match IS DISTINCT FROM true THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
    END LOOP;
END
$function$;
REVOKE ALL ON FUNCTION engram.require_generic_projection_visibility() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.require_generic_projection_visibility() TO engram_app, engram_readonly;

-- Invoker-only helper: no access beyond the caller's existing Event SELECT.
CREATE FUNCTION engram.require_generic_projection_event(event_id_to_check uuid,
    tenant_to_check uuid, site_to_check uuid, purpose_to_check text,
    historical_claim_id uuid DEFAULT NULL)
RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog AS $function$
DECLARE source_type text; source_purposes text[]; admission_purposes text[];
    source_actor uuid; source_recorded_at timestamptz; source_wire bytea; source_policy bytea;
BEGIN
    SELECT event.event_type, event.purpose_scope, admission.purpose_scope,
        event.source_actor_id, admission_clock.enqueued_at, admission.protobuf, policy.exact_policy
    INTO source_type, source_purposes, admission_purposes, source_actor,
        source_recorded_at, source_wire, source_policy
    FROM engram.events AS event
    LEFT JOIN engram.event_admission_records AS admission
      ON admission.tenant_id = event.tenant_id AND admission.site_id = event.site_id
     AND admission.event_id = event.event_id
    LEFT JOIN engram.site_event_local_policy AS policy ON policy.tenant_id = admission.tenant_id
      AND policy.site_id = admission.site_id AND policy.policy_snapshot_sha256 = admission.policy_snapshot_sha256
    LEFT JOIN engram.event_projection_outbox AS admission_clock
      ON admission_clock.tenant_id = admission.tenant_id AND admission_clock.site_id = admission.site_id
     AND admission_clock.event_id = admission.event_id
    WHERE event.tenant_id = tenant_to_check AND event.site_id = site_to_check
      AND event.event_id = event_id_to_check;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF NOT ('*' = ANY(source_purposes) OR purpose_to_check = ANY(source_purposes)) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF source_wire IS NULL THEN
        -- Historical compatibility only, never a modern admission/qualification
        -- receipt. The caller cannot assert age: an immutable actual v0 Claim
        -- must already bind this exact source. New v0 writes are forbidden by 0011.
        IF NOT EXISTS (SELECT 1 FROM engram.claims AS old_claim
            WHERE old_claim.tenant_id = tenant_to_check AND old_claim.site_id = site_to_check
              AND old_claim.claim_id = historical_claim_id AND old_claim.claim_contract_version = 0
              AND old_claim.source_event_id = event_id_to_check
              AND engram.context_matches(old_claim.tenant_id,old_claim.site_id,old_claim.purpose_scope))
            OR starts_with(source_type,'engram.homewalk.')
            OR EXISTS (SELECT 1 FROM engram.homewalk_source_admissions AS native
                WHERE native.tenant_id = tenant_to_check AND native.site_id = site_to_check
                  AND native.event_id = event_id_to_check)
            OR EXISTS (SELECT 1 FROM engram.homewalk_capability_grants AS capability
                WHERE capability.tenant_id = tenant_to_check AND capability.site_id = site_to_check
                  AND capability.actor_id = source_actor AND capability.source_role = 'CAPTURE') THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        RETURN;
    END IF;
    IF source_policy IS NULL OR source_recorded_at IS NULL
        OR NOT ('*' = ANY(admission_purposes) OR purpose_to_check = ANY(admission_purposes)) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF starts_with(source_type, 'engram.homewalk.') OR EXISTS (
        SELECT 1 FROM engram.homewalk_source_admissions AS native
        JOIN engram.homewalk_capability_grants AS capability
          ON capability.tenant_id = native.tenant_id AND capability.site_id = native.site_id
         AND capability.grant_id = native.grant_id AND capability.purpose = native.purpose
         AND capability.profile_sha256 = native.profile_sha256
         AND capability.producer_namespace = native.producer_namespace
        WHERE native.tenant_id = tenant_to_check AND native.site_id = site_to_check
          AND native.event_id = event_id_to_check AND native.wire_sha256 = public.digest(source_wire,'sha256')
          AND capability.actor_id = source_actor
    ) THEN
        RAISE EXCEPTION 'generic projection requires source qualification' USING ERRCODE = 'P7501';
    END IF;
    -- This is ambiguity, not a claim that generic evidence was Homewalk-admitted.
    -- Historical grants are provenance: expiration/revocation cannot erase them.
    IF source_type = 'engram.evidence.image.observed' AND (
        source_purposes <> ARRAY[purpose_to_check] OR admission_purposes <> ARRAY[purpose_to_check]
        OR EXISTS (SELECT 1 FROM engram.homewalk_capability_grants AS capability
            WHERE capability.tenant_id = tenant_to_check AND capability.site_id = site_to_check
              AND capability.actor_id = source_actor AND capability.source_role = 'CAPTURE'
              AND capability.issued_at <= source_recorded_at)
        OR EXISTS (SELECT 1 FROM jsonb_array_elements(convert_from(source_policy,'UTF8')::jsonb -> 'sources') AS registration,
            jsonb_array_elements_text(registration -> 'allowed_event_types') AS registered_type
            WHERE registration ->> 'tenant_id' = replace(tenant_to_check::text,'-','')
              AND registration ->> 'site_id' = replace(site_to_check::text,'-','')
              AND registration ->> 'source_actor_id' = replace(source_actor::text,'-','')
              AND starts_with(registered_type,'engram.homewalk.'))
    ) THEN
        RAISE EXCEPTION 'generic projection source origin is ambiguous' USING ERRCODE = 'P7502';
    END IF;
END
$function$;
REVOKE ALL ON FUNCTION engram.require_generic_projection_event(uuid,uuid,uuid,text,uuid)
    FROM PUBLIC, engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.require_generic_projection_event(uuid,uuid,uuid,text,uuid)
    TO engram_app, engram_readonly;

CREATE FUNCTION engram.require_generic_projection_sources(anchor_id uuid)
RETURNS void
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    anchor engram.claims%ROWTYPE;
    candidate engram.claims%ROWTYPE;
    relation engram.claim_edges%ROWTYPE;
    queue uuid[];
    visited uuid[] := ARRAY[]::uuid[];
    visited_edges uuid[] := ARRAY[]::uuid[];
    next_claim uuid;
    related_claim uuid;
BEGIN
    IF current_user <> 'engram_owner' THEN
        PERFORM engram.require_generic_projection_visibility();
    END IF;
    SELECT entry.* INTO anchor FROM engram.claims AS entry
    WHERE entry.claim_id = anchor_id
      AND engram.context_matches(entry.tenant_id, entry.site_id, entry.purpose_scope);
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    -- The whole key is classified, including Claims not selected as support.
    IF current_user <> 'engram_owner' AND anchor.claim_contract_version = 0
        AND anchor.purpose_scope <> ARRAY[engram.current_purpose()] THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    SELECT array_agg(bounded.claim_id ORDER BY bounded.claim_id) INTO queue FROM (
        SELECT claim.claim_id FROM engram.claims AS claim
        WHERE claim.tenant_id = anchor.tenant_id AND claim.site_id = anchor.site_id
          AND claim.subject_entity_id = anchor.subject_entity_id AND claim.predicate = anchor.predicate
          AND ((anchor.claim_contract_version = 0 AND
                ('*' = ANY(anchor.purpose_scope) OR claim.purpose_scope <@ anchor.purpose_scope))
            OR (claim.claim_contract_version = 1 AND ROW(claim.organization_scope_id,claim.household_scope_id,claim.user_scope_id,
            claim.robot_scope_id,claim.task_scope_id,claim.purpose_scope,
            claim.scope_valid_from_seconds,claim.scope_valid_from_nanos,
            claim.scope_valid_until_seconds,claim.scope_valid_until_nanos,
            claim.visibility_groups,claim.privacy_class)
          IS NOT DISTINCT FROM ROW(anchor.organization_scope_id,anchor.household_scope_id,
            anchor.user_scope_id,anchor.robot_scope_id,anchor.task_scope_id,anchor.purpose_scope,
            anchor.scope_valid_from_seconds,anchor.scope_valid_from_nanos,
            anchor.scope_valid_until_seconds,anchor.scope_valid_until_nanos,
            anchor.visibility_groups,anchor.privacy_class)))
        ORDER BY claim.claim_id LIMIT 257
    ) AS bounded;
    IF cardinality(queue) > 256 THEN
        RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
    END IF;
    WHILE cardinality(queue) > 0 LOOP
        next_claim := queue[1]; queue := queue[2:];
        IF next_claim = ANY(visited) THEN CONTINUE; END IF;
        visited := array_append(visited, next_claim);
        IF cardinality(visited) > 256 THEN
            RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
        END IF;
        SELECT claim.* INTO candidate FROM engram.claims AS claim
        WHERE claim.tenant_id = anchor.tenant_id AND claim.site_id = anchor.site_id
          AND claim.claim_id = next_claim;
        IF NOT FOUND OR NOT engram.context_matches(candidate.tenant_id,candidate.site_id,candidate.purpose_scope) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_event(candidate.source_event_id,
            anchor.tenant_id,anchor.site_id,engram.current_purpose(),
            CASE WHEN candidate.claim_contract_version = 0 THEN candidate.claim_id ELSE NULL END);
        FOR relation IN SELECT edge.* FROM engram.claim_edges AS edge
            WHERE edge.tenant_id = anchor.tenant_id AND edge.site_id = anchor.site_id
              AND ((edge.from_claim_id = next_claim AND
                  (edge.to_claim_id IS NULL OR edge.edge_kind <> 'SUPPORTS'))
                OR (edge.to_claim_id = next_claim AND edge.edge_kind IN
                    ('SUPPORTS','CONTRADICTS','SAME_PROPOSITION_AS')))
            ORDER BY edge.edge_id LIMIT 1025
        LOOP
            IF relation.claim_edge_contract_version <> 1 OR relation.edge_id IS NULL
                OR NOT engram.context_matches(relation.tenant_id,relation.site_id,relation.purpose_scope) THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            IF relation.edge_id = ANY(visited_edges) THEN CONTINUE; END IF;
            visited_edges := array_append(visited_edges, relation.edge_id);
            IF cardinality(visited_edges) > 1024 THEN
                RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
            END IF;
            PERFORM engram.require_generic_projection_event(relation.source_event_id,
                anchor.tenant_id,anchor.site_id,engram.current_purpose());
            IF relation.target_event_id IS NOT NULL THEN
                PERFORM engram.require_generic_projection_event(relation.target_event_id,
                    anchor.tenant_id,anchor.site_id,engram.current_purpose());
            ELSE
                related_claim := CASE WHEN relation.from_claim_id = next_claim
                    THEN relation.to_claim_id ELSE relation.from_claim_id END;
                IF NOT related_claim = ANY(visited) AND NOT related_claim = ANY(queue) THEN
                    queue := array_append(queue,related_claim);
                    IF cardinality(visited) + cardinality(queue) > 256 THEN
                        RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
                    END IF;
                END IF;
            END IF;
        END LOOP;
    END LOOP;
END
$function$;
REVOKE ALL ON FUNCTION engram.require_generic_projection_sources(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION engram.require_generic_projection_sources(uuid) TO engram_app, engram_readonly;

-- Trigger-only privileged enforcement: app SQL cannot choose a hidden anchor
-- to query. The entry is a real scoped persistence row, and every refusal is
-- deliberately indistinguishable at this privileged boundary.
CREATE FUNCTION engram.guard_generic_projection_sources()
RETURNS trigger LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog AS $function$
DECLARE effect record; anchor_id uuid; anchors_seen integer := 0; relation engram.claim_edges%ROWTYPE;
BEGIN
    IF TG_OP = 'DELETE' THEN effect := OLD; ELSE effect := NEW; END IF;
    IF NOT engram.context_matches(effect.tenant_id,effect.site_id,effect.purpose_scope) THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF TG_TABLE_NAME IN ('beliefs_current','belief_history') THEN
        -- A v0 history has no normalized key. The mandatory independent invoker
        -- trigger below binds its visible current parent and known JSON lineage.
        -- This owner function never gains SELECT on mutable current Beliefs.
        IF effect.subject_entity_id IS NULL THEN RETURN NULL; END IF;
        FOR anchor_id IN SELECT claim.claim_id FROM engram.claims AS claim
            WHERE claim.tenant_id = effect.tenant_id AND claim.site_id = effect.site_id
              AND claim.claim_contract_version = 1
              AND claim.subject_entity_id = effect.subject_entity_id AND claim.predicate = effect.predicate
              AND ('*' = ANY(effect.purpose_scope) OR claim.purpose_scope <@ effect.purpose_scope)
              AND (effect.belief_contract_version = 0 OR ROW(
                    claim.organization_scope_id,claim.household_scope_id,claim.user_scope_id,
                    claim.robot_scope_id,claim.task_scope_id,claim.purpose_scope,
                    claim.scope_valid_from_seconds,claim.scope_valid_from_nanos,
                    claim.scope_valid_until_seconds,claim.scope_valid_until_nanos,
                    claim.visibility_groups,claim.privacy_class)
                IS NOT DISTINCT FROM ROW(effect.organization_scope_id,effect.household_scope_id,
                    effect.user_scope_id,effect.robot_scope_id,effect.task_scope_id,effect.purpose_scope,
                    effect.scope_valid_from_seconds,effect.scope_valid_from_nanos,
                    effect.scope_valid_until_seconds,effect.scope_valid_until_nanos,
                    effect.visibility_groups,effect.privacy_class))
            ORDER BY claim.claim_id LIMIT 257
        LOOP
            anchors_seen := anchors_seen + 1;
            IF anchors_seen > 256 THEN
                RAISE EXCEPTION 'generic projection origin exceeds bounded input' USING ERRCODE = 'P7504';
            END IF;
            PERFORM engram.require_generic_projection_sources(anchor_id);
        END LOOP;
    ELSIF TG_TABLE_NAME IN ('belief_current_claim_edges','belief_history_claim_edges',
        'belief_history_replay_claim_edges') THEN
        SELECT edge.* INTO relation FROM engram.claim_edges AS edge
        WHERE edge.tenant_id = effect.tenant_id AND edge.site_id = effect.site_id
          AND edge.edge_id = effect.edge_id AND edge.claim_edge_contract_version = 1;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_event(relation.source_event_id,
            effect.tenant_id,effect.site_id,engram.current_purpose());
        PERFORM engram.require_generic_projection_sources(relation.from_claim_id);
        IF relation.to_claim_id IS NOT NULL THEN
            PERFORM engram.require_generic_projection_sources(relation.to_claim_id);
        ELSE
            PERFORM engram.require_generic_projection_event(relation.target_event_id,
                effect.tenant_id,effect.site_id,engram.current_purpose());
        END IF;
    ELSE
        PERFORM engram.require_generic_projection_sources(effect.claim_id);
    END IF;
    RETURN NULL;
EXCEPTION WHEN SQLSTATE 'P7501' OR SQLSTATE 'P7502' OR SQLSTATE 'P7504' THEN
    RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
END
$function$;
REVOKE ALL ON FUNCTION engram.guard_generic_projection_sources() FROM PUBLIC, engram_app, engram_readonly;

DO $triggers$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['beliefs_current','belief_history',
        'belief_current_claims','belief_history_claims','belief_current_unresolved_claims',
        'belief_history_unresolved_claims','belief_current_claim_edges','belief_history_claim_edges',
        'belief_history_replay_claims','belief_history_replay_claim_edges']
    LOOP
        EXECUTE format('CREATE CONSTRAINT TRIGGER guard_generic_projection_sources '
            'AFTER INSERT OR UPDATE OR DELETE ON engram.%I DEFERRABLE INITIALLY DEFERRED '
            'FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_sources()',table_name);
    END LOOP;
END
$triggers$;

-- Legacy history has no authoritative key in its JSON. Use the actual visible
-- current parent, without privileged access to mutable Beliefs. Deferred checks
-- see the normalized lineage the Inspector writes after inserting the snapshot.
CREATE FUNCTION engram.guard_generic_projection_legacy_history()
RETURNS trigger LANGUAGE plpgsql SET search_path = pg_catalog AS $function$
DECLARE effect record; snapshot engram.belief_history%ROWTYPE;
    parent engram.beliefs_current%ROWTYPE; anchor_id uuid; anchors_seen integer := 0;
    relation text; declared jsonb; retained jsonb; declared_count integer := 0;
BEGIN
    IF TG_OP = 'DELETE' THEN effect := OLD; ELSE effect := NEW; END IF;
    PERFORM engram.require_generic_projection_visibility();
    SELECT history.* INTO snapshot FROM engram.belief_history AS history
        WHERE history.tenant_id = effect.tenant_id AND history.site_id = effect.site_id
          AND history.belief_history_id = effect.belief_history_id;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    IF snapshot.belief_contract_version <> 0 THEN RETURN NULL; END IF;
    SELECT current.* INTO parent FROM engram.beliefs_current AS current
        WHERE current.tenant_id = snapshot.tenant_id AND current.site_id = snapshot.site_id
          AND current.belief_id = snapshot.belief_id;
    -- Context-only RLS cannot establish complete ancestry for other purposes.
    -- Do not treat a wildcard/multi-purpose legacy snapshot as a local proof.
    IF NOT FOUND OR parent.belief_contract_version <> 0
        OR snapshot.purpose_scope <> ARRAY[engram.current_purpose()]
        OR parent.purpose_scope <> snapshot.purpose_scope THEN
        RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
    END IF;
    FOR anchor_id IN SELECT claim.claim_id FROM engram.claims AS claim
        WHERE claim.tenant_id = parent.tenant_id AND claim.site_id = parent.site_id
          AND claim.subject_entity_id = parent.subject_entity_id AND claim.predicate = parent.predicate
          AND engram.context_matches(claim.tenant_id,claim.site_id,claim.purpose_scope)
        ORDER BY claim.claim_id LIMIT 257
    LOOP
        anchors_seen := anchors_seen + 1;
        IF anchors_seen > 256 THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        PERFORM engram.require_generic_projection_sources(anchor_id);
    END LOOP;
    -- These are the established Inspector snapshot fields, not a new general
    -- legacy JSON schema. Unknown legacy fields never supply source authority.
    IF snapshot.snapshot ?| ARRAY['supporting_claim_ids','contradicting_claim_ids'] THEN
        IF snapshot.snapshot -> 'subject_entity_id' IS DISTINCT FROM to_jsonb(parent.subject_entity_id) THEN
            RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
        END IF;
        FOREACH relation IN ARRAY ARRAY['SUPPORTS','CONTRADICTS'] LOOP
            declared := snapshot.snapshot -> CASE relation
                WHEN 'SUPPORTS' THEN 'supporting_claim_ids' ELSE 'contradicting_claim_ids' END;
            IF jsonb_typeof(declared) IS DISTINCT FROM 'array' THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            declared_count := declared_count + jsonb_array_length(declared);
            IF declared_count > 256 THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
            SELECT coalesce(jsonb_agg(to_jsonb(bounded.claim_id)), '[]'::jsonb) INTO retained FROM (
                SELECT lineage.claim_id FROM engram.belief_history_claims AS lineage
                WHERE lineage.tenant_id = snapshot.tenant_id AND lineage.site_id = snapshot.site_id
                  AND lineage.belief_history_id = snapshot.belief_history_id
                  AND lineage.relationship::text = relation
                ORDER BY lineage.claim_id LIMIT 257
            ) AS bounded;
            IF jsonb_array_length(retained) > 256 OR NOT (declared <@ retained AND retained <@ declared)
                OR jsonb_array_length(declared) <> jsonb_array_length(retained) THEN
                RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
            END IF;
        END LOOP;
    END IF;
    RETURN NULL;
EXCEPTION WHEN SQLSTATE 'P7501' OR SQLSTATE 'P7502' OR SQLSTATE 'P7504' THEN
    RAISE EXCEPTION 'generic projection source unavailable' USING ERRCODE = 'P7503';
END
$function$;
REVOKE ALL ON FUNCTION engram.guard_generic_projection_legacy_history() FROM PUBLIC, engram_app, engram_readonly;
CREATE CONSTRAINT TRIGGER guard_generic_projection_legacy_history
    AFTER INSERT OR UPDATE OR DELETE ON engram.belief_history DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_legacy_history();
CREATE CONSTRAINT TRIGGER guard_generic_projection_legacy_history
    AFTER INSERT OR UPDATE OR DELETE ON engram.belief_history_claims DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.guard_generic_projection_legacy_history();
