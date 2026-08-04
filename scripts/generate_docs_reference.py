#!/usr/bin/env python3
"""Create virtual protocol and API inventory pages during a MkDocs build."""

from __future__ import annotations

import re
from pathlib import Path

from mkdocs.config.defaults import MkDocsConfig
from mkdocs.structure.files import File, Files

REPOSITORY_URL = "https://github.com/generalrobotics/engram/blob/main"
REPOSITORY_ROOT = Path(__file__).resolve().parents[1]
DECLARATION = re.compile(
    r"^\s*(package\s+[^;]+;|(?:message|enum|service)\s+[A-Za-z_][A-Za-z0-9_]*|"
    r"rpc\s+[A-Za-z_][A-Za-z0-9_]*)",
    re.MULTILINE,
)


def source_link(path: Path) -> str:
    relative = path.relative_to(REPOSITORY_ROOT).as_posix()
    return f"{REPOSITORY_URL}/{relative}"


def proto_sources() -> list[Path]:
    return sorted((REPOSITORY_ROOT / "proto").rglob("*.proto"))


def api_sources() -> list[Path]:
    api_root = REPOSITORY_ROOT / "api"
    supported = {".json", ".md", ".proto", ".yaml", ".yml"}
    return sorted(
        path
        for path in api_root.rglob("*")
        if path.is_file() and path.suffix.lower() in supported
    )


def protocol_reference() -> str:
    lines = [
        "# Protocol contracts",
        "",
        "This page is generated at build time from the canonical files below "
        "`proto/`. Generated language bindings remain in `gen/` and must never "
        "be edited by hand.",
        "",
    ]
    sources = proto_sources()
    if not sources:
        lines.extend(
            [
                "No `.proto` contract has been materialized yet. M0-004 owns the "
                "initial EMP v1 source and descriptor baseline.",
                "",
            ]
        )
    for path in sources:
        relative = path.relative_to(REPOSITORY_ROOT).as_posix()
        declarations = DECLARATION.findall(path.read_text(encoding="utf-8"))
        lines.extend(
            [
                f"## `{relative}`",
                "",
                f"[View canonical source]({source_link(path)})",
                "",
            ]
        )
        if declarations:
            lines.extend(["```protobuf", *declarations, "```", ""])
        else:
            lines.extend(["No public declaration was detected.", ""])
    return "\n".join(lines)


def api_reference() -> str:
    sources = api_sources()
    service_sources = [
        path
        for path in proto_sources()
        if re.search(
            r"^\s*(?:service|rpc)\s+", path.read_text(encoding="utf-8"), re.MULTILINE
        )
    ]
    lines = [
        "# API contracts",
        "",
        "This inventory is generated from `api/` and from EMP Protobuf files "
        "that declare services or RPCs. It is a view of canonical contracts, "
        "not a second source of truth.",
        "",
    ]
    if not sources and not service_sources:
        lines.extend(["No machine-readable API contract is present yet.", ""])
    for path in [*sources, *service_sources]:
        relative = path.relative_to(REPOSITORY_ROOT).as_posix()
        lines.append(f"- [`{relative}`]({source_link(path)})")
    lines.append("")
    return "\n".join(lines)


def on_files(files: Files, config: MkDocsConfig, **_: object) -> Files:
    """Attach generated references as in-memory files without touching sources."""

    generated = {
        "reference/protocol.md": protocol_reference(),
        "reference/api.md": api_reference(),
    }
    for source_uri, content in generated.items():
        files.append(File.generated(config, source_uri, content=content))
    return files
