SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- This local-development lifecycle stores transfer facts only for an existing
-- authoritative Evidence parent. It neither authors Evidence metadata nor
-- grants production receipt or local-reclamation authority.
CREATE TABLE engram.hub_evidence_upload_tickets (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    manifest_message_id bytea NOT NULL,
    manifest_operation_digest bytea NOT NULL,
    ticket_id uuid NOT NULL DEFAULT uuidv7(),
    evidence_id uuid NOT NULL,
    evidence_kind engram.evidence_kind NOT NULL,
    mime_type text NOT NULL,
    evidence_byte_size numeric(20, 0) NOT NULL,
    evidence_sha256 bytea NOT NULL,
    source_created_at timestamptz NOT NULL,
    encrypted boolean NOT NULL,
    key_reference bytea,
    retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    source_actor_id uuid NOT NULL,
    ticket_token_sha256 bytea NOT NULL,
    local_root_id text NOT NULL,
    relative_path text NOT NULL,
    method text NOT NULL DEFAULT 'PUT',
    issued_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    expires_at timestamptz NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20, 0) NOT NULL,
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        manifest_message_id
    ),
    UNIQUE (tenant_id, site_id, ticket_id),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        evidence_sha256,
        evidence_byte_size
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        applied_session_epoch,
        applied_session_id
    ) REFERENCES engram.hub_sync_sessions (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        evidence_id,
        evidence_kind,
        evidence_byte_size,
        evidence_sha256
    ) REFERENCES engram.evidence_objects (
        tenant_id,
        site_id,
        evidence_id,
        kind,
        byte_size,
        sha256
    ),
    CHECK (octet_length(manifest_message_id) BETWEEN 1 AND 64),
    CHECK (octet_length(manifest_operation_digest) = 32),
    CHECK (uuid_extract_version(ticket_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(evidence_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(mime_type) BETWEEN 1 AND 256),
    CHECK (mime_type = btrim(mime_type) AND mime_type !~ '[^\x20-\x7e]'),
    CHECK (evidence_byte_size BETWEEN 0 AND 18446744073709551615),
    CHECK (octet_length(evidence_sha256) = 32),
    CHECK ((NOT encrypted AND key_reference IS NULL)
        OR (encrypted AND key_reference IS NOT NULL AND octet_length(key_reference) > 0)),
    CHECK (uuid_extract_version(source_actor_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(ticket_token_sha256) = 32),
    CHECK (octet_length(local_root_id) BETWEEN 1 AND 128),
    CHECK (local_root_id ~ '^[A-Za-z0-9][A-Za-z0-9._-]*$'),
    CHECK (octet_length(relative_path) BETWEEN 1 AND 4096),
    CHECK (relative_path !~ '(^/|\\|://|(^|/)\.{1,2}(/|$)|//)'),
    CHECK (method = 'PUT'),
    CHECK (expires_at > issued_at AND expires_at <= issued_at + interval '15 minutes'),
    CHECK (applied_session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- The manifest may repeat parent fields, but it cannot create or reinterpret
-- them. This trigger closes the fields not covered by the catalog identity FK.
CREATE FUNCTION engram.require_exact_evidence_upload_parent()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM engram.evidence_objects AS object
        WHERE object.tenant_id = NEW.tenant_id
          AND object.site_id = NEW.site_id
          AND object.evidence_id = NEW.evidence_id
          AND object.kind = NEW.evidence_kind
          AND object.mime_type = NEW.mime_type
          AND object.byte_size = NEW.evidence_byte_size
          AND object.sha256 = NEW.evidence_sha256
          AND object.created_at = NEW.source_created_at
          AND object.encrypted = NEW.encrypted
          AND object.key_reference IS NOT DISTINCT FROM NEW.key_reference
          AND object.retention_class = NEW.retention_class
          AND object.privacy_class = NEW.privacy_class
          AND object.source_actor_id = NEW.source_actor_id
    ) THEN
        RAISE EXCEPTION 'Evidence upload ticket requires its exact existing parent'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER require_exact_evidence_upload_parent
    BEFORE INSERT ON engram.hub_evidence_upload_tickets
    FOR EACH ROW EXECUTE FUNCTION engram.require_exact_evidence_upload_parent();

-- The streaming adapter records this row only after bounded transfer, exact
-- byte count, SHA-256, durable local placement, and object-version checks.
-- It is an upload observation, not a Hub durability receipt.
CREATE TABLE engram.hub_evidence_upload_observations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    ticket_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    evidence_sha256 bytea NOT NULL,
    uploaded_bytes numeric(20, 0) NOT NULL,
    object_version text NOT NULL,
    purpose_scope text[] NOT NULL,
    verified_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, ticket_id),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        evidence_sha256,
        uploaded_bytes,
        object_version
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        evidence_sha256,
        uploaded_bytes
    ) REFERENCES engram.hub_evidence_upload_tickets (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        evidence_sha256,
        evidence_byte_size
    ),
    CHECK (octet_length(evidence_sha256) = 32),
    CHECK (uploaded_bytes BETWEEN 0 AND 18446744073709551615),
    CHECK (object_version ~ '^[0-9a-f]{64}$'),
    CHECK (decode(object_version, 'hex') = evidence_sha256),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Receipt rows are separate from transfer observations. They remain unsigned
-- local facts and cannot authorize production cursor advancement or reclaim.
CREATE TABLE engram.hub_evidence_durability_receipts (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    completion_message_id bytea NOT NULL,
    completion_operation_digest bytea NOT NULL,
    ticket_id uuid NOT NULL,
    receipt_id uuid NOT NULL DEFAULT uuidv7(),
    evidence_id uuid NOT NULL,
    object_digest bytea NOT NULL,
    durable_bytes numeric(20, 0) NOT NULL,
    verified_object_version text NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20, 0) NOT NULL,
    receipt_authority text NOT NULL DEFAULT 'local-development-only',
    signature bytea NOT NULL DEFAULT ''::bytea,
    purpose_scope text[] NOT NULL,
    persisted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        completion_message_id
    ),
    UNIQUE (receipt_id),
    UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, ticket_id),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        evidence_id,
        object_digest
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        applied_session_epoch,
        applied_session_id
    ) REFERENCES engram.hub_sync_sessions (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        object_digest,
        durable_bytes,
        verified_object_version
    ) REFERENCES engram.hub_evidence_upload_observations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ticket_id,
        evidence_id,
        evidence_sha256,
        uploaded_bytes,
        object_version
    ),
    CHECK (octet_length(completion_message_id) BETWEEN 1 AND 64),
    CHECK (octet_length(completion_operation_digest) = 32),
    CHECK (uuid_extract_version(receipt_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(evidence_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(object_digest) = 32),
    CHECK (durable_bytes BETWEEN 0 AND 18446744073709551615),
    CHECK (verified_object_version ~ '^[0-9a-f]{64}$'),
    CHECK (applied_session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (receipt_authority = 'local-development-only'),
    CHECK (octet_length(signature) = 0),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.hub_evidence_upload_tickets ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_evidence_upload_tickets FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_evidence_upload_observations ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_evidence_upload_observations FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_evidence_durability_receipts ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_evidence_durability_receipts FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'hub_evidence_upload_tickets',
        'hub_evidence_upload_observations',
        'hub_evidence_durability_receipts'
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

DO $immutable_guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'hub_evidence_upload_tickets',
        'hub_evidence_upload_observations',
        'hub_evidence_durability_receipts'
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
$immutable_guards$;

REVOKE ALL ON engram.hub_evidence_upload_tickets FROM PUBLIC;
REVOKE ALL ON engram.hub_evidence_upload_observations FROM PUBLIC;
REVOKE ALL ON engram.hub_evidence_durability_receipts FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_exact_evidence_upload_parent() FROM PUBLIC;
GRANT SELECT, INSERT ON engram.hub_evidence_upload_tickets TO engram_app;
GRANT SELECT, INSERT ON engram.hub_evidence_upload_observations TO engram_app;
GRANT SELECT, INSERT ON engram.hub_evidence_durability_receipts TO engram_app;
GRANT SELECT ON engram.hub_evidence_upload_tickets TO engram_readonly;
GRANT SELECT ON engram.hub_evidence_upload_observations TO engram_readonly;
GRANT SELECT ON engram.hub_evidence_durability_receipts TO engram_readonly;
