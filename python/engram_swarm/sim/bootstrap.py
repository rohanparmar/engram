"""Initialize the native host from an imported scene and trusted canonical config.

Run from the checked-out Engram root, with python/ and gen/python on PYTHONPATH.
This entrypoint never imports assets, downloads, admits commands or creates keys.
"""

from __future__ import annotations

import argparse
import asyncio
import hashlib
import json
import os
from pathlib import Path

from google.protobuf import json_format
from jsonschema import Draft202012Validator

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import MAX_FRAME_BYTES, _decode_wire
from tools.swarm import import_assets as assets

from .gateway_wire import GatewayError, canonical
from .native_material import registered_profile
from .profiles import PhysicsError
from .transport import serve_gateway


def read_initialize(path: Path, expected_sha256: bytes):
    """Read one bounded canonical protobuf; never follow a caller's file symlink."""
    with assets.directory(path.parent) as root, assets.local_file(root, path.name) as stream:
        raw = stream.read(MAX_FRAME_BYTES + 1)
    if len(expected_sha256) != 32 or hashlib.sha256(raw).digest() != expected_sha256:
        raise GatewayError("CONFIGURATION_DIGEST_MISMATCH")
    return _decode_wire(raw, wire.GatewayInitialize)


def validate_scene(scene_root: Path, initialize, expected_sha256: bytes):
    """Revalidate the imported cache; NativeOwner remains the physics/binding owner."""
    if (
        len(expected_sha256) != 32
        or hashlib.sha256(canonical(initialize)).digest() != expected_sha256
    ):
        raise GatewayError("CONFIGURATION_DIGEST_MISMATCH")
    try:
        profile = registered_profile(initialize.source_profile_sha256)
    except PhysicsError:
        raise GatewayError("PROFILE_MISMATCH") from None
    with assets.directory(scene_root) as root:
        with assets.local_file(root, "scene-package.json") as stream:
            raw = stream.read(assets.JSON_LIMIT + 1)
        if (
            len(raw) > assets.JSON_LIMIT
            or hashlib.sha256(raw).digest() != initialize.scene_sha256
            or scene_root.name != initialize.scene_sha256.hex()
        ):
            raise GatewayError("IMPORTED_SCENE_MISMATCH")
        manifest = assets.strict_json(raw)
        schema = json.loads(assets.SCHEMA.read_text())
        if (
            not Draft202012Validator(schema).is_valid(manifest)
            or manifest["source_kind"] != "AUTHORED"
        ):
            raise GatewayError("AUTHORED_SCENE_REQUIRED")
        entries = manifest["assets"]
        if (
            any(e["size_bytes"] > 128 * 1024**2 for e in entries)
            or sum(e["size_bytes"] for e in entries) > 256 * 1024**2
        ):
            raise GatewayError("IMPORTED_SCENE_LIMIT")
        assets.verify_cache(
            root,
            entries
            + [
                {
                    "path": "scene-package.json",
                    "size_bytes": len(raw),
                    "sha256": initialize.scene_sha256.hex(),
                }
            ],
        )
        recipe = next(
            (
                e
                for e in entries
                if e["path"] == manifest["physics_recipe_path"] and e["kind"] == "PHYSICS_RECIPE"
            ),
            None,
        )
        if recipe is None or recipe["size_bytes"] > MAX_FRAME_BYTES:
            raise GatewayError("PHYSICS_RECIPE_REQUIRED")
        with assets.local_file(root, recipe["path"]) as stream:
            static = stream.read(MAX_FRAME_BYTES + 1)
        if (
            static != initialize.static_scene_mjcf
            or hashlib.sha256(static).digest() != initialize.static_scene_sha256
            or recipe["sha256"] != initialize.static_scene_sha256.hex()
        ):
            raise GatewayError("STATIC_SCENE_MISMATCH")
    return profile


async def serve_native(
    bootstrap_fd: int,
    scene_root: Path,
    initialize,
    expected_sha256: bytes,
    on_ready,
    *,
    continuation_cuts=False,
    restore_cut=None,
):
    """Consume inherited credentials and serve exactly one initialized native world."""
    try:
        initialize = _decode_wire(canonical(initialize), wire.GatewayInitialize)
        validate_scene(scene_root, initialize, expected_sha256)
    except BaseException:
        os.close(bootstrap_fd)
        raise
    await serve_gateway(
        bootstrap_fd,
        initialize=initialize,
        on_ready=on_ready,
        continuation_cuts=continuation_cuts,
        restore_cut=restore_cut,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bootstrap-fd", required=True, type=int)
    parser.add_argument("--scene-root", required=True, type=Path)
    parser.add_argument("--initialize", required=True, type=Path)
    parser.add_argument("--configuration-sha256", required=True)
    parser.add_argument("--continuation-cuts", action="store_true")
    parser.add_argument("--restore-cut-sha256")
    args = parser.parse_args()
    os.umask(0o077)
    try:
        digest = bytes.fromhex(args.configuration_sha256)
        initialize = read_initialize(args.initialize, digest)

        def ready(boot_id, reply):
            print(
                json.dumps(
                    {
                        "schema_version": "engram.swarm-demo/native-ready.v1",
                        "gateway_boot_id": boot_id.hex(),
                        "reply": json_format.MessageToDict(
                            reply, always_print_fields_with_no_presence=True
                        ),
                    },
                    separators=(",", ":"),
                    allow_nan=False,
                ),
                flush=True,
            )

        asyncio.run(
            serve_native(
                args.bootstrap_fd,
                args.scene_root,
                initialize,
                digest,
                ready,
                continuation_cuts=args.continuation_cuts,
                restore_cut=None
                if args.restore_cut_sha256 is None
                else bytes.fromhex(args.restore_cut_sha256),
            )
        )
    except Exception:
        # No native/file/credential parser diagnostics enter public readiness.
        print('{"status":"BLOCKED","reason":"NATIVE_BOOTSTRAP_FAILED"}', flush=True)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
