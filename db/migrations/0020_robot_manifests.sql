SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M3-007A stores the Draft known-field manifest bytes exactly as validated by
-- the current Rust artifact. manifest_storage_sha256 is an idempotency guard,
-- not the still-undefined protocol content-hash/signature preimage.
CREATE TABLE engram.robot_manifest_versions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    manifest_version text NOT NULL,
    manifest_wire bytea NOT NULL,
    manifest_storage_sha256 bytea NOT NULL,
    declared_content_hash bytea NOT NULL,
    issued_at timestamptz NOT NULL,
    registered_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    registered_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    integrity_verified boolean NOT NULL DEFAULT false,
    authority text NOT NULL DEFAULT 'local-development-only',
    PRIMARY KEY (tenant_id, site_id, robot_id, manifest_version),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, registered_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(robot_id) IS NOT DISTINCT FROM 7),
    CHECK (
        octet_length(manifest_version) BETWEEN 1 AND 256
        AND manifest_version = btrim(manifest_version)
        AND manifest_version !~ '[^\x20-\x7e]'
    ),
    CHECK (octet_length(manifest_wire) BETWEEN 1 AND 4194304),
    CHECK (octet_length(manifest_storage_sha256) = 32),
    CHECK (octet_length(declared_content_hash) = 32),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (integrity_verified = false),
    CHECK (authority = 'local-development-only')
);

-- This is the only mutable pointer. The generation is part of every future
-- compiler/planner cache token, so an activation cannot reuse a stale token.
CREATE TABLE engram.robot_manifest_active (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    active_manifest_version text NOT NULL,
    activation_generation numeric(20, 0) NOT NULL,
    activated_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    activated_at timestamptz NOT NULL,
    authority text NOT NULL DEFAULT 'local-development-only',
    PRIMARY KEY (tenant_id, site_id, robot_id),
    FOREIGN KEY (tenant_id, site_id, robot_id, active_manifest_version)
        REFERENCES engram.robot_manifest_versions (
            tenant_id,
            site_id,
            robot_id,
            manifest_version
        ),
    FOREIGN KEY (tenant_id, site_id, activated_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(robot_id) IS NOT DISTINCT FROM 7),
    CHECK (activation_generation BETWEEN 1 AND 18446744073709551615),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (authority = 'local-development-only')
);

-- Append-only activation history makes historical reactivation impossible at
-- the database boundary and retains server-owned actor/time provenance.
CREATE TABLE engram.robot_manifest_activations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    activation_generation numeric(20, 0) NOT NULL,
    manifest_version text NOT NULL,
    activated_by_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    activated_at timestamptz NOT NULL,
    authority text NOT NULL DEFAULT 'local-development-only',
    PRIMARY KEY (tenant_id, site_id, robot_id, activation_generation),
    UNIQUE (tenant_id, site_id, robot_id, manifest_version),
    FOREIGN KEY (tenant_id, site_id, robot_id, manifest_version)
        REFERENCES engram.robot_manifest_versions (
            tenant_id,
            site_id,
            robot_id,
            manifest_version
        ),
    FOREIGN KEY (tenant_id, site_id, activated_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(robot_id) IS NOT DISTINCT FROM 7),
    CHECK (activation_generation BETWEEN 1 AND 18446744073709551615),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (authority = 'local-development-only')
);

CREATE FUNCTION engram.guard_robot_manifest_activation()
RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $function$
DECLARE
    context_actor_id uuid;
BEGIN
    context_actor_id := engram.current_actor_id();
    IF context_actor_id IS NULL THEN
        RAISE EXCEPTION 'robot manifest activation requires trusted actor context'
            USING ERRCODE = '42501';
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NEW.activation_generation IS DISTINCT FROM 1 THEN
            RAISE EXCEPTION 'first robot manifest activation generation must be one'
                USING ERRCODE = '23514';
        END IF;
    ELSE
        IF NEW.active_manifest_version IS NOT DISTINCT FROM OLD.active_manifest_version THEN
            RAISE EXCEPTION 'robot manifest activation must select a new immutable version'
                USING ERRCODE = '23514';
        END IF;
        IF NEW.activation_generation IS DISTINCT FROM OLD.activation_generation + 1 THEN
            RAISE EXCEPTION 'robot manifest activation generation must advance exactly once'
                USING ERRCODE = '23514';
        END IF;
    END IF;
    IF EXISTS (
        SELECT 1
        FROM engram.robot_manifest_activations AS history
        WHERE history.tenant_id = NEW.tenant_id
          AND history.site_id = NEW.site_id
          AND history.robot_id = NEW.robot_id
          AND history.manifest_version = NEW.active_manifest_version
    ) THEN
        RAISE EXCEPTION 'historical robot manifest versions cannot be reactivated'
            USING ERRCODE = '23514';
    END IF;
    NEW.activated_by_actor_id := context_actor_id;
    NEW.activated_at := clock_timestamp();
    INSERT INTO engram.robot_manifest_activations (
        tenant_id,
        site_id,
        robot_id,
        activation_generation,
        manifest_version,
        activated_by_actor_id,
        purpose_scope,
        activated_at
    ) VALUES (
        NEW.tenant_id,
        NEW.site_id,
        NEW.robot_id,
        NEW.activation_generation,
        NEW.active_manifest_version,
        NEW.activated_by_actor_id,
        NEW.purpose_scope,
        NEW.activated_at
    );
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_robot_manifest_activation
    BEFORE INSERT OR UPDATE
    ON engram.robot_manifest_active
    FOR EACH ROW EXECUTE FUNCTION engram.guard_robot_manifest_activation();

CREATE TRIGGER reject_robot_manifest_version_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.robot_manifest_versions
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

CREATE TRIGGER reject_robot_manifest_active_identity_rewrite
    BEFORE UPDATE ON engram.robot_manifest_active
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'tenant_id',
        'site_id',
        'robot_id',
        'purpose_scope',
        'authority'
    );

CREATE TRIGGER reject_robot_manifest_active_delete
    BEFORE DELETE OR TRUNCATE ON engram.robot_manifest_active
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

CREATE TRIGGER reject_robot_manifest_activation_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.robot_manifest_activations
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

ALTER TABLE engram.robot_manifest_versions ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.robot_manifest_versions FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.robot_manifest_active ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.robot_manifest_active FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.robot_manifest_activations ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.robot_manifest_activations FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'robot_manifest_versions',
        'robot_manifest_active',
        'robot_manifest_activations'
    ]
    LOOP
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

-- This NOLOGIN owner path is reachable only through the fixed trigger body.
CREATE POLICY engram_owner_activation_operation
    ON engram.robot_manifest_activations
    AS PERMISSIVE FOR ALL TO engram_owner
    USING (true) WITH CHECK (true);

REVOKE ALL ON engram.robot_manifest_versions FROM PUBLIC;
REVOKE ALL ON engram.robot_manifest_active FROM PUBLIC;
REVOKE ALL ON engram.robot_manifest_activations FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_robot_manifest_activation() FROM PUBLIC;

GRANT SELECT, INSERT ON engram.robot_manifest_versions TO engram_app;
GRANT SELECT, INSERT ON engram.robot_manifest_active TO engram_app;
GRANT UPDATE (
    active_manifest_version,
    activation_generation
) ON engram.robot_manifest_active TO engram_app;
GRANT SELECT ON engram.robot_manifest_versions TO engram_readonly;
GRANT SELECT ON engram.robot_manifest_active TO engram_readonly;
GRANT SELECT ON engram.robot_manifest_activations TO engram_app, engram_readonly;
