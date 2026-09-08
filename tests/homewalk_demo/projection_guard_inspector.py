"""Exercise the actual Inspector v0 history writer using public admitted inputs."""

import json
import os
from pathlib import Path
import select
import subprocess
import tempfile
import time
import urllib.request


def run() -> None:
    repo = Path(__file__).resolve().parents[2]
    environment = {key: value for key, value in os.environ.items() if not key.startswith("ENGRAM_")}
    environment.update(
        ENGRAM_DATABASE_URL=os.environ["ENGRAM_SITE_LEDGER_TEST_URL"],
        ENGRAM_TENANT_ID="01989abc-0000-7000-8000-000000000002",
        ENGRAM_SITE_ID="01989abc-0000-7000-8000-000000000003",
        ENGRAM_ACTOR_ID="01989abc-0000-7000-8000-000000000004",
        ENGRAM_PURPOSE="fixture",
    )
    with tempfile.TemporaryDirectory(prefix="engram-projection-guard-http-") as directory:
        server = subprocess.Popen(
            [
                os.environ["ENGRAM_HTTP_BIN"],
                "--listen",
                "127.0.0.1:0",
                "--database",
                str(Path(directory) / "edge.sqlite"),
                "--evidence-root",
                str(repo / "adapters/mcap/fixtures"),
            ],
            env=environment,
            stdout=subprocess.PIPE,
            text=True,
        )
        try:
            assert server.stdout is not None
            deadline = time.monotonic() + 15
            address = None
            while time.monotonic() < deadline:
                assert server.poll() is None, "Inspector exited before listening"
                readable, _, _ = select.select([server.stdout], [], [], 0.1)
                if readable:
                    line = server.stdout.readline().strip()
                    if line.startswith("listening=http://127.0.0.1:"):
                        address = line.removeprefix("listening=")
                        break
            assert address, "Inspector did not listen before deadline"
            subject = "01989abc-0000-7000-8000-00000000000f"
            body = json.dumps(
                {"subject_entity_id": subject, "world_at": "2026-08-04T08:30:05Z"}
            ).encode()
            replies = []
            for _ in range(2):
                request = urllib.request.Request(
                    address + "/v1/ownership:project",
                    data=body,
                    headers={"Content-Type": "application/json"},
                )
                with urllib.request.urlopen(request, timeout=15) as response:
                    assert response.status == 200
                    replies.append(json.load(response))
            assert replies[0]["outcome"] == "PROJECTED"
            assert replies[1]["outcome"] == "UNCHANGED"
            assert replies[0]["belief"] == replies[1]["belief"]
            assert replies[0]["history"] == replies[1]["history"]
            assert any(
                snapshot["supporting_claim_ids"] == ["01989abc-0000-7000-8000-000000000028"]
                for snapshot in replies[0]["history"]
            )
            print("INSPECTOR|PROJECTED|NORMALIZED_HISTORY|UNCHANGED_EXACT_RETRY")
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait(timeout=10)


if __name__ == "__main__":
    run()
