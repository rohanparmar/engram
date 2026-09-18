"""Replay the exact public v11 failure capture; no DB/native authority is created."""

import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[3]
PACKETS = {
    "v11-terminal-identity": 1042,
    "v11-integrated-first-parent": 1084,
    "v11-floor-first-parent": 532,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--packet", choices=tuple(PACKETS), default="v11-terminal-identity")
    args = parser.parse_args()
    packet = ROOT / "tests/swarm/full_material/evidence" / args.packet
    archive = json.loads((packet / "receipt.json").read_text())["archive"]
    pieces = []
    for chunk in archive["chunks"]:
        raw = (packet / chunk["path"]).read_bytes()
        assert len(raw) == chunk["bytes"]
        assert hashlib.sha256(raw).hexdigest() == chunk["sha256"]
        pieces.append(raw)
    raw = b"".join(pieces)
    assert len(raw) == archive["bytes"]
    assert hashlib.sha256(raw).hexdigest() == archive["sha256"]
    with tempfile.TemporaryDirectory(prefix="engram-public-replay-") as directory:
        count = 0
        with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as bundle:
            for member in bundle:
                path = Path(member.name)
                if not member.isfile() or path.parent != Path("events"):
                    continue
                value = bundle.extractfile(member).read()
                assert path.name == hashlib.sha256(value).hexdigest() + ".pb"
                (Path(directory) / path.name).write_bytes(value)
                count += 1
        assert count == PACKETS[args.packet]
        subprocess.run(
            [
                str(ROOT / "scripts/mise.sh"),
                "exec",
                "--",
                "cargo",
                "test",
                "--release",
                "--offline",
                "--locked",
                "-p",
                "engram-hub",
                "--lib",
                "captured_full_profile_replay_and_changed_context"
                if args.packet == "v11-terminal-identity"
                else "captured_all_event_schema_validation_and_replay",
                "--",
                "--ignored",
                "--nocapture",
            ],
            cwd=ROOT,
            env={**os.environ, "ENGRAM_SWARM_REPLAY_EVENTS": directory},
            check=True,
        )


if __name__ == "__main__":
    main()
