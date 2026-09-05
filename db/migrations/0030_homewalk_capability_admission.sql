SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- E-02: operational local-demo grants, not Authority or production source
-- activation. Actor types are already immutable under migration 0003.
ALTER TABLE engram.actors ADD CONSTRAINT homewalk_actor_type_reference_key
    UNIQUE (tenant_id, site_id, actor_id, actor_type);

CREATE TABLE engram.homewalk_capability_grants (
    grant_id uuid PRIMARY KEY CHECK (uuid_extract_version(grant_id) IS NOT DISTINCT FROM 7),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    actor_type text NOT NULL,
    source_role text NOT NULL CHECK (source_role IN ('CAPTURE','HUMAN','MODEL','BRIDGE','SIMULATOR')),
    capability_kind text NOT NULL CHECK (capability_kind IN ('IMPORT','REVIEW','EVIDENCE_READ','MEMORY_READ','SIMULATOR_CONTROL')),
    token_sha256 bytea NOT NULL UNIQUE CHECK (octet_length(token_sha256) = 32),
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256) = 32),
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    issuer_actor_id uuid NOT NULL,
    issued_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    admission_scope text NOT NULL DEFAULT 'local-development-only'
        CHECK (admission_scope = 'local-development-only'),
    UNIQUE (tenant_id, site_id, grant_id, purpose),
    FOREIGN KEY (tenant_id, site_id, actor_id, actor_type)
        REFERENCES engram.actors (tenant_id, site_id, actor_id, actor_type),
    FOREIGN KEY (tenant_id, site_id, issuer_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (actor_type = CASE source_role
        WHEN 'CAPTURE' THEN 'ADAPTER' WHEN 'HUMAN' THEN 'HUMAN'
        WHEN 'MODEL' THEN 'MODEL' WHEN 'BRIDGE' THEN 'SERVICE'
        WHEN 'SIMULATOR' THEN 'ROBOT' END),
    CHECK (capability_kind = 'IMPORT'
        OR (capability_kind = 'REVIEW' AND source_role = 'HUMAN')
        OR (capability_kind IN ('EVIDENCE_READ','MEMORY_READ') AND source_role IN ('HUMAN','MODEL','BRIDGE'))
        OR (capability_kind = 'SIMULATOR_CONTROL' AND source_role IN ('HUMAN','BRIDGE'))),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND purpose <> '*'),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(issued_at) AND isfinite(expires_at)
        AND expires_at > issued_at AND expires_at <= issued_at + interval '24 hours')
);

CREATE TABLE engram.homewalk_capability_revocations (
    grant_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    revoked_by_actor_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (tenant_id, site_id, grant_id, purpose)
        REFERENCES engram.homewalk_capability_grants (tenant_id, site_id, grant_id, purpose),
    FOREIGN KEY (tenant_id, site_id, revoked_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

DO $guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['homewalk_capability_grants','homewalk_capability_revocations']
    LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY engram_context_guard ON engram.%1$I '
            'AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly '
            'USING (engram.context_matches(tenant_id, site_id, purpose_scope)) '
            'WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope))', table_name);
        EXECUTE format(
            'CREATE POLICY engram_app_operation ON engram.%1$I '
            'AS PERMISSIVE FOR ALL TO engram_app USING (true) WITH CHECK (true)', table_name);
        EXECUTE format(
            'CREATE POLICY engram_readonly_operation ON engram.%1$I '
            'AS PERMISSIVE FOR SELECT TO engram_readonly USING (false)', table_name);
        EXECUTE format(
            'CREATE TRIGGER reject_immutable_mutation '
            'BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()', table_name);
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC, engram_readonly', table_name);
        EXECUTE format('GRANT SELECT, INSERT ON engram.%I TO engram_app', table_name);
    END LOOP;
END
$guards$;
