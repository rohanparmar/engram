#!/usr/bin/env python3
"""Static contract checks for the M3-011E sync-control database ledger."""

from __future__ import annotations

from hashlib import sha256
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0026_sync_control_requests.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"
SNAPSHOT = ROOT / "db/schema.sql"


class SyncControlSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")
        cls.snapshot = SNAPSHOT.read_text(encoding="utf-8")

    def test_request_ledger_is_audited_scoped_and_bounded(self) -> None:
        for required in (
            "CREATE TABLE engram.sync_control_requests",
            "control_request_id uuid PRIMARY KEY",
            "audit_event_id uuid NOT NULL",
            "trace_id bytea NOT NULL",
            "octet_length(trace_id) = 16",
            "trace_id <> decode('00000000000000000000000000000000', 'hex')",
            "pg_catalog.encode(request_trace_id, 'hex')",
            "lane text NOT NULL",
            "lane = 'EVIDENCE'",
            "command_type text NOT NULL",
            "command_type = 'PAUSE_EVIDENCE_UPLOAD'",
            "authorization_profile text NOT NULL",
            "canonical_request_hash bytea GENERATED ALWAYS AS",
            "sync_control_request_hash(",
            "octet_length(reason) >= 1",
            "octet_length(reason) <= 256",
            "requested_at = date_trunc('milliseconds', requested_at)",
            "expires_at > requested_at",
            "expires_at <= requested_at + interval '10 minutes'",
            "purpose_scope[1] <> '*'",
            "REFERENCES engram.hub_sync_heads",
            "REFERENCES engram.sync_control_audit_events",
            "CREATE TABLE engram.sync_control_audit_events",
            "authorization_result = 'AUTHORIZED'",
            "FROM engram.actors AS robot",
            "FROM engram.hub_sync_heads AS head",
            "engram.current_actor_id()",
            "guard_sync_control_request_audit",
            "ALTER TABLE engram.sync_control_requests ENABLE ROW LEVEL SECURITY",
            "ALTER TABLE engram.sync_control_requests FORCE ROW LEVEL SECURITY",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "EXECUTE FUNCTION engram.reject_immutable_mutation()",
            "REVOKE ALL ON engram.sync_control_requests FROM PUBLIC",
            "GRANT SELECT ON engram.sync_control_audit_events TO engram_app",
            "GRANT SELECT ON engram.sync_control_requests TO engram_app",
            "GRANT SELECT ON engram.sync_control_outcomes TO engram_app",
        ):
            self.assertIn(required, self.source)

    def test_outcome_status_shapes_bind_the_full_request_scope(self) -> None:
        for required in (
            "CREATE TABLE engram.sync_control_outcomes",
            "outcome_id uuid PRIMARY KEY",
            "status text NOT NULL",
            "'UNSUPPORTED'",
            "'CONFLICT'",
            "observed_at timestamptz NOT NULL",
            "directive_revision numeric(20, 0)",
            "ack_message_id uuid",
            "DISPATCHED",
            "APPLIED",
            "REJECTED",
            "SUPERSEDED",
            "EXPIRED",
            "REFERENCES engram.sync_control_requests",
            "REFERENCES engram.hub_sync_sessions",
            "guard_sync_control_outcome_transition",
            "request.expires_at",
            "NEW.observed_at >= request_expires_at",
            "NEW.observed_at < request_expires_at",
            "NEW.observed_at < dispatched.observed_at",
            "sync_control_outcomes_one_dispatch_idx",
            "sync_control_outcomes_one_terminal_idx",
            "sync_control_outcomes_ack_message_idx",
            "ALTER TABLE engram.sync_control_outcomes ENABLE ROW LEVEL SECURITY",
            "ALTER TABLE engram.sync_control_outcomes FORCE ROW LEVEL SECURITY",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "EXECUTE FUNCTION engram.reject_immutable_mutation()",
            "REVOKE ALL ON engram.sync_control_outcomes FROM PUBLIC",
        ):
            self.assertIn(required, self.source)

    def test_snapshot_contains_the_canonical_ledger_and_security_shape(self) -> None:
        for required in (
            "CREATE TABLE engram.sync_control_requests",
            "CREATE TABLE engram.sync_control_audit_events",
            "CREATE TABLE engram.sync_control_outcomes",
            "CREATE POLICY engram_context_guard ON engram.sync_control_audit_events",
            "CREATE POLICY engram_context_guard ON engram.sync_control_requests",
            "CREATE POLICY engram_context_guard ON engram.sync_control_outcomes",
            "CREATE TRIGGER reject_sync_control_request_mutation",
            "CREATE TRIGGER reject_sync_control_audit_event_mutation",
            "CREATE TRIGGER reject_sync_control_outcome_mutation",
            "GRANT SELECT ON TABLE engram.sync_control_requests TO engram_app",
            "GRANT SELECT ON TABLE engram.sync_control_audit_events TO engram_app",
            "GRANT SELECT(outcome_id) ON TABLE engram.sync_control_outcomes TO engram_app",
            "GRANT SELECT(control_request_id) ON TABLE engram.sync_control_outcomes TO engram_app",
            "GRANT SELECT(status) ON TABLE engram.sync_control_outcomes TO engram_app",
        ):
            self.assertIn(required, self.snapshot)

        self.assertNotIn(
            "GRANT SELECT ON TABLE engram.sync_control_outcomes TO engram_app",
            self.snapshot,
        )
        for withheld_column in (
            "trace_id",
            "session_id",
            "session_epoch",
            "directive_id",
            "directive_revision",
            "ack_message_id",
            "ack_operation_digest",
        ):
            self.assertNotIn(
                f"GRANT SELECT({withheld_column}) ON TABLE "
                "engram.sync_control_outcomes TO engram_app",
                self.snapshot,
            )

    def test_manifest_receipt_matches_the_additive_migration(self) -> None:
        digest = sha256(MIGRATION.read_bytes()).hexdigest()
        self.assertIn(
            f"{digest}  0026_sync_control_requests.sql",
            MANIFEST.read_text(encoding="utf-8").splitlines(),
        )


if __name__ == "__main__":
    unittest.main()
