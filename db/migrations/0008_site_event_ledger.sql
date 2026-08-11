SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- This table is deliberately local-development-only. It is an append-once
-- fail-closed seam until authenticated policy activation exists.
CREATE TABLE engram.site_event_local_policy (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    policy_snapshot_sha256 bytea NOT NULL,
    policy_epoch numeric(20, 0) NOT NULL,
    exact_policy bytea NOT NULL,
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id),
    UNIQUE (
        tenant_id,
        site_id,
        policy_snapshot_sha256,
        policy_epoch,
        admission_scope
    ),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    CHECK (octet_length(policy_snapshot_sha256) = 32),
    CHECK (policy_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (octet_length(exact_policy) BETWEEN 1 AND 1048576),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Presence of this sidecar, rather than presence in the legacy events table,
-- proves that the exact envelope and all admission receipts were persisted.
CREATE TABLE engram.event_admission_records (
    event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    observed_at_seconds bigint NOT NULL,
    observed_at_nanos integer NOT NULL,
    recorded_at_seconds bigint NOT NULL,
    recorded_at_nanos integer NOT NULL,
    payload_type_url text NOT NULL,
    protobuf bytea NOT NULL,
    schema_receipt bytea NOT NULL,
    integrity_profile text NOT NULL,
    integrity_receipt bytea NOT NULL,
    source_policy_profile text NOT NULL,
    source_policy_receipt bytea NOT NULL,
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    policy_snapshot_sha256 bytea NOT NULL,
    policy_epoch numeric(20, 0) NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        policy_snapshot_sha256,
        policy_epoch,
        admission_scope
    ) REFERENCES engram.site_event_local_policy (
        tenant_id,
        site_id,
        policy_snapshot_sha256,
        policy_epoch,
        admission_scope
    ),
    CHECK (observed_at_seconds BETWEEN -62135596800 AND 253402300799),
    CHECK (observed_at_nanos BETWEEN 0 AND 999999999),
    CHECK (recorded_at_seconds BETWEEN -62135596800 AND 253402300799),
    CHECK (recorded_at_nanos BETWEEN 0 AND 999999999),
    CHECK (btrim(payload_type_url) <> ''),
    CHECK (octet_length(protobuf) BETWEEN 1 AND 1048576),
    CHECK (octet_length(schema_receipt) = 161),
    CHECK (get_byte(schema_receipt, 0) = 1),
    CHECK (btrim(integrity_profile) <> ''),
    CHECK (octet_length(integrity_receipt) = 125),
    CHECK (get_byte(integrity_receipt, 0) = 1),
    CHECK (
        substring(integrity_receipt FROM 34 FOR 32)
        = digest(protobuf, 'sha256')
    ),
    CHECK (btrim(source_policy_profile) <> ''),
    CHECK (octet_length(source_policy_receipt) = 42),
    CHECK (get_byte(source_policy_receipt, 0) = 1),
    CHECK (
        substring(source_policy_receipt FROM 2 FOR 32)
        = policy_snapshot_sha256
    ),
    CHECK (get_byte(source_policy_receipt, 41) IN (1, 2)),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (octet_length(policy_snapshot_sha256) = 32),
    CHECK (policy_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX event_admission_records_observed_time_idx
    ON engram.event_admission_records (
        tenant_id,
        site_id,
        observed_at_seconds,
        observed_at_nanos,
        event_id
    );
CREATE INDEX event_admission_records_recorded_time_idx
    ON engram.event_admission_records (
        tenant_id,
        site_id,
        recorded_at_seconds,
        recorded_at_nanos,
        event_id
    );

CREATE TABLE engram.event_projection_outbox (
    outbox_sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    enqueued_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX event_projection_outbox_scope_sequence_idx
    ON engram.event_projection_outbox (
        tenant_id,
        site_id,
        outbox_sequence
    );

CREATE TABLE engram.event_quarantine (
    quarantine_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    claimed_source_actor_id uuid NOT NULL,
    received_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    protobuf bytea NOT NULL,
    wire_sha256 bytea NOT NULL,
    reason_code text NOT NULL,
    claimed_privacy_class engram.privacy_class NOT NULL,
    claimed_retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    retention_class engram.retention_class NOT NULL,
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, wire_sha256),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    CHECK (uuid_extract_version(quarantine_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(protobuf) BETWEEN 1 AND 1048576),
    CHECK (octet_length(wire_sha256) = 32),
    CHECK (wire_sha256 = digest(protobuf, 'sha256')),
    CHECK (reason_code ~ '^[A-Z][A-Z0-9_]*$'),
    CHECK (privacy_class = 'SAFETY_CRITICAL'),
    CHECK (retention_class = 'AUDIT_REQUIRED'),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.site_event_local_policy ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.site_event_local_policy FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.event_admission_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.event_admission_records FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.event_projection_outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.event_projection_outbox FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.event_quarantine ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.event_quarantine FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'site_event_local_policy',
        'event_admission_records',
        'event_projection_outbox',
        'event_quarantine'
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

-- The NOLOGIN owner can reach the outbox only through the trigger function.
CREATE POLICY engram_owner_trigger_insert
    ON engram.event_projection_outbox
    AS PERMISSIVE FOR INSERT TO engram_owner
    WITH CHECK (true);

CREATE FUNCTION engram.enqueue_event_projection_outbox()
RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $function$
BEGIN
    INSERT INTO engram.event_projection_outbox (
        tenant_id,
        site_id,
        event_id,
        purpose_scope
    ) VALUES (
        NEW.tenant_id,
        NEW.site_id,
        NEW.event_id,
        NEW.purpose_scope
    );
    RETURN NEW;
END
$function$;

CREATE TRIGGER enqueue_event_projection_outbox
    AFTER INSERT ON engram.event_admission_records
    FOR EACH ROW EXECUTE FUNCTION engram.enqueue_event_projection_outbox();

-- Existing rows remain legacy. Only new inserts made while acting as the
-- runtime role must gain a lossless admission sidecar before commit.
CREATE FUNCTION engram.require_site_event_admission()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF current_user = 'engram_app'
       AND NOT EXISTS (
           SELECT 1
           FROM engram.event_admission_records AS admission
           WHERE admission.tenant_id = NEW.tenant_id
             AND admission.site_id = NEW.site_id
             AND admission.event_id = NEW.event_id
       ) THEN
        RAISE EXCEPTION 'new site event requires an admission record'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER require_site_event_admission
    AFTER INSERT ON engram.events
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.require_site_event_admission();

DO $guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'site_event_local_policy',
        'event_admission_records',
        'event_projection_outbox',
        'event_quarantine'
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

REVOKE ALL ON engram.site_event_local_policy FROM PUBLIC;
REVOKE ALL ON engram.event_admission_records FROM PUBLIC;
REVOKE ALL ON engram.event_projection_outbox FROM PUBLIC;
REVOKE ALL ON engram.event_quarantine FROM PUBLIC;
REVOKE ALL ON SEQUENCE
    engram.event_projection_outbox_outbox_sequence_seq
    FROM PUBLIC, engram_app, engram_readonly;
REVOKE SELECT, UPDATE ON SEQUENCE
    engram.event_projection_outbox_outbox_sequence_seq
    FROM engram_owner;
REVOKE ALL ON FUNCTION engram.enqueue_event_projection_outbox() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_site_event_admission() FROM PUBLIC;

GRANT SELECT, INSERT ON engram.site_event_local_policy TO engram_app;
GRANT SELECT, INSERT ON engram.event_admission_records TO engram_app;
GRANT SELECT ON engram.event_projection_outbox TO engram_app;
GRANT SELECT, INSERT ON engram.event_quarantine TO engram_app;
GRANT SELECT ON engram.event_admission_records TO engram_readonly;
GRANT SELECT ON engram.event_projection_outbox TO engram_readonly;
