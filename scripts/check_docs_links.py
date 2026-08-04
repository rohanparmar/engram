#!/usr/bin/env python3
"""Validate repository-aware links used by the published documentation."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

LINK = re.compile(r"(?<!!)\[[^\]]*\]\(\s*(<[^>]+>|[^\s)]+)")
HTML_LINK = re.compile(r"\b(?:href|src)=[\"']([^\"']+)[\"']", re.IGNORECASE)
HEADING = re.compile(r"^#{1,6}\s+(.+?)\s*#*\s*$", re.MULTILINE)
EXPLICIT_ID = re.compile(r"\{#([A-Za-z][A-Za-z0-9_.:-]*)\}")
HTML_ID = re.compile(r"<(?:a|span)\s+[^>]*id=[\"']([^\"']+)[\"']", re.IGNORECASE)
CANONICAL_PREFIXES = (
    "/generalrobotics/engram/blob/main/",
    "/rohanparmar/engram/blob/main/",
)
VIRTUAL_DOCS = {
    Path("docs/reference/api.md"),
    Path("docs/reference/protocol.md"),
}


def heading_slug(title: str) -> str:
    title = EXPLICIT_ID.sub("", title)
    title = re.sub(r"<[^>]+>", "", title)
    title = re.sub(r"[`*_~]", "", title).strip().lower()
    title = re.sub(r"[^\w\- ]", "", title, flags=re.UNICODE)
    return re.sub(r"[ -]+", "-", title).strip("-")


def anchors(path: Path) -> set[str]:
    text = path.read_text(encoding="utf-8")
    result = set(EXPLICIT_ID.findall(text)) | set(HTML_ID.findall(text))
    counts: dict[str, int] = {}
    for heading in HEADING.findall(text):
        slug = heading_slug(heading)
        if not slug:
            continue
        index = counts.get(slug, 0)
        counts[slug] = index + 1
        result.add(slug if index == 0 else f"{slug}-{index}")
    return result


def source_files(root: Path, requested: list[str]) -> list[Path]:
    files: set[Path] = set()
    for raw in requested:
        candidate = (root / raw).resolve()
        if not candidate.is_relative_to(root):
            raise ValueError(f"documentation source escapes repository root: {raw}")
        if candidate.is_dir():
            files.update(candidate.rglob("*.md"))
        elif candidate.is_file():
            files.add(candidate)
        else:
            raise ValueError(f"documentation source does not exist: {raw}")
    return sorted(files)


def internal_target(root: Path, source: Path, raw_target: str) -> tuple[Path, str] | None:
    target = raw_target.strip("<>")
    parsed = urlsplit(target)
    fragment = unquote(parsed.fragment)
    if parsed.scheme in {"http", "https"}:
        if parsed.netloc.lower() != "github.com":
            return None
        relative: str | None = None
        for prefix in CANONICAL_PREFIXES:
            if parsed.path.startswith(prefix):
                relative = parsed.path.removeprefix(prefix)
                break
        if relative is None:
            return None
        return (root / unquote(relative)).resolve(), fragment
    if parsed.scheme or target.startswith("//"):
        return None
    relative_path = unquote(parsed.path)
    if relative_path.startswith("/"):
        path = root / relative_path.removeprefix("/")
    elif relative_path:
        path = source.parent / relative_path
    else:
        path = source
    return path.resolve(), fragment


def collect_errors(root: Path, requested: list[str]) -> list[str]:
    root = root.resolve()
    errors: list[str] = []
    try:
        sources = source_files(root, requested)
    except ValueError as error:
        return [str(error)]
    virtual = {(root / path).resolve() for path in VIRTUAL_DOCS}
    for source in sources:
        text = source.read_text(encoding="utf-8")
        matches = sorted(
            [*LINK.finditer(text), *HTML_LINK.finditer(text)], key=lambda item: item.start()
        )
        for match in matches:
            raw_target = match.group(1)
            resolved = internal_target(root, source, raw_target)
            if resolved is None:
                continue
            target, fragment = resolved
            line = text.count("\n", 0, match.start()) + 1
            location = f"{source.relative_to(root)}:{line}"
            if not target.is_relative_to(root):
                errors.append(f"{location}: link escapes repository root: {raw_target}")
                continue
            if target in virtual:
                continue
            if not target.exists():
                errors.append(f"{location}: link target does not exist: {raw_target}")
                continue
            if fragment and target.is_file() and target.suffix.lower() == ".md":
                if fragment not in anchors(target):
                    errors.append(f"{location}: link anchor does not exist: {raw_target}")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    parser.add_argument("sources", nargs="+", help="Markdown files or directories")
    arguments = parser.parse_args()
    errors = collect_errors(arguments.root, arguments.sources)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print("Repository-aware documentation link check passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
