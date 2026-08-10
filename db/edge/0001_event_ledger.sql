CREATE TABLE edge_schema_migrations (
    version INTEGER PRIMARY KEY CHECK (version = 1),
    migration_id TEXT NOT NULL CHECK (
        migration_id = 'engram.edge-event-ledger/0001-local-candidate'
    )
) STRICT;

INSERT INTO edge_schema_migrations (version, migration_id)
VALUES (1, 'engram.edge-event-ledger/0001-local-candidate');

CREATE TABLE edge_local_candidate_policy (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    scope TEXT NOT NULL CHECK (scope = 'local-development-only'),
    policy_snapshot_sha256 BLOB NOT NULL CHECK (length(policy_snapshot_sha256) = 32),
    policy_epoch TEXT NOT NULL CHECK (
        length(policy_epoch) = 20
        AND policy_epoch NOT GLOB '*[^0-9]*'
        AND policy_epoch <> '00000000000000000000'
    ),
    exact_policy BLOB NOT NULL CHECK (length(exact_policy) > 0)
) STRICT;

CREATE TABLE edge_events_v1 (
    event_id BLOB PRIMARY KEY CHECK (length(event_id) = 16),
    tenant_id BLOB NOT NULL CHECK (length(tenant_id) = 16),
    site_id BLOB NOT NULL CHECK (length(site_id) = 16),
    source_actor_id BLOB NOT NULL CHECK (length(source_actor_id) = 16),
    robot_id BLOB NOT NULL CHECK (length(robot_id) = 16),
    robot_boot_id BLOB NOT NULL CHECK (length(robot_boot_id) = 16),
    source_sequence TEXT NOT NULL CHECK (
        length(source_sequence) = 20
        AND source_sequence NOT GLOB '*[^0-9]*'
    ),
    observed_at_seconds INTEGER NOT NULL,
    observed_at_nanos INTEGER NOT NULL CHECK (
        observed_at_nanos >= 0 AND observed_at_nanos < 1000000000
    ),
    recorded_at_seconds INTEGER NOT NULL,
    recorded_at_nanos INTEGER NOT NULL CHECK (
        recorded_at_nanos >= 0 AND recorded_at_nanos < 1000000000
    ),
    clock_uncertainty_ms INTEGER NOT NULL CHECK (
        clock_uncertainty_ms BETWEEN 0 AND 4294967295
    ),
    hlc_physical_time_ms INTEGER NOT NULL,
    hlc_logical_counter INTEGER NOT NULL CHECK (
        hlc_logical_counter BETWEEN 0 AND 4294967295
    ),
    hlc_node_id BLOB NOT NULL CHECK (length(hlc_node_id) > 0),
    hlc_source_clock_uncertainty_ms INTEGER NOT NULL CHECK (
        hlc_source_clock_uncertainty_ms BETWEEN 0 AND 4294967295
    ),
    event_type TEXT NOT NULL CHECK (length(event_type) > 0),
    schema_version TEXT NOT NULL CHECK (length(schema_version) > 0),
    payload_type_url TEXT NOT NULL CHECK (length(payload_type_url) > 0),
    trace_id BLOB NOT NULL CHECK (length(trace_id) = 16),
    content_hash BLOB NOT NULL CHECK (length(content_hash) = 32),
    privacy_class INTEGER NOT NULL CHECK (privacy_class BETWEEN 1 AND 6),
    retention_class INTEGER NOT NULL CHECK (retention_class BETWEEN 1 AND 7),
    protobuf BLOB NOT NULL CHECK (
        length(protobuf) > 0 AND length(protobuf) <= 1048576
    ),
    schema_receipt BLOB NOT NULL CHECK (length(schema_receipt) = 161),
    integrity_profile TEXT NOT NULL CHECK (length(integrity_profile) > 0),
    integrity_receipt BLOB NOT NULL CHECK (length(integrity_receipt) = 125),
    source_policy_profile TEXT NOT NULL CHECK (length(source_policy_profile) > 0),
    source_policy_receipt BLOB NOT NULL CHECK (length(source_policy_receipt) = 42),
    admission_scope TEXT NOT NULL CHECK (admission_scope = 'local-development-only'),
    policy_snapshot_sha256 BLOB NOT NULL CHECK (length(policy_snapshot_sha256) = 32),
    policy_epoch TEXT NOT NULL CHECK (
        length(policy_epoch) = 20
        AND policy_epoch NOT GLOB '*[^0-9]*'
        AND policy_epoch <> '00000000000000000000'
    ),
    UNIQUE (robot_id, robot_boot_id, source_sequence)
) STRICT, WITHOUT ROWID;

CREATE INDEX edge_events_v1_scope_time
ON edge_events_v1 (
    tenant_id,
    site_id,
    event_type,
    observed_at_seconds,
    observed_at_nanos
);

CREATE INDEX edge_events_v1_observed_time
ON edge_events_v1 (tenant_id, site_id, observed_at_seconds, observed_at_nanos);

CREATE INDEX edge_events_v1_recorded_time
ON edge_events_v1 (tenant_id, site_id, recorded_at_seconds, recorded_at_nanos);

CREATE TRIGGER edge_events_v1_reject_insert_collision
BEFORE INSERT ON edge_events_v1
WHEN EXISTS (
    SELECT 1 FROM edge_events_v1
    WHERE event_id = NEW.event_id
) OR EXISTS (
    SELECT 1 FROM edge_events_v1
    WHERE robot_id = NEW.robot_id
      AND robot_boot_id = NEW.robot_boot_id
      AND source_sequence = NEW.source_sequence
)
BEGIN
    SELECT RAISE(ABORT, 'edge event identity already exists');
END;

CREATE TRIGGER edge_events_v1_reject_update
BEFORE UPDATE ON edge_events_v1
BEGIN
    SELECT RAISE(ABORT, 'edge event ledger is append-only');
END;

CREATE TRIGGER edge_events_v1_reject_delete
BEFORE DELETE ON edge_events_v1
BEGIN
    SELECT RAISE(ABORT, 'edge event ledger is append-only');
END;
