#!/usr/bin/env python3
"""Verify non-root runtime boundaries for each repository-built image."""

from __future__ import annotations

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
SAFE_IMAGE = re.compile(r"^[A-Za-z0-9._:/@-]+$")
OTEL_SHA256_FIELDS = (
    "engram_config_sha256",
    "collector_source_license_sha256",
    "contrib_source_license_sha256",
    "contrib_source_notice_sha256",
)
SHA256 = re.compile(r"^[0-9a-f]{64}$")
OTEL_VERSION = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+$")


class RuntimeVerificationError(RuntimeError):
    pass


def validate_otel_runtime_lock(otel: object) -> None:
    if not isinstance(otel, dict):
        raise RuntimeVerificationError("OpenTelemetry versions.lock malformed [otel] table")
    required_fields = ("version", *OTEL_SHA256_FIELDS)
    missing = [field for field in required_fields if field not in otel]
    malformed = []
    for field in OTEL_SHA256_FIELDS:
        if field in otel:
            value = otel[field]
            if not isinstance(value, str) or SHA256.fullmatch(value) is None:
                malformed.append(field)
    version = otel.get("version")
    if "version" in otel and (
        not isinstance(version, str) or OTEL_VERSION.fullmatch(version) is None
    ):
        malformed.append("version")
    if missing or malformed:
        details = []
        if missing:
            details.append("missing " + ", ".join(missing))
        if malformed:
            details.append("malformed " + ", ".join(malformed))
        raise RuntimeVerificationError("OpenTelemetry versions.lock " + "; ".join(details))


def docker_run(
    image: str, entrypoint: str, *arguments: str, root: bool = False
) -> subprocess.CompletedProcess[str]:
    command = ["docker", "run", "--rm"]
    if root:
        command.extend(("--user", "0:0"))
    command.extend(("--entrypoint", entrypoint, image, *arguments))
    return subprocess.run(
        command,
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )


def main() -> int:
    try:
        return _main()
    except RuntimeVerificationError as error:
        print(
            f"Container runtime verification rejected the reviewed lock: {error}.", file=sys.stderr
        )
        return 1


def _main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--image", required=True)
    parser.add_argument(
        "--profile",
        choices=(
            "database",
            "grafana",
            "migrator",
            "otel",
            "nats",
            "temporal-admin-tools",
            "temporal-server",
        ),
        default="database",
    )
    arguments = parser.parse_args()
    image = arguments.image
    if not SAFE_IMAGE.fullmatch(image) or image.startswith("-"):
        print("Container runtime proof rejected an unsafe image reference.", file=sys.stderr)
        return 1

    profile = arguments.profile
    expected_users = {
        "database": "postgres",
        "grafana": "472:0",
        "migrator": "postgres",
        "otel": "10001:10001",
        "nats": "1000:1000",
        "temporal-admin-tools": "1000:1000",
        "temporal-server": "1000:1000",
    }
    configured_user = subprocess.run(
        ["docker", "image", "inspect", "--format", "{{.Config.User}}", image],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    expected_user = expected_users[profile]
    if configured_user.returncode != 0 or configured_user.stdout.strip() != expected_user:
        print(
            f"Final {profile} image does not default to USER {expected_user}.",
            file=sys.stderr,
        )
        return 1

    if profile in {"database", "migrator"}:
        expected = hashlib.sha256((ROOT / "db/container/gosu-wrapper.sh").read_bytes()).hexdigest()
        receipt = docker_run(image, "sha256sum", "/usr/local/bin/gosu")
        actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
        if actual != expected:
            diagnostic = receipt.stderr.strip() or receipt.stdout.strip()
            print(
                f"Final {profile} gosu wrapper digest mismatch: expected {expected}, got "
                f"{actual or diagnostic or 'missing'}.",
                file=sys.stderr,
            )
            return 1

    if profile == "database":
        expected_uid = docker_run(image, "id", "-u", "postgres", root=True)
        transitioned_uid = docker_run(
            image, "/usr/local/bin/gosu", "postgres", "id", "-u", root=True
        )
        if (
            expected_uid.returncode != 0
            or transitioned_uid.returncode != 0
            or transitioned_uid.stdout.strip() != expected_uid.stdout.strip()
        ):
            print("Final gosu wrapper did not transition to the postgres account.", file=sys.stderr)
            return 1

        rejected = docker_run(image, "/usr/local/bin/gosu", "root", "true", root=True)
        if rejected.returncode != 64 or "only permits" not in rejected.stderr:
            print("Final gosu wrapper accepted a non-postgres identity.", file=sys.stderr)
            return 1

        print(
            f"Final database USER, privilege-wrapper digest, and postgres-only "
            f"transition passed for UID {expected_uid.stdout.strip()}."
        )
        return 0

    if profile == "migrator":
        expected = hashlib.sha256(
            (ROOT / "deploy/compose/migrator/run.sh").read_bytes()
        ).hexdigest()
        receipt = docker_run(image, "sha256sum", "/engram/bin/run-migration")
        actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
        if actual != expected:
            print("Final migrator wrapper does not match tracked source.", file=sys.stderr)
            return 1
        for executable in ("/usr/bin/psql", "/usr/bin/pg_dump"):
            version = docker_run(image, executable, "--version")
            if version.returncode != 0 or "18." not in version.stdout:
                print(f"Final migrator image cannot execute {executable}.", file=sys.stderr)
                return 1
        uid = docker_run(image, "id", "-u")
    elif profile == "grafana":
        with (ROOT / "versions.lock").open("rb") as handle:
            grafana = tomllib.load(handle)["grafana"]
        for path, expected in (
            ("/etc/grafana/grafana.ini", grafana["source_sample_ini_sha256"]),
            ("/usr/share/licenses/grafana/LICENSE", grafana["source_license_sha256"]),
            ("/usr/share/licenses/grafana/LICENSING.md", grafana["source_licensing_sha256"]),
            ("/usr/share/licenses/grafana/NOTICE.md", grafana["source_notice_sha256"]),
        ):
            receipt = docker_run(image, "sha256sum", path)
            actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
            if actual != expected:
                print(f"Final Grafana image asset digest mismatch for {path}.", file=sys.stderr)
                return 1
        version = docker_run(image, "/usr/share/grafana/bin/grafana", "-v")
        if version.returncode != 0 or version.stdout.strip() != (
            f"grafana version {grafana['version']}"
        ):
            print("Final Grafana image version differs from versions.lock.", file=sys.stderr)
            return 1
        metadata = docker_run(image, "/usr/share/grafana/bin/grafana", "server", "--vv")
        expected_metadata = (
            f"Version {grafana['version']} (commit: {grafana['source_revision']}, "
            f"branch: {grafana['build_branch']})"
        )
        if metadata.returncode != 0 or metadata.stdout.splitlines()[:1] != [expected_metadata]:
            print("Final Grafana embedded source metadata differs from the lock.", file=sys.stderr)
            return 1
        buildstamp = docker_run(
            image,
            "/bin/sh",
            "-eu",
            "-c",
            f"strings /usr/share/grafana/bin/grafana | grep -Fqx '{grafana['source_date_epoch']}'",
        )
        if buildstamp.returncode != 0:
            print("Final Grafana embedded build timestamp differs from the lock.", file=sys.stderr)
            return 1
        runtime_packages = grafana["runtime_packages"]
        runtime = docker_run(
            image,
            "/bin/sh",
            "-eu",
            "-c",
            "apk info -e 'ca-certificates="
            f"{runtime_packages['ca_certificates']}'; "
            f"apk info -e 'tzdata={runtime_packages['tzdata']}'; "
            "test -s /etc/ssl/certs/ca-certificates.crt; "
            "wget --help >/dev/null 2>&1; "
            "test ! -e /run.sh; "
            'test -z "$(find /usr/share/grafana/data/plugins-bundled -mindepth 1 -print -quit)"',
        )
        if runtime.returncode != 0:
            print(
                "Final Grafana runtime or bundled-plugin-free boundary differs from the lock.",
                file=sys.stderr,
            )
            return 1
        configured_command = subprocess.run(
            [
                "docker",
                "image",
                "inspect",
                "--format",
                "{{json .Config.Entrypoint}} {{json .Config.Cmd}}",
                image,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        expected_command = (
            '["/usr/share/grafana/bin/grafana"] '
            '["server","--homepath=/usr/share/grafana",'
            '"--config=/etc/grafana/grafana.ini"]'
        )
        if configured_command.returncode != 0 or configured_command.stdout.strip() != (
            expected_command
        ):
            print(
                "Final Grafana entrypoint or command differs from the reviewed contract.",
                file=sys.stderr,
            )
            return 1
        uid = docker_run(image, "id", "-u")
        if uid.returncode != 0 or uid.stdout.strip() != "472":
            print("Final Grafana image did not execute as UID 472.", file=sys.stderr)
            return 1
        print(
            "Final Grafana version, embedded source metadata, source notices, command, "
            "bundled-plugin-free runtime, and non-root identity passed."
        )
        return 0
    elif profile == "nats":
        with (ROOT / "versions.lock").open("rb") as handle:
            nats = tomllib.load(handle)["nats"]
        tracked_config_sha = hashlib.sha256(
            (ROOT / "deploy/compose/nats/nats-server.conf").read_bytes()
        ).hexdigest()
        if tracked_config_sha != nats["engram_config_sha256"]:
            print("Tracked NATS config differs from versions.lock.", file=sys.stderr)
            return 1
        for path, expected in (
            ("/usr/local/bin/docker-entrypoint.sh", nats["upstream_entrypoint_sha256"]),
            ("/etc/nats/nats-server.conf", tracked_config_sha),
            ("/usr/share/licenses/nats/LICENSE", nats["source_license_sha256"]),
        ):
            receipt = docker_run(image, "sha256sum", path)
            actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
            if actual != expected:
                print(f"Final NATS image asset digest mismatch for {path}.", file=sys.stderr)
                return 1
        version = docker_run(image, "/usr/local/bin/nats-server", "--version")
        if version.returncode != 0 or version.stdout.strip() != (
            f"nats-server: v{nats['version']}"
        ):
            print("Final NATS image version differs from versions.lock.", file=sys.stderr)
            return 1
        configured_command = subprocess.run(
            [
                "docker",
                "image",
                "inspect",
                "--format",
                "{{json .Config.Entrypoint}} {{json .Config.Cmd}}",
                image,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        expected_command = (
            '["docker-entrypoint.sh"] ["nats-server","--config","/etc/nats/nats-server.conf"]'
        )
        if configured_command.returncode != 0 or configured_command.stdout.strip() != (
            expected_command
        ):
            print(
                "Final NATS image entrypoint or command differs from the official contract.",
                file=sys.stderr,
            )
            return 1
        uid = docker_run(image, "id", "-u")
        writable = docker_run(image, "sh", "-eu", "-c", "test -w /data; : > /data/probe")
        if uid.returncode != 0 or uid.stdout.strip() != "1000" or writable.returncode != 0:
            print(
                "Final NATS image did not preserve its non-root writable-data boundary.",
                file=sys.stderr,
            )
            return 1
        print(
            "Final NATS version, tracked config, source license, upstream entrypoint, command, "
            "and non-root writable-data boundary passed."
        )
        return 0
    elif profile == "otel":
        try:
            with (ROOT / "versions.lock").open("rb") as handle:
                versions = tomllib.load(handle)
        except (OSError, tomllib.TOMLDecodeError) as error:
            raise RuntimeVerificationError(
                f"OpenTelemetry versions.lock is unreadable: {error}"
            ) from error
        if "otel" not in versions:
            raise RuntimeVerificationError("OpenTelemetry versions.lock missing [otel] table")
        otel = versions["otel"]
        validate_otel_runtime_lock(otel)
        tracked_config_sha = hashlib.sha256(
            (ROOT / "deploy/compose/otel/collector.yaml").read_bytes()
        ).hexdigest()
        if tracked_config_sha != otel["engram_config_sha256"]:
            print("Tracked OpenTelemetry config differs from versions.lock.", file=sys.stderr)
            return 1
        for path, expected in (
            ("/etc/otelcol-contrib/engram-local.yaml", tracked_config_sha),
            (
                "/usr/share/licenses/opentelemetry-collector/collector-LICENSE",
                otel["collector_source_license_sha256"],
            ),
            (
                "/usr/share/licenses/opentelemetry-collector/contrib-LICENSE",
                otel["contrib_source_license_sha256"],
            ),
            (
                "/usr/share/licenses/opentelemetry-collector/contrib-NOTICE",
                otel["contrib_source_notice_sha256"],
            ),
        ):
            receipt = docker_run(image, "/engram/bin/busybox", "sha256sum", path)
            actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
            if actual != expected:
                print(
                    f"Final OpenTelemetry image asset digest mismatch for {path}.",
                    file=sys.stderr,
                )
                return 1
        version = docker_run(image, "/otelcol-contrib", "--version")
        if version.returncode != 0 or version.stdout.strip() != (
            f"otelcol-contrib version {otel['version']}"
        ):
            print("Final OpenTelemetry image version differs from versions.lock.", file=sys.stderr)
            return 1
        validation = docker_run(
            image,
            "/otelcol-contrib",
            "validate",
            "--config",
            "/etc/otelcol-contrib/engram-local.yaml",
        )
        if validation.returncode != 0:
            print(
                "Final OpenTelemetry image rejected its tracked configuration.",
                file=sys.stderr,
            )
            return 1
        configured_command = subprocess.run(
            [
                "docker",
                "image",
                "inspect",
                "--format",
                "{{json .Config.Entrypoint}} {{json .Config.Cmd}}",
                image,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        expected_command = (
            '["/otelcol-contrib"] ["--config","/etc/otelcol-contrib/engram-local.yaml"]'
        )
        if configured_command.returncode != 0 or configured_command.stdout.strip() != (
            expected_command
        ):
            print(
                "Final OpenTelemetry image entrypoint or command differs from the reviewed "
                "contract.",
                file=sys.stderr,
            )
            return 1
        uid = docker_run(image, "/engram/bin/busybox", "id", "-u")
        if uid.returncode != 0 or uid.stdout.strip() != "10001":
            print("Final OpenTelemetry image did not execute as UID 10001.", file=sys.stderr)
            return 1
        print(
            "Final OpenTelemetry version, tracked config, source licenses/notice, command, "
            "config validation, and non-root identity passed."
        )
        return 0
    elif profile in {"temporal-admin-tools", "temporal-server"}:
        with (ROOT / "versions.lock").open("rb") as handle:
            versions = tomllib.load(handle)
        temporal = versions["temporal"]
        runtime_packages = temporal["runtime_packages"]
        assets = [
            (
                "/usr/share/licenses/temporal/LICENSE",
                temporal["source_license_sha256"],
            )
        ]
        if profile == "temporal-server":
            assets.append(("/etc/temporal/entrypoint.sh", temporal["entrypoint_sha256"]))
        else:
            assets.append(
                (
                    "/usr/share/licenses/temporal-cli/LICENSE",
                    versions["temporal_cli"]["source_license_sha256"],
                )
            )
        for path, expected in assets:
            receipt = docker_run(image, "sha256sum", path)
            actual = receipt.stdout.partition(" ")[0] if receipt.returncode == 0 else ""
            if actual != expected:
                print(f"Final {profile} image asset digest mismatch for {path}.", file=sys.stderr)
                return 1
        runtime_assets = docker_run(
            image,
            "/bin/sh",
            "-eu",
            "-c",
            "apk info -e 'ca-certificates="
            f"{runtime_packages['ca_certificates']}'; "
            f"apk info -e 'tzdata={runtime_packages['tzdata']}'; "
            f"apk info -e 'zlib={runtime_packages['zlib']}'; "
            "test -s /etc/ssl/certs/ca-certificates.crt; "
            "test -e /usr/share/zoneinfo/UTC; "
            "nc -h >/dev/null 2>&1 || test $? -eq 1",
        )
        if runtime_assets.returncode != 0:
            print(
                f"Final {profile} runtime packages or health probe differ from versions.lock.",
                file=sys.stderr,
            )
            return 1
        inspect = subprocess.run(
            [
                "docker",
                "image",
                "inspect",
                "--format",
                "{{json .Config.Entrypoint}} {{json .Config.Cmd}}",
                image,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        if profile == "temporal-server":
            version = docker_run(image, "/usr/local/bin/temporal-server", "--version")
            expected_version = f"temporal version {temporal['version']}"
            expected_command = 'null ["/etc/temporal/entrypoint.sh"]'
            syntax = docker_run(image, "/bin/sh", "-n", "/etc/temporal/entrypoint.sh")
            if version.returncode != 0 or version.stdout.strip() != expected_version:
                print("Final Temporal server version differs from versions.lock.", file=sys.stderr)
                return 1
            if syntax.returncode != 0:
                print("Final Temporal server entrypoint is not valid shell.", file=sys.stderr)
                return 1
        else:
            cli_version = docker_run(image, "/usr/local/bin/temporal", "--version")
            expected_cli = (
                f"temporal version {versions['temporal_cli']['version']} "
                f"(Server {temporal['version']}, UI 2.49.1)"
            )
            expected_command = 'null ["sh","-c","trap exit INT HUP TERM; sleep infinity"]'
            if cli_version.returncode != 0 or cli_version.stdout.strip() != expected_cli:
                print("Final Temporal CLI version differs from versions.lock.", file=sys.stderr)
                return 1
            binary_versions = {
                "temporal-cassandra-tool": temporal["version"],
                "temporal-sql-tool": temporal["version"],
                "temporal-elasticsearch-tool": temporal["elasticsearch_tool_version"],
                "tdbg": temporal["version"],
            }
            for binary, expected_version in binary_versions.items():
                version = docker_run(image, f"/usr/local/bin/{binary}", "--version")
                if version.returncode != 0 or version.stdout.strip() != (
                    f"{binary} version {expected_version}"
                ):
                    print(f"Final Temporal admin binary {binary} version differs.", file=sys.stderr)
                    return 1
            schema = docker_run(
                image,
                "/bin/sh",
                "-eu",
                "-c",
                "test -f /etc/temporal/schema/postgresql/v12/temporal/versioned/v1.0/schema.sql; "
                "test -f /etc/temporal/schema/postgresql/v12/visibility/versioned/v1.0/schema.sql",
            )
            if schema.returncode != 0:
                print(
                    "Final Temporal admin image omitted PostgreSQL schema assets.", file=sys.stderr
                )
                return 1
        if inspect.returncode != 0 or inspect.stdout.strip() != expected_command:
            print(
                f"Final {profile} image command differs from the reviewed contract.",
                file=sys.stderr,
            )
            return 1
        uid = docker_run(image, "/bin/sh", "-c", "id -u")
        if uid.returncode != 0 or uid.stdout.strip() != "1000":
            print(f"Final {profile} image did not execute as UID 1000.", file=sys.stderr)
            return 1
        print(f"Final {profile} versions, assets, command, and non-root identity passed.")
        return 0
    else:
        uid = docker_run(image, "/engram/bin/busybox", "id", "-u")

    if uid.returncode != 0 or uid.stdout.strip() in {"", "0"}:
        print(f"Final {profile} image did not execute as a non-root UID.", file=sys.stderr)
        return 1
    detail = " with tracked privilege-wrapper digest" if profile == "migrator" else ""
    print(f"Final {profile} image runtime boundary passed for UID {uid.stdout.strip()}{detail}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
