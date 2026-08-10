SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- An MCAP catalog is an immutable, digest-bound projection of an existing
-- evidence object. The evidence object remains authoritative for stable URI,
-- byte size, content digest, retention, privacy, and ownership.
CREATE TABLE engram.mcap_catalogs (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    selector_profile text NOT NULL,
    indexed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, evidence_id),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.evidence_objects (tenant_id, site_id, evidence_id),
    CHECK (selector_profile = 'mcap-log-time-channel-order-half-open-v0'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Schema payload bytes stay in MCAP. SQL keeps only replay diagnostics.
CREATE TABLE engram.mcap_schemas (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    schema_id integer NOT NULL,
    record_ordinal numeric(20, 0) NOT NULL,
    name text NOT NULL,
    encoding text NOT NULL,
    data_bytes numeric(20, 0) NOT NULL,
    data_byte_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, evidence_id, schema_id),
    UNIQUE (tenant_id, site_id, evidence_id, record_ordinal),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.mcap_catalogs (tenant_id, site_id, evidence_id),
    CHECK (schema_id BETWEEN 1 AND 65535),
    CHECK (record_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (btrim(name) <> ''),
    CHECK (btrim(encoding) <> ''),
    CHECK (data_bytes BETWEEN 0 AND 18446744073709551615),
    CHECK (octet_length(data_byte_sha256) = 32),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.mcap_channels (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    channel_id integer NOT NULL,
    record_ordinal numeric(20, 0) NOT NULL,
    schema_id integer NOT NULL,
    topic text NOT NULL,
    message_encoding text NOT NULL,
    sensor_metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, evidence_id, channel_id),
    UNIQUE (tenant_id, site_id, evidence_id, record_ordinal),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.mcap_catalogs (tenant_id, site_id, evidence_id),
    CHECK (channel_id BETWEEN 1 AND 65535),
    CHECK (record_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (schema_id BETWEEN 0 AND 65535),
    CHECK (btrim(topic) <> ''),
    CHECK (btrim(message_encoding) <> ''),
    CHECK (jsonb_typeof(sensor_metadata) = 'object'),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX mcap_channels_topic_idx
    ON engram.mcap_channels (tenant_id, site_id, evidence_id, topic, channel_id);

-- Message payload bytes also stay in MCAP. Exact clocks, physical order,
-- per-channel order, size, and digest are sufficient to resolve and verify a
-- signed selector without collapsing nanoseconds into timestamptz.
CREATE TABLE engram.mcap_messages (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    message_ordinal numeric(20, 0) NOT NULL,
    record_ordinal numeric(20, 0) NOT NULL,
    channel_message_ordinal numeric(20, 0) NOT NULL,
    channel_id integer NOT NULL,
    sequence bigint NOT NULL,
    log_time_ns numeric(20, 0) NOT NULL,
    publish_time_ns numeric(20, 0) NOT NULL,
    data_bytes numeric(20, 0) NOT NULL,
    data_byte_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, evidence_id, message_ordinal),
    UNIQUE (tenant_id, site_id, evidence_id, record_ordinal),
    UNIQUE (
        tenant_id,
        site_id,
        evidence_id,
        channel_id,
        channel_message_ordinal
    ),
    FOREIGN KEY (tenant_id, site_id, evidence_id, channel_id)
        REFERENCES engram.mcap_channels (
            tenant_id,
            site_id,
            evidence_id,
            channel_id
        ),
    CHECK (message_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (record_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (channel_message_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (sequence BETWEEN 0 AND 4294967295),
    CHECK (log_time_ns BETWEEN 0 AND 18446744073709551615),
    CHECK (publish_time_ns BETWEEN 0 AND 18446744073709551615),
    CHECK (data_bytes BETWEEN 0 AND 18446744073709551615),
    CHECK (octet_length(data_byte_sha256) = 32),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX mcap_messages_time_idx
    ON engram.mcap_messages (
        tenant_id,
        site_id,
        evidence_id,
        channel_id,
        log_time_ns,
        message_ordinal
    );

CREATE INDEX mcap_messages_channel_ordinal_idx
    ON engram.mcap_messages (
        tenant_id,
        site_id,
        evidence_id,
        channel_id,
        channel_message_ordinal
    );

CREATE TABLE engram.mcap_metadata_records (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    record_ordinal numeric(20, 0) NOT NULL,
    name text NOT NULL,
    fields jsonb NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, evidence_id, record_ordinal),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.mcap_catalogs (tenant_id, site_id, evidence_id),
    CHECK (record_ordinal BETWEEN 0 AND 18446744073709551615),
    CHECK (btrim(name) <> ''),
    CHECK (jsonb_typeof(fields) = 'object'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- This projection retains the signed EventEnvelope reference order and its
-- normalized exact selector. It never accepts a caller-provided file or URL.
CREATE TABLE engram.event_mcap_evidence_references (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_id uuid NOT NULL,
    selector_profile text NOT NULL,
    channel_or_topic text NOT NULL,
    time_mode text NOT NULL,
    time_start_ns numeric(20, 0),
    time_end_exclusive_ns numeric(20, 0),
    frame_start numeric(20, 0),
    frame_end_exclusive numeric(20, 0),
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, event_id, reference_ordinal),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.mcap_catalogs (tenant_id, site_id, evidence_id),
    CHECK (reference_ordinal BETWEEN 0 AND 65535),
    CHECK (selector_profile = 'mcap-log-time-channel-order-half-open-v0'),
    CHECK (btrim(channel_or_topic) <> ''),
    CHECK (time_mode IN ('ALL', 'POINT', 'HALF_OPEN')),
    CHECK (
        (time_mode = 'ALL'
            AND time_start_ns IS NULL
            AND time_end_exclusive_ns IS NULL)
        OR
        (time_mode = 'POINT'
            AND time_start_ns IS NOT NULL
            AND time_end_exclusive_ns IS NULL)
        OR
        (time_mode = 'HALF_OPEN'
            AND time_start_ns IS NOT NULL
            AND time_end_exclusive_ns IS NOT NULL
            AND time_start_ns < time_end_exclusive_ns)
    ),
    CHECK (
        time_start_ns IS NULL
        OR time_start_ns BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        time_end_exclusive_ns IS NULL
        OR time_end_exclusive_ns BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        (frame_start IS NULL AND frame_end_exclusive IS NULL)
        OR
        (frame_start IS NOT NULL
            AND frame_end_exclusive IS NOT NULL
            AND frame_start < frame_end_exclusive)
    ),
    CHECK (
        frame_start IS NULL
        OR frame_start BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        frame_end_exclusive IS NULL
        OR frame_end_exclusive BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX event_mcap_evidence_object_idx
    ON engram.event_mcap_evidence_references (
        tenant_id,
        site_id,
        evidence_id,
        event_id,
        reference_ordinal
    );

ALTER TABLE engram.mcap_catalogs ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_catalogs FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_schemas ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_schemas FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_channels ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_channels FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_messages FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_metadata_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.mcap_metadata_records FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.event_mcap_evidence_references ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.event_mcap_evidence_references FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'mcap_catalogs',
        'mcap_schemas',
        'mcap_channels',
        'mcap_messages',
        'mcap_metadata_records',
        'event_mcap_evidence_references'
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

DO $guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'mcap_catalogs',
        'mcap_schemas',
        'mcap_channels',
        'mcap_messages',
        'mcap_metadata_records',
        'event_mcap_evidence_references'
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

REVOKE ALL ON engram.mcap_catalogs FROM PUBLIC;
REVOKE ALL ON engram.mcap_schemas FROM PUBLIC;
REVOKE ALL ON engram.mcap_channels FROM PUBLIC;
REVOKE ALL ON engram.mcap_messages FROM PUBLIC;
REVOKE ALL ON engram.mcap_metadata_records FROM PUBLIC;
REVOKE ALL ON engram.event_mcap_evidence_references FROM PUBLIC;

GRANT SELECT, INSERT ON engram.mcap_catalogs TO engram_app;
GRANT SELECT, INSERT ON engram.mcap_schemas TO engram_app;
GRANT SELECT, INSERT ON engram.mcap_channels TO engram_app;
GRANT SELECT, INSERT ON engram.mcap_messages TO engram_app;
GRANT SELECT, INSERT ON engram.mcap_metadata_records TO engram_app;
GRANT SELECT, INSERT ON engram.event_mcap_evidence_references TO engram_app;
GRANT SELECT ON engram.mcap_catalogs TO engram_readonly;
GRANT SELECT ON engram.mcap_schemas TO engram_readonly;
GRANT SELECT ON engram.mcap_channels TO engram_readonly;
GRANT SELECT ON engram.mcap_messages TO engram_readonly;
GRANT SELECT ON engram.mcap_metadata_records TO engram_readonly;
GRANT SELECT ON engram.event_mcap_evidence_references TO engram_readonly;
