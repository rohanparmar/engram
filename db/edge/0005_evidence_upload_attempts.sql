CREATE TABLE edge_evidence_upload_attempts_v1 (
    attempt_order INTEGER PRIMARY KEY AUTOINCREMENT,
    evidence_id BLOB NOT NULL CHECK (length(evidence_id) = 16)
        REFERENCES edge_evidence_queue_items_v1 (evidence_id) ON DELETE RESTRICT,
    tenant_id BLOB NOT NULL CHECK (length(tenant_id) = 16),
    site_id BLOB NOT NULL CHECK (length(site_id) = 16),
    robot_id BLOB NOT NULL CHECK (length(robot_id) = 16),
    robot_boot_id BLOB NOT NULL CHECK (length(robot_boot_id) = 16),
    peer_id BLOB NOT NULL CHECK (length(peer_id) = 16),
    capability_sha256 BLOB NOT NULL CHECK (length(capability_sha256) = 32),
    upload_origin TEXT NOT NULL CHECK (
        length(CAST(upload_origin AS BLOB)) BETWEEN 1 AND 256
        AND instr(upload_origin, char(0)) = 0
    ),
    ticket_id BLOB NOT NULL CHECK (length(ticket_id) = 16),
    upload_uri TEXT NOT NULL CHECK (
        length(CAST(upload_uri AS BLOB)) BETWEEN 1 AND 2048
        AND instr(upload_uri, char(0)) = 0
    ),
    expires_at_seconds INTEGER NOT NULL CHECK (
        expires_at_seconds BETWEEN 0 AND 253402300799
    ),
    expires_at_nanos INTEGER NOT NULL CHECK (
        expires_at_nanos BETWEEN 0 AND 999999999
    ),
    completion_message_id BLOB NOT NULL CHECK (length(completion_message_id) = 16),
    completion_trace_id BLOB NOT NULL CHECK (length(completion_trace_id) = 16),
    scope TEXT NOT NULL CHECK (scope = 'LOCAL_DEVELOPMENT_ONLY'),
    UNIQUE (evidence_id, ticket_id),
    UNIQUE (evidence_id, completion_message_id)
) STRICT;

CREATE INDEX edge_evidence_upload_attempt_latest_v1
ON edge_evidence_upload_attempts_v1 (evidence_id, attempt_order DESC);

CREATE TRIGGER edge_evidence_upload_attempts_no_update_v1
BEFORE UPDATE ON edge_evidence_upload_attempts_v1
BEGIN
    SELECT RAISE(ABORT, 'edge evidence upload attempts are immutable');
END;

CREATE TRIGGER edge_evidence_upload_attempts_no_delete_v1
BEFORE DELETE ON edge_evidence_upload_attempts_v1
BEGIN
    SELECT RAISE(ABORT, 'edge evidence upload attempts cannot be deleted');
END;

CREATE TRIGGER edge_evidence_upload_completion_requires_attempt_v1
BEFORE UPDATE OF upload_receipt_id, upload_ticket_id,
    completion_message_id, completion_trace_id
ON edge_evidence_queue_items_v1
WHEN
    OLD.upload_receipt_id IS NULL
    AND NEW.upload_receipt_id IS NOT NULL
    AND NOT EXISTS (
        SELECT 1
        FROM edge_evidence_upload_attempts_v1 AS attempt
        WHERE attempt.evidence_id = NEW.evidence_id
          AND attempt.attempt_order = (
              SELECT max(latest.attempt_order)
              FROM edge_evidence_upload_attempts_v1 AS latest
              WHERE latest.evidence_id = NEW.evidence_id
          )
          AND attempt.ticket_id = NEW.upload_ticket_id
          AND attempt.completion_message_id = NEW.completion_message_id
          AND attempt.completion_trace_id = NEW.completion_trace_id
          AND attempt.scope = NEW.scope
    )
BEGIN
    SELECT RAISE(ABORT, 'edge evidence upload completion requires its exact durable attempt');
END;

INSERT INTO edge_schema_migrations (version, migration_id)
VALUES (5, 'engram.edge-evidence-upload-attempts/0005-local-candidate');
