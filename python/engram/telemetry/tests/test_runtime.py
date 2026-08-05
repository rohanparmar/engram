from __future__ import annotations

import unittest

from engram.telemetry.runtime import RuntimeConfigurationError, _validate_local_collector


class RuntimeConfigurationTest(unittest.TestCase):
    def test_only_reviewed_local_collector_endpoints_are_accepted(self) -> None:
        self.assertEqual(
            _validate_local_collector("http://127.0.0.1:4318"),
            "http://127.0.0.1:4318",
        )
        self.assertEqual(
            _validate_local_collector("http://otel-collector:4318/"),
            "http://otel-collector:4318",
        )
        self.assertEqual(
            _validate_local_collector("http://localhost:49152"),
            "http://localhost:49152",
        )
        for unsafe in (
            "https://collector.example:4318",
            "http://10.0.0.2:4318",
            "http://user:secret@127.0.0.1:4318",
            "http://127.0.0.1:4318?token=secret",
            "http://otel-collector:4317",
            "http://127.0.0.1",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:4318/v1/traces",
        ):
            with self.subTest(unsafe=unsafe), self.assertRaises(RuntimeConfigurationError):
                _validate_local_collector(unsafe)


if __name__ == "__main__":
    unittest.main()
