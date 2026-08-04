DO $health$
DECLARE
    actual text;
    overlap_rejected boolean := false;
BEGIN
    IF current_setting('server_version_num')::integer <> 180004 THEN
        RAISE EXCEPTION 'expected PostgreSQL 18.4.x, got %', version();
    END IF;

    SELECT extversion INTO actual FROM pg_extension WHERE extname = 'postgis';
    IF actual <> '3.6.4' THEN
        RAISE EXCEPTION 'expected PostGIS 3.6.4, got %', COALESCE(actual, 'missing');
    END IF;
    IF NOT ST_Equals(ST_Point(1, 2), ST_GeomFromText('POINT(1 2)')) THEN
        RAISE EXCEPTION 'PostGIS functional check failed';
    END IF;

    SELECT extversion INTO actual FROM pg_extension WHERE extname = 'vector';
    IF actual <> '0.8.6' THEN
        RAISE EXCEPTION 'expected pgvector 0.8.6, got %', COALESCE(actual, 'missing');
    END IF;
    IF abs(('[1,2]'::vector <-> '[4,6]'::vector) - 5.0) > 0.000001 THEN
        RAISE EXCEPTION 'pgvector functional check failed';
    END IF;

    SELECT extversion INTO actual FROM pg_extension WHERE extname = 'pgcrypto';
    IF actual IS NULL OR encode(digest('engram', 'sha256'), 'hex')
        <> '450dcf23e621ff10542114dd8f622660cc8b96bdb2abb02af641e69f94c7b2da' THEN
        RAISE EXCEPTION 'pgcrypto functional check failed';
    END IF;

    SELECT extversion INTO actual FROM pg_extension WHERE extname = 'btree_gist';
    IF actual IS NULL THEN
        RAISE EXCEPTION 'btree_gist is missing';
    END IF;
    CREATE TEMP TABLE btree_gist_health (
        key text NOT NULL,
        valid_time tstzrange NOT NULL,
        EXCLUDE USING gist (key WITH =, valid_time WITH &&)
    ) ON COMMIT DROP;
    INSERT INTO btree_gist_health VALUES (
        'key',
        tstzrange('2026-01-01 UTC', '2026-01-02 UTC', '[)')
    );
    BEGIN
        INSERT INTO btree_gist_health VALUES (
            'key',
            tstzrange('2026-01-01 12:00 UTC', '2026-01-03 UTC', '[)')
        );
    EXCEPTION
        WHEN exclusion_violation THEN
            overlap_rejected := true;
    END;
    IF NOT overlap_rejected THEN
        RAISE EXCEPTION 'btree_gist functional check failed';
    END IF;

    IF uuid_extract_version(uuidv7()) <> 7 THEN
        RAISE EXCEPTION 'PostgreSQL uuidv7 functional check failed';
    END IF;

    IF NOT engram.emp_time_interval(
        tstzrange('2026-01-01 UTC', NULL, '[)')
    ) OR engram.emp_time_interval(
        tstzrange(NULL, '2026-01-02 UTC', '()')
    ) OR engram.emp_time_interval(
        tstzrange('2026-01-01 UTC', '2026-01-02 UTC', '[]')
    ) THEN
        RAISE EXCEPTION 'EMP TimeInterval relational invariant failed';
    END IF;

    IF (SELECT count(*) FROM pg_roles
        WHERE rolname IN ('engram_owner', 'engram_app', 'engram_readonly')) <> 3 THEN
        RAISE EXCEPTION 'one or more required Engram roles are missing';
    END IF;

    IF EXISTS (
        SELECT 1
        FROM engram_meta.schema_migrations AS history
        FULL JOIN pg_temp.engram_expected_migrations AS expected USING (version)
        WHERE history.version IS NULL
           OR expected.version IS NULL
           OR history.name <> expected.name
           OR history.checksum <> expected.checksum
    ) THEN
        RAISE EXCEPTION 'migration history is not the committed manifest';
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM pg_trigger AS trigger
        JOIN pg_proc AS procedure ON procedure.oid = trigger.tgfoid
        WHERE trigger.tgrelid = 'engram_meta.schema_migrations'::regclass
          AND trigger.tgname = 'reject_schema_migration_history_mutation'
          AND trigger.tgenabled = 'O'
          AND (trigger.tgtype & 2) = 2
          AND (trigger.tgtype & 8) = 8
          AND (trigger.tgtype & 16) = 16
          AND (trigger.tgtype & 32) = 32
          AND procedure.proname = 'reject_immutable_mutation'
    ) THEN
        RAISE EXCEPTION 'migration history immutability trigger is missing or disabled';
    END IF;

    IF EXISTS (
        SELECT 1
        FROM pg_class AS relation
        JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
        WHERE namespace.nspname = 'engram'
          AND relation.relkind IN ('r', 'p')
          AND relation.relname <> 'tenants'
          AND (NOT relation.relrowsecurity OR NOT relation.relforcerowsecurity)
    ) THEN
        RAISE EXCEPTION 'an Engram scoped table lacks FORCE RLS';
    END IF;

    IF EXISTS (
        SELECT 1
        FROM pg_roles
        WHERE rolname IN ('engram_owner', 'engram_app', 'engram_readonly')
          AND (
              rolcanlogin OR rolsuper OR rolinherit OR rolcreatedb OR rolcreaterole
              OR rolreplication OR rolbypassrls
          )
    ) THEN
        RAISE EXCEPTION 'an Engram role has unsafe attributes';
    END IF;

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
        RAISE EXCEPTION 'Engram capability roles must not participate in role membership';
    END IF;
END
$health$;

BEGIN;
SET LOCAL ROLE engram_app;
DO $rls_health$
BEGIN
    IF EXISTS (SELECT 1 FROM engram.events) THEN
        RAISE EXCEPTION 'engram_app can see rows without trusted context';
    END IF;
END
$rls_health$;
ROLLBACK;

SELECT
    current_setting('server_version') AS postgresql,
    postgis_lib_version() AS postgis,
    (SELECT extversion FROM pg_extension WHERE extname = 'vector') AS pgvector,
    (SELECT max(version) FROM engram_meta.schema_migrations) AS schema_version,
    'healthy' AS status;
