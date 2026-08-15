DROP TABLE edge_evidence_retention_decisions_v1;
DROP TABLE edge_evidence_queue_items_v1;

CREATE TABLE edge_evidence_queue_items_v1 (
    queue_order INTEGER PRIMARY KEY AUTOINCREMENT,
    evidence_id BLOB NOT NULL UNIQUE CHECK (length(evidence_id) = 16),
    site_id BLOB NOT NULL CHECK (length(site_id) = 16),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 1 AND 11),
    local_locator TEXT NOT NULL CHECK (
        length(CAST(local_locator AS BLOB)) BETWEEN 1 AND 1024
        AND local_locator NOT LIKE '/%'
        AND local_locator NOT LIKE '%/'
        AND local_locator NOT LIKE '%//%'
        AND instr(local_locator, char(92)) = 0
        AND instr(local_locator, char(0)) = 0
        AND local_locator <> '.'
        AND local_locator <> '..'
        AND local_locator NOT LIKE './%'
        AND local_locator NOT LIKE '../%'
        AND local_locator NOT LIKE '%/./%'
        AND local_locator NOT LIKE '%/../%'
        AND local_locator NOT LIKE '%/.'
        AND local_locator NOT LIKE '%/..'
    ),
    mime_type TEXT NOT NULL CHECK (
        length(CAST(mime_type AS BLOB)) BETWEEN 3 AND 255
        AND mime_type = lower(mime_type)
        AND instr(mime_type, '/') BETWEEN 2 AND 254
        AND instr(substr(mime_type, instr(mime_type, '/') + 1), '/') = 0
        AND instr(mime_type, char(0)) = 0
    ),
    sha256 BLOB NOT NULL CHECK (length(sha256) = 32),
    byte_size TEXT NOT NULL CHECK (
        length(byte_size) = 20
        AND byte_size NOT GLOB '*[^0-9]*'
        AND byte_size <> '00000000000000000000'
        AND byte_size <= '18446744073709551615'
    ),
    created_at_seconds INTEGER NOT NULL CHECK (
        created_at_seconds BETWEEN -62135596800 AND 253402300799
    ),
    created_at_nanos INTEGER NOT NULL CHECK (
        created_at_nanos BETWEEN 0 AND 999999999
    ),
    encrypted INTEGER NOT NULL CHECK (encrypted = 0),
    key_reference BLOB NOT NULL CHECK (length(key_reference) = 0),
    privacy_class INTEGER NOT NULL CHECK (privacy_class BETWEEN 1 AND 6),
    retention_class INTEGER NOT NULL CHECK (retention_class BETWEEN 1 AND 7),
    source_actor_id BLOB NOT NULL CHECK (length(source_actor_id) = 16),
    scope TEXT NOT NULL CHECK (scope = 'LOCAL_DEVELOPMENT_ONLY'),
    upload_receipt_id BLOB CHECK (
        upload_receipt_id IS NULL OR length(upload_receipt_id) = 16
    ),
    upload_ticket_id BLOB CHECK (
        upload_ticket_id IS NULL OR length(upload_ticket_id) = 16
    ),
    completion_message_id BLOB CHECK (
        completion_message_id IS NULL OR length(completion_message_id) = 16
    ),
    completion_trace_id BLOB CHECK (
        completion_trace_id IS NULL OR length(completion_trace_id) = 16
    ),
    ack_receipt_id BLOB CHECK (
        ack_receipt_id IS NULL OR length(ack_receipt_id) = 16
    ),
    ack_scope TEXT CHECK (
        ack_scope IS NULL OR ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    CHECK ((ack_receipt_id IS NULL) = (ack_scope IS NULL)),
    CHECK (
        (upload_receipt_id IS NULL) = (upload_ticket_id IS NULL)
        AND (upload_receipt_id IS NULL) = (completion_message_id IS NULL)
        AND (upload_receipt_id IS NULL) = (completion_trace_id IS NULL)
    )
) STRICT;

CREATE INDEX edge_evidence_queue_unresolved_fifo_v1
ON edge_evidence_queue_items_v1 (queue_order)
WHERE ack_receipt_id IS NULL;

CREATE TRIGGER edge_evidence_queue_no_delete_v1
BEFORE DELETE ON edge_evidence_queue_items_v1
BEGIN
    SELECT RAISE(ABORT, 'edge evidence queue rows cannot be deleted');
END;

CREATE TRIGGER edge_evidence_queue_descriptor_immutable_v1
BEFORE UPDATE ON edge_evidence_queue_items_v1
WHEN
    NEW.queue_order <> OLD.queue_order
    OR NEW.evidence_id <> OLD.evidence_id
    OR NEW.site_id <> OLD.site_id
    OR NEW.kind <> OLD.kind
    OR NEW.local_locator <> OLD.local_locator
    OR NEW.mime_type <> OLD.mime_type
    OR NEW.sha256 <> OLD.sha256
    OR NEW.byte_size <> OLD.byte_size
    OR NEW.created_at_seconds <> OLD.created_at_seconds
    OR NEW.created_at_nanos <> OLD.created_at_nanos
    OR NEW.encrypted <> OLD.encrypted
    OR NEW.key_reference <> OLD.key_reference
    OR NEW.privacy_class <> OLD.privacy_class
    OR NEW.retention_class <> OLD.retention_class
    OR NEW.source_actor_id <> OLD.source_actor_id
    OR NEW.scope <> OLD.scope
BEGIN
    SELECT RAISE(ABORT, 'edge evidence queue descriptor is immutable');
END;

CREATE TRIGGER edge_evidence_queue_milestones_monotonic_v1
BEFORE UPDATE ON edge_evidence_queue_items_v1
WHEN
    (
        OLD.upload_receipt_id IS NOT NULL
        AND (
            NEW.upload_receipt_id IS NULL
            OR NEW.upload_receipt_id <> OLD.upload_receipt_id
            OR NEW.upload_ticket_id <> OLD.upload_ticket_id
            OR NEW.completion_message_id <> OLD.completion_message_id
            OR NEW.completion_trace_id <> OLD.completion_trace_id
        )
    )
    OR (
        OLD.ack_receipt_id IS NOT NULL
        AND (
            NEW.ack_receipt_id IS NULL
            OR NEW.ack_receipt_id <> OLD.ack_receipt_id
            OR NEW.ack_scope <> OLD.ack_scope
        )
    )
BEGIN
    SELECT RAISE(ABORT, 'edge evidence queue milestones are monotonic');
END;

CREATE TABLE edge_evidence_retention_decisions_v1 (
    decision_order INTEGER PRIMARY KEY AUTOINCREMENT,
    decision_id BLOB NOT NULL UNIQUE CHECK (length(decision_id) = 16),
    evidence_id BLOB NOT NULL CHECK (length(evidence_id) = 16)
        REFERENCES edge_evidence_queue_items_v1 (evidence_id) ON DELETE RESTRICT,
    policy_sha256 BLOB NOT NULL CHECK (length(policy_sha256) = 32),
    policy_epoch TEXT NOT NULL CHECK (
        length(policy_epoch) = 20
        AND policy_epoch NOT GLOB '*[^0-9]*'
        AND policy_epoch <= '18446744073709551615'
    ),
    disposition TEXT NOT NULL CHECK (
        disposition IN ('RETAIN', 'ALLOW_RECLAIM_AFTER_HUB_DURABILITY')
    ),
    scope TEXT NOT NULL CHECK (scope = 'LOCAL_DEVELOPMENT_ONLY'),
    UNIQUE (evidence_id, policy_epoch)
) STRICT;

CREATE INDEX edge_evidence_retention_latest_v1
ON edge_evidence_retention_decisions_v1 (
    evidence_id,
    policy_epoch DESC,
    decision_order DESC
);

CREATE TRIGGER edge_evidence_retention_no_update_v1
BEFORE UPDATE ON edge_evidence_retention_decisions_v1
BEGIN
    SELECT RAISE(ABORT, 'edge evidence retention decisions are immutable');
END;

CREATE TRIGGER edge_evidence_retention_no_delete_v1
BEFORE DELETE ON edge_evidence_retention_decisions_v1
BEGIN
    SELECT RAISE(ABORT, 'edge evidence retention decisions cannot be deleted');
END;

INSERT INTO edge_schema_migrations (version, migration_id)
VALUES (4, 'engram.edge-evidence-sync-descriptor/0004-local-candidate');
