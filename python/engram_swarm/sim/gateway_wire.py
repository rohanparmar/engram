"""Private, role-authenticated protobuf framing for the native swarm host."""

from __future__ import annotations

import hmac
from pathlib import Path
import secrets
import socket
import struct
import sys
import time
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import ContractError, MAX_FRAME_BYTES, NAME, _decode_wire, _uuid

VERSION = "engram.swarm-demo/gateway.v1"
DOMAIN = VERSION.encode() + b"\0"
ADAPTER = "engram-sim/mujoco-swarm-v1"


class GatewayError(ValueError):
    """Fixed diagnostic; no payload, path, key or private state is echoed."""


def uuid7() -> UUID:
    """UUIDv7 with millisecond audit time and cryptographically random tail."""
    value = (time.time_ns() // 1_000_000) << 80
    value |= 7 << 76 | secrets.randbits(12) << 64 | 2 << 62 | secrets.randbits(62)
    return UUID(int=value)


def canonical(message) -> bytes:
    return message.SerializeToString(deterministic=True)


def authenticated_bytes(frame, secret: bytes) -> bytes:
    unsigned = wire.GatewayFrame()
    unsigned.CopyFrom(frame)
    unsigned.ClearField("authentication_tag")
    unsigned.authentication_tag = hmac.digest(secret, DOMAIN + canonical(unsigned), "sha256")
    encoded = canonical(unsigned)
    if not 0 < len(encoded) <= MAX_FRAME_BYTES:
        raise GatewayError("FRAME_SIZE")
    return struct.pack("!I", len(encoded)) + encoded


def decode_authenticated(payload: bytes, secret: bytes):
    try:
        frame = _decode_wire(payload, wire.GatewayFrame)
        _uuid(frame.request_id)
        if frame.gateway_boot_id:
            _uuid(frame.gateway_boot_id)
        if (
            frame.schema_version != VERSION
            or NAME.fullmatch(frame.credential_name) is None
            or not frame.sequence
            or len(frame.authentication_tag) != 32
            or frame.WhichOneof("payload") is None
        ):
            raise GatewayError("INVALID_FRAME")
        supplied = bytes(frame.authentication_tag)
        unsigned = wire.GatewayFrame()
        unsigned.CopyFrom(frame)
        unsigned.ClearField("authentication_tag")
        expected = hmac.digest(secret, DOMAIN + canonical(unsigned), "sha256")
        if not hmac.compare_digest(supplied, expected):
            raise GatewayError("AUTHENTICATION_FAILED")
        return frame
    except (ContractError, ValueError, TypeError):
        raise GatewayError("INVALID_FRAME") from None


def peer_uid(connection) -> int:
    """Kernel credentials, before processing a role credential or any frame."""
    if sys.platform == "darwin":
        # macOS SDK sys/un.h SOL_LOCAL=0, LOCAL_PEERCRED=1; sys/ucred.h xucred v0.
        raw = connection.getsockopt(0, socket.LOCAL_PEERCRED, 76)
        version, uid = struct.unpack_from("=II", raw)
        if len(raw) != 76 or version != 0:
            raise GatewayError("PEER_CREDENTIAL_VERSION")
        return uid
    if sys.platform.startswith("linux"):
        raw = connection.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12)
        return struct.unpack("=iii", raw)[1]
    raise GatewayError("UNSUPPORTED_PEER_CREDENTIALS")


def receive(connection, *, timeout=5):
    deadline = time.monotonic() + timeout

    def exact(size):
        result = bytearray()
        while len(result) < size:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise GatewayError("READ_TIMEOUT")
            connection.settimeout(remaining)
            chunk = connection.recv(size - len(result))
            if not chunk:
                raise GatewayError("CONNECTION_CLOSED")
            result.extend(chunk)
        return bytes(result)

    size = struct.unpack("!I", exact(4))[0]
    if not 0 < size <= MAX_FRAME_BYTES:
        raise GatewayError("FRAME_SIZE")
    return exact(size)


class GatewayClient:
    """Bounded local client; credentials belong to the trusted calling process."""

    def __init__(self, socket_path: str | Path, credential_name: str, secret: bytes):
        if NAME.fullmatch(credential_name) is None or len(secret) != 32:
            raise GatewayError("INVALID_CREDENTIAL")
        self.name, self.secret = credential_name, secret
        self.sequence = 0
        self.boot_id = self.session_nonce = b""
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.socket.settimeout(5)
        try:
            self.socket.connect(str(socket_path))
            nonce = secrets.token_bytes(32)
            self.hello = self.request("hello", wire.GatewayHello(client_nonce=nonce))
            if (
                self.hello.WhichOneof("result") != "hello"
                or self.hello.hello.client_nonce != nonce
                or self.hello.hello.adapter_id != ADAPTER
            ):
                raise GatewayError("HELLO_REJECTED")
        except Exception:
            self.socket.close()
            raise

    def frame(self, operation: str, message, *, request_id: bytes | None = None):
        """Build the next request; caller may send once and lose its response."""
        self.sequence += 1
        frame = wire.GatewayFrame(
            schema_version=VERSION,
            credential_name=self.name,
            sequence=self.sequence,
            request_id=request_id or uuid7().bytes,
            gateway_boot_id=self.boot_id,
            session_nonce=self.session_nonce,
        )
        getattr(frame, operation).CopyFrom(message)
        return frame

    def request(self, operation: str, message, *, request_id: bytes | None = None):
        frame = self.frame(operation, message, request_id=request_id)
        self.socket.sendall(authenticated_bytes(frame, self.secret))
        response = decode_authenticated(
            receive(self.socket, timeout=30 if operation == "initialize" else 5), self.secret
        )
        if (
            response.WhichOneof("payload") != "reply"
            or response.reply.WhichOneof("result") is None
            or response.credential_name != self.name
            or response.sequence != frame.sequence
            or response.request_id != frame.request_id
            or len(response.gateway_boot_id) != 16
            or len(response.session_nonce) != 32
            or (self.boot_id and response.gateway_boot_id != self.boot_id)
            or (self.session_nonce and response.session_nonce != self.session_nonce)
        ):
            self.close()
            raise GatewayError("RESPONSE_SCOPE")
        self.boot_id, self.session_nonce = response.gateway_boot_id, response.session_nonce
        return response.reply

    def close(self):
        self.socket.close()

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        self.close()
