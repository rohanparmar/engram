#!/usr/bin/env python3
"""Validate a local scene package and atomically publish its immutable asset cache."""

import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import re
import stat
import struct
import sys
import uuid
import xml.etree.ElementTree as ET

from jsonschema import Draft202012Validator


SCHEMA = Path(__file__).resolve().parents[2] / "config/swarm/scene.schema.json"
JSON_LIMIT = 1024 * 1024
DIRECTORY_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW


class ImportFailure(Exception):
    def __init__(self, reason, code="INVALID_ARGUMENT"):
        self.reason = reason
        self.code = code
        super().__init__(reason)


def parts(path):
    if (
        not isinstance(path, str)
        or not path
        or any(
            not re.fullmatch(r"[A-Za-z0-9_.-]+", part) or part in {".", ".."}
            for part in path.split("/")
        )
    ):
        raise ImportFailure("ASSET_PATH_UNSAFE")
    return path.split("/")


@contextmanager
def directory(path, *, create=False, root_fd=None):
    path = os.fspath(path)
    if root_fd is None:
        if not path.startswith("/"):
            raise ImportFailure("ABSOLUTE_ROOT_REQUIRED")
        components = path[1:].split("/")
        if any(p in {"", ".", ".."} for p in components):
            raise ImportFailure("ASSET_PATH_UNSAFE")
        fd = os.open("/", DIRECTORY_FLAGS)
    else:
        components = parts(path)
        fd = os.dup(root_fd)
    try:
        for component in components:
            if create:
                try:
                    os.mkdir(component, 0o700, dir_fd=fd)
                except FileExistsError:
                    pass
            next_fd = os.open(component, DIRECTORY_FLAGS, dir_fd=fd)
            os.close(fd)
            fd = next_fd
        yield fd
    finally:
        os.close(fd)


@contextmanager
def local_file(root_fd, path, *, write=False):
    components = parts(path)
    with (
        directory("/".join(components[:-1]), create=write, root_fd=root_fd)
        if len(components) > 1
        else duplicate_fd(root_fd) as parent
    ):
        flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL if write else os.O_RDONLY
        fd = os.open(components[-1], flags | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600, dir_fd=parent)
        with os.fdopen(fd, "wb" if write else "rb") as stream:
            if not stat.S_ISREG(os.fstat(stream.fileno()).st_mode):
                raise ImportFailure("ASSET_NOT_REGULAR")
            yield stream


@contextmanager
def duplicate_fd(fd):
    copied = os.dup(fd)
    try:
        yield copied
    finally:
        os.close(copied)


def strict_json(data):
    def object_pairs(pairs):
        value = {}
        for key, item in pairs:
            if key in value:
                raise ImportFailure("INVALID_JSON")
            value[key] = item
        return value

    try:
        result = json.loads(data, object_pairs_hook=object_pairs)
    except (ValueError, UnicodeError, RecursionError):
        raise ImportFailure("INVALID_JSON") from None
    stack = [result]
    while stack:
        value = stack.pop()
        if isinstance(value, (int, float)):
            try:
                finite = math.isfinite(value)
            except OverflowError:
                finite = False
            if not finite:
                raise ImportFailure("INVALID_JSON")
        if isinstance(value, dict):
            stack.extend(value.values())
        elif isinstance(value, list):
            stack.extend(value)
    return result


def read_json(path):
    path = Path(path)
    with directory(path.parent) as parent, local_file(parent, path.name) as stream:
        data = stream.read(JSON_LIMIT + 1)
    if len(data) > JSON_LIMIT:
        raise ImportFailure("MANIFEST_TOO_LARGE")
    return strict_json(data)


def clear_stage(fd):
    for name in os.listdir(fd):
        if stat.S_ISDIR(os.stat(name, dir_fd=fd, follow_symlinks=False).st_mode):
            with directory(name, root_fd=fd) as child:
                clear_stage(child)
            os.rmdir(name, dir_fd=fd)
        else:
            os.unlink(name, dir_fd=fd)


def reject_external_references(value):
    stack = [value]
    while stack:
        value = stack.pop()
        if isinstance(value, dict):
            if "uri" in value or "url" in value:
                raise ImportFailure("ASSET_REFERENCE_UNSAFE")
            if any(value.get(k) for k in ("extensions", "extensionsRequired", "extensionsUsed")):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            stack.extend(value.values())
        elif isinstance(value, list):
            stack.extend(value)
        elif isinstance(value, str) and re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:", value.strip()):
            raise ImportFailure("ASSET_REFERENCE_UNSAFE")


def validate_asset(root_fd, entry, assets):
    suffixes = {
        "PHYSICS_RECIPE": {".xml"},
        "SPLAT_RAD": {".rad"},
        "MESH_GLB": {".glb"},
        "LIGHT_PROBES": {".json"},
        "NAVIGATION": {".json"},
        "RIGHTS_DOCUMENT": {".txt", ".md"},
    }
    if Path(entry["path"]).suffix not in suffixes.get(entry["kind"], set()):
        raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
    if entry["kind"] in {"RIGHTS_DOCUMENT", "LIGHT_PROBES", "NAVIGATION"}:
        with local_file(root_fd, entry["path"]) as stream:
            data = stream.read(JSON_LIMIT + 1)
        if len(data) > JSON_LIMIT or data.startswith(b"#!") or b"\x00" in data:
            raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
        if entry["kind"] == "RIGHTS_DOCUMENT":
            data.decode("utf-8")
        else:
            content = strict_json(data)
            if not isinstance(content, dict):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            reject_external_references(content)
    if entry["kind"] == "SPLAT_RAD":
        with local_file(root_fd, entry["path"]) as stream:
            header = stream.read(8)
            if len(header) != 8 or header[:4] != b"RAD0":
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            length = struct.unpack("<I", header[4:])[0]
            if not 0 < length <= JSON_LIMIT:
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            meta = strict_json(stream.read(length))
            if (
                not isinstance(meta, dict)
                or meta.get("version") != 1
                or meta.get("type") != "gsplat"
            ):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            start = 8 + (length + 7) // 8 * 8
            if (
                type(meta.get("allChunkBytes")) is not int
                or meta["allChunkBytes"] < 0
                or start + meta["allChunkBytes"] != entry["size_bytes"]
            ):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            if not isinstance(meta.get("chunks"), list):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            for chunk in meta["chunks"]:
                if not isinstance(chunk, dict):
                    raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
                if chunk.get("filename"):
                    raise ImportFailure("ASSET_REFERENCE_UNSAFE")
                if (
                    any(type(chunk.get(k)) is not int or chunk[k] < 0 for k in ("offset", "bytes"))
                    or chunk["offset"] + chunk["bytes"] > meta["allChunkBytes"]
                ):
                    raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
    if entry["kind"] == "MESH_GLB":
        with local_file(root_fd, entry["path"]) as stream:
            header = stream.read(20)
            if len(header) != 20:
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            magic, version, size, length, chunk = struct.unpack("<4sIII4s", header)
            if (
                magic != b"glTF"
                or version != 2
                or size != entry["size_bytes"]
                or chunk != b"JSON"
                or not 0 < length <= JSON_LIMIT
                or length % 4
                or length + 20 > size
            ):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            content = strict_json(stream.read(length))
            if (
                not isinstance(content, dict)
                or not isinstance(content.get("asset"), dict)
                or content["asset"].get("version") != "2.0"
            ):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            for node in content.get("nodes", []):
                if not isinstance(node, dict):
                    raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
                scale = node.get("scale", [1, 1, 1])
                if len(scale) != 3 or any(
                    type(n) not in (int, float) or not math.isfinite(n) or n <= 0 for n in scale
                ):
                    raise ImportFailure("COORDINATE_TRANSFORM_INVALID")
                # Matrix decompositions can hide reflection, shear or unit changes.
                if "matrix" in node:
                    raise ImportFailure("COORDINATE_TRANSFORM_INVALID")
            reject_external_references(content)
            remaining = size - 20 - length
            if remaining:
                header = stream.read(8)
                if len(header) != 8:
                    raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
                length, kind = struct.unpack("<I4s", header)
                if kind != b"BIN\x00" or length % 4 or length + 8 != remaining:
                    raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
    if entry["kind"] == "PHYSICS_RECIPE":
        with local_file(root_fd, entry["path"]) as stream:
            data = stream.read(JSON_LIMIT + 1)
        if len(data) > JSON_LIMIT or b"<!" in data:
            raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
        try:
            model = ET.fromstring(data)
        except ET.ParseError:
            raise ImportFailure("ASSET_FORMAT_UNSUPPORTED") from None
        if model.tag != "mujoco":
            raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
        for element in model.iter():
            if element.tag in {"plugin", "extension"} or any(
                key in element.attrib for key in ("meshdir", "texturedir", "assetdir")
            ):
                raise ImportFailure("ASSET_FORMAT_UNSUPPORTED")
            if "file" in element.attrib:
                ref = str(Path(entry["path"]).parent / element.attrib["file"])
                try:
                    parts(ref)
                except ImportFailure:
                    raise ImportFailure("ASSET_REFERENCE_UNSAFE") from None
                if ref not in assets:
                    raise ImportFailure("ASSET_REFERENCE_UNSAFE")


def validate_coordinates(manifest, config):
    limit = config.get("max_scene_extent_m")
    if type(limit) not in (int, float) or not math.isfinite(limit) or not 0 < limit <= 100000:
        raise ImportFailure("SCENE_EXTENT_LIMIT_REQUIRED")
    for pose in [manifest["view_from_scene"]] + [z["center"] for z in manifest["work_zones"]]:
        values = pose["position_m"] + pose["quaternion_xyzw"]
        if not all(math.isfinite(n) for n in values) or not math.isclose(
            sum(n * n for n in pose["quaternion_xyzw"]), 1, abs_tol=1e-9
        ):
            raise ImportFailure("COORDINATE_TRANSFORM_INVALID")
        if any(abs(n) > limit for n in pose["position_m"]):
            raise ImportFailure("SCENE_EXTENT_EXCEEDED")
    for zone in manifest["work_zones"]:
        x, y, z, w = zone["center"]["quaternion_xyzw"]
        rotation = (
            (1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)),
            (2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)),
            (2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)),
        )
        for center, row in zip(zone["center"]["position_m"], rotation, strict=True):
            extent = sum(abs(r) * h for r, h in zip(row, zone["half_extents_m"], strict=True))
            if not math.isfinite(extent) or abs(center) + extent > limit:
                raise ImportFailure("SCENE_EXTENT_EXCEEDED")


def verify_cache(fd, entries):
    expected = {"": set()}
    for entry in entries:
        components = parts(entry["path"])
        for index, name in enumerate(components):
            expected.setdefault("/".join(components[:index]), set()).add(name)
    for parent, names in expected.items():
        with directory(parent, root_fd=fd) if parent else duplicate_fd(fd) as child:
            if set(os.listdir(child)) != names:
                raise ImportFailure("CACHE_CONFLICT", "EVIDENCE_UNAVAILABLE")
    for entry in entries:
        with local_file(fd, entry["path"]) as src:
            if (
                os.fstat(src.fileno()).st_size != entry["size_bytes"]
                or hashlib.file_digest(src, "sha256").hexdigest() != entry["sha256"]
            ):
                raise ImportFailure("CACHE_CONFLICT", "EVIDENCE_UNAVAILABLE")


def import_assets(manifest_path, config_path):
    config = read_json(config_path)
    if not isinstance(config, dict) or type(config.get("allow_dependency_download")) is not bool:
        raise ImportFailure("RUN_CONFIG_INVALID")
    manifest = read_json(manifest_path)
    schema = json.loads(SCHEMA.read_text())
    if not Draft202012Validator(schema).is_valid(manifest):
        raise ImportFailure("SCENE_SCHEMA_INVALID")
    validate_coordinates(manifest, config)
    maximum = config.get("max_asset_bytes")
    total_maximum = config.get("max_total_asset_bytes")
    if any(type(n) is not int or not 0 < n <= 8 * 1024**3 for n in (maximum, total_maximum)):
        raise ImportFailure("ASSET_LIMITS_REQUIRED")
    entries = manifest["assets"]
    names = {"scene-package.json"}
    for entry in entries:
        parts(entry["path"])
        name = entry["path"].casefold()
        if any(
            name == existing or name.startswith(existing + "/") or existing.startswith(name + "/")
            for existing in names
        ):
            raise ImportFailure("ASSET_PATH_CONFLICT")
        names.add(name)
    assets_by_path = {entry["path"]: entry for entry in entries}
    recipe = assets_by_path.get(manifest["physics_recipe_path"])
    if recipe is None or recipe["kind"] != "PHYSICS_RECIPE":
        raise ImportFailure("PHYSICS_RECIPE_MISSING")
    for entry in entries:
        rights = entry["rights"]
        if rights["status"] != "PERMITTED" or not rights["redistribution_allowed"]:
            raise ImportFailure("ASSET_RIGHTS_UNRESOLVED", "DEPENDENCY_FAILED")
        proof = assets_by_path.get(rights["evidence_path"])
        if proof is None or proof["kind"] != "RIGHTS_DOCUMENT" or proof["size_bytes"] == 0:
            raise ImportFailure("ASSET_RIGHTS_EVIDENCE_MISSING", "EVIDENCE_UNAVAILABLE")
    if sum(e["size_bytes"] for e in entries) > total_maximum or any(
        e["size_bytes"] > maximum for e in entries
    ):
        raise ImportFailure("ASSET_SIZE_LIMIT")
    encoded = (
        json.dumps(manifest, sort_keys=True, separators=(",", ":"), allow_nan=False) + "\n"
    ).encode()
    scene_hash = hashlib.sha256(encoded).hexdigest()
    with (
        directory(config["scene_root"]) as source,
        directory(config["workspace"], create=True) as workspace,
        directory("assets", create=True, root_fd=workspace) as cache,
    ):
        lock = os.open(
            ".import.lock",
            os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK,
            0o600,
            dir_fd=cache,
        )
        with os.fdopen(lock, "rb") as lockfile:
            if not stat.S_ISREG(os.fstat(lockfile.fileno()).st_mode):
                raise ImportFailure("ASSET_NOT_REGULAR")
            fcntl.flock(lockfile, fcntl.LOCK_EX)
            stage = ".import-" + uuid.uuid4().hex
            os.mkdir(stage, 0o700, dir_fd=cache)
            try:
                with directory(stage, root_fd=cache) as staged:
                    for entry in entries:
                        digest = hashlib.sha256()
                        size = 0
                        with (
                            local_file(source, entry["path"]) as src,
                            local_file(staged, entry["path"], write=True) as dst,
                        ):
                            while block := src.read(1024 * 1024):
                                size += len(block)
                                if size > entry["size_bytes"]:
                                    raise ImportFailure(
                                        "ASSET_SIZE_MISMATCH", "EVIDENCE_UNAVAILABLE"
                                    )
                                digest.update(block)
                                dst.write(block)
                            dst.flush()
                            os.fsync(dst.fileno())
                        if size != entry["size_bytes"] or digest.hexdigest() != entry["sha256"]:
                            raise ImportFailure("ASSET_DIGEST_MISMATCH", "EVIDENCE_UNAVAILABLE")
                        validate_asset(staged, entry, assets_by_path)
                    with local_file(staged, "scene-package.json", write=True) as output:
                        output.write(encoded)
                        output.flush()
                        os.fsync(output.fileno())
                    os.fsync(staged)
                try:
                    existing_stat = os.stat(scene_hash, dir_fd=cache, follow_symlinks=False)
                except FileNotFoundError:
                    os.rename(stage, scene_hash, src_dir_fd=cache, dst_dir_fd=cache)
                    stage = None
                    os.fsync(cache)
                else:
                    if not stat.S_ISDIR(existing_stat.st_mode):
                        raise ImportFailure("CACHE_CONFLICT", "EVIDENCE_UNAVAILABLE")
                    with directory(scene_hash, root_fd=cache) as existing:
                        verify_cache(
                            existing,
                            entries
                            + [
                                {
                                    "path": "scene-package.json",
                                    "sha256": scene_hash,
                                    "size_bytes": len(encoded),
                                }
                            ],
                        )
            finally:
                if stage is not None:
                    with directory(stage, root_fd=cache) as staged:
                        clear_stage(staged)
                    os.rmdir(stage, dir_fd=cache)
    return {
        "status": "IMPORTED",
        "scene_id": manifest["scene_id"],
        "scene_hash": scene_hash,
        "asset_root": str(Path(config["workspace"]) / "assets" / scene_hash),
        "evidence_class": manifest["evidence_class"],
        "assets_verified": len(entries),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest")
    parser.add_argument("run_config")
    args = parser.parse_args()
    try:
        receipt = import_assets(args.manifest, args.run_config)
    except ImportFailure as error:
        print(
            json.dumps(
                {
                    "status": "BLOCKED",
                    "error": {"code": error.code, "reason": error.reason, "retryable": False},
                }
            )
        )
        return 1
    except (OSError, ValueError, KeyError, TypeError):
        print(
            json.dumps(
                {
                    "status": "BLOCKED",
                    "error": {
                        "code": "EVIDENCE_UNAVAILABLE",
                        "reason": "LOCAL_INPUT_UNAVAILABLE",
                        "retryable": False,
                    },
                }
            )
        )
        return 1
    print(json.dumps(receipt))
    return 0


if __name__ == "__main__":
    sys.exit(main())
