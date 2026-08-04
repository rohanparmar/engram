#!/usr/bin/env python3
"""Prove the container scanner rejects mutable bases and permits locked aliases."""

from pathlib import Path
import tempfile

from container_digests import scan_dockerfiles, verify_database_dockerfile


def main() -> int:
    digest = "a" * 64
    with tempfile.TemporaryDirectory(prefix="engram-container-digest-") as temporary:
        root = Path(temporary)
        dockerfile = root / "Dockerfile"

        dockerfile.write_text("FROM ubuntu:26.04\n")
        failures = scan_dockerfiles(root)
        if len(failures) != 1 or "mutable FROM" not in failures[0]:
            raise AssertionError("tag-only container reference was not rejected")

        dockerfile.write_text(
            "# syntax=docker/dockerfile:1.7\n"
            f"FROM ubuntu:26.04@sha256:{digest}\n"
        )
        failures = scan_dockerfiles(root)
        if len(failures) != 1 or "mutable syntax frontend" not in failures[0]:
            raise AssertionError("tag-only Dockerfile syntax frontend was not rejected")

        dockerfile.write_text(
            f"# syntax=docker/dockerfile:1.7@sha256:{digest}\n"
            f"FROM ubuntu:26.04@sha256:{digest} AS locked\n"
            "FROM locked AS final\n"
        )
        if failures := scan_dockerfiles(root):
            raise AssertionError(f"locked multi-stage fixture failed: {failures}")

        database_root = root / "database-fixture"
        database_container = database_root / "db/container"
        database_container.mkdir(parents=True)
        base = f"postgres:18.4@sha256:{digest}"
        packages = {
            "postgis": "postgresql-18-postgis-3=3.6.4-test",
            "postgis_scripts": "postgresql-18-postgis-3-scripts=3.6.4-test",
            "pgvector": "postgresql-18-pgvector=0.8.6-test",
        }
        versions = {
            "containers": {"postgres_18_4": {"reference": base}},
            "database": {"packages": packages},
        }
        database_dockerfile = database_container / "Dockerfile"
        package_inventory = " \\\n        ".join(
            f'"{package}"' for package in packages.values()
        )
        package_install = package_inventory
        locked_run = (
            "RUN set -eux; \\\n"
            "    for package in \\\n"
            f"        {package_inventory}; \\\n"
            "    do \\\n"
            "        apt-cache show \"$package\"; \\\n"
            "    done; \\\n"
            "    apt-get install --yes --no-install-recommends \\\n"
            f"        {package_install}; \\\n"
            "    dpkg-query --show\n"
        )
        database_dockerfile.write_text(f"FROM {base}\n{locked_run}")
        if failures := verify_database_dockerfile(versions, database_root):
            raise AssertionError(f"locked database fixture failed: {failures}")

        database_dockerfile.write_text(
            f"FROM {base}\nARG EXTENSION_VERSION\n{locked_run}"
        )
        failures = verify_database_dockerfile(versions, database_root)
        if not any("caller-overridable" in failure for failure in failures):
            raise AssertionError("database build argument override was not rejected")

        commented_pins = "\n".join(
            f"# expected pin: {package}" for package in packages.values()
        )
        unpinned_names = " ".join(
            package.partition("=")[0] for package in packages.values()
        )
        database_dockerfile.write_text(
            f"FROM {base}\n"
            f"{commented_pins}\n"
            "RUN set -eux; \\\n"
            f"    for package in {unpinned_names}; do apt-cache show \"$package\"; done; \\\n"
            f"    apt-get install --yes --no-install-recommends {unpinned_names}; \\\n"
            "    dpkg-query --show\n"
        )
        failures = verify_database_dockerfile(versions, database_root)
        if not any("apt-get install differs" in failure for failure in failures):
            raise AssertionError("commented pins spoofed an unpinned executable install")
        if not any("unpinned executable package" in failure for failure in failures):
            raise AssertionError("unpinned target packages were not diagnosed")

    print("Container digest negative and alias fixtures passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
