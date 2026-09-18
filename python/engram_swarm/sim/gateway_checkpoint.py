"""Private bounded native cuts and immutable, fsynced local artifact storage."""

from __future__ import annotations

import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import secrets
import stat
import struct
import zlib

import mujoco
import numpy

MAX_CUT_BYTES = 64 * 1024 * 1024
MAX_EVIDENCE_BYTES = 1024 * 1024


def canonical_json(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def private_directory(path: Path) -> None:
    path.mkdir(mode=0o700, exist_ok=True)
    info = path.lstat()
    if not (
        stat.S_ISDIR(info.st_mode)
        and info.st_uid == os.geteuid()
        and stat.S_IMODE(info.st_mode) == 0o700
    ):
        raise OSError("PRIVATE_ARTIFACT_DIRECTORY_REQUIRED")


def read_cas(directory: Path, digest: bytes, suffix: str, limit: int) -> bytes:
    if len(digest) != 32:
        raise OSError("INVALID_ARTIFACT_DIGEST")
    private_directory(directory)
    directory_fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fd = os.open(digest.hex() + suffix, os.O_RDONLY | os.O_NOFOLLOW, dir_fd=directory_fd)
        with os.fdopen(fd, "rb") as stream:
            info = os.fstat(stream.fileno())
            if not (
                stat.S_ISREG(info.st_mode)
                and info.st_uid == os.geteuid()
                and stat.S_IMODE(info.st_mode) == 0o600
                and 0 < info.st_size <= limit
            ):
                raise OSError("INVALID_ARTIFACT_FILE")
            data = stream.read(limit + 1)
        if not 0 < len(data) <= limit or hashlib.sha256(data).digest() != digest:
            raise OSError("ARTIFACT_HASH_MISMATCH")
        return data
    finally:
        os.close(directory_fd)


def atomic_cas(directory: Path, data: bytes, suffix: str, limit: int) -> bytes:
    if not 0 < len(data) <= limit:
        raise OSError("ARTIFACT_SIZE")
    private_directory(directory)
    digest = hashlib.sha256(data).digest()
    name, temporary = digest.hex() + suffix, ".pending-" + secrets.token_hex(16)
    directory_fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        fd = os.open(
            temporary,
            os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
            0o600,
            dir_fd=directory_fd,
        )
        try:
            with os.fdopen(fd, "wb") as stream:
                stream.write(data)
                stream.flush()
                os.fsync(stream.fileno())
            try:
                # link publishes atomically without replacing an existing CAS object.
                os.link(temporary, name, src_dir_fd=directory_fd, dst_dir_fd=directory_fd)
            except FileExistsError:
                if read_cas(directory, digest, suffix, limit) != data:
                    raise OSError("ARTIFACT_CONTENT_CHANGED") from None
        finally:
            os.unlink(temporary, dir_fd=directory_fd)
        os.fsync(directory_fd)
    finally:
        os.close(directory_fd)
    # Persist the CAS directory's own creation before returning its content address.
    parent_fd = os.open(directory.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        os.fsync(parent_fd)
    finally:
        os.close(parent_fd)
    return digest


def implementation_identity() -> dict:
    directory = Path(__file__).parent
    paths = [
        directory / name
        for name in (
            "world.py",
            "proximity.py",
            "controllers.py",
            "profiles.py",
            "native_material.py",
            "manipulation_observations.py",
            "gateway_manipulation.py",
            "gateway_carrier.py",
            "construction.py",
            "gateway_wire.py",
            "gateway_state.py",
            "gateway_presentation.py",
            "gateway_generation.py",
            "gateway_checkpoint.py",
            "gateway_continuation.py",
            "gateway_restore.py",
            "transport.py",
        )
    ]
    paths.extend(
        (
            directory.parent / "contracts.py",
            directory / "mechanisms.py",
            directory.parent / "controllers/manipulation.py",
            directory.parent / "controllers/battery_service.py",
            directory / "batteries.py",
            directory.parent / "controllers/carrier.py",
            directory / "energy.py",
            directory / "chargers.py",
            directory.parent / "controllers/docking.py",
        )
    )
    sources = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}
    sources["controllers/transport.py"] = hashlib.sha256(
        (directory.parent / "controllers/transport.py").read_bytes()
    ).hexdigest()
    return {
        "source_sha256": sources,
        "source_set_sha256": hashlib.sha256(canonical_json(sources)).hexdigest(),
        "python": platform.python_version(),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "numpy": numpy.__version__,
        "mujoco": mujoco.__version__,
    }


def encode_cut(native, gateway: dict, implementation: dict, *, compressed=False) -> bytes:
    state, model = native.integration_state_le_f64, native.model_mjb
    if len(state) != native.state_count * 8:
        raise ValueError("STATE_SIZE")
    manifest = canonical_json(
        {
            "schema_version": "engram.swarm-demo/native-cut.v1",
            "world": json.loads(native.metadata_json),
            "gateway": gateway,
            "implementation": implementation,
            "implementation_sha256": hashlib.sha256(canonical_json(implementation)).hexdigest(),
            "model_mjb_sha256": hashlib.sha256(model).hexdigest(),
            "integration_state_sha256": hashlib.sha256(state).hexdigest(),
            "integration_state_spec": native.state_spec,
            "integration_state_count": native.state_count,
            "integration_state_encoding": "little-endian-ieee754-float64-finite",
            "numeric_policy": "JSON finite numbers only; no NaN or Infinity",
        }
    )
    result = b"EGSWCUT1" + struct.pack("!QQQ", len(manifest), len(model), len(state))
    result += manifest + model + state
    if len(result) > MAX_CUT_BYTES:
        raise ValueError("CUT_SIZE")
    if compressed:
        # Versioned storage envelope; the decoded legacy cut remains byte exact.
        result = (
            b"EGSWGZ02"
            + struct.pack("!Q", len(result))
            + hashlib.sha256(result).digest()
            + gzip.compress(result, compresslevel=6, mtime=0)
        )
        if len(result) > MAX_CUT_BYTES:
            raise ValueError("CUT_SIZE")
    return result


def read_cut(directory: Path, digest: bytes) -> bytes:
    """Verify stored identity and bounded legacy export or frozen continuation."""
    stored = read_cas(directory, digest, ".bin", MAX_CUT_BYTES)
    raw = stored
    if stored[:8] == b"EGSWGZ02":
        if len(stored) <= 48:
            raise OSError("INVALID_CUT_ENCODING")
        expected = struct.unpack("!Q", stored[8:16])[0]
        if not 32 <= expected <= MAX_CUT_BYTES:
            raise OSError("CUT_SIZE")
        decoder = zlib.decompressobj(wbits=31)
        try:
            raw = decoder.decompress(stored[48:], expected + 1)
        except zlib.error:
            raise OSError("INVALID_CUT_ENCODING") from None
        if (
            len(raw) != expected
            or not decoder.eof
            or decoder.unused_data
            or decoder.unconsumed_tail
            or hashlib.sha256(raw).digest() != stored[16:48]
        ):
            raise OSError("INVALID_CUT_ENCODING")
    if len(raw) >= 24 and raw[:8] == b"EGSWFR01":
        if 24 + sum(struct.unpack("!QQ", raw[8:24])) != len(raw):
            raise OSError("INVALID_CUT_ENCODING")
        return raw
    if len(raw) < 32 or raw[:8] != b"EGSWCUT1":
        raise OSError("INVALID_CUT_ENCODING")
    if 32 + sum(struct.unpack("!QQQ", raw[8:32])) != len(raw):
        raise OSError("INVALID_CUT_ENCODING")
    return raw
