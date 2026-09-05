SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Local operator assertion only: no activation, calibration or source grant.
CREATE TABLE engram.homewalk_model_registrar_profiles (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256) = 32),
    registrar_actor_id uuid NOT NULL,
    registrar_actor_type text NOT NULL CHECK (registrar_actor_type IN ('HUMAN','SERVICE')),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, purpose),
    UNIQUE (tenant_id, site_id, purpose, profile_sha256),
    FOREIGN KEY (tenant_id, site_id, registrar_actor_id, registrar_actor_type)
        REFERENCES engram.actors (tenant_id, site_id, actor_id, actor_type),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND purpose <> '*'),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

-- Index the canonical retained Event; never duplicate a private model manifest.
-- Model/version identity cannot be reused under a different purpose/profile.
CREATE TABLE engram.homewalk_model_bindings (
    event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    model_id uuid NOT NULL CHECK (uuid_extract_version(model_id) IS NOT DISTINCT FROM 7),
    proposer_version text NOT NULL,
    proposing_actor_id uuid NOT NULL,
    proposing_actor_type text NOT NULL CHECK (proposing_actor_type = 'MODEL'),
    payload_sha256 bytea NOT NULL CHECK (octet_length(payload_sha256) = 32),
    manifest_wire_sha256 bytea NOT NULL CHECK (octet_length(manifest_wire_sha256) = 32),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, model_id, proposer_version),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, purpose, profile_sha256)
        REFERENCES engram.homewalk_model_registrar_profiles (tenant_id, site_id, purpose, profile_sha256),
    FOREIGN KEY (tenant_id, site_id, proposing_actor_id, proposing_actor_type)
        REFERENCES engram.actors (tenant_id, site_id, actor_id, actor_type),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[proposer_version], 1, 256)),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

CREATE FUNCTION engram.stamp_homewalk_model_recorded_at() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, engram
AS $function$
BEGIN
    NEW.recorded_at := clock_timestamp();
    RETURN NEW;
END
$function$;
REVOKE ALL ON FUNCTION engram.stamp_homewalk_model_recorded_at() FROM PUBLIC;

DO $guards$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['homewalk_model_registrar_profiles','homewalk_model_bindings']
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
            'CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()', table_name);
        EXECUTE format(
            'CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.%1$I '
            'FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at()', table_name);
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC, engram_readonly', table_name);
        EXECUTE format('GRANT SELECT, INSERT ON engram.%I TO engram_app', table_name);
    END LOOP;
END
$guards$;
