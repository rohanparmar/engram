import base64
import hashlib
import json
import re
import stat
import subprocess
import sys
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "demo-event-ledger.sh"
SESSION = ROOT / "examples" / "event-ledger" / "demo-session.jsonl"
CATALOG = ROOT / "examples" / "event-ledger" / "evidence-catalog.json"
MCAP = ROOT / "adapters" / "mcap" / "fixtures" / "synthetic-two-channel.mcap"
TUTORIAL = ROOT / "docs" / "tutorials" / "event-ledger.md"


class EventLedgerDemoPackagingContract(unittest.TestCase):
    def test_demo_uses_current_cli_timeline_evidence_and_restart_contracts(self) -> None:
        script = SCRIPT.read_text()

        self.assertTrue(SCRIPT.stat().st_mode & stat.S_IXUSR)

        for required in (
            "demo-session.jsonl",
            "evidence-catalog.json",
            "ENGRAM_LOCAL_EVIDENCE_CAPABILITY",
            "ENGRAM_LOCAL_TIMELINE_CAPABILITY",
            "ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET",
            "ENGRAM_LOCAL_TIMELINE_TENANT_ID",
            "ENGRAM_LOCAL_TIMELINE_SITE_ID",
            "ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID",
            "ENGRAM_LOCAL_TIMELINE_PURPOSE",
            "X-Engram-Timeline-Capability",
            "X-Engram-Evidence-Capability",
            "next_page_cursor",
            "mcap-log-time-channel-order-half-open-v0",
            "restart=ok",
        ):
            self.assertIn(required, script)

        self.assertIn('"$cli_binary" ingest', script)
        self.assertGreaterEqual(script.count("start_api"), 3)
        self.assertNotIn("/v1/evidence/lookup", script)
        self.assertNotIn("next_after_sequence", script)

    def test_demo_verification_cannot_be_optimized_away(self) -> None:
        script = SCRIPT.read_text()
        verifier = script.split("<<'PY'\n", 1)[1].split("\nPY\n}", 1)[0]

        self.assertIn("sys.flags.optimize", script)
        self.assertIn("def require(condition, diagnostic):", script)
        self.assertNotRegex(script, r"(?m)^\s*assert ")
        completed = subprocess.run(
            [sys.executable, "-O", "-", *("unused",) * 6],
            input=verifier,
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("demo verification requires unoptimized Python", completed.stderr)

    def test_demo_api_starts_with_only_its_allowlisted_environment(self) -> None:
        script = SCRIPT.read_text()
        api_environment = script.split("env -i \\\n", 1)[1].split(
            '    "$api_binary"', 1
        )[0]

        self.assertIn("env -i \\", script)
        self.assertEqual(
            re.findall(r"(?m)^\s*(ENGRAM_[A-Z0-9_]+)=", api_environment),
            [
                "ENGRAM_LOCAL_EVIDENCE_CAPABILITY",
                "ENGRAM_LOCAL_TIMELINE_CAPABILITY",
                "ENGRAM_LOCAL_TIMELINE_CURSOR_SECRET",
                "ENGRAM_LOCAL_TIMELINE_TENANT_ID",
                "ENGRAM_LOCAL_TIMELINE_SITE_ID",
                "ENGRAM_LOCAL_TIMELINE_PRINCIPAL_ID",
                "ENGRAM_LOCAL_TIMELINE_PURPOSE",
            ],
        )

    def test_demo_session_and_catalog_are_canonical_and_exact(self) -> None:
        lines = SESSION.read_text().splitlines()
        self.assertEqual(len(lines), 1)
        record = json.loads(lines[0])
        self.assertEqual(set(record), {"eventWire"})
        wire = base64.b64decode(record["eventWire"], validate=True)
        self.assertGreater(len(wire), 256)
        self.assertEqual(base64.b64encode(wire).decode(), record["eventWire"])

        catalog = json.loads(CATALOG.read_text())
        self.assertEqual(catalog["profile"], "engram.local-evidence-catalog/v0")
        self.assertEqual(catalog["root_id"], "event-ledger-demo-fixtures")
        self.assertEqual(catalog["purpose"], "local-inspection")
        self.assertEqual(len(catalog["entries"]), 1)
        entry = catalog["entries"][0]
        self.assertEqual(
            entry,
            {
                "evidence_id": "01989abc-0000-7000-8000-000000000009",
                "relative_path": "synthetic-two-channel.mcap",
                "content_sha256": hashlib.sha256(MCAP.read_bytes()).hexdigest(),
                "privacy_class": "SENSITIVE_PERSONAL",
            },
        )

    def test_demo_tutorial_documents_expected_operator_outputs(self) -> None:
        tutorial = TUTORIAL.read_text()
        for required in (
            "just demo-event-ledger",
            "restart=ok",
            "timeline_events=1",
            "evidence_messages=2",
            "Expected screenshot",
            "LOCAL DEVELOPMENT ONLY",
        ):
            self.assertIn(required, tutorial)


if __name__ == "__main__":
    unittest.main()
