#!/usr/bin/env python3
"""Validate the rendered local Compose model and adversarial controls."""

from __future__ import annotations

import copy
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
COMPOSE = ROOT / "deploy/compose/docker-compose.yml"
LIFECYCLE = ROOT / "tests/compose_lifecycle.sh"
VERSIONS = ROOT / "versions.lock"
PROJECT = "engram-dev-contract"

EXPECTED_SERVICES = {
    "database",
    "database-migrate",
    "engram-hub",
    "engram-inspector",
    "engram-model-gateway",
    "engram-temporal-worker",
    "minio",
    "minio-volume-init",
    "nats",
    "otel-collector",
    "temporal",
    "temporal-admin",
    "temporal-schema",
}
HEALTHY_SERVICES = {
    "database",
    "engram-hub",
    "engram-inspector",
    "engram-model-gateway",
    "engram-temporal-worker",
    "minio",
    "nats",
    "otel-collector",
    "temporal",
    "temporal-admin",
}
COMPLETED_SERVICES = {"database-migrate", "minio-volume-init", "temporal-schema"}
PLACEHOLDERS = {
    "engram-hub",
    "engram-inspector",
    "engram-model-gateway",
    "engram-temporal-worker",
}
PLACEHOLDER_TASKS = {
    "engram-hub": "M1-006",
    "engram-inspector": "M2-009",
    "engram-model-gateway": "M4-002",
    "engram-temporal-worker": "M9-003",
}
EXPECTED_DEPENDENCIES = {
    "database": {},
    "database-migrate": {"database": "service_healthy"},
    "engram-hub": {
        "database-migrate": "service_completed_successfully",
        "minio": "service_healthy",
        "nats": "service_healthy",
        "otel-collector": "service_healthy",
        "temporal-admin": "service_healthy",
    },
    "engram-inspector": {"engram-hub": "service_healthy"},
    "engram-model-gateway": {"otel-collector": "service_healthy"},
    "engram-temporal-worker": {
        "engram-hub": "service_healthy",
        "temporal-admin": "service_healthy",
    },
    "minio": {"minio-volume-init": "service_completed_successfully"},
    "minio-volume-init": {},
    "nats": {},
    "otel-collector": {},
    "temporal": {"temporal-schema": "service_completed_successfully"},
    "temporal-admin": {"temporal": "service_healthy"},
    "temporal-schema": {"database-migrate": "service_completed_successfully"},
}
EXPECTED_VOLUMES = {"database_data", "minio_data", "nats_data"}
LOCKED_SERVICE_IMAGES = {
    "nats": "nats_2_14_0",
    "minio": "minio_2025_10_15",
    "minio-volume-init": "busybox_1_37_0_uclibc",
    "temporal": "temporal_server_1_31_2",
    "temporal-admin": "temporal_admin_tools_1_31_2",
    "temporal-schema": "temporal_admin_tools_1_31_2",
    "engram-hub": "busybox_1_37_0_uclibc",
    "engram-inspector": "busybox_1_37_0_uclibc",
    "engram-model-gateway": "busybox_1_37_0_uclibc",
    "engram-temporal-worker": "busybox_1_37_0_uclibc",
}


def validate_lifecycle_source(source: str) -> list[str]:
    """Lock the destructive lifecycle harness to its fail-closed boundaries."""
    failures: list[str] = []
    if "secrets.token_hex(12)" not in source:
        failures.append("lifecycle project names require a cryptographic run nonce")
    if not re.search(
        r'if ! "\$repo_root/scripts/dev[.]sh" config >/dev/null; then.*?'
        r"local_docker_validated=1",
        source,
        flags=re.DOTALL,
    ):
        failures.append("lifecycle must validate the local endpoint through the guarded wrapper")
    if "--env-file /dev/null" not in source:
        failures.append("lifecycle raw Compose calls must use an explicit empty env file")
    if not re.search(
        r'docker inspect "\$container" \| python3 -c .*?'
        r"document = json[.]load\(sys[.]stdin\)",
        source,
        flags=re.DOTALL,
    ):
        failures.append("lifecycle mount assertions must parse the Docker JSON model")
    if "compose down --volumes" in source or re.search(
        r'docker\s+volume\s+rm\s+"\$(?:collision_volume|outside_volume)"',
        source,
    ):
        failures.append("lifecycle contains an unguarded destructive cleanup fallback")

    ownership_helper = re.search(
        r"^remove_owned_test_volume\(\) \{\n(?P<body>.*?)^\}\n",
        source,
        flags=re.MULTILINE | re.DOTALL,
    )
    if ownership_helper is None or not all(
        required in ownership_helper.group("body")
        for required in (
            "io.engram.test-run",
            "io.engram.test-purpose",
            '[[ "$labels" == "$run_id|$purpose" ]] || return 1',
        )
    ):
        failures.append("lifecycle test-volume deletion must recheck exact run ownership")

    cleanup = re.search(
        r"^cleanup\(\) \{\n(?P<body>.*?)^\}\n",
        source,
        flags=re.MULTILINE | re.DOTALL,
    )
    if cleanup is None:
        failures.append("lifecycle is missing its scoped EXIT cleanup")
    else:
        body = cleanup.group("body")
        collision = body.find('remove_owned_test_volume "$collision_volume" collision')
        guarded_reset = body.find('"$repo_root/scripts/dev.sh" reset')
        outside = body.find(
            'remove_owned_test_volume "$outside_volume" outside-control'
        )
        if (
            '[[ "$local_docker_validated" != 1 ]]' not in body
            or min(collision, guarded_reset, outside) < 0
            or not collision < guarded_reset < outside
        ):
            failures.append(
                "lifecycle cleanup must guard locality, remove its collision, use scoped reset, then remove its control"
            )
    return failures


def run_lifecycle_source_selftests(source: str) -> None:
    cases = [
        (
            "predictable namespace",
            source.replace("secrets.token_hex(12)", "str(os.getpid())"),
            "cryptographic run nonce",
        ),
        (
            "endpoint guard bypass",
            source.replace('"$repo_root/scripts/dev.sh" config', "compose config"),
            "guarded wrapper",
        ),
        (
            "implicit Compose env file",
            source.replace("--env-file /dev/null", "", 1),
            "explicit empty env file",
        ),
        (
            "text-only Docker mount inspection",
            source.replace("document = json.load(sys.stdin)", "document = []", 1),
            "Docker JSON model",
        ),
        (
            "unguarded cleanup fallback",
            source + "\ncompose down --volumes --remove-orphans\n",
            "unguarded destructive cleanup",
        ),
        (
            "name-only test-volume deletion",
            source.replace(
                '[[ "$labels" == "$run_id|$purpose" ]] || return 1',
                '[[ -n "$labels" ]] || return 1',
            ),
            "recheck exact run ownership",
        ),
    ]
    for label, candidate, expected in cases:
        failures = validate_lifecycle_source(candidate)
        if not any(expected in failure for failure in failures):
            raise AssertionError(
                f"{label} did not fail with {expected!r}: {failures}"
            )
    print(f"Compose lifecycle safety negative controls passed ({len(cases)} cases).")


def load_versions() -> dict[str, Any]:
    with VERSIONS.open("rb") as handle:
        return tomllib.load(handle)


def render_compose() -> dict[str, Any]:
    environment = os.environ.copy()
    for key in list(environment):
        if key.startswith("ENGRAM_"):
            environment.pop(key)
    environment.pop("COMPOSE_ENV_FILES", None)
    environment["COMPOSE_DISABLE_ENV_FILE"] = "1"
    git_common = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--path-format=absolute", "--git-common-dir"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    git_dir = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--path-format=absolute", "--git-dir"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    expected_head = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--verify", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    git_relative = Path(git_dir).relative_to(Path(git_common))
    container_git_dir = (
        "/git-common"
        if str(git_relative) == "."
        else f"/git-common/{git_relative.as_posix()}"
    )
    environment.update(
        {
            "ENGRAM_DEV_PROJECT": PROJECT,
            "ENGRAM_GIT_COMMON_DIR": git_common,
            "ENGRAM_CONTAINER_GIT_DIR": container_git_dir,
            "ENGRAM_EXPECTED_HEAD": expected_head,
        }
    )
    rendered = subprocess.run(
        [
            "docker",
            "compose",
            "--env-file",
            "/dev/null",
            "--project-name",
            PROJECT,
            "--file",
            str(COMPOSE),
            "config",
            "--format",
            "json",
        ],
        check=True,
        capture_output=True,
        text=True,
        env=environment,
    )
    return json.loads(rendered.stdout)


def validate(model: dict[str, Any], versions: dict[str, Any]) -> list[str]:
    failures: list[str] = []
    services = model.get("services", {})
    volumes = model.get("volumes", {})
    networks = model.get("networks", {})

    if set(services) != EXPECTED_SERVICES:
        failures.append("service inventory differs from the required local stack")
    if set(volumes) != EXPECTED_VOLUMES:
        failures.append("named-volume inventory differs from the exact data set")
    if set(networks) != {"engram-local"} or not networks.get("engram-local", {}).get(
        "internal"
    ):
        failures.append("engram-local must be the only network and must be internal")

    locked = versions["containers"]
    for service_name, lock_name in LOCKED_SERVICE_IMAGES.items():
        actual = services.get(service_name, {}).get("image")
        expected = locked[lock_name]["reference"]
        if actual != expected:
            failures.append(f"{service_name} image differs from versions.lock")

    for service_name, expected_dependencies in EXPECTED_DEPENDENCIES.items():
        service_dependencies = services.get(service_name, {}).get("depends_on", {})
        actual_dependencies = {
            dependency: settings.get("condition")
            for dependency, settings in service_dependencies.items()
        }
        if actual_dependencies != expected_dependencies:
            failures.append(f"{service_name} dependency graph or condition differs")

    database = services.get("database", {})
    database_build = database.get("build", {})
    if database.get("image") != "engram-db:m0-008-local":
        failures.append("database must use the canonical local database image")
    if not str(database_build.get("context", "")).endswith("/db/container"):
        failures.append("database build context must be db/container")
    if database_build.get("dockerfile") != "Dockerfile":
        failures.append("database build must use db/container/Dockerfile")
    database_volume_mounts = [
        mount for mount in database.get("volumes", []) if mount.get("type") == "volume"
    ]
    if len(database_volume_mounts) != 1 or database_volume_mounts[0].get(
        "source"
    ) != "database_data" or database_volume_mounts[0].get(
        "target"
    ) != "/var/lib/postgresql":
        failures.append("database named volume must cover the upstream parent VOLUME")
    expected_database_health = [
        "CMD-SHELL",
        "pg_isready --host 127.0.0.1 --port 5432 --username postgres --dbname engram",
    ]
    if database.get("healthcheck", {}).get("test") != expected_database_health:
        failures.append(
            "database health must wait for the final TCP postmaster on 127.0.0.1:5432"
        )

    migrator = services.get("database-migrate", {})
    migrator_build = migrator.get("build", {})
    if migrator.get("image") != "engram-db-migrator:m0-008-local":
        failures.append("database-migrate must use the canonical local migrator image")
    if not str(migrator_build.get("context", "")).endswith("/deploy/compose/migrator"):
        failures.append("database-migrate build context must be deploy/compose/migrator")

    otel = services.get("otel-collector", {})
    if otel.get("image") != "engram-otel-collector:m0-008-local":
        failures.append("otel-collector must use the canonical local derived image")
    if not str(otel.get("build", {}).get("context", "")).endswith("/deploy/compose/otel"):
        failures.append("otel-collector build context must be deploy/compose/otel")

    for service_name, service in services.items():
        if service.get("labels", {}).get("io.engram.stack") != "local-compose":
            failures.append(f"{service_name} is missing the local stack ownership label")
        if service.get("privileged"):
            failures.append(f"{service_name} must not be privileged")
        if service.get("network_mode") not in {None, "none"}:
            failures.append(f"{service_name} has a forbidden network_mode")
        if service.get("pid") == "host" or service.get("ipc") == "host":
            failures.append(f"{service_name} must not join a host namespace")
        for port in service.get("ports", []):
            if port.get("host_ip") != "127.0.0.1":
                failures.append(f"{service_name} publishes a non-localhost port")
        for mount in service.get("volumes", []):
            if mount.get("type") == "bind" and not mount.get("read_only"):
                failures.append(f"{service_name} has a writable bind mount")
            if "docker.sock" in str(mount.get("source", "")):
                failures.append(f"{service_name} mounts the Docker socket")

    for service_name in HEALTHY_SERVICES:
        if not services.get(service_name, {}).get("healthcheck", {}).get("test"):
            failures.append(f"{service_name} is missing an executable health check")
    for service_name in COMPLETED_SERVICES:
        if services.get(service_name, {}).get("restart") != "no":
            failures.append(f"{service_name} must remain a failure-closed one-shot")

    for name, volume in volumes.items():
        if volume.get("labels", {}).get("io.engram.stack") != "local-compose":
            failures.append(f"{name} is missing the local stack ownership label")
        if volume.get("labels", {}).get("io.engram.data-scope") != "local-development-only":
            failures.append(f"{name} is missing the local-development-only label")
        if volume.get("external"):
            failures.append(f"{name} must be Compose-owned, not external")

    network_labels = networks.get("engram-local", {}).get("labels", {})
    if network_labels.get("io.engram.stack") != "local-compose":
        failures.append("engram-local is missing the local stack ownership label")
    if network_labels.get("io.engram.data-scope") != "local-development-only":
        failures.append("engram-local is missing the local-development-only label")

    migration = services.get("database-migrate", {})
    if migration.get("entrypoint") != ["/engram/bin/run-migration"]:
        failures.append("database-migrate must enforce the Git HEAD parity wrapper")
    if migration.get("command") != ["/workspace/scripts/db.sh", "up"]:
        failures.append("database-migrate bypasses canonical scripts/db.sh up")
    if migration.get("labels", {}).get("io.engram.migration-source") != (
        "canonical-db-runner"
    ):
        failures.append("database-migrate lacks its canonical-source receipt")
    migration_mounts = {mount.get("target"): mount for mount in migration.get("volumes", [])}
    for target in ("/workspace", "/git-common"):
        mount = migration_mounts.get(target, {})
        if mount.get("type") != "bind" or not mount.get("read_only"):
            failures.append(f"database-migrate requires a read-only {target} bind")
    migration_env = migration.get("environment", {})
    host_common_dir = Path(
        subprocess.run(
            [
                "git",
                "-C",
                str(ROOT),
                "rev-parse",
                "--path-format=absolute",
                "--git-common-dir",
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    )
    host_git_dir = Path(
        subprocess.run(
            [
                "git",
                "-C",
                str(ROOT),
                "rev-parse",
                "--path-format=absolute",
                "--git-dir",
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    )
    host_git_relative = host_git_dir.relative_to(host_common_dir)
    expected_container_git_dir = (
        "/git-common"
        if str(host_git_relative) == "."
        else f"/git-common/{host_git_relative.as_posix()}"
    )
    if migration_env.get("GIT_DIR") != expected_container_git_dir:
        failures.append("database-migrate must resolve this checkout's worktree HEAD")
    if migration_env.get("GIT_COMMON_DIR") != "/git-common":
        failures.append("database-migrate must read immutable common Git history")
    host_head = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--verify", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    if migration_env.get("ENGRAM_EXPECTED_HEAD") != host_head:
        failures.append("database-migrate expected HEAD must equal the host checkout")

    temporal = services.get("temporal", {})
    temporal_config_path = "/etc/temporal/config/dynamicconfig/engram-local.yaml"
    if temporal.get("environment", {}).get("DYNAMIC_CONFIG_FILE_PATH") != (
        temporal_config_path
    ):
        failures.append("temporal must use the repository-owned dynamic config")
    temporal_mounts = {
        mount.get("target"): mount for mount in temporal.get("volumes", [])
    }
    temporal_config_mount = temporal_mounts.get(temporal_config_path, {})
    if (
        temporal_config_mount.get("type") != "bind"
        or not temporal_config_mount.get("read_only")
    ):
        failures.append("temporal dynamic config must be a read-only bind")

    for service_name in PLACEHOLDERS:
        service = services.get(service_name, {})
        labels = service.get("labels", {})
        if labels.get("io.engram.placeholder") != "true":
            failures.append(f"{service_name} is not labeled as a placeholder")
        if labels.get("io.engram.implementation-status") != "NOT_IMPLEMENTED":
            failures.append(f"{service_name} overclaims implementation status")
        if service.get("read_only") is not True:
            failures.append(f"{service_name} root filesystem must be read-only")
        if service.get("cap_drop") != ["ALL"]:
            failures.append(f"{service_name} must drop every Linux capability")
        if "no-new-privileges:true" not in service.get("security_opt", []):
            failures.append(f"{service_name} must prohibit privilege escalation")
        receipt_path = COMPOSE.parent / "placeholders" / service_name / "index.html"
        try:
            receipt = json.loads(receipt_path.read_text())
        except (OSError, json.JSONDecodeError):
            failures.append(f"{service_name} placeholder receipt is not valid JSON")
            continue
        expected_receipt = {
            "service": service_name,
            "implemented": False,
            "status": "NOT_IMPLEMENTED",
            "task": PLACEHOLDER_TASKS[service_name],
        }
        if receipt != expected_receipt:
            failures.append(f"{service_name} placeholder receipt is dishonest or stale")

    temporal_samples_revision = versions.get("compose", {}).get(
        "temporal_samples_revision"
    )
    temporal_samples_source = versions.get("sources", {}).get("temporal_samples", "")
    if not re.fullmatch(r"[0-9a-f]{40}", str(temporal_samples_revision)) or (
        f"/tree/{temporal_samples_revision}/compose" not in temporal_samples_source
    ):
        failures.append("Temporal samples provenance must use an immutable revision")

    raw = COMPOSE.read_text()
    host_ip_values = re.findall(r"^\s+host_ip:\s*(\S+)\s*$", raw, flags=re.MULTILINE)
    if not host_ip_values or set(host_ip_values) != {"127.0.0.1"}:
        failures.append("published host_ip values must be literal 127.0.0.1")
    if "OpenAI Sites" in raw or "openai/hosting" in raw:
        failures.append("local Compose source must not contain a hosted Sites path")
    for dockerfile_path in (
        ROOT / "deploy/compose/migrator/Dockerfile",
        ROOT / "deploy/compose/otel/Dockerfile",
    ):
        dockerfile = dockerfile_path.read_text()
        if 'org.opencontainers.image.licenses="NOASSERTION"' not in dockerfile:
            failures.append(
                f"{dockerfile_path.relative_to(ROOT)} must not overclaim its mixed aggregate license"
            )
    dev_script = (ROOT / "scripts/dev.sh").read_text()
    normalized_dev_script = dev_script.replace("\\\n", " ")
    if not re.search(
        r"compose run --rm --no-deps database-migrate\s+"
        r"/workspace/scripts/db[.]sh health",
        normalized_dev_script,
    ):
        failures.append("dev health must execute the canonical database health contract")
    return failures


def expect_mutation_failure(
    baseline: dict[str, Any],
    versions: dict[str, Any],
    label: str,
    mutate: Any,
    expected: str,
) -> None:
    candidate = copy.deepcopy(baseline)
    mutate(candidate)
    if candidate == baseline:
        raise AssertionError(f"{label} mutation was a no-op")
    failures = validate(candidate, versions)
    if not any(expected in failure for failure in failures):
        raise AssertionError(f"{label} did not fail with {expected!r}: {failures}")


def mutate_git_dir_to_wrong_checkout(item: dict[str, Any]) -> None:
    """Choose a Git directory that differs in clones and linked worktrees."""
    migration_env = item["services"]["database-migrate"]["environment"]
    migration_env["GIT_DIR"] = (
        "/git-common/worktrees/not-this-checkout"
        if migration_env.get("GIT_DIR") == "/git-common"
        else "/git-common"
    )


def run_selftests(model: dict[str, Any], versions: dict[str, Any]) -> None:
    cases = [
        (
            "public bind",
            lambda item: item["services"]["database"]["ports"][0].update(
                {"host_ip": "0.0.0.0"}
            ),
            "non-localhost",
        ),
        (
            "mutable image",
            lambda item: item["services"]["nats"].update({"image": "nats:latest"}),
            "versions.lock",
        ),
        (
            "missing health",
            lambda item: item["services"]["minio"].pop("healthcheck"),
            "missing an executable health check",
        ),
        (
            "external network",
            lambda item: item["networks"]["engram-local"].update({"internal": False}),
            "only network and must be internal",
        ),
        (
            "foreign volume",
            lambda item: item["volumes"].update({"foreign": {}}),
            "named-volume inventory",
        ),
        (
            "migration bypass",
            lambda item: item["services"]["database-migrate"].update(
                {"command": ["psql", "-f", "/tmp/init.sql"]}
            ),
            "bypasses canonical",
        ),
        (
            "wrong worktree Git directory",
            mutate_git_dir_to_wrong_checkout,
            "worktree HEAD",
        ),
        (
            "nested postgres volume",
            lambda item: item["services"]["database"]["volumes"][0].update(
                {"target": "/var/lib/postgresql/18/docker"}
            ),
            "upstream parent VOLUME",
        ),
        (
            "placeholder overclaim",
            lambda item: item["services"]["engram-hub"]["labels"].update(
                {"io.engram.placeholder": "false"}
            ),
            "not labeled as a placeholder",
        ),
        (
            "writable source",
            lambda item: item["services"]["database-migrate"]["volumes"][0].update(
                {"read_only": False}
            ),
            "writable bind mount",
        ),
        (
            "privileged service",
            lambda item: item["services"]["temporal"].update({"privileged": True}),
            "must not be privileged",
        ),
        (
            "missing temporal config",
            lambda item: item["services"]["temporal"]["environment"].pop(
                "DYNAMIC_CONFIG_FILE_PATH"
            ),
            "repository-owned dynamic config",
        ),
        (
            "weakened dependency condition",
            lambda item: item["services"]["engram-hub"]["depends_on"]["nats"].update(
                {"condition": "service_started"}
            ),
            "dependency graph or condition differs",
        ),
        (
            "missing stack ownership",
            lambda item: item["services"]["temporal"]["labels"].pop(
                "io.engram.stack"
            ),
            "missing the local stack ownership label",
        ),
        (
            "bootstrap socket readiness",
            lambda item: item["services"]["database"]["healthcheck"].update(
                {
                    "test": [
                        "CMD-SHELL",
                        "pg_isready --username postgres --dbname engram",
                    ]
                }
            ),
            "final TCP postmaster",
        ),
    ]
    for label, mutate, expected in cases:
        expect_mutation_failure(model, versions, label, mutate, expected)
    print(f"Compose contract negative controls passed ({len(cases)} cases).")


def main() -> int:
    try:
        versions = load_versions()
        model = render_compose()
        lifecycle_source = LIFECYCLE.read_text()
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        print(f"FAIL: unable to render Compose model: {error}", file=sys.stderr)
        return 1

    failures = validate(model, versions)
    failures.extend(validate_lifecycle_source(lifecycle_source))
    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1
    run_selftests(model, versions)
    run_lifecycle_source_selftests(lifecycle_source)
    print("Compose contract checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
