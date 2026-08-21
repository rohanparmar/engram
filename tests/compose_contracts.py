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
DEV_SCRIPT = ROOT / "scripts/dev.sh"
VERSIONS = ROOT / "versions.lock"
PROJECT = "engram-dev-contract"

EXPECTED_SERVICES = {
    "database",
    "database-migrate",
    "engram-hub",
    "engram-inspector",
    "engram-model-gateway",
    "engram-temporal-worker",
    "grafana",
    "minio",
    "minio-volume-init",
    "nats",
    "nats-volume-init",
    "otel-collector",
    "prometheus",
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
    "grafana",
    "minio",
    "nats",
    "otel-collector",
    "prometheus",
    "temporal",
    "temporal-admin",
}
COMPLETED_SERVICES = {
    "database-migrate",
    "minio-volume-init",
    "nats-volume-init",
    "temporal-schema",
}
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
    "grafana": {"prometheus": "service_healthy"},
    "minio": {"minio-volume-init": "service_completed_successfully"},
    "minio-volume-init": {},
    "nats": {"nats-volume-init": "service_completed_successfully"},
    "nats-volume-init": {},
    "otel-collector": {},
    "prometheus": {"otel-collector": "service_healthy"},
    "temporal": {"temporal-schema": "service_completed_successfully"},
    "temporal-admin": {"temporal": "service_healthy"},
    "temporal-schema": {"database-migrate": "service_completed_successfully"},
}
EXPECTED_VOLUMES = {"database_data", "minio_data", "nats_data"}
LOCKED_SERVICE_IMAGES = {
    "minio": "minio_2025_10_15",
    "minio-volume-init": "busybox_1_37_0_uclibc",
    "nats-volume-init": "busybox_1_37_0_uclibc",
    "engram-hub": "busybox_1_37_0_uclibc",
    "engram-inspector": "busybox_1_37_0_uclibc",
    "engram-model-gateway": "busybox_1_37_0_uclibc",
    "engram-temporal-worker": "busybox_1_37_0_uclibc",
    "prometheus": "prometheus_3_14_0_distroless",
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
    namespace_helper = re.search(
        r"^assert_project_namespace_empty\(\) \{\n(?P<body>.*?)^\}\n",
        source,
        flags=re.MULTILINE | re.DOTALL,
    )
    if namespace_helper is None or not all(
        required in namespace_helper.group("body")
        for required in (
            "docker ps --all",
            "docker volume ls",
            "docker network ls",
            "label=com.docker.compose.project=$project",
        )
    ):
        failures.append("lifecycle must prove zero project containers, volumes, and networks")
    if (
        source.count("assert_project_namespace_empty") != 3
        or re.search(
            r'"\$repo_root/scripts/dev[.]sh" reset\n'
            r"(?:.*\n){0,4}assert_project_namespace_empty\n"
            r'docker volume inspect "\$outside_volume"',
            source,
        )
        is None
    ):
        failures.append("lifecycle final success must prove the project namespace is empty")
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
    if 'assert_service_volume nats-volume-init "${project}_nats_data" /data' not in source:
        failures.append("lifecycle must bind the NATS ownership one-shot to the retained volume")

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
        outside = body.find('remove_owned_test_volume "$outside_volume" outside-control')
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
        (
            "missing final namespace proof",
            source.rsplit("assert_project_namespace_empty", 1)[0]
            + "true # removed final namespace proof"
            + source.rsplit("assert_project_namespace_empty", 1)[1],
            "final success must prove",
        ),
        (
            "container-only final proof",
            source.replace("docker network ls", "docker container ls", 1),
            "zero project containers, volumes, and networks",
        ),
        (
            "unbound NATS ownership one-shot",
            source.replace(
                '  assert_service_volume nats-volume-init "${project}_nats_data" /data\n',
                "",
                1,
            ),
            "bind the NATS ownership one-shot",
        ),
    ]
    for label, candidate, expected in cases:
        failures = validate_lifecycle_source(candidate)
        if not any(expected in failure for failure in failures):
            raise AssertionError(f"{label} did not fail with {expected!r}: {failures}")
    print(f"Compose lifecycle safety negative controls passed ({len(cases)} cases).")


def validate_dev_source(source: str) -> list[str]:
    """Bind reset and health to every canonical service and one-shot."""
    failures: list[str] = []
    normalized = source.replace("\\\n", " ")
    expected_helper = re.search(
        r"^is_expected_service\(\) \{(?P<body>.*?)^\}",
        normalized,
        flags=re.MULTILINE | re.DOTALL,
    )
    expected_services: set[str] = set()
    if expected_helper is not None:
        service_case = re.search(
            r'case "\$1" in\s*(?P<services>[a-z0-9| -]+)\)',
            expected_helper.group("body"),
        )
        if service_case is not None:
            expected_services = set(service_case.group("services").replace(" ", "").split("|"))
    if expected_services != EXPECTED_SERVICES:
        failures.append("dev reset expected-service allowlist differs from canonical Compose")

    completed_match = re.search(r"local -a completed_services=\((?P<services>[^)]*)\)", normalized)
    completed_services = (
        completed_match.group("services").split() if completed_match is not None else []
    )
    if completed_services != [
        "database-migrate",
        "minio-volume-init",
        "nats-volume-init",
        "temporal-schema",
    ]:
        failures.append("dev health completed-service list differs from canonical one-shots")

    if not re.search(
        r"compose run --rm --no-deps database-migrate\s+"
        r"/workspace/scripts/db[.]sh health",
        normalized,
    ):
        failures.append("dev health must execute the canonical database health contract")
    return failures


def run_dev_source_selftests(source: str) -> None:
    cases = (
        (
            "missing reset one-shot",
            source.replace("|nats-volume-init", "", 1),
            "expected-service allowlist",
        ),
        (
            "missing health one-shot",
            source.replace(" nats-volume-init temporal-schema", " temporal-schema", 1),
            "completed-service list",
        ),
    )
    for label, candidate, expected in cases:
        failures = validate_dev_source(candidate)
        if not any(expected in failure for failure in failures):
            raise AssertionError(f"{label} did not fail with {expected!r}: {failures}")
    print(f"Dev lifecycle negative controls passed ({len(cases)} cases).")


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
        "/git-common" if str(git_relative) == "." else f"/git-common/{git_relative.as_posix()}"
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
    if set(networks) != {
        "engram-local",
        "engram-nats-loopback",
        "engram-observability-loopback",
    }:
        failures.append(
            "network inventory differs from the internal and dedicated publication boundaries"
        )
    if not networks.get("engram-local", {}).get("internal"):
        failures.append("engram-local service network must remain internal")
    loopback = networks.get("engram-observability-loopback", {})
    if loopback.get("internal"):
        failures.append("observability loopback network must support localhost port publication")
    if loopback.get("driver_opts") != {"com.docker.network.bridge.host_binding_ipv4": "127.0.0.1"}:
        failures.append("observability publication must default to literal loopback")
    nats_loopback = networks.get("engram-nats-loopback", {})
    if nats_loopback.get("internal"):
        failures.append("NATS loopback network must support localhost port publication")
    if nats_loopback.get("driver_opts") != {
        "com.docker.network.bridge.host_binding_ipv4": "127.0.0.1"
    }:
        failures.append("NATS publication must default to literal loopback")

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
    if (
        len(database_volume_mounts) != 1
        or database_volume_mounts[0].get("source") != "database_data"
        or database_volume_mounts[0].get("target") != "/var/lib/postgresql"
    ):
        failures.append("database named volume must cover the upstream parent VOLUME")
    expected_database_health = [
        "CMD-SHELL",
        "pg_isready --host 127.0.0.1 --port 5432 --username postgres --dbname engram",
    ]
    if database.get("healthcheck", {}).get("test") != expected_database_health:
        failures.append("database health must wait for the final TCP postmaster on 127.0.0.1:5432")

    migrator = services.get("database-migrate", {})
    migrator_build = migrator.get("build", {})
    if migrator.get("image") != "engram-db-migrator:m0-008-local":
        failures.append("database-migrate must use the canonical local migrator image")
    if Path(str(migrator_build.get("context", ""))).resolve() != ROOT.resolve():
        failures.append("database-migrate build context must be the repository root")
    if migrator_build.get("dockerfile") != "deploy/compose/migrator/Dockerfile":
        failures.append("database-migrate must use deploy/compose/migrator/Dockerfile")
    migrator_tmpfs = [
        mount
        for mount in migrator.get("volumes", [])
        if mount.get("target") == "/var/lib/postgresql"
    ]
    if (
        len(migrator_tmpfs) != 1
        or migrator_tmpfs[0].get("type") != "tmpfs"
        or migrator_tmpfs[0].get("tmpfs", {}).get("size") != "65536"
    ):
        failures.append("database-migrate must cover the inherited parent VOLUME with tmpfs")

    otel = services.get("otel-collector", {})
    otel_build = otel.get("build", {})
    if otel.get("image") != "engram-otel-collector:m0-011-local":
        failures.append("otel-collector must use the canonical local source-rebuilt image")
    if not str(otel_build.get("context", "")).endswith("/deploy/compose/otel"):
        failures.append("otel-collector build context must be deploy/compose/otel")
    if otel_build.get("dockerfile") != "Dockerfile":
        failures.append("otel-collector must use deploy/compose/otel/Dockerfile")
    if versions.get("compose", {}).get("otel_collector_contrib") != "0.159.0":
        failures.append("otel-collector Compose version must match the reviewed source release")
    if otel.get("user") != "10001:10001":
        failures.append("otel-collector must run as its fixed non-root identity")
    if otel.get("read_only") is not True:
        failures.append("otel-collector root filesystem must be read-only")
    if otel.get("cap_drop") != ["ALL"]:
        failures.append("otel-collector must drop every Linux capability")
    if "no-new-privileges:true" not in otel.get("security_opt", []):
        failures.append("otel-collector must prohibit privilege escalation")
    if otel.get("command") != ["--config", "/etc/otelcol-contrib/engram-local.yaml"]:
        failures.append("otel-collector must use the reviewed config command")
    if otel.get("healthcheck") != {
        "test": [
            "CMD",
            "/engram/bin/busybox",
            "wget",
            "--spider",
            "-q",
            "http://127.0.0.1:13133/",
        ],
        "interval": "5s",
        "timeout": "3s",
        "retries": 20,
        "start_period": "5s",
    }:
        failures.append("otel-collector must use the exact health endpoint contract")
    expected_otel_mounts = [
        (
            "/etc/otelcol-contrib/engram-local.yaml",
            "bind",
            str((COMPOSE.parent / "otel/collector.yaml").resolve()),
            True,
        )
    ]
    actual_otel_mounts = sorted(
        (
            str(mount.get("target")),
            str(mount.get("type")),
            str(mount.get("source")),
            bool(mount.get("read_only")),
        )
        for mount in otel.get("volumes", [])
    )
    if actual_otel_mounts != expected_otel_mounts:
        failures.append("otel-collector tracked-config mounts differ from the exact contract")

    nats = services.get("nats", {})
    nats_build = nats.get("build", {})
    if nats.get("image") != "engram-nats:m0-011-local":
        failures.append("nats must use the canonical local source-rebuilt image")
    if not str(nats_build.get("context", "")).endswith("/deploy/compose/nats"):
        failures.append("nats build context must be deploy/compose/nats")
    if nats_build.get("dockerfile") != "Dockerfile":
        failures.append("nats build must use deploy/compose/nats/Dockerfile")
    if versions.get("compose", {}).get("nats") != "2.14.5":
        failures.append("nats Compose version must match the reviewed source release")
    if nats.get("user") != "1000:1000":
        failures.append("nats must run as its fixed non-root identity")
    if nats.get("read_only") is not True:
        failures.append("nats root filesystem must be read-only")
    if nats.get("cap_drop") != ["ALL"]:
        failures.append("nats must drop every Linux capability")
    if "no-new-privileges:true" not in nats.get("security_opt", []):
        failures.append("nats must prohibit privilege escalation")
    if nats.get("command") != [
        "nats-server",
        "--config",
        "/etc/nats/nats-server.conf",
    ]:
        failures.append("nats must use the reviewed config command")
    if nats.get("healthcheck") != {
        "test": [
            "CMD-SHELL",
            "wget -q -O - 'http://127.0.0.1:8222/healthz?js-enabled-only=true' "
            '| grep -q \'"status":"ok"\'',
        ],
        "timeout": "3s",
        "interval": "5s",
        "retries": 20,
        "start_period": "5s",
    }:
        failures.append("nats must use the exact JetStream health contract")
    nats_mounts = nats.get("volumes", [])
    expected_nats_mounts = {
        "/data": ("volume", "nats_data", False),
        "/etc/nats/nats-server.conf": (
            "bind",
            str((COMPOSE.parent / "nats/nats-server.conf").resolve()),
            True,
        ),
    }
    actual_nats_mounts = {
        mount.get("target"): (
            mount.get("type"),
            mount.get("source"),
            bool(mount.get("read_only")),
        )
        for mount in nats_mounts
    }
    if actual_nats_mounts != expected_nats_mounts:
        failures.append("nats data and tracked-config mounts differ from the exact contract")
    nats_init = services.get("nats-volume-init", {})
    if nats_init.get("user") != "0:0" or nats_init.get("network_mode") != "none":
        failures.append("NATS volume migration must be an isolated root one-shot")
    if nats_init.get("command") != [
        "sh",
        "-eu",
        "-c",
        "chown -R 1000:1000 /data && chmod 0750 /data",
    ]:
        failures.append("NATS volume migration must use the exact ownership program")
    nats_init_mounts = nats_init.get("volumes", [])
    if len(nats_init_mounts) != 1 or not any(
        mount.get("type") == "volume"
        and mount.get("source") == "nats_data"
        and mount.get("target") == "/data"
        for mount in nats_init_mounts
    ):
        failures.append("NATS volume migration must own only the retained NATS volume")

    prometheus = services.get("prometheus", {})
    if prometheus.get("read_only") is not True:
        failures.append("prometheus root filesystem must be read-only")
    if prometheus.get("user") != "65532:65532":
        failures.append("prometheus must run as its distroless non-root user")
    if prometheus.get("cap_drop") != ["ALL"]:
        failures.append("prometheus must drop every Linux capability")
    if "no-new-privileges:true" not in prometheus.get("security_opt", []):
        failures.append("prometheus must prohibit privilege escalation")
    prometheus_mounts = {mount.get("target"): mount for mount in prometheus.get("volumes", [])}
    prometheus_config = prometheus_mounts.get("/etc/prometheus/prometheus.yml", {})
    if prometheus_config.get("type") != "bind" or not prometheus_config.get("read_only"):
        failures.append("prometheus must use the read-only repository scrape config")
    if prometheus.get("ports"):
        failures.append("prometheus must remain network-internal")
    if not any(str(item).startswith("/prometheus:") for item in prometheus.get("tmpfs", [])):
        failures.append("prometheus TSDB must remain ephemeral tmpfs state")
    prometheus_command = prometheus.get("command", [])
    if prometheus_command != [
        "--config.file=/etc/prometheus/prometheus.yml",
        "--storage.tsdb.path=/prometheus",
        "--storage.tsdb.retention.time=1h",
        "--storage.tsdb.retention.size=48MB",
    ]:
        failures.append("prometheus must use the bounded local-only runtime flags")
    if any(
        flag in prometheus_command for flag in ("--web.enable-admin-api", "--web.enable-lifecycle")
    ):
        failures.append("prometheus administrative web mutation APIs must remain disabled")

    grafana = services.get("grafana", {})
    grafana_build = grafana.get("build", {})
    if grafana.get("image") != "engram-grafana:m0-011-local":
        failures.append("grafana must use the canonical local source-rebuilt image")
    if not str(grafana_build.get("context", "")).endswith("/deploy/compose/grafana"):
        failures.append("grafana build context must be deploy/compose/grafana")
    if grafana_build.get("dockerfile") != "Dockerfile":
        failures.append("grafana must use deploy/compose/grafana/Dockerfile")
    if grafana.get("read_only") is not True:
        failures.append("grafana root filesystem must be read-only")
    if grafana.get("user") != "472:0":
        failures.append("grafana must run as its unprivileged fixed user")
    if grafana.get("cap_drop") != ["ALL"]:
        failures.append("grafana must drop every Linux capability")
    if "no-new-privileges:true" not in grafana.get("security_opt", []):
        failures.append("grafana must prohibit privilege escalation")
    grafana_env = grafana.get("environment", {})
    if grafana_env.get("GF_AUTH_ANONYMOUS_ORG_ROLE") != "Viewer":
        failures.append("grafana anonymous access must be Viewer-only")
    if grafana_env.get("GF_SECURITY_DISABLE_INITIAL_ADMIN_CREATION") != "true":
        failures.append("grafana must not create a default local admin")
    if grafana_env.get("GF_ANALYTICS_REPORTING_ENABLED") != "false":
        failures.append("grafana analytics reporting must remain disabled")
    if not any(
        mount.get("target") == "/etc/grafana/provisioning" and mount.get("read_only")
        for mount in grafana.get("volumes", [])
    ):
        failures.append("grafana provisioning must be a read-only bind")

    for service_name, service in services.items():
        if service.get("labels", {}).get("io.engram.stack") != "local-compose":
            failures.append(f"{service_name} is missing the local stack ownership label")
        if service.get("privileged"):
            failures.append(f"{service_name} must not be privileged")
        if service.get("network_mode") not in {None, "none"}:
            failures.append(f"{service_name} has a forbidden network_mode")
        actual_networks = set(service.get("networks", {}))
        if service.get("network_mode") == "none":
            expected_networks: set[str] = set()
        elif service_name == "nats":
            expected_networks = {"engram-local", "engram-nats-loopback"}
        elif service_name in {"grafana", "otel-collector"}:
            expected_networks = {"engram-local", "engram-observability-loopback"}
        else:
            expected_networks = {"engram-local"}
        if actual_networks != expected_networks:
            failures.append(f"{service_name} crosses an unreviewed network boundary")
        if service_name in {"grafana", "nats", "otel-collector"}:
            publication_network = (
                "engram-nats-loopback"
                if service_name == "nats"
                else "engram-observability-loopback"
            )
            loopback_settings = service.get("networks", {}).get(publication_network, {})
            if (
                loopback_settings.get("priority") != 1000
                or loopback_settings.get("gw_priority") != 1
            ):
                failures.append(
                    f"{service_name} must select the loopback network for published ports"
                )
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

    for network_name in (
        "engram-local",
        "engram-nats-loopback",
        "engram-observability-loopback",
    ):
        network_labels = networks.get(network_name, {}).get("labels", {})
        if network_labels.get("io.engram.stack") != "local-compose":
            failures.append(f"{network_name} is missing the local stack ownership label")
        if network_labels.get("io.engram.data-scope") != "local-development-only":
            failures.append(f"{network_name} is missing the local-development-only label")

    migration = services.get("database-migrate", {})
    if migration.get("entrypoint") != ["/engram/bin/run-migration"]:
        failures.append("database-migrate must enforce the Git HEAD parity wrapper")
    if migration.get("command") != ["/workspace/scripts/db.sh", "up"]:
        failures.append("database-migrate bypasses canonical scripts/db.sh up")
    if migration.get("labels", {}).get("io.engram.migration-source") != ("canonical-db-runner"):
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

    temporal_expected = {
        "temporal": ("engram-temporal-server:m0-011-local", "server.Dockerfile"),
        "temporal-admin": (
            "engram-temporal-admin-tools:m0-011-local",
            "admin-tools.Dockerfile",
        ),
        "temporal-schema": (
            "engram-temporal-admin-tools:m0-011-local",
            "admin-tools.Dockerfile",
        ),
    }
    temporal_context = (COMPOSE.parent / "temporal").resolve()
    temporal_tmpfs = {
        "temporal": "/tmp:size=16m,uid=1000,gid=1000,mode=0700",
        "temporal-admin": "/tmp:size=8m,uid=1000,gid=1000,mode=0700",
        "temporal-schema": "/tmp:size=8m,uid=1000,gid=1000,mode=0700",
    }
    for service_name, (expected_image, expected_dockerfile) in temporal_expected.items():
        service = services.get(service_name, {})
        build = service.get("build", {})
        if service.get("image") != expected_image:
            failures.append(f"{service_name} must use the canonical local Temporal image")
        build_context = build.get("context")
        if build_context is None or Path(str(build_context)).resolve() != temporal_context:
            failures.append(f"{service_name} build context must be deploy/compose/temporal")
        if build.get("dockerfile") != expected_dockerfile:
            failures.append(f"{service_name} must use temporal/{expected_dockerfile}")
        if service.get("user") != "1000:1000":
            failures.append(f"{service_name} must run as the fixed Temporal identity")
        if service.get("read_only") is not True:
            failures.append(f"{service_name} root filesystem must be read-only")
        if service.get("cap_drop") != ["ALL"]:
            failures.append(f"{service_name} must drop every Linux capability")
        if service.get("security_opt") != ["no-new-privileges:true"]:
            failures.append(f"{service_name} must prohibit privilege escalation")
        if service.get("tmpfs") != [temporal_tmpfs[service_name]]:
            failures.append(f"{service_name} must use its exact ephemeral tmpfs contract")

    temporal = services.get("temporal", {})
    temporal_admin = services.get("temporal-admin", {})
    temporal_schema = services.get("temporal-schema", {})
    if temporal.get("healthcheck", {}).get("test") != [
        "CMD",
        "nc",
        "-z",
        "127.0.0.1",
        "7233",
    ]:
        failures.append("temporal must use the exact TCP health command")
    if temporal_admin.get("healthcheck", {}).get("test") != [
        "CMD",
        "temporal",
        "operator",
        "cluster",
        "health",
        "--address",
        "temporal:7233",
    ]:
        failures.append("temporal-admin must use the exact cluster health command")
    if temporal_schema.get("entrypoint") != ["/bin/sh"]:
        failures.append("temporal-schema must use the exact shell entrypoint")
    if temporal_schema.get("command") != ["/compose/temporal/setup-postgres.sh"]:
        failures.append("temporal-schema must use the exact schema setup command")
    schema_mounts = {mount.get("target"): mount for mount in temporal_schema.get("volumes", [])}
    schema_mount = schema_mounts.get("/compose/temporal", {})
    if (
        schema_mount.get("type") != "bind"
        or schema_mount.get("source") != str((COMPOSE.parent / "temporal").resolve())
        or schema_mount.get("read_only") is not True
    ):
        failures.append("temporal-schema must use the exact read-only repository script mount")
    temporal_config_path = "/etc/temporal/config/dynamicconfig/engram-local.yaml"
    if temporal.get("environment", {}).get("DYNAMIC_CONFIG_FILE_PATH") != (temporal_config_path):
        failures.append("temporal must use the repository-owned dynamic config")
    temporal_mounts = {mount.get("target"): mount for mount in temporal.get("volumes", [])}
    temporal_config_mount = temporal_mounts.get(temporal_config_path, {})
    if temporal_config_mount.get("type") != "bind" or not temporal_config_mount.get("read_only"):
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

    temporal_samples_revision = versions.get("compose", {}).get("temporal_samples_revision")
    temporal_samples_source = versions.get("sources", {}).get("temporal_samples", "")
    if not re.fullmatch(r"[0-9a-f]{40}", str(temporal_samples_revision)) or (
        f"/tree/{temporal_samples_revision}/compose" not in temporal_samples_source
    ):
        failures.append("Temporal samples provenance must use an immutable revision")

    raw = COMPOSE.read_text()
    temporal_source_contract = {
        "temporal": (
            "${ENGRAM_TEMPORAL_SERVER_IMAGE:-engram-temporal-server:m0-011-local}",
            "server.Dockerfile",
        ),
        "temporal-admin": (
            "${ENGRAM_TEMPORAL_ADMIN_IMAGE:-engram-temporal-admin-tools:m0-011-local}",
            "admin-tools.Dockerfile",
        ),
        "temporal-schema": (
            "${ENGRAM_TEMPORAL_ADMIN_IMAGE:-engram-temporal-admin-tools:m0-011-local}",
            "admin-tools.Dockerfile",
        ),
    }
    for service_name, (expected_image, expected_dockerfile) in temporal_source_contract.items():
        service_match = re.search(
            rf"(?ms)^  {re.escape(service_name)}:\n(?P<body>.*?)(?=^  [a-z0-9][a-z0-9-]*:\n|\Z)",
            raw,
        )
        if service_match is None:
            failures.append(f"{service_name} source block is missing")
            continue
        service_source = service_match.group("body")
        if not re.search(rf"(?m)^\s+image:\s+{re.escape(expected_image)}\s*$", service_source):
            failures.append(
                f"{service_name} source image binding is not the reviewed local variable"
            )
        if not re.search(
            rf"(?m)^\s+dockerfile:\s+{re.escape(expected_dockerfile)}\s*$", service_source
        ):
            failures.append(
                f"{service_name} source Dockerfile binding is not the reviewed local file"
            )
        if not re.search(r"(?m)^\s{6}context:\s+\./temporal\s*$", service_source):
            failures.append(f"{service_name} source build context is not ./temporal")
        if not re.search(r"(?m)^\s{6}pull:\s*false\s*$", service_source):
            failures.append(f"{service_name} local build must disable remote pulls")

    grafana_match = re.search(
        r"(?ms)^  grafana:\n(?P<body>.*?)(?=^  [a-z0-9][a-z0-9-]*:\n|\Z)", raw
    )
    if grafana_match is None:
        failures.append("grafana source block is missing")
    else:
        grafana_source = grafana_match.group("body")
        for pattern, message in (
            (
                r"(?m)^\s+image:\s+\$\{ENGRAM_GRAFANA_IMAGE:-engram-grafana:m0-011-local\}\s*$",
                "grafana source image binding is not the reviewed local variable",
            ),
            (
                r"(?m)^\s{6}context:\s+\./grafana\s*$",
                "grafana source build context is not ./grafana",
            ),
            (
                r"(?m)^\s+dockerfile:\s+Dockerfile\s*$",
                "grafana source Dockerfile binding is not the reviewed local file",
            ),
            (
                r"(?m)^\s{6}pull:\s*false\s*$",
                "grafana local build must disable remote pulls",
            ),
        ):
            if re.search(pattern, grafana_source) is None:
                failures.append(message)

    env_example = COMPOSE.parent / ".env.example"
    try:
        env_source = env_example.read_text()
    except OSError:
        failures.append("Compose .env.example is not readable")
    else:
        for name, expected in (
            ("ENGRAM_GRAFANA_IMAGE", "engram-grafana:m0-011-local"),
            (
                "ENGRAM_TEMPORAL_ADMIN_IMAGE",
                "engram-temporal-admin-tools:m0-011-local",
            ),
            ("ENGRAM_TEMPORAL_SERVER_IMAGE", "engram-temporal-server:m0-011-local"),
        ):
            if len(re.findall(rf"^{name}={re.escape(expected)}$", env_source, re.MULTILINE)) != 1:
                failures.append(f"Compose .env.example must expose exactly {name}")

    host_ip_values = re.findall(r"^\s+host_ip:\s*(\S+)\s*$", raw, flags=re.MULTILINE)
    if not host_ip_values or set(host_ip_values) != {"127.0.0.1"}:
        failures.append("published host_ip values must be literal 127.0.0.1")
    if "OpenAI Sites" in raw or "openai/hosting" in raw:
        failures.append("local Compose source must not contain a hosted Sites path")
    for dockerfile_path in (
        ROOT / "deploy/compose/migrator/Dockerfile",
        ROOT / "deploy/compose/otel/Dockerfile",
        ROOT / "deploy/compose/nats/Dockerfile",
        ROOT / "deploy/compose/grafana/Dockerfile",
    ):
        dockerfile = dockerfile_path.read_text()
        if 'org.opencontainers.image.licenses="NOASSERTION"' not in dockerfile:
            failures.append(
                f"{dockerfile_path.relative_to(ROOT)} must not overclaim its mixed aggregate license"
            )
    failures.extend(validate_dev_source(DEV_SCRIPT.read_text()))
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
            lambda item: item["services"]["database"]["ports"][0].update({"host_ip": "0.0.0.0"}),
            "non-localhost",
        ),
        (
            "mutable image",
            lambda item: item["services"]["nats"].update({"image": "nats:latest"}),
            "canonical local source-rebuilt image",
        ),
        (
            "missing health",
            lambda item: item["services"]["minio"].pop("healthcheck"),
            "missing an executable health check",
        ),
        (
            "external network",
            lambda item: item["networks"]["engram-local"].update({"internal": False}),
            "service network must remain internal",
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
            "missing migrator parent tmpfs",
            lambda item: item["services"]["database-migrate"].update(
                {
                    "volumes": [
                        mount
                        for mount in item["services"]["database-migrate"]["volumes"]
                        if mount.get("target") != "/var/lib/postgresql"
                    ]
                }
            ),
            "inherited parent VOLUME with tmpfs",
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
            lambda item: next(
                mount
                for mount in item["services"]["database-migrate"]["volumes"]
                if mount.get("target") == "/workspace"
            ).update({"read_only": False}),
            "writable bind mount",
        ),
        (
            "privileged service",
            lambda item: item["services"]["temporal"].update({"privileged": True}),
            "must not be privileged",
        ),
        (
            "Temporal server image binding",
            lambda item: item["services"]["temporal"].update(
                {"image": "docker.io/temporalio/server:1.31.2"}
            ),
            "canonical local Temporal image",
        ),
        (
            "Temporal server build context",
            lambda item: item["services"]["temporal"]["build"].update(
                {"context": "/tmp/attacker-context"}
            ),
            "build context must be deploy/compose/temporal",
        ),
        (
            "Temporal server Dockerfile binding",
            lambda item: item["services"]["temporal"]["build"].update({"dockerfile": "Dockerfile"}),
            "must use temporal/server.Dockerfile",
        ),
        (
            "Temporal admin image binding",
            lambda item: item["services"]["temporal-admin"].update(
                {"image": "docker.io/temporalio/admin-tools:1.31.2"}
            ),
            "canonical local Temporal image",
        ),
        (
            "Temporal schema Dockerfile binding",
            lambda item: item["services"]["temporal-schema"]["build"].update(
                {"dockerfile": "Dockerfile"}
            ),
            "must use temporal/admin-tools.Dockerfile",
        ),
        (
            "Temporal server health substitution",
            lambda item: item["services"]["temporal"]["healthcheck"].update(
                {"test": ["CMD", "true"]}
            ),
            "exact TCP health command",
        ),
        (
            "Temporal admin health substitution",
            lambda item: item["services"]["temporal-admin"]["healthcheck"].update(
                {"test": ["CMD", "true"]}
            ),
            "exact cluster health command",
        ),
        (
            "Temporal schema entrypoint substitution",
            lambda item: item["services"]["temporal-schema"].update({"entrypoint": ["/bin/bash"]}),
            "exact shell entrypoint",
        ),
        (
            "Temporal schema command substitution",
            lambda item: item["services"]["temporal-schema"].update(
                {"command": ["/tmp/attacker.sh"]}
            ),
            "exact schema setup command",
        ),
        (
            "Temporal schema script mount substitution",
            lambda item: next(
                mount
                for mount in item["services"]["temporal-schema"]["volumes"]
                if mount.get("target") == "/compose/temporal"
            ).update({"source": "/tmp/attacker-scripts"}),
            "exact read-only repository script mount",
        ),
        (
            "Temporal UID substitution",
            lambda item: item["services"]["temporal"].update({"user": "0:0"}),
            "fixed Temporal identity",
        ),
        (
            "Temporal read-only substitution",
            lambda item: item["services"]["temporal-admin"].update({"read_only": False}),
            "root filesystem must be read-only",
        ),
        (
            "Temporal capability substitution",
            lambda item: item["services"]["temporal-schema"].update({"cap_drop": []}),
            "drop every Linux capability",
        ),
        (
            "Temporal privilege escalation substitution",
            lambda item: item["services"]["temporal"].update({"security_opt": []}),
            "prohibit privilege escalation",
        ),
        (
            "Temporal server tmpfs substitution",
            lambda item: item["services"]["temporal"].update({"tmpfs": []}),
            "exact ephemeral tmpfs contract",
        ),
        (
            "Temporal admin tmpfs substitution",
            lambda item: item["services"]["temporal-admin"].update({"tmpfs": []}),
            "exact ephemeral tmpfs contract",
        ),
        (
            "Temporal schema tmpfs substitution",
            lambda item: item["services"]["temporal-schema"].update({"tmpfs": []}),
            "exact ephemeral tmpfs contract",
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
            lambda item: item["services"]["temporal"]["labels"].pop("io.engram.stack"),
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
        (
            "grafana anonymous editor",
            lambda item: item["services"]["grafana"]["environment"].update(
                {"GF_AUTH_ANONYMOUS_ORG_ROLE": "Editor"}
            ),
            "Viewer-only",
        ),
        (
            "persistent prometheus volume",
            lambda item: item["services"]["prometheus"].update(
                {
                    "tmpfs": [],
                    "volumes": [
                        *item["services"]["prometheus"]["volumes"],
                        {
                            "type": "volume",
                            "source": "database_data",
                            "target": "/prometheus",
                        },
                    ],
                }
            ),
            "ephemeral tmpfs state",
        ),
        (
            "prometheus admin API",
            lambda item: item["services"]["prometheus"]["command"].append("--web.enable-admin-api"),
            "administrative web mutation APIs",
        ),
        (
            "prometheus loopback attachment",
            lambda item: item["services"]["prometheus"]["networks"].update(
                {"engram-observability-loopback": {}}
            ),
            "unreviewed network boundary",
        ),
        (
            "nats missing loopback publication path",
            lambda item: item["services"]["nats"]["networks"].pop("engram-nats-loopback"),
            "unreviewed network boundary",
        ),
        (
            "nats observability lateral attachment",
            lambda item: item["services"]["nats"]["networks"].update(
                {"engram-observability-loopback": {}}
            ),
            "unreviewed network boundary",
        ),
        (
            "nats root runtime",
            lambda item: item["services"]["nats"].update({"user": "0:0"}),
            "fixed non-root identity",
        ),
        (
            "nats writable root filesystem",
            lambda item: item["services"]["nats"].update({"read_only": False}),
            "root filesystem must be read-only",
        ),
        (
            "nats ambient capabilities",
            lambda item: item["services"]["nats"].update({"cap_drop": []}),
            "drop every Linux capability",
        ),
        (
            "nats config substitution",
            lambda item: next(
                mount
                for mount in item["services"]["nats"]["volumes"]
                if mount.get("target") == "/etc/nats/nats-server.conf"
            ).update({"source": "/tmp/attacker.conf"}),
            "tracked-config mounts differ",
        ),
        (
            "nats health substitution",
            lambda item: item["services"]["nats"]["healthcheck"].update({"test": ["CMD", "true"]}),
            "exact JetStream health contract",
        ),
        (
            "nats ownership migration weakened",
            lambda item: item["services"]["nats-volume-init"].update(
                {"command": ["sh", "-eu", "-c", "chown 1000:1000 /data"]}
            ),
            "exact ownership program",
        ),
        (
            "otel root runtime",
            lambda item: item["services"]["otel-collector"].update({"user": "0:0"}),
            "fixed non-root identity",
        ),
        (
            "otel writable root filesystem",
            lambda item: item["services"]["otel-collector"].update({"read_only": False}),
            "root filesystem must be read-only",
        ),
        (
            "otel ambient capabilities",
            lambda item: item["services"]["otel-collector"].update({"cap_drop": []}),
            "drop every Linux capability",
        ),
        (
            "otel privilege escalation",
            lambda item: item["services"]["otel-collector"].update({"security_opt": []}),
            "prohibit privilege escalation",
        ),
        (
            "otel config command substitution",
            lambda item: item["services"]["otel-collector"].update(
                {"command": ["--config", "/tmp/attacker.yaml"]}
            ),
            "reviewed config command",
        ),
        (
            "otel config mount substitution",
            lambda item: next(
                mount
                for mount in item["services"]["otel-collector"]["volumes"]
                if mount.get("target") == "/etc/otelcol-contrib/engram-local.yaml"
            ).update({"source": "/tmp/attacker.yaml"}),
            "tracked-config mounts differ",
        ),
        (
            "otel health substitution",
            lambda item: item["services"]["otel-collector"]["healthcheck"].update(
                {"test": ["CMD", "true"]}
            ),
            "exact health endpoint contract",
        ),
        (
            "foreign NATS publication attachment",
            lambda item: item["services"]["otel-collector"]["networks"].update(
                {"engram-nats-loopback": {}}
            ),
            "unreviewed network boundary",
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
        dev_source = DEV_SCRIPT.read_text()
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
    run_dev_source_selftests(dev_source)
    print("Compose contract checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
