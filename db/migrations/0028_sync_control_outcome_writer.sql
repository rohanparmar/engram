SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M3-011G keeps the local-development control ledger append-only while giving
-- the authenticated Hub two narrow outcome-writing seams. Stream integration
-- remains responsible for deciding which exact negotiated Draft version
-- supports operator Pause; the database only verifies the immutable session
-- version supplied by that already-negotiated stream.

CREATE POLICY sync_control_writer_owner_audit_read
    ON engram.sync_control_audit_events
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY sync_control_writer_owner_session_read
    ON engram.hub_sync_sessions
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (engram.context_matches(tenant_id, site_id, purpose_scope));

-- PostgreSQL evaluates SELECT ... FOR UPDATE against UPDATE policies as well
-- as SELECT policies. This policy lets the owner-backed writer lock only the
-- current trusted Scope; it does not grant the application role direct UPDATE.
CREATE POLICY sync_control_writer_owner_head_lock
    ON engram.hub_sync_heads
    AS PERMISSIVE FOR UPDATE TO engram_owner
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY sync_control_writer_owner_outcome_insert
    ON engram.sync_control_outcomes
    AS PERMISSIVE FOR INSERT TO engram_owner
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

-- The accepted Draft Hub controller emits at most one directive revision per
-- session. Keep revision 1 truthful by making a second distinct dispatch in
-- the same session impossible even outside the narrow writer.
CREATE UNIQUE INDEX sync_control_outcomes_one_session_dispatch_idx
    ON engram.sync_control_outcomes (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_id,
        session_epoch
    )
    WHERE status = 'DISPATCHED';

CREATE FUNCTION engram.dispatch_sync_pause(
    p_control_request_id uuid,
    p_session_id uuid,
    p_session_epoch numeric,
    p_selected_protocol_version text
)
RETURNS TABLE (
    writer_result text,
    outcome_id uuid,
    control_request_id uuid,
    status text,
    trace_id bytea,
    reason text,
    expires_at timestamptz,
    session_id uuid,
    session_epoch numeric,
    directive_id uuid,
    directive_revision numeric,
    selected_protocol_version text
)
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, engram, public
AS $function$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_purpose text;
    trusted_purpose_scope text[];
    request_row engram.sync_control_requests%ROWTYPE;
    existing_outcome engram.sync_control_outcomes%ROWTYPE;
    existing_outcome_commit_status text;
    observed_at_value timestamptz;
    generated_outcome_id uuid;
    generated_directive_id uuid;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'sync control dispatch writer requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_purpose := engram.current_purpose();
    trusted_purpose_scope := ARRAY[trusted_purpose];

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR engram.current_actor_id() IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR octet_length(trusted_purpose) < 1
       OR octet_length(trusted_purpose) > 256
       OR trusted_purpose <> btrim(trusted_purpose)
       OR trusted_purpose ~ '[^\x20-\x7e]'
       OR p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_session_id IS NULL
       OR uuid_extract_version(p_session_id) IS DISTINCT FROM 7
       OR p_session_epoch IS NULL
       OR p_session_epoch < 1
       OR p_session_epoch > 18446744073709551615
       OR p_session_epoch <> trunc(p_session_epoch)
       OR p_selected_protocol_version IS NULL
       OR octet_length(p_selected_protocol_version) < 1
       OR octet_length(p_selected_protocol_version) > 128
       OR p_selected_protocol_version <> btrim(p_selected_protocol_version)
       OR p_selected_protocol_version ~ '[^\x21-\x7e]'
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    SELECT request.*
    INTO request_row
    FROM engram.sync_control_requests AS request
    JOIN engram.sync_control_audit_events AS audit
      ON audit.tenant_id = request.tenant_id
     AND audit.site_id = request.site_id
     AND audit.robot_id = request.robot_id
     AND audit.robot_boot_id = request.robot_boot_id
     AND audit.control_request_id = request.control_request_id
     AND audit.audit_event_id = request.audit_event_id
     AND audit.trace_id = request.trace_id
     AND audit.lane = request.lane
     AND audit.command_type = request.command_type
     AND audit.reason = request.reason
     AND audit.requested_at = request.requested_at
     AND audit.expires_at = request.expires_at
     AND audit.authorization_profile = request.authorization_profile
     AND audit.purpose = request.purpose
     AND audit.canonical_request_hash = request.canonical_request_hash
     AND audit.authorization_result = 'AUTHORIZED'
    WHERE request.tenant_id = trusted_tenant_id
      AND request.site_id = trusted_site_id
      AND request.control_request_id = p_control_request_id
      AND request.purpose = trusted_purpose
      AND request.purpose_scope = trusted_purpose_scope
      AND request.lane = 'EVIDENCE'
      AND request.command_type = 'PAUSE_EVIDENCE_UPLOAD'
      -- Admission and dispatch are separate durable phases. A request created
      -- by this still-open transaction is not dispatchable.
      AND pg_xact_status(request.xmin::text::xid8) = 'committed';

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    -- Match the Hub stream's lock order: scope advisory lock, then command
    -- advisory lock, then head row lock. The request supplies the exact Scope
    -- before either lock; taking the command lock first would deadlock a future
    -- stream transaction that already owns the Scope while calling this writer.
    PERFORM pg_advisory_xact_lock(
        hashtextextended(
            request_row.tenant_id::text || ':'
                || request_row.site_id::text || ':'
                || request_row.robot_id::text || ':'
                || request_row.robot_boot_id::text,
            0
        )
    );

    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 28)
    );

    PERFORM 1
    FROM engram.hub_sync_heads AS head
    WHERE head.tenant_id = request_row.tenant_id
      AND head.site_id = request_row.site_id
      AND head.robot_id = request_row.robot_id
      AND head.robot_boot_id = request_row.robot_boot_id
      AND head.purpose_scope = request_row.purpose_scope
      AND head.active_session_id = p_session_id
      AND head.active_session_epoch = p_session_epoch
    FOR UPDATE;

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    IF NOT EXISTS (
           SELECT 1
           FROM engram.hub_sync_sessions AS session
           WHERE session.tenant_id = request_row.tenant_id
             AND session.site_id = request_row.site_id
             AND session.robot_id = request_row.robot_id
             AND session.robot_boot_id = request_row.robot_boot_id
             AND session.session_id = p_session_id
             AND session.session_epoch = p_session_epoch
             AND session.purpose_scope = request_row.purpose_scope
             AND session.selected_protocol_version = p_selected_protocol_version
       ) THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    SELECT outcome.*
    INTO existing_outcome
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status <> 'CONFLICT'
    ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
    LIMIT 1;

    IF FOUND THEN
        SELECT pg_xact_status(outcome.xmin::text::xid8)
        INTO existing_outcome_commit_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.outcome_id = existing_outcome.outcome_id;
    END IF;

    IF FOUND
       AND existing_outcome.status = 'DISPATCHED'
       AND existing_outcome.session_id = p_session_id
       AND existing_outcome.session_epoch = p_session_epoch
       AND existing_outcome_commit_status = 'committed'
    THEN
        RETURN QUERY SELECT
            'EXACT_REPLAY'::text,
            existing_outcome.outcome_id,
            request_row.control_request_id,
            existing_outcome.status,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            existing_outcome.session_id,
            existing_outcome.session_epoch,
            existing_outcome.directive_id,
            existing_outcome.directive_revision,
            p_selected_protocol_version;
        RETURN;
    ELSIF FOUND
          AND existing_outcome.status = 'DISPATCHED'
          AND existing_outcome.session_id = p_session_id
          AND existing_outcome.session_epoch = p_session_epoch
    THEN
        -- The first call has written only an uncommitted candidate. Returning
        -- no delivery fields makes a later committed exact replay the sole
        -- source of wire authority.
        RETURN QUERY SELECT
            'PENDING_COMMIT'::text,
            NULL::uuid,
            request_row.control_request_id,
            'DISPATCHED'::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    ELSIF FOUND THEN
        -- A terminal result or a dispatch from an earlier session is history,
        -- not permission to emit old session-bound bytes on this stream.
        RETURN QUERY SELECT
            'ALREADY_RECORDED'::text,
            existing_outcome.outcome_id,
            request_row.control_request_id,
            existing_outcome.status,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            p_selected_protocol_version;
        RETURN;
    END IF;

    observed_at_value := date_trunc('milliseconds', clock_timestamp());
    generated_outcome_id := uuidv7();

    IF observed_at_value >= request_row.expires_at THEN
        INSERT INTO engram.sync_control_outcomes (
            outcome_id,
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            control_request_id,
            trace_id,
            status,
            observed_at,
            purpose,
            purpose_scope
        ) VALUES (
            generated_outcome_id,
            request_row.tenant_id,
            request_row.site_id,
            request_row.robot_id,
            request_row.robot_boot_id,
            request_row.control_request_id,
            request_row.trace_id,
            'EXPIRED',
            observed_at_value,
            request_row.purpose,
            request_row.purpose_scope
        );

        RETURN QUERY SELECT
            'CREATED'::text,
            generated_outcome_id,
            request_row.control_request_id,
            'EXPIRED'::text,
            request_row.trace_id,
            request_row.reason,
            request_row.expires_at,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            p_selected_protocol_version;
        RETURN;
    END IF;

    IF EXISTS (
           SELECT 1
           FROM engram.sync_control_outcomes AS outcome
           WHERE outcome.tenant_id = request_row.tenant_id
             AND outcome.site_id = request_row.site_id
             AND outcome.robot_id = request_row.robot_id
             AND outcome.robot_boot_id = request_row.robot_boot_id
             AND outcome.session_id = p_session_id
             AND outcome.session_epoch = p_session_epoch
             AND outcome.status = 'DISPATCHED'
       ) THEN
        -- This Draft controller supports one revision only. Leave the current
        -- request pending for a later session instead of reusing revision 1.
        RETURN QUERY SELECT
            'SESSION_LIMIT'::text,
            NULL::uuid,
            request_row.control_request_id,
            NULL::text,
            NULL::bytea,
            NULL::text,
            NULL::timestamptz,
            NULL::uuid,
            NULL::numeric,
            NULL::uuid,
            NULL::numeric,
            NULL::text;
        RETURN;
    END IF;

    generated_directive_id := uuidv7();
    INSERT INTO engram.sync_control_outcomes (
        outcome_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        trace_id,
        status,
        observed_at,
        session_id,
        session_epoch,
        directive_id,
        directive_revision,
        purpose,
        purpose_scope
    ) VALUES (
        generated_outcome_id,
        request_row.tenant_id,
        request_row.site_id,
        request_row.robot_id,
        request_row.robot_boot_id,
        request_row.control_request_id,
        request_row.trace_id,
        'DISPATCHED',
        observed_at_value,
        p_session_id,
        p_session_epoch,
        generated_directive_id,
        1,
        request_row.purpose,
        request_row.purpose_scope
    );

    RETURN QUERY SELECT
        'CREATED'::text,
        generated_outcome_id,
        request_row.control_request_id,
        'DISPATCHED'::text,
        NULL::bytea,
        NULL::text,
        NULL::timestamptz,
        NULL::uuid,
        NULL::numeric,
        NULL::uuid,
        NULL::numeric,
        NULL::text;
END
$function$;

CREATE FUNCTION engram.record_sync_pause_ack(
    p_control_request_id uuid,
    p_session_id uuid,
    p_session_epoch numeric,
    p_directive_id uuid,
    p_directive_revision numeric,
    p_ack_message_id uuid,
    p_ack_operation_digest bytea,
    p_status text
)
RETURNS TABLE (
    writer_result text,
    outcome_id uuid,
    control_request_id uuid,
    status text
)
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, engram, public
AS $function$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_purpose text;
    request_row engram.sync_control_requests%ROWTYPE;
    dispatched engram.sync_control_outcomes%ROWTYPE;
    existing_terminal engram.sync_control_outcomes%ROWTYPE;
    existing_terminal_commit_status text;
    generated_outcome_id uuid;
    observed_at_value timestamptz;
    reason_code_value text;
    conflict_constraint text;
BEGIN
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION
            'sync control acknowledgement writer requires read committed isolation'
            USING ERRCODE = '25001';
    END IF;

    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_purpose := engram.current_purpose();

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR engram.current_actor_id() IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_session_id IS NULL
       OR uuid_extract_version(p_session_id) IS DISTINCT FROM 7
       OR p_session_epoch IS NULL
       OR p_session_epoch < 1
       OR p_session_epoch > 18446744073709551615
       OR p_session_epoch <> trunc(p_session_epoch)
       OR p_directive_id IS NULL
       OR uuid_extract_version(p_directive_id) IS DISTINCT FROM 7
       OR p_directive_revision IS NULL
       OR p_directive_revision < 1
       OR p_directive_revision > 18446744073709551615
       OR p_directive_revision <> trunc(p_directive_revision)
       OR p_ack_message_id IS NULL
       OR uuid_extract_version(p_ack_message_id) IS DISTINCT FROM 7
       OR p_ack_operation_digest IS NULL
       OR octet_length(p_ack_operation_digest) <> 32
       OR p_status IS NULL
       OR p_status NOT IN ('APPLIED', 'REJECTED', 'SUPERSEDED', 'EXPIRED')
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text;
        RETURN;
    END IF;

    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 28)
    );

    SELECT request.*
    INTO request_row
    FROM engram.sync_control_requests AS request
    WHERE request.tenant_id = trusted_tenant_id
      AND request.site_id = trusted_site_id
      AND request.control_request_id = p_control_request_id
      AND request.purpose = trusted_purpose
      AND request.purpose_scope = ARRAY[trusted_purpose]
      AND pg_xact_status(request.xmin::text::xid8) = 'committed';

    SELECT outcome.*
    INTO dispatched
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status = 'DISPATCHED'
      AND outcome.session_id = p_session_id
      AND outcome.session_epoch = p_session_epoch
      AND outcome.directive_id = p_directive_id
      AND outcome.directive_revision = p_directive_revision
      AND pg_xact_status(outcome.xmin::text::xid8) = 'committed';

    IF request_row.control_request_id IS NULL OR NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text;
        RETURN;
    END IF;

    SELECT outcome.*
    INTO existing_terminal
    FROM engram.sync_control_outcomes AS outcome
    WHERE outcome.tenant_id = request_row.tenant_id
      AND outcome.site_id = request_row.site_id
      AND outcome.robot_id = request_row.robot_id
      AND outcome.robot_boot_id = request_row.robot_boot_id
      AND outcome.control_request_id = request_row.control_request_id
      AND outcome.purpose = request_row.purpose
      AND outcome.status IN (
          'APPLIED', 'REJECTED', 'SUPERSEDED', 'EXPIRED', 'UNSUPPORTED'
      )
    ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
    LIMIT 1;

    IF FOUND THEN
        SELECT pg_xact_status(outcome.xmin::text::xid8)
        INTO existing_terminal_commit_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.outcome_id = existing_terminal.outcome_id;
    END IF;

    reason_code_value := CASE WHEN p_status = 'REJECTED'
        THEN 'EDGE_REJECTED'
        ELSE NULL
    END;

    IF FOUND THEN
        IF existing_terminal_commit_status IS DISTINCT FROM 'committed' THEN
            RETURN QUERY SELECT
                'PENDING_COMMIT'::text,
                NULL::uuid,
                request_row.control_request_id,
                NULL::text;
        ELSIF existing_terminal.session_id = p_session_id
           AND existing_terminal.session_epoch = p_session_epoch
           AND existing_terminal.directive_id = p_directive_id
           AND existing_terminal.directive_revision = p_directive_revision
           AND existing_terminal.ack_message_id = p_ack_message_id
           AND existing_terminal.ack_operation_digest = p_ack_operation_digest
           AND existing_terminal.status = p_status
           AND existing_terminal.reason_code IS NOT DISTINCT FROM reason_code_value
        THEN
            RETURN QUERY SELECT
                'EXACT_REPLAY'::text,
                existing_terminal.outcome_id,
                request_row.control_request_id,
                existing_terminal.status;
        ELSE
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                existing_terminal.outcome_id,
                request_row.control_request_id,
                existing_terminal.status;
        END IF;
        RETURN;
    END IF;

    generated_outcome_id := uuidv7();
    observed_at_value := date_trunc('milliseconds', clock_timestamp());
    BEGIN
        INSERT INTO engram.sync_control_outcomes (
            outcome_id,
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id,
            control_request_id,
            trace_id,
            status,
            observed_at,
            session_id,
            session_epoch,
            directive_id,
            directive_revision,
            ack_message_id,
            ack_operation_digest,
            reason_code,
            purpose,
            purpose_scope
        ) VALUES (
            generated_outcome_id,
            request_row.tenant_id,
            request_row.site_id,
            request_row.robot_id,
            request_row.robot_boot_id,
            request_row.control_request_id,
            request_row.trace_id,
            p_status,
            observed_at_value,
            p_session_id,
            p_session_epoch,
            p_directive_id,
            p_directive_revision,
            p_ack_message_id,
            p_ack_operation_digest,
            reason_code_value,
            request_row.purpose,
            request_row.purpose_scope
        );
    EXCEPTION
        WHEN unique_violation THEN
            GET STACKED DIAGNOSTICS conflict_constraint = CONSTRAINT_NAME;
            IF conflict_constraint IS DISTINCT FROM
               'sync_control_outcomes_ack_message_idx' THEN
                RAISE;
            END IF;
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                NULL::uuid,
                request_row.control_request_id,
                NULL::text;
            RETURN;
    END;

    RETURN QUERY SELECT
        'CREATED'::text,
        generated_outcome_id,
        request_row.control_request_id,
        p_status;
END
$function$;

ALTER FUNCTION engram.dispatch_sync_pause(uuid, uuid, numeric, text)
    OWNER TO engram_owner;
ALTER FUNCTION engram.record_sync_pause_ack(
    uuid, uuid, numeric, uuid, numeric, uuid, bytea, text
) OWNER TO engram_owner;

REVOKE SELECT, INSERT ON engram.sync_control_outcomes
    FROM engram_app;
GRANT SELECT (
    outcome_id,
    tenant_id,
    site_id,
    robot_id,
    robot_boot_id,
    control_request_id,
    status,
    observed_at,
    reason_code,
    purpose,
    purpose_scope
) ON engram.sync_control_outcomes TO engram_app;
REVOKE INSERT ON engram.sync_control_outcomes FROM engram_readonly;
REVOKE ALL ON FUNCTION engram.dispatch_sync_pause(
    uuid, uuid, numeric, text
) FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.dispatch_sync_pause(
    uuid, uuid, numeric, text
) FROM engram_readonly;
REVOKE ALL ON FUNCTION engram.record_sync_pause_ack(
    uuid, uuid, numeric, uuid, numeric, uuid, bytea, text
) FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.record_sync_pause_ack(
    uuid, uuid, numeric, uuid, numeric, uuid, bytea, text
) FROM engram_readonly;
GRANT EXECUTE ON FUNCTION engram.dispatch_sync_pause(
    uuid, uuid, numeric, text
) TO engram_app;
GRANT EXECUTE ON FUNCTION engram.record_sync_pause_ack(
    uuid, uuid, numeric, uuid, numeric, uuid, bytea, text
) TO engram_app;
