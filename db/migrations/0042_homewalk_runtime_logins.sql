SET LOCAL ROLE engram_owner;
SET LOCAL search_path = pg_catalog, engram_meta, public;

-- One explicitly administered local database per cluster. This private receipt
-- permits only two exact service memberships; it is not product authorization.
CREATE TABLE engram_meta.homewalk_runtime_logins (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    provisioning_id uuid NOT NULL UNIQUE CHECK (uuid_extract_version(provisioning_id) IS NOT DISTINCT FROM 7),
    request_sha256 bytea NOT NULL CHECK (octet_length(request_sha256)=32),
    app_credential_sha256 bytea NOT NULL CHECK (octet_length(app_credential_sha256)=32),
    consent_credential_sha256 bytea NOT NULL CHECK (octet_length(consent_credential_sha256)=32),
    database_oid oid NOT NULL,
    database_name name NOT NULL,
    cluster_identifier text NOT NULL,
    app_login_oid oid NOT NULL,
    app_login name NOT NULL,
    consent_login_oid oid NOT NULL CHECK (consent_login_oid<>app_login_oid),
    consent_login name NOT NULL CHECK (consent_login<>app_login),
    app_role_oid oid NOT NULL,
    consent_role_oid oid NOT NULL CHECK (consent_role_oid<>app_role_oid),
    app_membership_oid oid NOT NULL,
    consent_membership_oid oid NOT NULL CHECK (consent_membership_oid<>app_membership_oid),
    grantor_oid oid NOT NULL,
    provisioner_oid oid NOT NULL,
    app_verifier_sha256 bytea NOT NULL CHECK (octet_length(app_verifier_sha256)=32),
    consent_verifier_sha256 bytea NOT NULL CHECK (octet_length(consent_verifier_sha256)=32),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TRIGGER reject_runtime_login_audit_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram_meta.homewalk_runtime_logins
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
REVOKE ALL ON engram_meta.homewalk_runtime_logins
    FROM PUBLIC, engram_app, engram_readonly, engram_consent_receiver;

-- Invoker rights, private administration only. The same live catalog invariant
-- governs operator retries and db-health; no SECURITY DEFINER credential reader.
CREATE FUNCTION engram_meta.homewalk_runtime_logins_valid(require_dedicated boolean DEFAULT false)
RETURNS boolean LANGUAGE plpgsql SET search_path=pg_catalog,engram_meta,public AS $valid$
DECLARE
    retained engram_meta.homewalk_runtime_logins%ROWTYPE;
    capabilities oid[];
    runtime oid[] := ARRAY[]::oid[];
    protected oid[];
    database_id oid := (SELECT oid FROM pg_database WHERE datname=current_database());
BEGIN
    SELECT array_agg(oid) INTO capabilities FROM pg_roles
        WHERE rolname IN ('engram_owner','engram_app','engram_readonly','engram_consent_receiver')
          AND NOT (rolcanlogin OR rolsuper OR rolinherit OR rolcreatedb
                   OR rolcreaterole OR rolreplication OR rolbypassrls);
    IF cardinality(capabilities) IS DISTINCT FROM 4 THEN RETURN false; END IF;
    SELECT * INTO retained FROM engram_meta.homewalk_runtime_logins;
    IF FOUND THEN
        runtime := ARRAY[retained.app_login_oid,retained.consent_login_oid];
        IF retained.database_oid<>database_id OR retained.database_name<>current_database()
            OR retained.cluster_identifier<>(SELECT system_identifier::text FROM pg_control_system())
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.app_role_oid AND rolname='engram_app')
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.consent_role_oid AND rolname='engram_consent_receiver')
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.grantor_oid AND rolsuper)
            OR NOT EXISTS (SELECT FROM pg_roles WHERE oid=retained.provisioner_oid AND rolsuper)
        THEN RETURN false; END IF;
        IF (SELECT count(*) FROM pg_authid r WHERE r.oid=ANY(runtime)
            AND r.rolcanlogin AND NOT (r.rolsuper OR r.rolinherit OR r.rolcreatedb
                OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls)
            AND r.rolconnlimit=-1 AND r.rolvaliduntil IS NULL
            AND left(r.rolpassword,14)='SCRAM-SHA-256$'
            AND ((r.oid=retained.app_login_oid AND r.rolname=retained.app_login
                    AND digest(r.rolpassword,'sha256')=retained.app_verifier_sha256)
              OR (r.oid=retained.consent_login_oid AND r.rolname=retained.consent_login
                    AND digest(r.rolpassword,'sha256')=retained.consent_verifier_sha256)))<>2
        THEN RETURN false; END IF;
        IF (SELECT count(*) FROM pg_auth_members m
            WHERE NOT m.admin_option AND NOT m.inherit_option AND m.set_option
              AND m.grantor=retained.grantor_oid
              AND ((m.oid=retained.app_membership_oid AND m.roleid=retained.app_role_oid AND m.member=retained.app_login_oid)
                OR (m.oid=retained.consent_membership_oid AND m.roleid=retained.consent_role_oid AND m.member=retained.consent_login_oid)))<>2
        THEN RETURN false; END IF;
    END IF;
    protected := capabilities || runtime;
    IF EXISTS (SELECT FROM pg_auth_members m
        WHERE (m.roleid=ANY(protected) OR m.member=ANY(protected) OR m.grantor=ANY(protected))
          AND NOT (retained.singleton IS TRUE AND NOT m.admin_option AND NOT m.inherit_option
            AND m.set_option AND m.grantor=retained.grantor_oid
            AND ((m.oid=retained.app_membership_oid AND m.roleid=retained.app_role_oid AND m.member=retained.app_login_oid)
              OR (m.oid=retained.consent_membership_oid AND m.roleid=retained.consent_role_oid AND m.member=retained.consent_login_oid))))
        OR EXISTS (SELECT FROM pg_db_role_setting WHERE setrole=ANY(protected))
        OR EXISTS (SELECT FROM pg_shdepend d WHERE d.refclassid='pg_authid'::regclass
            AND d.refobjid=ANY(protected) AND (d.refobjid=ANY(runtime)
              OR ((retained.singleton IS TRUE OR require_dedicated)
                AND d.dbid<>database_id)))
    THEN RETURN false; END IF;
    RETURN true;
END
$valid$;
REVOKE ALL ON FUNCTION engram_meta.homewalk_runtime_logins_valid(boolean)
    FROM PUBLIC, engram_app, engram_readonly, engram_consent_receiver;
