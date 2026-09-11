#!/usr/bin/env python3
"""Real static server boundary and canonical SDK delivery."""

import http.client
from pathlib import Path
import selectors
import subprocess
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]


class InspectorUiTest(unittest.TestCase):
    def test_only_canonical_sdk_and_contained_ui_are_served(self):
        with subprocess.Popen(
            [sys.executable, str(ROOT / "scripts/inspector_ui.py"), "0"],
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
        ) as server:
            try:
                with selectors.DefaultSelector() as ready:
                    ready.register(server.stdout, selectors.EVENT_READ)
                    self.assertTrue(ready.select(5), "server must announce readiness")
                line = server.stdout.readline().strip()
                self.assertTrue(line.startswith("listening=http://127.0.0.1:"), line)
                port = int(line.split(":")[-1].split("/")[0])

                def get(path):
                    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
                    try:
                        connection.request("GET", path)
                        response = connection.getresponse()
                        return response.status, response.read()
                    finally:
                        connection.close()

                status, body = get("/sdk/typescript/native-source/client.js")
                self.assertEqual(status, 200)
                self.assertEqual(
                    body, (ROOT / "sdk/typescript/native-source/client.js").read_bytes()
                )
                for page in ["/app/entities/", "/app/events/", "/app/claims/"]:
                    self.assertEqual(get(page)[0], 200, page)
                for path in [
                    "/sdk/",
                    "/sdk/client.js",
                    "/sdk/typescript/native-source/client.js?x=1",
                    "/sdk/%6eative-source.js",
                    "/sdk/../native-source.js",
                    "/../Cargo.toml",
                    "/%2e%2e/Cargo.toml",
                    "/app/%2e%2e/%2e%2e/Cargo.toml",
                ]:
                    self.assertEqual(get(path)[0], 404, path)
            finally:
                server.terminate()
                server.wait(timeout=5)
        self.assertIsNotNone(server.returncode)


if __name__ == "__main__":
    unittest.main()
