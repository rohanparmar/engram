#!/usr/bin/env python3
"""Static contract checks for the local Hub sync-control outcome writer."""

from __future__ import annotations

from hashlib import sha256
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0028_sync_control_outcome_writer.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"
SNAPSHOT = ROOT / "db/schema.sql"


class SyncControlOutcomeWriterContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")
        cls.snapshot = SNAPSHOT.read_text(encoding="utf-8")

    def test_dispatch_writer_is_exact_scope_and_audit_before_effect(self) -> None:
        for required in (
            "CREATE FUNCTION engram.dispatch_sync_pause(",
            "SECURITY DEFINER",
            "SET search_path = pg_catalog, engram, public",
            "engram.current_tenant_id()",
            "engram.current_site_id()",
            "engram.current_purpose()",
            "pg_advisory_xact_lock",
            "FROM engram.sync_control_requests AS request",
            "JOIN engram.sync_control_audit_events AS audit",
            "authorization_result = 'AUTHORIZED'",
            "head.active_session_id = p_session_id",
            "head.active_session_epoch = p_session_epoch",
            "session.selected_protocol_version = p_selected_protocol_version",
            "pg_xact_status(request.xmin::text::xid8) = 'committed'",
            "pg_xact_status(outcome.xmin::text::xid8)",
            "'DISPATCHED'",
            "'EXPIRED'",
            "'PENDING_COMMIT'",
            "'SESSION_LIMIT'",
            "'ALREADY_RECORDED'",
            "sync_control_outcomes_one_session_dispatch_idx",
            "date_trunc('milliseconds', clock_timestamp())",
            "INSERT INTO engram.sync_control_outcomes",
        ):
            self.assertIn(required, self.source)

    def test_ack_writer_binds_exact_dispatch_and_replays_exactly(self) -> None:
        for required in (
            "CREATE FUNCTION engram.record_sync_pause_ack(",
            "p_ack_message_id uuid",
            "p_ack_operation_digest bytea",
            "p_status text",
            "p_status NOT IN ('APPLIED', 'REJECTED', 'SUPERSEDED', 'EXPIRED')",
            "status = 'DISPATCHED'",
            "ack_message_id = p_ack_message_id",
            "ack_operation_digest = p_ack_operation_digest",
            "'EXACT_REPLAY'",
            "'IDEMPOTENCY_CONFLICT'",
            "'EDGE_REJECTED'",
            "sync_control_outcomes_ack_message_idx",
        ):
            self.assertIn(required, self.source)

    def test_only_narrow_functions_can_write_outcomes(self) -> None:
        for required in (
            "REVOKE SELECT, INSERT ON engram.sync_control_outcomes",
            "GRANT SELECT (",
            "REVOKE INSERT ON engram.sync_control_outcomes FROM engram_readonly",
            "GRANT EXECUTE ON FUNCTION engram.dispatch_sync_pause(",
            "GRANT EXECUTE ON FUNCTION engram.record_sync_pause_ack(",
            "TO engram_app",
            "FROM PUBLIC",
            "FROM engram_readonly",
        ):
            self.assertIn(required, self.source)

    def test_snapshot_and_manifest_include_the_writer(self) -> None:
        for required in (
            "CREATE FUNCTION engram.dispatch_sync_pause",
            "CREATE FUNCTION engram.record_sync_pause_ack",
            "CREATE UNIQUE INDEX sync_control_outcomes_one_session_dispatch_idx",
        ):
            self.assertIn(required, self.snapshot)
        digest = sha256(MIGRATION.read_bytes()).hexdigest()
        self.assertIn(
            f"{digest}  0028_sync_control_outcome_writer.sql",
            MANIFEST.read_text(encoding="utf-8").splitlines(),
        )


if __name__ == "__main__":
    unittest.main()
