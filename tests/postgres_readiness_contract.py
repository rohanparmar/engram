#!/usr/bin/env python3
"""Keep database harnesses off the image entrypoint's temporary socket server."""

from pathlib import Path
import re
import shlex
import unittest

ROOT = Path(__file__).resolve().parents[1]
HARNESSES = (
    "tests/database_migrations.sh",
    "tests/site-ledger/postgres.sh",
    "tests/homewalk_demo/current_consent_postgres.sh",
    "tests/homewalk_demo/native_import_postgres.sh",
    "tests/homewalk_demo/projection_guard_postgres.sh",
)


class PostgresReadinessContract(unittest.TestCase):
    def test_every_startup_probe_requires_the_final_tcp_server(self):
        for name in HARNESSES:
            with self.subTest(harness=name):
                source = (ROOT / name).read_text()
                probes = re.findall(
                    r'if docker exec "\$container" (?:psql|pg_isready)\s+(.*?); then',
                    source,
                    re.DOTALL,
                )
                self.assertEqual(len(probes), 1, "expected one readiness probe")
                arguments = shlex.split(probes[0].replace("\\\n", " "))
                self.assertTrue(
                    "--host=127.0.0.1" in arguments
                    or any(
                        left in ("--host", "-h") and right == "127.0.0.1"
                        for left, right in zip(arguments, arguments[1:])
                    ),
                    "socket-only readiness can succeed before initialization stops",
                )


if __name__ == "__main__":
    unittest.main()
