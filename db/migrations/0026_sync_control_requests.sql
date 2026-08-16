SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- M3-011E is a local-development foundation. A row is an audited command
-- request, not proof of dispatch, Edge application, or production Authority.
CREATE FUNCTION engram.sync_control_request_hash(
    request_control_request_id uuid,
    request_tenant_id uuid,
    request_site_id uuid,
    request_robot_id uuid,
    request_robot_boot_id uuid,
    request_requested_by uuid,
    request_trace_id bytea,
    request_lane text,
    request_command_type text,
    request_reason text,
    request_requested_at timestamptz,
    request_expires_at timestamptz,
    request_authorization_profile text,
    request_audit_event_id uuid,
    request_purpose text
)
RETURNS bytea
LANGUAGE sql
IMMUTABLE
PARALLEL SAFE
SET search_path = pg_catalog, public
RETURN public.digest(
    pg_catalog.convert_to(
        pg_catalog.jsonb_build_array(
            'engram.sync-control-request/v1',
            request_control_request_id::text,
            request_tenant_id::text,
            request_site_id::text,
            request_robot_id::text,
            request_robot_boot_id::text,
            request_requested_by::text,
            pg_catalog.encode(request_trace_id, 'hex'),
            request_lane,
            request_command_type,
            request_reason,
            extract(epoch FROM request_requested_at)::text,
            extract(epoch FROM request_expires_at)::text,
            request_authorization_profile,
            request_audit_event_id::text,
            request_purpose
        )::text,
        'UTF8'
    ),
    'sha256'
);

-- The generic audit_events.decision vocabulary describes memory/action
-- decisions and cannot truthfully encode control authorization. This dedicated
-- immutable audit fact keeps AUTHORIZED distinct while committing every
-- dispatch-bearing field through the canonical hash.
CREATE TABLE engram.sync_control_audit_events (
    audit_event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    control_request_id uuid NOT NULL UNIQUE,
    requested_by uuid NOT NULL,
    trace_id bytea NOT NULL,
    lane text NOT NULL,
    command_type text NOT NULL,
    reason text NOT NULL,
    requested_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    authorization_profile text NOT NULL,
    authorization_result text NOT NULL,
    canonical_request_hash bytea GENERATED ALWAYS AS (
        engram.sync_control_request_hash(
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
            purpose
        )
    ) STORED,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        audit_event_id,
        trace_id,
        purpose,
        canonical_request_hash
    ),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, requested_by)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id)
        REFERENCES engram.hub_sync_heads (
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id
        ),
    CHECK (uuid_extract_version(audit_event_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(control_request_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(robot_boot_id) IS NOT DISTINCT FROM 7),
    CHECK (
        octet_length(trace_id) = 16
        AND trace_id <> decode('00000000000000000000000000000000', 'hex')
    ),
    CHECK (lane = 'EVIDENCE'),
    CHECK (command_type = 'PAUSE_EVIDENCE_UPLOAD'),
    CHECK (
        octet_length(reason) >= 1
        AND octet_length(reason) <= 256
        AND reason = btrim(reason)
        AND reason !~ '[^\x20-\x7e]'
    ),
    CHECK (requested_at = date_trunc('milliseconds', requested_at)),
    CHECK (expires_at = date_trunc('milliseconds', expires_at)),
    CHECK (expires_at > requested_at),
    CHECK (expires_at <= requested_at + interval '10 minutes'),
    CHECK (
        authorization_profile = 'engram.local-sync-control-capability/v1'
    ),
    CHECK (authorization_result = 'AUTHORIZED'),
    CHECK (
        octet_length(purpose) >= 1
        AND octet_length(purpose) <= 256
        AND purpose = btrim(purpose)
        AND purpose <> '*'
        AND purpose !~ '[^\x20-\x7e]'
    ),
    CHECK (cardinality(purpose_scope) = 1),
    CHECK (purpose_scope[1] <> '*'),
    CHECK (purpose_scope = ARRAY[purpose])
);

CREATE TABLE engram.sync_control_requests (
    control_request_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    trace_id bytea NOT NULL,
    lane text NOT NULL,
    command_type text NOT NULL,
    reason text NOT NULL,
    requested_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    authorization_profile text NOT NULL,
    audit_event_id uuid NOT NULL UNIQUE,
    canonical_request_hash bytea GENERATED ALWAYS AS (
        engram.sync_control_request_hash(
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
            purpose
        )
    ) STORED,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        trace_id,
        purpose
    ),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, requested_by)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, robot_id, robot_boot_id)
        REFERENCES engram.hub_sync_heads (
            tenant_id,
            site_id,
            robot_id,
            robot_boot_id
        ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        audit_event_id,
        trace_id,
        purpose,
        canonical_request_hash
    ) REFERENCES engram.sync_control_audit_events (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        audit_event_id,
        trace_id,
        purpose,
        canonical_request_hash
    ),
    CHECK (uuid_extract_version(control_request_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(robot_boot_id) IS NOT DISTINCT FROM 7),
    CHECK (
        octet_length(trace_id) = 16
        AND trace_id <> decode('00000000000000000000000000000000', 'hex')
    ),
    CHECK (lane = 'EVIDENCE'),
    CHECK (command_type = 'PAUSE_EVIDENCE_UPLOAD'),
    CHECK (
        octet_length(reason) >= 1
        AND octet_length(reason) <= 256
        AND reason = btrim(reason)
        AND reason !~ '[^\x20-\x7e]'
    ),
    CHECK (requested_at = date_trunc('milliseconds', requested_at)),
    CHECK (expires_at = date_trunc('milliseconds', expires_at)),
    CHECK (expires_at > requested_at),
    CHECK (expires_at <= requested_at + interval '10 minutes'),
    CHECK (
        authorization_profile = 'engram.local-sync-control-capability/v1'
    ),
    CHECK (
        octet_length(purpose) >= 1
        AND octet_length(purpose) <= 256
        AND purpose = btrim(purpose)
        AND purpose <> '*'
        AND purpose !~ '[^\x20-\x7e]'
    ),
    CHECK (cardinality(purpose_scope) = 1),
    CHECK (purpose_scope[1] <> '*'),
    CHECK (purpose_scope = ARRAY[purpose])
);

-- Status is derived from ordered immutable facts. The first tranche records
-- one dispatch and at most one terminal outcome for a request; CONFLICT is a
-- later diagnostic fact and never rewrites the terminal result.
CREATE TABLE engram.sync_control_outcomes (
    outcome_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    control_request_id uuid NOT NULL,
    trace_id bytea NOT NULL,
    status text NOT NULL,
    observed_at timestamptz NOT NULL,
    session_id uuid,
    session_epoch numeric(20, 0),
    directive_id uuid,
    directive_revision numeric(20, 0),
    ack_message_id uuid,
    ack_operation_digest bytea,
    reason_code text,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        outcome_id
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        trace_id,
        purpose
    ) REFERENCES engram.sync_control_requests (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        trace_id,
        purpose
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ) REFERENCES engram.hub_sync_sessions (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch,
        session_id
    ),
    CHECK (uuid_extract_version(outcome_id) IS NOT DISTINCT FROM 7),
    CHECK (
        octet_length(trace_id) = 16
        AND trace_id <> decode('00000000000000000000000000000000', 'hex')
    ),
    CHECK (
        status IN (
            'DISPATCHED',
            'APPLIED',
            'REJECTED',
            'SUPERSEDED',
            'EXPIRED',
            'UNSUPPORTED',
            'CONFLICT'
        )
    ),
    CHECK (observed_at = date_trunc('milliseconds', observed_at)),
    CHECK (
        session_epoch IS NULL
        OR session_epoch BETWEEN 1 AND 18446744073709551615
    ),
    CHECK (
        directive_revision IS NULL
        OR directive_revision BETWEEN 1 AND 18446744073709551615
    ),
    CHECK (
        session_id IS NULL
        OR uuid_extract_version(session_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        directive_id IS NULL
        OR uuid_extract_version(directive_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        ack_message_id IS NULL
        OR uuid_extract_version(ack_message_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        ack_operation_digest IS NULL
        OR octet_length(ack_operation_digest) = 32
    ),
    CHECK (
        reason_code IS NULL
        OR (
            octet_length(reason_code) >= 1
            AND octet_length(reason_code) <= 128
            AND reason_code = btrim(reason_code)
            AND reason_code !~ '[^A-Z0-9_]'
        )
    ),
    CHECK (
        (status = 'DISPATCHED'
            AND session_id IS NOT NULL
            AND session_epoch IS NOT NULL
            AND directive_id IS NOT NULL
            AND directive_revision IS NOT NULL
            AND ack_message_id IS NULL
            AND ack_operation_digest IS NULL
            AND reason_code IS NULL)
        OR (status IN ('APPLIED', 'SUPERSEDED')
            AND session_id IS NOT NULL
            AND session_epoch IS NOT NULL
            AND directive_id IS NOT NULL
            AND directive_revision IS NOT NULL
            AND ack_message_id IS NOT NULL
            AND ack_operation_digest IS NOT NULL
            AND reason_code IS NULL)
        OR (status IN ('REJECTED', 'CONFLICT')
            AND session_id IS NOT NULL
            AND session_epoch IS NOT NULL
            AND directive_id IS NOT NULL
            AND directive_revision IS NOT NULL
            AND ack_message_id IS NOT NULL
            AND ack_operation_digest IS NOT NULL
            AND reason_code IS NOT NULL)
        OR (status = 'EXPIRED'
            AND (
                (session_id IS NULL
                    AND session_epoch IS NULL
                    AND directive_id IS NULL
                    AND directive_revision IS NULL
                    AND ack_message_id IS NULL
                    AND ack_operation_digest IS NULL)
                OR (session_id IS NOT NULL
                    AND session_epoch IS NOT NULL
                    AND directive_id IS NOT NULL
                    AND directive_revision IS NOT NULL
                    AND ack_message_id IS NOT NULL
                    AND ack_operation_digest IS NOT NULL)
            )
            AND reason_code IS NULL)
        OR (status = 'UNSUPPORTED'
            AND session_id IS NOT NULL
            AND session_epoch IS NOT NULL
            AND directive_id IS NULL
            AND directive_revision IS NULL
            AND ack_message_id IS NULL
            AND ack_operation_digest IS NULL
            AND reason_code IS NOT NULL)
    ),
    CHECK (
        (session_id IS NULL) = (session_epoch IS NULL)
        AND (directive_id IS NULL) = (directive_revision IS NULL)
        AND (ack_message_id IS NULL) = (ack_operation_digest IS NULL)
    ),
    CHECK (
        octet_length(purpose) >= 1
        AND octet_length(purpose) <= 256
        AND purpose = btrim(purpose)
        AND purpose <> '*'
        AND purpose !~ '[^\x20-\x7e]'
    ),
    CHECK (cardinality(purpose_scope) = 1),
    CHECK (purpose_scope[1] <> '*'),
    CHECK (purpose_scope = ARRAY[purpose])
);

CREATE INDEX sync_control_requests_pending_dispatch_idx
    ON engram.sync_control_requests (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        expires_at,
        requested_at,
        control_request_id
    );

CREATE INDEX sync_control_outcomes_ordered_idx
    ON engram.sync_control_outcomes (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id,
        observed_at,
        outcome_id
    );

CREATE UNIQUE INDEX sync_control_outcomes_one_dispatch_idx
    ON engram.sync_control_outcomes (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id
    )
    WHERE status = 'DISPATCHED';

CREATE UNIQUE INDEX sync_control_outcomes_one_terminal_idx
    ON engram.sync_control_outcomes (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        control_request_id
    )
    WHERE status IN (
        'APPLIED',
        'REJECTED',
        'SUPERSEDED',
        'EXPIRED',
        'UNSUPPORTED'
    );

CREATE UNIQUE INDEX sync_control_outcomes_ack_message_idx
    ON engram.sync_control_outcomes (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        ack_message_id
    )
    WHERE ack_message_id IS NOT NULL;

CREATE OR REPLACE FUNCTION engram.guard_sync_control_audit_event()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    robot_actor_type text;
    head_purpose_scope text[];
BEGIN
    SELECT robot.actor_type
    INTO robot_actor_type
    FROM engram.actors AS robot
    WHERE robot.tenant_id = NEW.tenant_id
      AND robot.site_id = NEW.site_id
      AND robot.actor_id = NEW.robot_id;

    SELECT head.purpose_scope
    INTO head_purpose_scope
    FROM engram.hub_sync_heads AS head
    WHERE head.tenant_id = NEW.tenant_id
      AND head.site_id = NEW.site_id
      AND head.robot_id = NEW.robot_id
      AND head.robot_boot_id = NEW.robot_boot_id;

    IF engram.current_actor_id() IS NULL
       OR engram.current_actor_id() IS DISTINCT FROM NEW.requested_by
       OR robot_actor_type IS DISTINCT FROM 'ROBOT'
       OR head_purpose_scope IS DISTINCT FROM NEW.purpose_scope THEN
        RAISE EXCEPTION 'sync control audit requires its current actor and exact robot boot'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_sync_control_audit_event
    BEFORE INSERT ON engram.sync_control_audit_events
    FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_audit_event();

CREATE OR REPLACE FUNCTION engram.guard_sync_control_request_audit()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF engram.current_actor_id() IS NULL
       OR engram.current_actor_id() IS DISTINCT FROM NEW.requested_by THEN
        RAISE EXCEPTION 'sync control request requires its exact prior audit event'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_sync_control_request_audit
    BEFORE INSERT ON engram.sync_control_requests
    FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_request_audit();

CREATE OR REPLACE FUNCTION engram.guard_sync_control_outcome_transition()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    request_requested_at timestamptz;
    request_expires_at timestamptz;
    session_purpose text;
    dispatched engram.sync_control_outcomes%ROWTYPE;
BEGIN
    PERFORM pg_catalog.pg_advisory_xact_lock(
        pg_catalog.hashtextextended(NEW.control_request_id::text, 26)
    );

    SELECT request.requested_at, request.expires_at
    INTO request_requested_at, request_expires_at
    FROM engram.sync_control_requests AS request
    WHERE request.tenant_id = NEW.tenant_id
      AND request.site_id = NEW.site_id
      AND request.robot_id = NEW.robot_id
      AND request.robot_boot_id = NEW.robot_boot_id
      AND request.control_request_id = NEW.control_request_id
      AND request.purpose = NEW.purpose;

    IF request_requested_at IS NULL
       OR NEW.observed_at < request_requested_at THEN
        RAISE EXCEPTION 'sync control outcome precedes its request'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status = 'EXPIRED'
       AND NEW.observed_at < request_expires_at THEN
        RAISE EXCEPTION 'sync control request cannot expire before its deadline'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status = 'DISPATCHED'
       AND NEW.observed_at >= request_expires_at THEN
        RAISE EXCEPTION 'expired sync control request cannot be dispatched'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.session_id IS NOT NULL THEN
        SELECT session.purpose_scope[1]
        INTO session_purpose
        FROM engram.hub_sync_sessions AS session
        WHERE session.tenant_id = NEW.tenant_id
          AND session.site_id = NEW.site_id
          AND session.robot_id = NEW.robot_id
          AND session.robot_boot_id = NEW.robot_boot_id
          AND session.session_epoch = NEW.session_epoch
          AND session.session_id = NEW.session_id;
        IF session_purpose IS NULL
           OR session_purpose = '*'
           OR session_purpose IS DISTINCT FROM NEW.purpose THEN
            RAISE EXCEPTION 'sync control outcome requires an exact-purpose session'
                USING ERRCODE = '23514';
        END IF;
    END IF;

    SELECT prior.*
    INTO dispatched
    FROM engram.sync_control_outcomes AS prior
    WHERE prior.tenant_id = NEW.tenant_id
      AND prior.site_id = NEW.site_id
      AND prior.robot_id = NEW.robot_id
      AND prior.robot_boot_id = NEW.robot_boot_id
      AND prior.control_request_id = NEW.control_request_id
      AND prior.status = 'DISPATCHED';

    IF NEW.status = 'DISPATCHED' THEN
        IF EXISTS (
            SELECT 1
            FROM engram.sync_control_outcomes AS prior
            WHERE prior.tenant_id = NEW.tenant_id
              AND prior.site_id = NEW.site_id
              AND prior.robot_id = NEW.robot_id
              AND prior.robot_boot_id = NEW.robot_boot_id
              AND prior.control_request_id = NEW.control_request_id
        ) THEN
            RAISE EXCEPTION 'sync control dispatch must be the first outcome'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.status IN ('APPLIED', 'REJECTED', 'SUPERSEDED', 'CONFLICT')
          OR (NEW.status = 'EXPIRED' AND NEW.directive_id IS NOT NULL) THEN
        IF dispatched.outcome_id IS NULL
           OR dispatched.session_id IS DISTINCT FROM NEW.session_id
           OR dispatched.session_epoch IS DISTINCT FROM NEW.session_epoch
           OR dispatched.directive_id IS DISTINCT FROM NEW.directive_id
           OR dispatched.directive_revision IS DISTINCT FROM NEW.directive_revision
           OR NEW.observed_at < dispatched.observed_at THEN
            RAISE EXCEPTION 'sync control acknowledgement requires its exact dispatch'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.status IN ('EXPIRED', 'UNSUPPORTED')
          AND EXISTS (
              SELECT 1
              FROM engram.sync_control_outcomes AS prior
              WHERE prior.tenant_id = NEW.tenant_id
                AND prior.site_id = NEW.site_id
                AND prior.robot_id = NEW.robot_id
                AND prior.robot_boot_id = NEW.robot_boot_id
                AND prior.control_request_id = NEW.control_request_id
          ) THEN
        RAISE EXCEPTION 'pre-dispatch terminal outcome must be the first outcome'
            USING ERRCODE = '23514';
    END IF;

    IF NEW.status <> 'CONFLICT'
       AND EXISTS (
           SELECT 1
           FROM engram.sync_control_outcomes AS prior
           WHERE prior.tenant_id = NEW.tenant_id
             AND prior.site_id = NEW.site_id
             AND prior.robot_id = NEW.robot_id
             AND prior.robot_boot_id = NEW.robot_boot_id
             AND prior.control_request_id = NEW.control_request_id
             AND prior.status IN (
                 'APPLIED',
                 'REJECTED',
                 'SUPERSEDED',
                 'EXPIRED',
                 'UNSUPPORTED'
             )
       ) THEN
        RAISE EXCEPTION 'sync control request already has a terminal outcome'
            USING ERRCODE = '23514';
    END IF;

    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_sync_control_outcome_transition
    BEFORE INSERT ON engram.sync_control_outcomes
    FOR EACH ROW EXECUTE FUNCTION engram.guard_sync_control_outcome_transition();

ALTER TABLE engram.sync_control_audit_events ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.sync_control_audit_events FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.sync_control_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.sync_control_requests FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.sync_control_outcomes ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.sync_control_outcomes FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.sync_control_audit_events
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.sync_control_audit_events
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.sync_control_audit_events
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE POLICY engram_context_guard ON engram.sync_control_requests
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.sync_control_requests
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.sync_control_requests
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE POLICY engram_context_guard ON engram.sync_control_outcomes
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.sync_control_outcomes
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.sync_control_outcomes
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE TRIGGER reject_sync_control_audit_event_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.sync_control_audit_events
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
CREATE TRIGGER reject_sync_control_request_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.sync_control_requests
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
CREATE TRIGGER reject_sync_control_outcome_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.sync_control_outcomes
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.sync_control_audit_events FROM PUBLIC;
REVOKE ALL ON engram.sync_control_requests FROM PUBLIC;
REVOKE ALL ON engram.sync_control_outcomes FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.sync_control_request_hash(
    uuid, uuid, uuid, uuid, uuid, uuid, bytea, text, text, text,
    timestamptz, timestamptz, text, uuid, text
) FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_sync_control_audit_event() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_sync_control_request_audit() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_sync_control_outcome_transition() FROM PUBLIC;

-- This foundation is intentionally inert until the authenticated Hub writer
-- lands. The general application role may inspect scoped facts but cannot mint
-- authorization, requests, or outcomes, nor execute the canonical hash helper.
GRANT SELECT ON engram.sync_control_audit_events TO engram_app;
GRANT SELECT ON engram.sync_control_requests TO engram_app;
GRANT SELECT ON engram.sync_control_outcomes TO engram_app;
GRANT SELECT ON engram.sync_control_audit_events TO engram_readonly;
GRANT SELECT ON engram.sync_control_requests TO engram_readonly;
GRANT SELECT ON engram.sync_control_outcomes TO engram_readonly;
