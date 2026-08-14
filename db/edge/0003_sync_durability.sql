CREATE TABLE edge_sync_event_operations_v1 (
    operation_order INTEGER PRIMARY KEY AUTOINCREMENT,
    peer_id BLOB NOT NULL CHECK (
        length(peer_id) = 16
        AND substr(hex(peer_id), 13, 1) = '7'
        AND substr(hex(peer_id), 17, 1) IN ('8', '9', 'A', 'B')
    ),
    tenant_id BLOB NOT NULL CHECK (length(tenant_id) = 16),
    site_id BLOB NOT NULL CHECK (length(site_id) = 16),
    robot_id BLOB NOT NULL CHECK (length(robot_id) = 16),
    robot_boot_id BLOB NOT NULL CHECK (
        length(robot_boot_id) = 16
        AND substr(hex(robot_boot_id), 13, 1) = '7'
        AND substr(hex(robot_boot_id), 17, 1) IN ('8', '9', 'A', 'B')
    ),
    message_id BLOB NOT NULL CHECK (length(message_id) = 16),
    trace_id BLOB NOT NULL CHECK (length(trace_id) = 16),
    operation_digest BLOB NOT NULL CHECK (length(operation_digest) = 32),
    batch_id BLOB NOT NULL CHECK (length(batch_id) BETWEEN 1 AND 64),
    batch_hash BLOB NOT NULL CHECK (length(batch_hash) = 32),
    prior_cursor_token BLOB NOT NULL CHECK (length(prior_cursor_token) = 32),
    prior_cursor_receipt_id BLOB NOT NULL CHECK (length(prior_cursor_receipt_id) = 16),
    prior_resolved_source_sequence TEXT CHECK (
        prior_resolved_source_sequence IS NULL OR (
            length(prior_resolved_source_sequence) = 20
            AND prior_resolved_source_sequence NOT GLOB '*[^0-9]*'
            AND prior_resolved_source_sequence <= '18446744073709551615'
        )
    ),
    event_count INTEGER NOT NULL CHECK (event_count BETWEEN 1 AND 64),
    uncompressed_event_bytes INTEGER NOT NULL CHECK (
        uncompressed_event_bytes BETWEEN 1 AND 4194304
    ),
    canonical_event_batch_body BLOB NOT NULL CHECK (
        length(canonical_event_batch_body) BETWEEN 1 AND 4200000
    ),
    authority_scope TEXT NOT NULL CHECK (
        authority_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    UNIQUE (
        peer_id, tenant_id, site_id, robot_id, robot_boot_id, message_id
    ),
    UNIQUE (
        peer_id, tenant_id, site_id, robot_id, robot_boot_id, batch_id
    )
) STRICT;

CREATE TABLE edge_sync_operation_events_v1 (
    operation_order INTEGER NOT NULL
        REFERENCES edge_sync_event_operations_v1 (operation_order)
        ON DELETE RESTRICT,
    input_index INTEGER NOT NULL CHECK (input_index BETWEEN 0 AND 63),
    event_id BLOB NOT NULL CHECK (length(event_id) = 16)
        REFERENCES edge_events_v1 (event_id) ON DELETE RESTRICT,
    source_sequence TEXT NOT NULL CHECK (
        length(source_sequence) = 20
        AND source_sequence NOT GLOB '*[^0-9]*'
        AND source_sequence <= '18446744073709551615'
    ),
    event_wire_sha256 BLOB NOT NULL CHECK (length(event_wire_sha256) = 32),
    PRIMARY KEY (operation_order, input_index),
    UNIQUE (operation_order, event_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE edge_sync_event_acks_v1 (
    ack_order INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_order INTEGER NOT NULL UNIQUE
        REFERENCES edge_sync_event_operations_v1 (operation_order)
        ON DELETE RESTRICT,
    response_message_id BLOB NOT NULL CHECK (length(response_message_id) = 16),
    response_operation_digest BLOB NOT NULL CHECK (
        length(response_operation_digest) = 32
    ),
    batch_id BLOB NOT NULL CHECK (length(batch_id) BETWEEN 1 AND 64),
    batch_hash BLOB NOT NULL CHECK (length(batch_hash) = 32),
    committed_cursor_token BLOB NOT NULL CHECK (
        length(committed_cursor_token) = 32
    ),
    committed_cursor_receipt_id BLOB NOT NULL CHECK (
        length(committed_cursor_receipt_id) = 16
    ),
    committed_resolved_source_sequence TEXT CHECK (
        committed_resolved_source_sequence IS NULL OR (
            length(committed_resolved_source_sequence) = 20
            AND committed_resolved_source_sequence NOT GLOB '*[^0-9]*'
            AND committed_resolved_source_sequence <= '18446744073709551615'
        )
    ),
    canonical_cursor_bytes BLOB NOT NULL CHECK (
        length(canonical_cursor_bytes) BETWEEN 1 AND 512
    ),
    canonical_ack_body_bytes BLOB NOT NULL CHECK (
        length(canonical_ack_body_bytes) BETWEEN 1 AND 1048576
    ),
    authority_scope TEXT NOT NULL CHECK (
        authority_scope = 'LOCAL_DEVELOPMENT_ONLY'
    )
) STRICT;

CREATE TABLE edge_sync_event_results_v1 (
    ack_order INTEGER NOT NULL
        REFERENCES edge_sync_event_acks_v1 (ack_order) ON DELETE RESTRICT,
    input_index INTEGER NOT NULL CHECK (input_index BETWEEN 0 AND 63),
    event_id BLOB NOT NULL CHECK (length(event_id) = 16)
        REFERENCES edge_events_v1 (event_id) ON DELETE RESTRICT,
    event_wire_sha256 BLOB NOT NULL CHECK (length(event_wire_sha256) = 32),
    result_status TEXT NOT NULL CHECK (
        result_status IN (
            'ACCEPTED', 'DUPLICATE', 'RETRYABLE', 'REJECTED', 'QUARANTINED'
        )
    ),
    reason_code INTEGER NOT NULL CHECK (reason_code >= 0),
    error_code INTEGER,
    error_retryable INTEGER CHECK (error_retryable IN (0, 1)),
    receipt_id BLOB CHECK (receipt_id IS NULL OR length(receipt_id) = 16),
    original_session_id BLOB CHECK (
        original_session_id IS NULL OR length(original_session_id) = 16
    ),
    canonical_receipt_bytes BLOB CHECK (
        canonical_receipt_bytes IS NULL OR (
            length(canonical_receipt_bytes) BETWEEN 1 AND 4096
        )
    ),
    authority_scope TEXT NOT NULL CHECK (
        authority_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    PRIMARY KEY (ack_order, input_index),
    CHECK ((error_code IS NULL) = (error_retryable IS NULL)),
    CHECK (
        (
            result_status IN ('ACCEPTED', 'DUPLICATE')
            AND receipt_id IS NOT NULL
            AND original_session_id IS NOT NULL
            AND canonical_receipt_bytes IS NOT NULL
            AND error_code IS NULL
        )
        OR
        (
            result_status NOT IN ('ACCEPTED', 'DUPLICATE')
            AND receipt_id IS NULL
            AND original_session_id IS NULL
            AND canonical_receipt_bytes IS NULL
        )
    )
) STRICT, WITHOUT ROWID;

CREATE INDEX edge_sync_event_results_terminal_v1
ON edge_sync_event_results_v1 (event_id, result_status);

CREATE TABLE edge_sync_heads_v1 (
    peer_id BLOB NOT NULL CHECK (
        length(peer_id) = 16
        AND substr(hex(peer_id), 13, 1) = '7'
        AND substr(hex(peer_id), 17, 1) IN ('8', '9', 'A', 'B')
    ),
    tenant_id BLOB NOT NULL CHECK (length(tenant_id) = 16),
    site_id BLOB NOT NULL CHECK (length(site_id) = 16),
    robot_id BLOB NOT NULL CHECK (length(robot_id) = 16),
    robot_boot_id BLOB NOT NULL CHECK (
        length(robot_boot_id) = 16
        AND substr(hex(robot_boot_id), 13, 1) = '7'
        AND substr(hex(robot_boot_id), 17, 1) IN ('8', '9', 'A', 'B')
    ),
    cursor_token BLOB NOT NULL CHECK (length(cursor_token) = 32),
    cursor_receipt_id BLOB NOT NULL CHECK (length(cursor_receipt_id) = 16),
    resolved_source_sequence TEXT CHECK (
        resolved_source_sequence IS NULL OR (
            length(resolved_source_sequence) = 20
            AND resolved_source_sequence NOT GLOB '*[^0-9]*'
            AND resolved_source_sequence <= '18446744073709551615'
        )
    ),
    canonical_cursor_bytes BLOB NOT NULL CHECK (
        length(canonical_cursor_bytes) BETWEEN 1 AND 512
    ),
    pending_operation_order INTEGER UNIQUE
        REFERENCES edge_sync_event_operations_v1 (operation_order)
        ON DELETE RESTRICT,
    authority_scope TEXT NOT NULL CHECK (
        authority_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    PRIMARY KEY (peer_id, tenant_id, site_id, robot_id, robot_boot_id)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER edge_sync_operations_no_update_v1
BEFORE UPDATE ON edge_sync_event_operations_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync operations are immutable');
END;

CREATE TRIGGER edge_sync_operations_no_delete_v1
BEFORE DELETE ON edge_sync_event_operations_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync operations cannot be deleted');
END;

CREATE TRIGGER edge_sync_operation_events_no_update_v1
BEFORE UPDATE ON edge_sync_operation_events_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync operation Events are immutable');
END;

CREATE TRIGGER edge_sync_operation_events_no_delete_v1
BEFORE DELETE ON edge_sync_operation_events_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync operation Events cannot be deleted');
END;

CREATE TRIGGER edge_sync_event_acks_no_update_v1
BEFORE UPDATE ON edge_sync_event_acks_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync acknowledgements are immutable');
END;

CREATE TRIGGER edge_sync_event_acks_no_delete_v1
BEFORE DELETE ON edge_sync_event_acks_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync acknowledgements cannot be deleted');
END;

CREATE TRIGGER edge_sync_event_acks_binding_v1
BEFORE INSERT ON edge_sync_event_acks_v1
WHEN NOT EXISTS (
    SELECT 1
    FROM edge_sync_event_operations_v1 AS operation
    WHERE operation.operation_order = NEW.operation_order
      AND operation.batch_id = NEW.batch_id
      AND operation.batch_hash = NEW.batch_hash
      AND operation.authority_scope = NEW.authority_scope
)
BEGIN
    SELECT RAISE(ABORT, 'edge sync acknowledgement binding is invalid');
END;

CREATE TRIGGER edge_sync_event_results_no_update_v1
BEFORE UPDATE ON edge_sync_event_results_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync Event results are immutable');
END;

CREATE TRIGGER edge_sync_event_results_no_delete_v1
BEFORE DELETE ON edge_sync_event_results_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync Event results cannot be deleted');
END;

CREATE TRIGGER edge_sync_event_results_binding_v1
BEFORE INSERT ON edge_sync_event_results_v1
WHEN NOT EXISTS (
    SELECT 1
    FROM edge_sync_event_acks_v1 AS acknowledgement
    JOIN edge_sync_event_operations_v1 AS operation
      ON operation.operation_order = acknowledgement.operation_order
    JOIN edge_sync_operation_events_v1 AS binding
      ON binding.operation_order = operation.operation_order
     AND binding.input_index = NEW.input_index
     AND binding.event_id = NEW.event_id
     AND binding.event_wire_sha256 = NEW.event_wire_sha256
    WHERE acknowledgement.ack_order = NEW.ack_order
      AND acknowledgement.authority_scope = NEW.authority_scope
      AND operation.authority_scope = NEW.authority_scope
)
BEGIN
    SELECT RAISE(ABORT, 'edge sync Event result binding is invalid');
END;

CREATE TRIGGER edge_sync_heads_no_delete_v1
BEFORE DELETE ON edge_sync_heads_v1
BEGIN
    SELECT RAISE(ABORT, 'edge sync heads cannot be deleted');
END;

CREATE TRIGGER edge_sync_heads_transition_v1
BEFORE UPDATE ON edge_sync_heads_v1
WHEN
    NEW.peer_id <> OLD.peer_id
    OR NEW.tenant_id <> OLD.tenant_id
    OR NEW.site_id <> OLD.site_id
    OR NEW.robot_id <> OLD.robot_id
    OR NEW.robot_boot_id <> OLD.robot_boot_id
    OR NEW.authority_scope <> OLD.authority_scope
    OR NOT (
        (
            OLD.pending_operation_order IS NULL
            AND NEW.pending_operation_order IS NOT NULL
            AND NEW.cursor_token = OLD.cursor_token
            AND NEW.cursor_receipt_id = OLD.cursor_receipt_id
            AND NEW.resolved_source_sequence
                IS NOT DISTINCT FROM OLD.resolved_source_sequence
            AND NEW.canonical_cursor_bytes = OLD.canonical_cursor_bytes
            AND EXISTS (
                SELECT 1
                FROM edge_sync_event_operations_v1 AS operation
                WHERE operation.operation_order = NEW.pending_operation_order
                  AND operation.peer_id = OLD.peer_id
                  AND operation.tenant_id = OLD.tenant_id
                  AND operation.site_id = OLD.site_id
                  AND operation.robot_id = OLD.robot_id
                  AND operation.robot_boot_id = OLD.robot_boot_id
                  AND operation.prior_cursor_token = OLD.cursor_token
                  AND operation.prior_cursor_receipt_id = OLD.cursor_receipt_id
                  AND operation.prior_resolved_source_sequence
                      IS NOT DISTINCT FROM OLD.resolved_source_sequence
            )
        )
        OR
        (
            OLD.pending_operation_order IS NOT NULL
            AND NEW.pending_operation_order IS NULL
            AND EXISTS (
                SELECT 1
                FROM edge_sync_event_acks_v1 AS acknowledgement
                JOIN edge_sync_event_operations_v1 AS operation
                  ON operation.operation_order = acknowledgement.operation_order
                WHERE acknowledgement.operation_order = OLD.pending_operation_order
                  AND acknowledgement.batch_id = operation.batch_id
                  AND acknowledgement.batch_hash = operation.batch_hash
                  AND acknowledgement.authority_scope = OLD.authority_scope
                  AND operation.authority_scope = OLD.authority_scope
                  AND acknowledgement.committed_cursor_token = NEW.cursor_token
                  AND acknowledgement.committed_cursor_receipt_id
                      = NEW.cursor_receipt_id
                  AND acknowledgement.committed_resolved_source_sequence
                      IS NOT DISTINCT FROM NEW.resolved_source_sequence
                  AND acknowledgement.canonical_cursor_bytes
                      = NEW.canonical_cursor_bytes
                  AND (
                      SELECT count(*)
                      FROM edge_sync_event_results_v1 AS result
                      WHERE result.ack_order = acknowledgement.ack_order
                  ) = operation.event_count
                  AND NOT EXISTS (
                      SELECT 1
                      FROM edge_sync_operation_events_v1 AS binding
                      LEFT JOIN edge_sync_event_results_v1 AS result
                        ON result.ack_order = acknowledgement.ack_order
                       AND result.input_index = binding.input_index
                       AND result.event_id = binding.event_id
                       AND result.event_wire_sha256 = binding.event_wire_sha256
                       AND result.authority_scope = OLD.authority_scope
                      WHERE binding.operation_order = operation.operation_order
                        AND result.ack_order IS NULL
                  )
            )
        )
        OR
        (
            NEW.pending_operation_order
                IS NOT DISTINCT FROM OLD.pending_operation_order
            AND NEW.cursor_token = OLD.cursor_token
            AND NEW.cursor_receipt_id = OLD.cursor_receipt_id
            AND NEW.resolved_source_sequence
                IS NOT DISTINCT FROM OLD.resolved_source_sequence
            AND NEW.canonical_cursor_bytes = OLD.canonical_cursor_bytes
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'edge sync head transition is invalid');
END;

INSERT INTO edge_schema_migrations (version, migration_id)
VALUES (3, 'engram.edge-sync-durability/0003-local-candidate');
