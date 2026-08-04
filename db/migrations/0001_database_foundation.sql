CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS vector;

REVOKE CREATE ON SCHEMA public FROM PUBLIC;

DO $role_attribute_guard$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM pg_roles
        WHERE rolname IN ('engram_owner', 'engram_app', 'engram_readonly')
          AND (
              rolcanlogin
              OR rolsuper
              OR rolinherit
              OR rolcreatedb
              OR rolcreaterole
              OR rolreplication
              OR rolbypassrls
          )
    ) THEN
        RAISE EXCEPTION 'a pre-existing Engram role has unsafe attributes';
    END IF;
END
$role_attribute_guard$;

DO $roles$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = 'engram_owner') THEN
        BEGIN
            CREATE ROLE engram_owner
                NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT
                NOREPLICATION NOBYPASSRLS;
        EXCEPTION
            WHEN duplicate_object OR unique_violation THEN NULL;
        END;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = 'engram_app') THEN
        BEGIN
            CREATE ROLE engram_app
                NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT
                NOREPLICATION NOBYPASSRLS;
        EXCEPTION
            WHEN duplicate_object OR unique_violation THEN NULL;
        END;
    END IF;
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_roles WHERE rolname = 'engram_readonly') THEN
        BEGIN
            CREATE ROLE engram_readonly
                NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT
                NOREPLICATION NOBYPASSRLS;
        EXCEPTION
            WHEN duplicate_object OR unique_violation THEN NULL;
        END;
    END IF;
END
$roles$;

DO $created_role_attribute_guard$
BEGIN
    IF (
        SELECT count(*)
        FROM pg_roles
        WHERE rolname IN ('engram_owner', 'engram_app', 'engram_readonly')
    ) <> 3 OR EXISTS (
        SELECT 1
        FROM pg_roles
        WHERE rolname IN ('engram_owner', 'engram_app', 'engram_readonly')
          AND (
              rolcanlogin
              OR rolsuper
              OR rolinherit
              OR rolcreatedb
              OR rolcreaterole
              OR rolreplication
              OR rolbypassrls
          )
    ) THEN
        RAISE EXCEPTION 'Engram capability roles were not created safely';
    END IF;
END
$created_role_attribute_guard$;

DO $role_membership_guard$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM pg_auth_members AS membership
        JOIN pg_roles AS granted_role ON granted_role.oid = membership.roleid
        JOIN pg_roles AS member_role ON member_role.oid = membership.member
        WHERE granted_role.rolname IN (
                  'engram_owner',
                  'engram_app',
                  'engram_readonly'
              )
           OR member_role.rolname IN (
                  'engram_owner',
                  'engram_app',
                  'engram_readonly'
        )
    ) THEN
        RAISE EXCEPTION
            'an Engram capability role already participates in role membership';
    END IF;
END
$role_membership_guard$;

COMMENT ON ROLE engram_owner IS
    'NOLOGIN owner for Engram database objects; never used by application sessions';
COMMENT ON ROLE engram_app IS
    'NOLOGIN capability role for the trusted Engram transactional application path';
COMMENT ON ROLE engram_readonly IS
    'NOLOGIN capability role for tenant- and site-scoped read access';

CREATE SCHEMA IF NOT EXISTS engram AUTHORIZATION engram_owner;
ALTER SCHEMA engram OWNER TO engram_owner;
ALTER SCHEMA engram_meta OWNER TO engram_owner;
ALTER TABLE engram_meta.schema_migrations OWNER TO engram_owner;

REVOKE ALL ON SCHEMA engram FROM PUBLIC;
REVOKE ALL ON SCHEMA engram_meta FROM PUBLIC;
REVOKE ALL ON TABLE engram_meta.schema_migrations FROM PUBLIC;

SET LOCAL ROLE engram_owner;

CREATE TYPE engram.tenant_status AS ENUM (
    'ACTIVE',
    'SUSPENDED',
    'RETIRED'
);

CREATE TYPE engram.entity_status AS ENUM (
    'ACTIVE',
    'UNRESOLVED',
    'MERGED',
    'SPLIT',
    'RETIRED',
    'REDACTED'
);

CREATE TYPE engram.evidence_kind AS ENUM (
    'MCAP',
    'IMAGE',
    'VIDEO_CLIP',
    'AUDIO_CLIP',
    'TRANSCRIPT',
    'POINT_CLOUD',
    'TELEMETRY',
    'DOCUMENT',
    'EXTERNAL_RECORD',
    'MODEL_ARTIFACT',
    'HUMAN_ATTESTATION'
);

CREATE TYPE engram.retention_class AS ENUM (
    'EPHEMERAL_RING',
    'TASK_WINDOW',
    'INCIDENT',
    'TRAINING_OPT_IN',
    'AUDIT_REQUIRED',
    'LEGAL_HOLD',
    'DELETE_ON_COMPLETION'
);

CREATE TYPE engram.privacy_class AS ENUM (
    'PUBLIC',
    'SITE_INTERNAL',
    'PERSONAL',
    'SENSITIVE_PERSONAL',
    'RESTRICTED_OPERATIONAL',
    'SAFETY_CRITICAL'
);

CREATE TYPE engram.claim_status AS ENUM (
    'RAW',
    'PROPOSED',
    'PROVISIONAL',
    'CORROBORATED',
    'DISPUTED',
    'REJECTED',
    'STALE',
    'SUPERSEDED',
    'REDACTED'
);

CREATE TYPE engram.claim_edge_kind AS ENUM (
    'SUPPORTS',
    'CONTRADICTS',
    'SUPERSEDES',
    'DERIVED_FROM',
    'DEPENDS_ON',
    'SAME_PROPOSITION_AS',
    'NARROWS_SCOPE_OF'
);

CREATE TYPE engram.belief_status AS ENUM (
    'UNKNOWN',
    'PROVISIONAL',
    'CORROBORATED',
    'DISPUTED',
    'STALE',
    'SUPERSEDED',
    'REDACTED'
);

CREATE TYPE engram.decision_kind AS ENUM (
    'USE',
    'INSPECT',
    'ASK',
    'IGNORE',
    'ABSTAIN',
    'DENY'
);

CREATE TYPE engram.evaluation_result_kind AS ENUM (
    'ALLOW',
    'REQUIRE_INSPECTION',
    'REQUIRE_HUMAN',
    'ABSTAIN',
    'DENY',
    'ERROR'
);

CREATE TYPE engram.risk_group_kind AS ENUM (
    'LOW',
    'MODERATE',
    'HIGH',
    'CRITICAL'
);

CREATE TYPE engram.action_outcome_status AS ENUM (
    'STARTED',
    'SUCCEEDED',
    'FAILED',
    'CANCELLED',
    'OUTCOME_UNKNOWN'
);

CREATE TYPE engram.commitment_status AS ENUM (
    'OPEN',
    'IN_PROGRESS',
    'BLOCKED',
    'COMPLETED',
    'CANCELLED',
    'EXPIRED',
    'TRANSFERRED'
);
