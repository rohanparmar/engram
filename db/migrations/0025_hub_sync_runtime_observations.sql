SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Runtime sync-session lifecycle is an append-only observation history.  It is
-- deliberately separate from hub_sync_heads: head timestamps describe cursor
-- arbitration, not liveness or last-seen time.
CREATE TABLE engram.hub_sync_runtime_observations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    robot_boot_id uuid NOT NULL,
    session_id uuid NOT NULL,
    session_epoch numeric(20, 0) NOT NULL,
    server_observation_id uuid NOT NULL DEFAULT uuidv7(),
    message_id bytea NOT NULL,
    operation_digest bytea NOT NULL,
    producer_revision numeric(20, 0) NOT NULL,
    observation_kind text NOT NULL,
    transport_profile text NOT NULL,
    observed_at_seconds bigint NOT NULL,
    observed_at_nanos integer NOT NULL,
    last_local_source_sequence numeric(20, 0),
    last_acknowledged_source_sequence numeric(20, 0),
    cursor_token bytea,
    cursor_receipt_id uuid,
    cursor_tenant_id uuid,
    cursor_site_id uuid,
    cursor_robot_id uuid,
    cursor_robot_boot_id uuid,
    cursor_resolved_through_source_sequence numeric(20, 0),
    canonical_observation_bytes bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, robot_id, robot_boot_id, message_id),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        server_observation_id
    ),
    UNIQUE (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_id,
        session_epoch,
        producer_revision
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
    CHECK (uuid_extract_version(session_id) IS NOT DISTINCT FROM 7),
    CHECK (session_epoch BETWEEN 1 AND 18446744073709551615),
    CHECK (uuid_extract_version(server_observation_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(message_id) BETWEEN 1 AND 64),
    CHECK (octet_length(operation_digest) = 32),
    CHECK (producer_revision BETWEEN 1 AND 18446744073709551615),
    CHECK (observation_kind IN ('HEARTBEAT', 'GOODBYE')),
    CHECK (
        observation_kind = 'HEARTBEAT'
        OR (
            observation_kind = 'GOODBYE'
            AND last_local_source_sequence IS NULL
            AND last_acknowledged_source_sequence IS NULL
            AND cursor_token IS NULL
            AND cursor_receipt_id IS NULL
            AND cursor_tenant_id IS NULL
            AND cursor_site_id IS NULL
            AND cursor_robot_id IS NULL
            AND cursor_robot_boot_id IS NULL
            AND cursor_resolved_through_source_sequence IS NULL
        )
    ),
    CHECK (transport_profile IN ('LOCAL_DEVELOPMENT_ONLY', 'WORKLOAD_MTLS')),
    CHECK (observed_at_seconds BETWEEN -62135596800 AND 253402300799),
    CHECK (observed_at_nanos BETWEEN 0 AND 999999999),
    CHECK (
        last_local_source_sequence IS NULL
        OR last_local_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        last_acknowledged_source_sequence IS NULL
        OR last_acknowledged_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        cursor_resolved_through_source_sequence IS NULL
        OR cursor_resolved_through_source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (cursor_token IS NULL OR octet_length(cursor_token) = 32),
    CHECK (
        cursor_receipt_id IS NULL
        OR uuid_extract_version(cursor_receipt_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        (
            cursor_token IS NULL
            AND cursor_receipt_id IS NULL
            AND cursor_tenant_id IS NULL
            AND cursor_site_id IS NULL
            AND cursor_robot_id IS NULL
            AND cursor_robot_boot_id IS NULL
            AND cursor_resolved_through_source_sequence IS NULL
        )
        OR
        (
            cursor_token IS NOT NULL
            AND cursor_receipt_id IS NOT NULL
            AND cursor_tenant_id IS NOT NULL
            AND cursor_site_id IS NOT NULL
            AND cursor_robot_id IS NOT NULL
            AND cursor_robot_boot_id IS NOT NULL
        )
    ),
    CHECK (octet_length(canonical_observation_bytes) BETWEEN 1 AND 1048576),
    CHECK (cardinality(purpose_scope) > 0)
);

-- The latest observation lookup remains bounded by the robot Scope and seeks
-- the newest durable row without turning the source history into a projection.
CREATE INDEX hub_sync_runtime_observations_latest_idx
    ON engram.hub_sync_runtime_observations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_epoch DESC,
        producer_revision DESC
    );

CREATE INDEX hub_sync_runtime_observations_session_revision_idx
    ON engram.hub_sync_runtime_observations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_id,
        session_epoch,
        producer_revision
    );

CREATE UNIQUE INDEX hub_sync_runtime_observations_one_goodbye_idx
    ON engram.hub_sync_runtime_observations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        session_id,
        session_epoch
    )
    WHERE observation_kind = 'GOODBYE';

CREATE INDEX hub_sync_runtime_observations_inspector_scope_idx
    ON engram.hub_sync_runtime_observations (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        (purpose_scope[1]),
        session_epoch DESC,
        producer_revision DESC,
        server_observation_id DESC
    );

CREATE FUNCTION engram.guard_hub_sync_runtime_observation_close()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    maximum_revision numeric;
    retained_observations bigint;
    retained_bytes bigint;
    session_purpose text;
BEGIN
    PERFORM pg_advisory_xact_lock(
        hashtextextended(
            format(
                '%s:%s:%s:%s',
                NEW.tenant_id,
                NEW.site_id,
                NEW.robot_id,
                NEW.robot_boot_id
            ),
            0
        )
    );
    NEW.recorded_at := clock_timestamp();
    SELECT session.purpose_scope[1]
      INTO session_purpose
      FROM engram.hub_sync_sessions AS session
     WHERE session.tenant_id = NEW.tenant_id
       AND session.site_id = NEW.site_id
       AND session.robot_id = NEW.robot_id
       AND session.robot_boot_id = NEW.robot_boot_id
       AND session.session_id = NEW.session_id
       AND session.session_epoch = NEW.session_epoch;
    IF session_purpose IS NULL
       OR session_purpose = '*'
       OR session_purpose IS DISTINCT FROM NEW.purpose_scope[1] THEN
        RAISE EXCEPTION 'runtime observation purpose does not match session purpose'
            USING ERRCODE = '23514';
    END IF;
    IF EXISTS (
        SELECT 1
        FROM engram.hub_sync_runtime_observations AS prior
        WHERE prior.tenant_id = NEW.tenant_id
          AND prior.site_id = NEW.site_id
          AND prior.robot_id = NEW.robot_id
          AND prior.robot_boot_id = NEW.robot_boot_id
          AND prior.session_id = NEW.session_id
          AND prior.session_epoch = NEW.session_epoch
          AND prior.observation_kind = 'GOODBYE'
    ) THEN
        RAISE EXCEPTION 'runtime observation session is already closed'
            USING ERRCODE = '23514';
    END IF;
    SELECT max(prior.producer_revision)
      INTO maximum_revision
      FROM engram.hub_sync_runtime_observations AS prior
     WHERE prior.tenant_id = NEW.tenant_id
       AND prior.site_id = NEW.site_id
       AND prior.robot_id = NEW.robot_id
       AND prior.robot_boot_id = NEW.robot_boot_id
       AND prior.session_id = NEW.session_id
       AND prior.session_epoch = NEW.session_epoch;
    IF maximum_revision IS NULL THEN
        IF NEW.observation_kind <> 'HEARTBEAT' OR NEW.producer_revision <> 1 THEN
            RAISE EXCEPTION 'runtime observation session must begin with heartbeat revision one'
                USING ERRCODE = '23514';
        END IF;
    ELSIF NEW.producer_revision <> maximum_revision + 1 THEN
        RAISE EXCEPTION 'runtime observation producer revision is not contiguous'
            USING ERRCODE = '23514';
    END IF;
    SELECT count(*), COALESCE(sum(candidate.body_bytes), 0)
      INTO retained_observations, retained_bytes
      FROM (
          SELECT octet_length(prior.canonical_observation_bytes) AS body_bytes
            FROM engram.hub_sync_runtime_observations AS prior
           WHERE prior.tenant_id = NEW.tenant_id
             AND prior.site_id = NEW.site_id
             AND prior.robot_id = NEW.robot_id
             AND prior.robot_boot_id = NEW.robot_boot_id
             AND prior.purpose_scope[1] IN (NEW.purpose_scope[1], '*')
           ORDER BY prior.session_epoch,
                    prior.producer_revision,
                    prior.server_observation_id
           LIMIT 16385
      ) AS candidate;
    IF retained_observations >= 16384
       OR retained_bytes + octet_length(NEW.canonical_observation_bytes) > 16777216 THEN
        RAISE EXCEPTION 'runtime observation retention limit is exhausted'
            USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER guard_hub_sync_runtime_observation_close
    BEFORE INSERT ON engram.hub_sync_runtime_observations
    FOR EACH ROW EXECUTE FUNCTION engram.guard_hub_sync_runtime_observation_close();

ALTER TABLE engram.hub_sync_runtime_observations ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.hub_sync_runtime_observations FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.hub_sync_runtime_observations
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));

CREATE POLICY engram_app_operation ON engram.hub_sync_runtime_observations
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true)
    WITH CHECK (true);

CREATE POLICY engram_readonly_operation ON engram.hub_sync_runtime_observations
    AS PERMISSIVE FOR SELECT TO engram_readonly
    USING (true);

ALTER TABLE engram.hub_sync_runtime_observations
    ADD CONSTRAINT hub_sync_runtime_observations_single_purpose_scope_check
    CHECK (
        cardinality(purpose_scope) = 1
        AND engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)
        AND array_ndims(purpose_scope) = 1
        AND array_lower(purpose_scope, 1) = 1
        AND array_upper(purpose_scope, 1) = 1
        AND purpose_scope[1] IS NOT NULL
        AND purpose_scope[1] <> '*'
    );

CREATE TRIGGER reject_hub_sync_runtime_observation_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE
    ON engram.hub_sync_runtime_observations
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.hub_sync_runtime_observations FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.guard_hub_sync_runtime_observation_close() FROM PUBLIC;
GRANT SELECT, INSERT ON engram.hub_sync_runtime_observations TO engram_app;
GRANT SELECT ON engram.hub_sync_runtime_observations TO engram_readonly;
