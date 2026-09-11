"""Restart only a harness-owned disposable PostgreSQL container and volume."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import time

LABEL = "org.engram.native-db-restart"


def docker(args, endpoint):
    return subprocess.check_output(
        ["docker", "--host", endpoint, *args], text=True, stderr=subprocess.PIPE, timeout=40
    ).strip()


def inspect(kind, name, endpoint):
    return json.loads(docker([kind, "inspect", name], endpoint))[0]


def owned(descriptor):
    if set(descriptor) != {"container", "owner", "volume", "endpoint"} or not re.fullmatch(
        r"[a-f0-9]{64}", descriptor["container"]
    ):
        raise ValueError("invalid owned restart descriptor")
    if (
        not isinstance(descriptor["owner"], str)
        or not re.fullmatch(r"engram-native-db-[a-f0-9]{32}", descriptor["owner"])
        or not isinstance(descriptor["volume"], str)
        or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]+", descriptor["volume"])
        or not isinstance(descriptor["endpoint"], str)
        or not descriptor["endpoint"].startswith("unix:///")
        or any(c in descriptor["endpoint"] for c in "\n\r\0")
    ):
        raise ValueError("invalid owner, volume or local Docker endpoint")
    container = inspect("container", descriptor["container"], descriptor["endpoint"])
    volume = inspect("volume", descriptor["volume"], descriptor["endpoint"])
    if (
        container["Id"] != descriptor["container"]
        or container["Config"].get("Labels", {}).get(LABEL) != descriptor["owner"]
        or volume.get("Labels", {}).get(LABEL) != descriptor["owner"]
        or volume["Name"] != descriptor["volume"]
        or not any(
            m.get("Type") == "volume"
            and m.get("Name") == descriptor["volume"]
            and m.get("Destination") == "/var/lib/postgresql"
            for m in container["Mounts"]
        )
    ):
        raise ValueError("resource ownership or retained volume mismatch")
    return container


def restart(descriptor):
    before = owned(descriptor)
    if not before["State"]["Running"]:
        raise ValueError("owned PostgreSQL was not running")
    container = descriptor["container"]
    endpoint = descriptor["endpoint"]
    docker(["stop", "--time", "20", container], endpoint)
    stopped = inspect("container", container, endpoint)["State"]
    if stopped["Running"] or stopped["ExitCode"] != 0 or stopped["OOMKilled"]:
        raise ValueError("clean PostgreSQL stop was not observed")
    probe = [
        "exec",
        container,
        "psql",
        "--no-psqlrc",
        "--host=127.0.0.1",
        "--username",
        "postgres",
        "--dbname",
        "engram",
        "--command",
        "SELECT 1",
    ]
    try:
        docker(probe, endpoint)
    except subprocess.CalledProcessError:
        pass
    else:
        raise ValueError("PostgreSQL unavailable interval was not observed")
    docker(["start", container], endpoint)
    deadline = time.monotonic() + 60
    while True:
        try:
            docker(
                [
                    "exec",
                    container,
                    "psql",
                    "--no-psqlrc",
                    "--host=127.0.0.1",
                    "--username",
                    "postgres",
                    "--dbname",
                    "engram",
                    "--command",
                    "SELECT 1",
                ],
                endpoint,
            )
            break
        except subprocess.CalledProcessError:
            if time.monotonic() >= deadline:
                raise TimeoutError("PostgreSQL restart readiness deadline") from None
            time.sleep(0.1)
    after = owned(descriptor)
    if not after["State"]["Running"]:
        raise ValueError("PostgreSQL did not remain running")
    return {
        **descriptor,
        "image": before.get("Image"),
        "stopped_state": stopped,
        "observed_stopped": True,
        "database_unavailable_observed": True,
        "ready": True,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("descriptor", type=Path)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    descriptor = json.loads(args.descriptor.read_text())
    if args.verify_only:
        owned(descriptor)
        print("Owned PostgreSQL container and volume verified before fixture writes")
    else:
        print(json.dumps(restart(descriptor)))


if __name__ == "__main__":
    main()
