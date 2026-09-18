"""Opt-in native host entry point; one authenticated local transport, one World."""

from __future__ import annotations

import argparse
import asyncio
import json
import os
from pathlib import Path
import secrets
import select
import signal
import stat
import struct
import time
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import MAX_FRAME_BYTES, NAME, _decode_wire

from .gateway_state import NativeOwner
from .gateway_wire import (
    ADAPTER,
    VERSION,
    GatewayClient,
    GatewayError,
    authenticated_bytes,
    decode_authenticated,
    peer_uid,
    uuid7,
)

__all__ = ["GatewayClient", "GatewayError", "serve_gateway", "uuid7"]


def _bootstrap(fd: int) -> tuple[Path, dict]:
    deadline = time.monotonic() + 3
    payload = bytearray()
    try:
        while True:
            timeout = deadline - time.monotonic()
            if timeout <= 0 or not select.select([fd], [], [], timeout)[0]:
                raise GatewayError("BOOTSTRAP_TIMEOUT")
            chunk = os.read(fd, 65537 - len(payload))
            if not chunk:
                break
            payload.extend(chunk)
            if len(payload) > 65536:
                raise GatewayError("BOOTSTRAP_SIZE")
    finally:
        os.close(fd)

    def unique_pairs(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise GatewayError("BOOTSTRAP_DUPLICATE")
            result[key] = value
        return result

    document = json.loads(payload, object_pairs_hook=unique_pairs)
    if (
        set(document) != {"schema_version", "private_dir", "credentials"}
        or document["schema_version"] != "engram.swarm-demo/gateway-bootstrap.v1"
    ):
        raise GatewayError("BOOTSTRAP_SCHEMA")
    directory = Path(document["private_dir"])
    info = directory.lstat()
    if (
        not directory.is_absolute()
        or directory.resolve() != directory
        or not stat.S_ISDIR(info.st_mode)
        or info.st_uid != os.geteuid()
        or stat.S_IMODE(info.st_mode) != 0o700
    ):
        raise GatewayError("PRIVATE_DIRECTORY_REQUIRED")
    credentials = {}
    actor_ids, keys = set(), set()
    if not isinstance(document["credentials"], list) or not 1 <= len(document["credentials"]) <= 8:
        raise GatewayError("CREDENTIAL_BOUND")
    for item in document["credentials"]:
        if set(item) != {"name", "role", "actor_id", "secret_hex"}:
            raise GatewayError("CREDENTIAL_SCHEMA")
        name = item["name"]
        actor = UUID(item["actor_id"])
        secret = bytes.fromhex(item["secret_hex"])
        if (
            NAME.fullmatch(name) is None
            or name in credentials
            or item["role"] not in {"OPERATOR", "DRIVER", "PRESENTATION"}
            or actor.version != 7
            or actor in actor_ids
            or secret in keys
            or len(secret) != 32
        ):
            raise GatewayError("CREDENTIAL_SCOPE")
        credentials[name] = (item["role"], actor.bytes, secret)
        actor_ids.add(actor)
        keys.add(secret)
    return directory, credentials


class _Server:
    def __init__(
        self, directory: Path, credentials: dict, *, continuation_cuts=False, restore=None
    ):
        self.directory, self.credentials = directory, credentials
        self.boot_id = uuid7().bytes
        self.origin = time.monotonic_ns()
        self.sessions = 0
        self.stopping = asyncio.Event()
        self.owner = NativeOwner(
            directory,
            self.boot_id,
            self.clock,
            continuation_cuts=continuation_cuts,
            restore=restore,
        )

    def clock(self) -> int:
        return time.monotonic_ns() - self.origin

    async def read(self, reader):
        async with asyncio.timeout(3):
            size = struct.unpack("!I", await reader.readexactly(4))[0]
            if not 0 < size <= MAX_FRAME_BYTES:
                raise GatewayError("FRAME_SIZE")
            return await reader.readexactly(size)

    async def send(self, writer, request, session, secret, reply):
        response = wire.GatewayFrame(
            schema_version=VERSION,
            credential_name=request.credential_name,
            sequence=request.sequence,
            request_id=request.request_id,
            gateway_boot_id=self.boot_id,
            session_nonce=session,
            reply=reply,
        )
        writer.write(authenticated_bytes(response, secret))
        async with asyncio.timeout(1):
            await writer.drain()

    async def connection(self, reader, writer):
        if self.sessions >= 16:
            writer.close()
            return
        self.sessions += 1
        try:
            if peer_uid(writer.get_extra_info("socket")) != os.geteuid():
                raise GatewayError("PEER_UID_DENIED")
            payload = await self.read(reader)
            untrusted = _decode_wire(payload, wire.GatewayFrame)
            identity = self.credentials.get(untrusted.credential_name)
            if identity is None:
                raise GatewayError("CREDENTIAL_DENIED")
            role, actor, secret = identity
            request = decode_authenticated(payload, secret)
            if (
                request.sequence != 1
                or request.gateway_boot_id
                or request.session_nonce
                or request.WhichOneof("payload") != "hello"
                or len(request.hello.client_nonce) != 32
            ):
                raise GatewayError("HELLO_REQUIRED")
            session = secrets.token_bytes(32)
            reply = wire.GatewayReply(
                gateway_monotonic_ns=self.clock(),
                hello=wire.GatewayHelloReply(
                    client_nonce=request.hello.client_nonce,
                    adapter_id=ADAPTER,
                    initialized=bool(self.owner.configuration_sha256),
                    configuration_sha256=self.owner.configuration_sha256,
                ),
            )
            await self.send(writer, request, session, secret, reply)
            sequence = 1
            while not self.stopping.is_set():
                request = decode_authenticated(await self.read(reader), secret)
                if (
                    request.sequence != sequence + 1
                    or request.credential_name != untrusted.credential_name
                    or request.gateway_boot_id != self.boot_id
                    or request.session_nonce != session
                    or request.WhichOneof("payload") in {"hello", "reply"}
                ):
                    raise GatewayError("SESSION_SCOPE")
                sequence = request.sequence
                # Cold CAD validation and native model compilation are bounded
                # startup work, separate from dispatch/observation deadlines.
                timeout = 30 if request.WhichOneof("payload") == "initialize" else 3
                async with asyncio.timeout(timeout):
                    reply = await asyncio.wrap_future(self.owner.submit(role, actor, request))
                await self.send(writer, request, session, secret, reply)
        except (ValueError, OSError, asyncio.IncompleteReadError, TimeoutError):
            pass
        finally:
            self.sessions -= 1
            writer.close()
            try:
                async with asyncio.timeout(1):
                    await writer.wait_closed()
            except (OSError, TimeoutError):
                pass

    async def monitor(self):
        while self.owner.thread.is_alive():
            await asyncio.sleep(0.02)
        self.stopping.set()

    async def run(self, on_ready=None):
        path = self.directory / "gateway.sock"
        # Never unlink an unknown socket: the launcher owns stale-path cleanup.
        if path.exists() or path.is_symlink():
            raise GatewayError("SOCKET_PATH_EXISTS")
        server = await asyncio.start_unix_server(
            self.connection, path=path, limit=MAX_FRAME_BYTES + 4
        )
        os.chmod(path, 0o600)
        loop = asyncio.get_running_loop()
        for signum in (signal.SIGINT, signal.SIGTERM):
            loop.add_signal_handler(signum, self.stopping.set)
        monitor = asyncio.create_task(self.monitor())
        try:
            async with server:
                if on_ready is not None:
                    on_ready()
                await self.stopping.wait()
        finally:
            server.close()
            await server.wait_closed()
            self.owner.close()
            monitor.cancel()
            path.unlink()


async def serve_gateway(
    bootstrap_fd: int, *, initialize=None, on_ready=None, continuation_cuts=False, restore_cut=None
):
    """Serve the existing host using private inherited setup, optionally initialized.

    The synchronous callback receives actual boot bytes and the original native
    initialization reply only after socket bind. It grants no command authority.
    """
    directory, credentials = _bootstrap(bootstrap_fd)
    path = directory / "gateway.sock"
    if path.exists() or path.is_symlink():
        raise GatewayError("SOCKET_PATH_EXISTS")
    if initialize is not None:
        initialize = _decode_wire(
            initialize.SerializeToString(deterministic=True), wire.GatewayInitialize
        )
        operators = [actor for role, actor, _ in credentials.values() if role == "OPERATOR"]
        if len(operators) != 1:
            raise GatewayError("ONE_BOOTSTRAP_OPERATOR_REQUIRED")
    if restore_cut is not None and (initialize is None or continuation_cuts):
        raise GatewayError("RESTORE_CONFIGURATION_REQUIRED")
    host = _Server(
        directory,
        credentials,
        continuation_cuts=continuation_cuts,
        restore=None if restore_cut is None else (initialize, restore_cut),
    )
    try:
        reply = None
        if initialize is not None:
            request = wire.GatewayFrame(request_id=uuid7().bytes, initialize=initialize)
            async with asyncio.timeout(30):
                reply = await asyncio.wrap_future(
                    host.owner.submit("OPERATOR", operators[0], request)
                )
            if reply.WhichOneof("result") != "ready":
                raise GatewayError(reply.error.reason or "INITIALIZATION_FAILED")
        await host.run(None if on_ready is None else lambda: on_ready(host.boot_id, reply))
    finally:
        host.owner.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bootstrap-fd", required=True, type=int)
    parser.add_argument("--continuation-cuts", action="store_true")
    parser.add_argument("--restore-cut-sha256")
    parser.add_argument("--restore-initialize", type=Path)
    parser.add_argument("--configuration-sha256")
    args = parser.parse_args()
    os.umask(0o077)
    try:
        initialize, digest = None, None
        if any((args.restore_cut_sha256, args.restore_initialize, args.configuration_sha256)):
            if not all(
                (args.restore_cut_sha256, args.restore_initialize, args.configuration_sha256)
            ):
                raise GatewayError("RESTORE_CONFIGURATION_REQUIRED")
            from .bootstrap import read_initialize

            initialize = read_initialize(
                args.restore_initialize, bytes.fromhex(args.configuration_sha256)
            )
            digest = bytes.fromhex(args.restore_cut_sha256)
        asyncio.run(
            serve_gateway(
                args.bootstrap_fd,
                initialize=initialize,
                continuation_cuts=args.continuation_cuts,
                restore_cut=digest,
            )
        )
    except Exception:
        # Bootstrap/native/private diagnostics must not leak into caller/model logs.
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
