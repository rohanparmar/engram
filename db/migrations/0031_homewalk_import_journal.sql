SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Bind a producer at source admission, never by guessing from a later import.
ALTER TABLE engram.homewalk_capability_grants ADD CONSTRAINT homewalk_grant_source_reference_key
    UNIQUE (tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace);

CREATE TABLE engram.homewalk_source_admissions (
    event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    grant_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL,
    producer_namespace text NOT NULL,
    wire_sha256 bytea NOT NULL CHECK (octet_length(wire_sha256) = 32),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace)
        REFERENCES engram.homewalk_capability_grants
        (tenant_id, site_id, grant_id, purpose, profile_sha256, producer_namespace),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

CREATE TABLE engram.homewalk_imports (
    import_id uuid PRIMARY KEY CHECK (uuid_extract_version(import_id) IS NOT DISTINCT FROM 7),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    profile_sha256 bytea NOT NULL CHECK (octet_length(profile_sha256) = 32),
    producer_namespace text NOT NULL,
    source_session_id text NOT NULL CHECK (octet_length(source_session_id) BETWEEN 1 AND 256),
    imported_revision numeric(20,0) NOT NULL CHECK (imported_revision BETWEEN 1 AND 18446744073709551615),
    request_wire bytea NOT NULL CHECK (octet_length(request_wire) BETWEEN 1 AND 1048576),
    request_sha256 bytea NOT NULL CHECK (octet_length(request_sha256) = 32),
    created_by_actor_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, producer_namespace, source_session_id, imported_revision),
    UNIQUE (tenant_id, site_id, producer_namespace, purpose, import_id),
    FOREIGN KEY (tenant_id, site_id, created_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND purpose <> '*'),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (request_sha256 = digest(decode('454e4752414d00484f4d4557414c4b5f494d504f52545f5245515545535400563100', 'hex') || request_wire, 'sha256')),
    CHECK (isfinite(recorded_at))
);

-- Both keys remain bound forever, even when content or purpose changes.
CREATE TABLE engram.homewalk_import_keys (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    caller_key text NOT NULL CHECK (octet_length(caller_key) BETWEEN 1 AND 128)
        CHECK (caller_key ~ '^[A-Za-z0-9._:-]+$'),
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    import_id uuid NOT NULL,
    PRIMARY KEY (tenant_id, site_id, producer_namespace, caller_key),
    FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, import_id)
        REFERENCES engram.homewalk_imports (tenant_id, site_id, producer_namespace, purpose, import_id),
    CHECK (purpose_scope = ARRAY[purpose])
);

CREATE TABLE engram.homewalk_import_receipts (
    import_id uuid NOT NULL,
    receipt_revision bigint NOT NULL CHECK (receipt_revision > 0),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    phase smallint NOT NULL CHECK (phase BETWEEN 1 AND 7),
    protobuf bytea NOT NULL CHECK (octet_length(protobuf) BETWEEN 1 AND 1048576),
    wire_sha256 bytea NOT NULL CHECK (wire_sha256 = digest(protobuf, 'sha256')),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (import_id, receipt_revision),
    FOREIGN KEY (tenant_id, site_id, producer_namespace, purpose, import_id)
        REFERENCES engram.homewalk_imports (tenant_id, site_id, producer_namespace, purpose, import_id),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

DO $guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['homewalk_source_admissions','homewalk_imports','homewalk_import_keys','homewalk_import_receipts']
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
