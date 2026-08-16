SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M3-011F is a local-development admission seam. The function creates an
-- authorized request and its dedicated audit fact, but it does not dispatch
-- anything or establish production Authority.

-- FORCE ROW LEVEL SECURITY applies to the owner too. These policies expose
-- only the current trusted tenant/site rows needed by the definer function.
CREATE POLICY sync_control_admit_owner_actor_read ON engram.actors
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (
        tenant_id = engram.current_tenant_id()
        AND site_id = engram.current_site_id()
    );

CREATE POLICY sync_control_admit_owner_head_read ON engram.hub_sync_heads
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (
        tenant_id = engram.current_tenant_id()
        AND site_id = engram.current_site_id()
    );

CREATE POLICY sync_control_admit_owner_request_read
    ON engram.sync_control_requests
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY sync_control_admit_owner_outcome_read
    ON engram.sync_control_outcomes
    AS PERMISSIVE FOR SELECT TO engram_owner
    USING (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY sync_control_admit_owner_audit_insert
    ON engram.sync_control_audit_events
    AS PERMISSIVE FOR INSERT TO engram_owner
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY sync_control_admit_owner_request_insert
    ON engram.sync_control_requests
    AS PERMISSIVE FOR INSERT TO engram_owner
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE FUNCTION engram.admit_sync_pause(
    p_control_request_id uuid,
    p_robot_id uuid,
    p_robot_boot_id uuid,
    p_reason text,
    p_lifetime_milliseconds bigint
)
RETURNS TABLE (
    admission_result text,
    control_request_id uuid,
    audit_event_id uuid,
    outcome_id uuid,
    status text,
    requested_at timestamptz,
    expires_at timestamptz
)
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog, engram, public
AS $function$
DECLARE
    trusted_tenant_id uuid;
    trusted_site_id uuid;
    trusted_actor_id uuid;
    trusted_purpose text;
    trusted_purpose_scope text[];
    requested_at_value timestamptz;
    expires_at_value timestamptz;
    generated_audit_event_id uuid;
    generated_trace_id bytea;
    existing_audit_event_id uuid;
    existing_robot_id uuid;
    existing_robot_boot_id uuid;
    existing_requested_by uuid;
    existing_reason text;
    existing_requested_at timestamptz;
    existing_expires_at timestamptz;
    existing_purpose text;
    existing_outcome_id uuid;
    existing_status text;
    ignored_head_purpose_scope text[];
    conflict_constraint text;
BEGIN
    trusted_tenant_id := engram.current_tenant_id();
    trusted_site_id := engram.current_site_id();
    trusted_actor_id := engram.current_actor_id();
    trusted_purpose := engram.current_purpose();
    trusted_purpose_scope := ARRAY[trusted_purpose];

    IF trusted_tenant_id IS NULL
       OR trusted_site_id IS NULL
       OR trusted_actor_id IS NULL
       OR trusted_purpose IS NULL
       OR trusted_purpose = '*'
       OR octet_length(trusted_purpose) < 1
       OR octet_length(trusted_purpose) > 256
       OR trusted_purpose <> btrim(trusted_purpose)
       OR trusted_purpose ~ '[^\x20-\x7e]'
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    IF p_control_request_id IS NULL
       OR uuid_extract_version(p_control_request_id) IS DISTINCT FROM 7
       OR p_robot_id IS NULL
       OR uuid_extract_version(p_robot_id) IS DISTINCT FROM 7
       OR p_robot_boot_id IS NULL
       OR uuid_extract_version(p_robot_boot_id) IS DISTINCT FROM 7
       OR p_reason IS NULL
       OR octet_length(p_reason) < 1
       OR octet_length(p_reason) > 256
       OR p_reason <> btrim(p_reason)
       OR p_reason ~ '[^\x20-\x7e]'
       OR p_lifetime_milliseconds IS NULL
       OR p_lifetime_milliseconds < 1
       OR p_lifetime_milliseconds > 600000
    THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- This lock serializes all retries for one caller-minted command ID while
    -- leaving independent control requests concurrent.
    PERFORM pg_advisory_xact_lock(
        hashtextextended(p_control_request_id::text, 27)
    );

    -- The requester's actor row is part of trusted context, not caller input.
    -- Requiring its purpose scope here avoids turning a malformed GUC into a
    -- foreign-key error inside the security-definer transaction.
    IF NOT EXISTS (
        SELECT 1
        FROM engram.actors AS requester
        WHERE requester.tenant_id = trusted_tenant_id
          AND requester.site_id = trusted_site_id
          AND requester.actor_id = trusted_actor_id
          AND (
              '*' = ANY (requester.purpose_scope)
              OR trusted_purpose = ANY (requester.purpose_scope)
          )
    ) THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- Head and robot visibility are deliberately exact. A hidden, unknown, or
    -- wrong-purpose target has one non-disclosing structured result, including
    -- when the caller reuses an existing command ID.
    SELECT head.purpose_scope
    INTO ignored_head_purpose_scope
    FROM engram.hub_sync_heads AS head
    JOIN engram.actors AS robot
      ON robot.tenant_id = head.tenant_id
     AND robot.site_id = head.site_id
     AND robot.actor_id = head.robot_id
    WHERE head.tenant_id = trusted_tenant_id
      AND head.site_id = trusted_site_id
      AND head.robot_id = p_robot_id
      AND head.robot_boot_id = p_robot_boot_id
      AND robot.actor_type = 'ROBOT'
      AND head.purpose_scope = trusted_purpose_scope;

    IF NOT FOUND THEN
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
        RETURN;
    END IF;

    -- A caller in the trusted current scope receives the original immutable
    -- identities only when the target, reason, purpose, and lifetime are
    -- byte-for-byte equivalent.
    SELECT
        request.audit_event_id,
        request.robot_id,
        request.robot_boot_id,
        request.requested_by,
        request.reason,
        request.requested_at,
        request.expires_at,
        request.purpose
    INTO
        existing_audit_event_id,
        existing_robot_id,
        existing_robot_boot_id,
        existing_requested_by,
        existing_reason,
        existing_requested_at,
        existing_expires_at,
        existing_purpose
    FROM engram.sync_control_requests AS request
    WHERE request.control_request_id = p_control_request_id;

    IF FOUND THEN
        SELECT outcome.outcome_id, outcome.status
        INTO existing_outcome_id, existing_status
        FROM engram.sync_control_outcomes AS outcome
        WHERE outcome.tenant_id = trusted_tenant_id
          AND outcome.site_id = trusted_site_id
          AND outcome.robot_id = existing_robot_id
          AND outcome.robot_boot_id = existing_robot_boot_id
          AND outcome.control_request_id = p_control_request_id
          AND outcome.purpose = existing_purpose
          AND outcome.status <> 'CONFLICT'
        ORDER BY outcome.observed_at DESC, outcome.outcome_id DESC
        LIMIT 1;

        IF existing_robot_id = p_robot_id
           AND existing_robot_boot_id = p_robot_boot_id
           AND existing_requested_by = trusted_actor_id
           AND existing_reason = p_reason
           AND existing_purpose = trusted_purpose
           AND existing_expires_at - existing_requested_at =
               p_lifetime_milliseconds * interval '1 millisecond'
        THEN
            RETURN QUERY SELECT
                'EXACT_REPLAY'::text,
                p_control_request_id,
                existing_audit_event_id,
                existing_outcome_id,
                COALESCE(existing_status, 'PENDING_EDGE_CONTACT')::text,
                existing_requested_at,
                existing_expires_at;
        ELSE
            RETURN QUERY SELECT
                'IDEMPOTENCY_CONFLICT'::text,
                p_control_request_id,
                existing_audit_event_id,
                existing_outcome_id,
                COALESCE(existing_status, 'PENDING_EDGE_CONTACT')::text,
                existing_requested_at,
                existing_expires_at;
        END IF;
        RETURN;
    END IF;

    requested_at_value := date_trunc('milliseconds', clock_timestamp());
    expires_at_value := requested_at_value
        + (p_lifetime_milliseconds * interval '1 millisecond');
    generated_audit_event_id := uuidv7();

    LOOP
        generated_trace_id := gen_random_bytes(16);
        EXIT WHEN generated_trace_id <>
            decode('00000000000000000000000000000000', 'hex');
    END LOOP;

    INSERT INTO engram.sync_control_audit_events (
        audit_event_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        requested_by,
        trace_id,
        lane,
        command_type,
        reason,
        requested_at,
        expires_at,
        authorization_profile,
        authorization_result,
        purpose,
        purpose_scope
    ) VALUES (
        generated_audit_event_id,
        trusted_tenant_id,
        trusted_site_id,
        p_robot_id,
        p_robot_boot_id,
        p_control_request_id,
        trusted_actor_id,
        generated_trace_id,
        'EVIDENCE',
        'PAUSE_EVIDENCE_UPLOAD',
        p_reason,
        requested_at_value,
        expires_at_value,
        'engram.local-sync-control-capability/v1',
        'AUTHORIZED',
        trusted_purpose,
        trusted_purpose_scope
    );

    INSERT INTO engram.sync_control_requests (
        control_request_id,
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        requested_by,
        trace_id,
        lane,
        command_type,
        reason,
        requested_at,
        expires_at,
        authorization_profile,
        audit_event_id,
        purpose,
        purpose_scope
    ) VALUES (
        p_control_request_id,
        trusted_tenant_id,
        trusted_site_id,
        p_robot_id,
        p_robot_boot_id,
        trusted_actor_id,
        generated_trace_id,
        'EVIDENCE',
        'PAUSE_EVIDENCE_UPLOAD',
        p_reason,
        requested_at_value,
        expires_at_value,
        'engram.local-sync-control-capability/v1',
        generated_audit_event_id,
        trusted_purpose,
        trusted_purpose_scope
    );

    RETURN QUERY SELECT
        'CREATED'::text,
        p_control_request_id,
        generated_audit_event_id,
        NULL::uuid,
        'PENDING_EDGE_CONTACT'::text,
        requested_at_value,
        expires_at_value;
EXCEPTION
    WHEN unique_violation THEN
        -- A command ID that exists outside the current RLS scope is not
        -- disclosed. The structured result is the same non-disclosing
        -- NOT_FOUND shape; exact in-scope replays were returned above.
        GET STACKED DIAGNOSTICS conflict_constraint = CONSTRAINT_NAME;
        IF conflict_constraint NOT IN (
            'sync_control_requests_pkey',
            'sync_control_requests_audit_event_id_key',
            'sync_control_audit_events_pkey',
            'sync_control_audit_events_control_request_id_key'
        ) THEN
            RAISE;
        END IF;
        RETURN QUERY SELECT
            'NOT_FOUND'::text,
            NULL::uuid,
            NULL::uuid,
            NULL::uuid,
            'NOT_FOUND'::text,
            NULL::timestamptz,
            NULL::timestamptz;
END
$function$;

ALTER FUNCTION engram.admit_sync_pause(uuid, uuid, uuid, text, bigint)
    OWNER TO engram_owner;

REVOKE INSERT ON engram.sync_control_audit_events FROM engram_app, engram_readonly;
REVOKE INSERT ON engram.sync_control_requests FROM engram_app, engram_readonly;
REVOKE EXECUTE ON FUNCTION engram.sync_control_request_hash(
    uuid, uuid, uuid, uuid, uuid, uuid, bytea, text, text, text,
    timestamptz, timestamptz, text, uuid, text
) FROM engram_app, engram_readonly;
REVOKE ALL ON FUNCTION engram.admit_sync_pause(
    uuid, uuid, uuid, text, bigint
) FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.admit_sync_pause(
    uuid, uuid, uuid, text, bigint
) FROM engram_readonly;
GRANT EXECUTE ON FUNCTION engram.admit_sync_pause(
    uuid, uuid, uuid, text, bigint
) TO engram_app;
