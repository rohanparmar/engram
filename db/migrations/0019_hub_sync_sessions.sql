SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M3-004A is deliberately a local-development candidate. These rows must not
-- be interpreted as authenticated Hub receipts, production cursor authority,
-- Evidence reclaim permission, or package activation authority.
CREATE TABLE engram.hub_sync_heads (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    active_session_id uuid NOT NULL,
    active_session_epoch numeric(20, 0) NOT NULL,
    current_cursor_token bytea NOT NULL,
    cursor_receipt_id uuid NOT NULL,
    resolved_through_source_sequence numeric(20, 0),
    durable_watermark numeric(20, 0),
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(robot_boot_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(active_session_id) IS NOT DISTINCT FROM 7),
    CHECK (active_session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (octet_length(current_cursor_token) = 32),
    CHECK (uuid_extract_version(cursor_receipt_id) IS NOT DISTINCT FROM 7),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR resolved_through_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        durable_watermark IS NULL
        OR durable_watermark BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR durable_watermark >= resolved_through_source_sequence
    ),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Session history is append-only. The mutable head above is the arbitration
-- point; a lease is authoritative only while it exactly matches that head.
CREATE TABLE engram.hub_sync_sessions (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    session_id uuid NOT NULL,
    session_epoch numeric(20, 0) NOT NULL,
    selected_protocol_version text NOT NULL,
    presented_cursor_token bytea,
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    opened_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch
    ),
    UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, session_id),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ),
    FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id)
        REFERENCES engram.hub_sync_heads (
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id
        ),
    CHECK (uuid_extract_version(session_id) IS NOT DISTINCT FROM 7),
    CHECK (session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (
        octet_length(selected_protocol_version) >= 1
        AND octet_length(selected_protocol_version) <= 128
        AND selected_protocol_version = btrim(selected_protocol_version)
        AND selected_protocol_version !~ '[^\x20-\x7e]'
        AND selected_protocol_version !~ '\+'
    ),
    CHECK (
        presented_cursor_token IS NULL
        OR octet_length(presented_cursor_token) = 32
    ),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Every admitted cursor token remains durable so a reconnect can present an
-- older persisted cursor after an uncertain acknowledgement transaction.
CREATE TABLE engram.hub_sync_checkpoints (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    cursor_token bytea NOT NULL,
    cursor_receipt_id uuid NOT NULL DEFAULT uuidv7(),
    created_by_session_id uuid NOT NULL,
    created_by_session_epoch numeric(20, 0) NOT NULL,
    operation_message_id bytea,
    resolved_through_source_sequence numeric(20, 0),
    durable_watermark numeric(20, 0),
    receipt_authority text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        cursor_token
    ),
    UNIQUE (cursor_receipt_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        created_by_session_epoch,
        created_by_session_id
    ) REFERENCES engram.hub_sync_sessions (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ),
    CHECK (octet_length(cursor_token) = 32),
    CHECK (uuid_extract_version(cursor_receipt_id) IS NOT DISTINCT FROM 7),
    CHECK (created_by_session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (
        operation_message_id IS NULL
        OR octet_length(operation_message_id) BETWEEN 1 AND 64
    ),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR resolved_through_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        durable_watermark IS NULL
        OR durable_watermark BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR durable_watermark >= resolved_through_source_sequence
    ),
    CHECK (receipt_authority = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Message identity is scoped independently from the session epoch. An exact
-- reconnect retry can replay its durable semantic result, while the same ID
-- with a different exact-body digest remains a permanent conflict.
CREATE TABLE engram.hub_sync_operations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    message_id bytea NOT NULL,
    operation_digest bytea NOT NULL,
    batch_id bytea NOT NULL,
    batch_sha256 bytea NOT NULL,
    applied_session_id uuid NOT NULL,
    applied_session_epoch numeric(20, 0) NOT NULL,
    committed_cursor_token bytea NOT NULL,
    resolved_through_source_sequence numeric(20, 0),
    durable_watermark numeric(20, 0),
    admission_scope text NOT NULL DEFAULT 'local-development-only',
    purpose_scope text[] NOT NULL,
    committed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id),
    UNIQUE (tenant_id, site_id, robot_id, robot_boot_id, batch_id),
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
    FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, committed_cursor_token)
        REFERENCES engram.hub_sync_checkpoints (
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            cursor_token
        ),
    CHECK (octet_length(operation_digest) = 32),
    CHECK (octet_length(message_id) BETWEEN 1 AND 64),
    CHECK (octet_length(batch_id) BETWEEN 1 AND 64),
    CHECK (octet_length(batch_sha256) = 32),
    CHECK (applied_session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (octet_length(committed_cursor_token) = 32),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR resolved_through_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        durable_watermark IS NULL
        OR durable_watermark BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        resolved_through_source_sequence IS NULL
        OR durable_watermark >= resolved_through_source_sequence
    ),
    CHECK (admission_scope = 'local-development-only'),
    CHECK (cardinality(purpose_scope) > 0)
);

-- Give receipt rows a single machine-enforced reference to the exact durable
-- robot/boot/sequence/Event identity, not merely an independently valid Event.
CREATE UNIQUE INDEX events_hub_sync_identity_unique
    ON engram.events (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        source_sequence,
        event_id
    );

-- One ordered result row is stored for every input Event. Only ACCEPTED and
-- exact DUPLICATE rows carry a local receipt and participate in checkpoints.
CREATE TABLE engram.hub_sync_event_results (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    message_id bytea NOT NULL,
    input_index smallint NOT NULL,
    exact_wire_sha256 bytea NOT NULL,
    claimed_event_id uuid,
    durable_event_id uuid,
    source_sequence numeric(20, 0),
    result_status text NOT NULL,
    reason_code text,
    receipt_id uuid,
    receipt_authority text,
    purpose_scope text[] NOT NULL,
    persisted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        message_id,
        input_index
    ),
    UNIQUE (receipt_id),
    FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id)
        REFERENCES engram.hub_sync_operations (
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            message_id
        ) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (tenant_id, site_id, durable_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        source_sequence,
        durable_event_id
    ) REFERENCES engram.events (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        source_sequence,
        event_id
    ),
    CHECK (input_index BETWEEN 0 AND 63),
    CHECK (octet_length(exact_wire_sha256) = 32),
    CHECK (
        source_sequence IS NULL
        OR source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (result_status IN ('ACCEPTED', 'DUPLICATE', 'REJECTED', 'QUARANTINED')),
    CHECK (reason_code IS NULL OR reason_code ~ '^[A-Z][A-Z0-9_]*$'),
    CHECK (
        (
            result_status IN ('ACCEPTED', 'DUPLICATE')
            AND claimed_event_id IS NOT NULL
            AND durable_event_id = claimed_event_id
            AND source_sequence IS NOT NULL
            AND reason_code IS NULL
            AND receipt_id IS NOT NULL
            AND receipt_authority = 'local-development-only'
        )
        OR
        (
            result_status IN ('REJECTED', 'QUARANTINED')
            AND durable_event_id IS NULL
            AND source_sequence IS NULL
            AND reason_code IS NOT NULL
            AND receipt_id IS NULL
            AND receipt_authority IS NULL
        )
    ),
    CHECK (
        receipt_id IS NULL
        OR uuid_extract_version(receipt_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX hub_sync_event_results_durable_sequence_idx
    ON engram.hub_sync_event_results (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        source_sequence
    )
    WHERE receipt_id IS NOT NULL;

CREATE INDEX hub_sync_sessions_scope_opened_idx
    ON engram.hub_sync_sessions (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        opened_at DESC
    );

ALTER TABLE engram.hub_sync_checkpoints
    ADD FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        operation_message_id
    ) REFERENCES engram.hub_sync_operations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        message_id
    ) DEFERRABLE INITIALLY DEFERRED;

-- The head is staged before its first session/checkpoint rows and therefore
-- needs a deferred, commit-time consistency guard rather than an immediate FK.
CREATE FUNCTION engram.guard_hub_sync_head()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM engram.hub_sync_sessions AS session
        WHERE session.tenant_id = NEW.tenant_id
          AND session.site_id = NEW.site_id
          AND session.robot_id = NEW.robot_id
          AND session.robot_boot_id = NEW.robot_boot_id
          AND session.session_epoch = NEW.active_session_epoch
          AND session.session_id = NEW.active_session_id
    ) THEN
        RAISE EXCEPTION 'Hub sync head requires its exact active session'
            USING ERRCODE = '23503';
    END IF;
    IF NEW.cursor_receipt_id IS NULL OR NOT EXISTS (
        SELECT 1
        FROM engram.hub_sync_checkpoints AS checkpoint
        WHERE checkpoint.tenant_id = NEW.tenant_id
          AND checkpoint.site_id = NEW.site_id
          AND checkpoint.robot_id = NEW.robot_id
          AND checkpoint.robot_boot_id = NEW.robot_boot_id
          AND checkpoint.cursor_token = NEW.current_cursor_token
          AND checkpoint.cursor_receipt_id = NEW.cursor_receipt_id
          AND checkpoint.resolved_through_source_sequence
              IS NOT DISTINCT FROM NEW.resolved_through_source_sequence
    ) THEN
        RAISE EXCEPTION 'Hub sync head requires its exact cursor checkpoint'
            USING ERRCODE = '23503';
    END IF;
    RETURN NEW;
END
$function$;

CREATE CONSTRAINT TRIGGER guard_hub_sync_head
    AFTER INSERT OR UPDATE ON engram.hub_sync_heads
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_head();

-- An active lease may advance only to a distinct session at the immediately
-- following epoch. Cursor-only updates retain the exact active lease.
CREATE FUNCTION engram.guard_hub_sync_head_transition()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF NEW.active_session_id IS NOT DISTINCT FROM OLD.active_session_id THEN
        IF NEW.active_session_epoch IS DISTINCT FROM OLD.active_session_epoch THEN
            RAISE EXCEPTION 'Hub sync session epoch cannot change without a new session'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.active_session_epoch IS DISTINCT FROM OLD.active_session_epoch + 1 THEN
        RAISE EXCEPTION 'Hub sync session transition must advance exactly one epoch'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_hub_sync_head_transition
    BEFORE UPDATE OF active_session_id, active_session_epoch
    ON engram.hub_sync_heads
    FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_head_transition();

ALTER TABLE engram.hub_sync_heads ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_heads FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_sessions FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_checkpoints ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_checkpoints FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_operations ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_operations FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_event_results ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_event_results FORCE ROW LEVEL SECURITY;

DO $rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'hub_sync_heads',
        'hub_sync_sessions',
        'hub_sync_checkpoints',
        'hub_sync_operations',
        'hub_sync_event_results'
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
        'hub_sync_sessions',
        'hub_sync_checkpoints',
        'hub_sync_operations',
        'hub_sync_event_results'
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

CREATE TRIGGER reject_hub_sync_head_identity_rewrite
    BEFORE UPDATE ON engram.hub_sync_heads
    FOR EACH ROW EXECUTE FUNCTION engram.reject_immutable_column_rewrite(
        'tenant_id',
        'site_id',
        'robot_id',
        'robot_boot_id',
        'admission_scope',
        'purpose_scope'
    );

CREATE TRIGGER reject_hub_sync_head_delete
    BEFORE DELETE OR TRUNCATE ON engram.hub_sync_heads
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.hub_sync_heads FROM PUBLIC;
REVOKE ALL ON engram.hub_sync_sessions FROM PUBLIC;
REVOKE ALL ON engram.hub_sync_checkpoints FROM PUBLIC;
REVOKE ALL ON engram.hub_sync_operations FROM PUBLIC;
REVOKE ALL ON engram.hub_sync_event_results FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_hub_sync_head() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_hub_sync_head_transition() FROM PUBLIC;

GRANT SELECT, INSERT ON engram.hub_sync_heads TO engram_app;
GRANT UPDATE (
    active_session_id,
    active_session_epoch,
    current_cursor_token,
    cursor_receipt_id,
    resolved_through_source_sequence,
    durable_watermark,
    updated_at
) ON engram.hub_sync_heads TO engram_app;
GRANT SELECT, INSERT ON engram.hub_sync_sessions TO engram_app;
GRANT SELECT, INSERT ON engram.hub_sync_checkpoints TO engram_app;
GRANT SELECT, INSERT ON engram.hub_sync_operations TO engram_app;
GRANT SELECT, INSERT ON engram.hub_sync_event_results TO engram_app;
