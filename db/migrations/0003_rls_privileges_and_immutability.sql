SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE FUNCTION engram.current_tenant_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
SET search_path = pg_catalog
AS $function$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.tenant_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$function$;

CREATE FUNCTION engram.current_site_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
SET search_path = pg_catalog
AS $function$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.site_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$function$;

CREATE FUNCTION engram.current_actor_id()
RETURNS uuid
LANGUAGE plpgsql
STABLE
SET search_path = pg_catalog
AS $function$
DECLARE
    value text;
BEGIN
    value := NULLIF(btrim(current_setting('engram.actor_id', true)), '');
    IF value IS NULL THEN
        RETURN NULL;
    END IF;
    RETURN value::uuid;
EXCEPTION
    WHEN invalid_text_representation THEN
        RETURN NULL;
END
$function$;

CREATE FUNCTION engram.current_purpose()
RETURNS text
LANGUAGE sql
STABLE
SET search_path = pg_catalog
RETURN NULLIF(btrim(current_setting('engram.purpose', true)), '');

CREATE FUNCTION engram.context_matches(
    row_tenant_id uuid,
    row_site_id uuid,
    row_purpose_scope text[]
)
RETURNS boolean
LANGUAGE sql
STABLE
SET search_path = pg_catalog, engram
RETURN
    engram.current_tenant_id() IS NOT NULL
    AND engram.current_site_id() IS NOT NULL
    AND engram.current_actor_id() IS NOT NULL
    AND engram.current_purpose() IS NOT NULL
    AND row_tenant_id = engram.current_tenant_id()
    AND row_site_id = engram.current_site_id()
    AND (
        '*' = ANY (row_purpose_scope)
        OR engram.current_purpose() = ANY (row_purpose_scope)
    );

CREATE FUNCTION engram.reject_immutable_mutation()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    RAISE EXCEPTION '% is append-only; % is forbidden',
        TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME,
        TG_OP
        USING ERRCODE = '55000';
END
$function$;

CREATE FUNCTION engram.reject_immutable_column_rewrite()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    column_name text;
BEGIN
    FOREACH column_name IN ARRAY TG_ARGV
    LOOP
        IF to_jsonb(OLD) -> column_name IS DISTINCT FROM to_jsonb(NEW) -> column_name THEN
            RAISE EXCEPTION '% cannot rewrite immutable column %',
                TG_TABLE_SCHEMA || '.' || TG_TABLE_NAME,
                column_name
                USING ERRCODE = '55000';
        END IF;
    END LOOP;
    RETURN NEW;
END
$function$;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'sites',
        'actors',
        'events',
        'evidence_objects',
        'evidence_segments',
        'event_causal_parents',
        'event_evidence_segments',
        'entities',
        'entity_aliases',
        'claims',
        'claim_edges',
        'beliefs_current',
        'belief_history',
        'belief_current_claims',
        'belief_history_claims',
        'action_proposals',
        'action_proposal_beliefs',
        'action_proposal_claims',
        'authorization_decisions',
        'action_outcomes',
        'action_outcome_evidence',
        'procedures',
        'procedure_demonstrations',
        'procedure_source_outcomes',
        'commitments',
        'audit_events'
    ]
    LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY', table_name);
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
        'events',
        'evidence_objects',
        'evidence_segments',
        'event_causal_parents',
        'event_evidence_segments',
        'entity_aliases',
        'claims',
        'claim_edges',
        'belief_history',
        'belief_history_claims',
        'action_proposals',
        'action_proposal_beliefs',
        'action_proposal_claims',
        'authorization_decisions',
        'action_outcomes',
        'action_outcome_evidence',
        'procedures',
        'procedure_demonstrations',
        'procedure_source_outcomes',
        'audit_events'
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

DO $hard_delete_guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'tenants',
        'sites',
        'actors',
        'entities',
        'commitments'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER reject_hard_delete '
            'BEFORE DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',
            table_name
        );
    END LOOP;
END
$hard_delete_guards$;

CREATE TRIGGER reject_schema_migration_history_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram_meta.schema_migrations
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

CREATE TRIGGER reject_tenant_identity_rewrite
    BEFORE UPDATE ON engram.tenants
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'tenant_id',
        'created_at'
    );

CREATE TRIGGER reject_site_identity_rewrite
    BEFORE UPDATE ON engram.sites
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'site_id',
        'tenant_id',
        'created_at'
    );

CREATE TRIGGER reject_actor_identity_rewrite
    BEFORE UPDATE ON engram.actors
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'actor_id',
        'tenant_id',
        'site_id',
        'actor_type',
        'created_at'
    );

CREATE TRIGGER reject_entity_identity_rewrite
    BEFORE UPDATE ON engram.entities
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'entity_id',
        'tenant_id',
        'site_id',
        'created_at'
    );

CREATE TRIGGER reject_belief_identity_rewrite
    BEFORE UPDATE ON engram.beliefs_current
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'belief_id',
        'tenant_id',
        'site_id',
        'subject_entity_id',
        'predicate'
    );

CREATE TRIGGER reject_commitment_origin_rewrite
    BEFORE UPDATE ON engram.commitments
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'commitment_id',
        'tenant_id',
        'site_id',
        'requested_by',
        'beneficiary',
        'purpose',
        'requested_effect',
        'created_event_id',
        'created_at'
    );

REVOKE ALL ON ALL TABLES IN SCHEMA engram FROM PUBLIC;
REVOKE ALL ON ALL SEQUENCES IN SCHEMA engram FROM PUBLIC;
REVOKE ALL ON ALL FUNCTIONS IN SCHEMA engram FROM PUBLIC;
REVOKE ALL ON SCHEMA engram FROM PUBLIC;

GRANT USAGE ON SCHEMA engram TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.current_tenant_id() TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.current_site_id() TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.current_actor_id() TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.current_purpose() TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.context_matches(uuid, uuid, text[])
    TO engram_app, engram_readonly;
GRANT EXECUTE ON FUNCTION engram.emp_time_interval(tstzrange) TO engram_app;

GRANT SELECT ON ALL TABLES IN SCHEMA engram TO engram_app, engram_readonly;
REVOKE ALL ON engram.tenants FROM engram_app, engram_readonly;

GRANT INSERT ON engram.events TO engram_app;
GRANT INSERT ON engram.evidence_objects TO engram_app;
GRANT INSERT ON engram.evidence_segments TO engram_app;
GRANT INSERT ON engram.event_causal_parents TO engram_app;
GRANT INSERT ON engram.event_evidence_segments TO engram_app;
GRANT INSERT ON engram.entities TO engram_app;
GRANT UPDATE (
    entity_type,
    canonical_name,
    display_name,
    status,
    retired_at,
    metadata,
    privacy_scope,
    purpose_scope
) ON engram.entities TO engram_app;
GRANT INSERT ON engram.entity_aliases TO engram_app;
GRANT INSERT ON engram.claims TO engram_app;
GRANT INSERT ON engram.claim_edges TO engram_app;
GRANT INSERT, DELETE ON engram.beliefs_current TO engram_app;
GRANT UPDATE (
    selected_value,
    alternative_values,
    probability,
    status,
    valid_time,
    computed_at,
    projection_version,
    adjudicator_version,
    independent_evidence_count,
    organization_scope_id,
    household_scope_id,
    user_scope_id,
    robot_scope_id,
    task_scope_id,
    purpose_scope,
    scope_time,
    privacy_class,
    actionability_summary
) ON engram.beliefs_current TO engram_app;
GRANT INSERT, DELETE ON engram.belief_current_claims TO engram_app;
GRANT INSERT ON engram.belief_history TO engram_app;
GRANT INSERT ON engram.belief_history_claims TO engram_app;
GRANT INSERT ON engram.action_proposals TO engram_app;
GRANT INSERT ON engram.action_proposal_beliefs TO engram_app;
GRANT INSERT ON engram.action_proposal_claims TO engram_app;
GRANT INSERT ON engram.authorization_decisions TO engram_app;
GRANT INSERT ON engram.action_outcomes TO engram_app;
GRANT INSERT ON engram.action_outcome_evidence TO engram_app;
GRANT INSERT ON engram.procedures TO engram_app;
GRANT INSERT ON engram.procedure_demonstrations TO engram_app;
GRANT INSERT ON engram.procedure_source_outcomes TO engram_app;
GRANT INSERT ON engram.commitments TO engram_app;
GRANT UPDATE (
    assigned_to,
    deadline,
    priority,
    status,
    completion_event_id,
    cancel_event_id,
    purpose_scope
) ON engram.commitments TO engram_app;
GRANT INSERT ON engram.audit_events TO engram_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA engram TO engram_app;

ALTER DEFAULT PRIVILEGES FOR ROLE engram_owner IN SCHEMA engram
    REVOKE ALL ON TABLES FROM PUBLIC;
ALTER DEFAULT PRIVILEGES FOR ROLE engram_owner IN SCHEMA engram
    REVOKE ALL ON SEQUENCES FROM PUBLIC;
ALTER DEFAULT PRIVILEGES FOR ROLE engram_owner IN SCHEMA engram
    REVOKE ALL ON FUNCTIONS FROM PUBLIC;
