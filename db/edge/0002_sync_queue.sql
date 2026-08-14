ALTER TABLE edge_schema_migrations RENAME TO edge_schema_migrations_v1_legacy;

CREATE TABLE edge_schema_migrations (
    version INTEGER PRIMARY KEY CHECK (version > 0),
    migration_id TEXT NOT NULL UNIQUE CHECK (length(migration_id) > 0)
) STRICT;

INSERT INTO edge_schema_migrations (version, migration_id)
SELECT version, migration_id
FROM edge_schema_migrations_v1_legacy;

DROP TABLE edge_schema_migrations_v1_legacy;

CREATE TABLE edge_event_outbox_v1 (
    queue_order INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id BLOB NOT NULL UNIQUE CHECK (length(event_id) = 16)
        REFERENCES edge_events_v1 (event_id) ON DELETE RESTRICT,
    ack_receipt_id BLOB CHECK (
        ack_receipt_id IS NULL OR length(ack_receipt_id) = 16
    ),
    ack_scope TEXT CHECK (
        ack_scope IS NULL OR ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    CHECK ((ack_receipt_id IS NULL) = (ack_scope IS NULL))
) STRICT;

INSERT INTO edge_event_outbox_v1 (queue_order, event_id)
SELECT
    ROW_NUMBER() OVER (
        ORDER BY
            recorded_at_seconds,
            recorded_at_nanos,
            robot_id,
            robot_boot_id,
            source_sequence,
            event_id
    ),
    event_id
FROM edge_events_v1;

CREATE INDEX edge_event_outbox_pending_v1
ON edge_event_outbox_v1 (queue_order)
WHERE ack_receipt_id IS NULL;

CREATE TRIGGER edge_event_outbox_enqueue_v1
AFTER INSERT ON edge_events_v1
BEGIN
    INSERT INTO edge_event_outbox_v1 (event_id) VALUES (NEW.event_id);
END;

CREATE TRIGGER edge_event_outbox_no_delete_v1
BEFORE DELETE ON edge_event_outbox_v1
BEGIN
    SELECT RAISE(ABORT, 'edge event outbox rows cannot be deleted');
END;

CREATE TRIGGER edge_event_outbox_identity_immutable_v1
BEFORE UPDATE ON edge_event_outbox_v1
WHEN NEW.queue_order <> OLD.queue_order OR NEW.event_id <> OLD.event_id
BEGIN
    SELECT RAISE(ABORT, 'edge event outbox identity is immutable');
END;

CREATE TRIGGER edge_event_outbox_ack_monotonic_v1
BEFORE UPDATE ON edge_event_outbox_v1
WHEN OLD.ack_receipt_id IS NOT NULL AND (
    NEW.ack_receipt_id IS NULL
    OR NEW.ack_receipt_id <> OLD.ack_receipt_id
    OR NEW.ack_scope <> OLD.ack_scope
)
BEGIN
    SELECT RAISE(ABORT, 'edge event outbox acknowledgement is monotonic');
END;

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
    sha256 BLOB NOT NULL CHECK (length(sha256) = 32),
    byte_size TEXT NOT NULL CHECK (
        length(byte_size) = 20
        AND byte_size NOT GLOB '*[^0-9]*'
        AND byte_size <> '00000000000000000000'
        AND byte_size <= '18446744073709551615'
    ),
    privacy_class INTEGER NOT NULL CHECK (privacy_class BETWEEN 1 AND 6),
    retention_class INTEGER NOT NULL CHECK (retention_class BETWEEN 1 AND 7),
    scope TEXT NOT NULL CHECK (scope = 'LOCAL_DEVELOPMENT_ONLY'),
    upload_receipt_id BLOB CHECK (
        upload_receipt_id IS NULL OR length(upload_receipt_id) = 16
    ),
    ack_receipt_id BLOB CHECK (
        ack_receipt_id IS NULL OR length(ack_receipt_id) = 16
    ),
    ack_scope TEXT CHECK (
        ack_scope IS NULL OR ack_scope = 'LOCAL_DEVELOPMENT_ONLY'
    ),
    CHECK ((ack_receipt_id IS NULL) = (ack_scope IS NULL))
) STRICT;

CREATE INDEX edge_evidence_queue_upload_fifo_v1
ON edge_evidence_queue_items_v1 (queue_order)
WHERE upload_receipt_id IS NULL;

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
    OR NEW.sha256 <> OLD.sha256
    OR NEW.byte_size <> OLD.byte_size
    OR NEW.privacy_class <> OLD.privacy_class
    OR NEW.retention_class <> OLD.retention_class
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
VALUES (2, 'engram.edge-offline-queues/0002-local-candidate');
