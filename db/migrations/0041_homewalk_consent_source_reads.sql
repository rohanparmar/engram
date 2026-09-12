SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- The consent receiver verifies original canonical sources in its own
-- transaction. It never selects engram_app or gains source mutation rights.
GRANT EXECUTE ON FUNCTION engram.context_matches(uuid, uuid, text[])
    TO engram_consent_receiver;

DO $source_reads$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'events', 'event_admission_records', 'actors',
        'evidence_objects', 'site_event_local_policy'
    ] LOOP
        EXECUTE format('GRANT SELECT ON engram.%I TO engram_consent_receiver', table_name);
        EXECUTE format('CREATE POLICY consent_source_context_guard ON engram.%I '
            'AS RESTRICTIVE FOR SELECT TO engram_consent_receiver '
            'USING (engram.context_matches(tenant_id,site_id,purpose_scope))', table_name);
        EXECUTE format('CREATE POLICY consent_source_read ON engram.%I '
            'AS PERMISSIVE FOR SELECT TO engram_consent_receiver USING (true)', table_name);
    END LOOP;
END
$source_reads$;
