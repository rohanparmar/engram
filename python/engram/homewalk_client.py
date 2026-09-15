"""One-shot native import transport; caller expectations never confer server scope."""

from dataclasses import dataclass
from http.client import HTTPConnection
from io import BufferedReader, RawIOBase
import math
import re
import socket
import time
from urllib.parse import urlsplit
from uuid import UUID

from engram.homewalk_demo import _decode_closed, decode_import_failure
from engram.homewalk_ingest import decode_verified_import_request, decode_verified_import_receipt
from engram.homewalk_source_import import (
    SourceImportContract,
    decode_source_import_request,
    decode_source_import_receipt,
    decode_personal_source_import_request,
    decode_personal_source_import_receipt,
)
from engram.homewalk_operations import _scope
from engram.v1.common_pb2 import Scope
from engram.v1.homewalk_demo_pb2 import HomewalkFailure, HomewalkImportReceipt
from engram.v1.homewalk_source_import_pb2 import HomewalkSourceImportReceipt


@dataclass(frozen=True, repr=False)
class VerifiedImportReceipt:
    original_wire: bytes

    @property
    def receipt(self) -> HomewalkImportReceipt:
        return HomewalkImportReceipt.FromString(self.original_wire)

    def __repr__(self) -> str:
        return "VerifiedImportReceipt(<redacted>)"


@dataclass(frozen=True, repr=False)
class SourceImportReceipt:
    original_wire: bytes

    @property
    def receipt(self) -> HomewalkSourceImportReceipt:
        return HomewalkSourceImportReceipt.FromString(self.original_wire)

    def __repr__(self) -> str:
        return "SourceImportReceipt(<redacted>)"


class ImportClientError(Exception):
    """Fixed diagnostics and optional typed failure; caller construction is not attestation."""

    code: str
    outcome_unknown: bool
    status: int | None
    _failure_wire: bytes | None

    def __init__(
        self,
        code: str,
        *,
        outcome_unknown: bool = False,
        status: int | None = None,
        failure_wire: bytes | None = None,
    ) -> None:
        super().__init__(code)
        self.code = code
        self.outcome_unknown = outcome_unknown
        self.status = status
        self._failure_wire = None if failure_wire is None else bytes(failure_wire)

    @property
    def failure(self) -> HomewalkFailure | None:
        """Fresh parsed scalars; transport attaches bytes only after contract/status validation."""
        return (
            None if self._failure_wire is None else HomewalkFailure.FromString(self._failure_wire)
        )


def _remaining(deadline):
    remaining = deadline - time.monotonic()
    if remaining <= 0:
        raise TimeoutError
    return remaining


class _DeadlineRead(RawIOBase):
    def __init__(self, sock, deadline):
        self.sock = sock
        self.deadline = deadline
        # Preserve makefile's ownership when HTTPConnection closes its reference.
        self.raw = sock.makefile("rb", buffering=0)

    def readable(self):
        return True

    def readinto(self, buffer):
        self.sock.settimeout(_remaining(self.deadline))
        size = self.raw.readinto(buffer)
        _remaining(self.deadline)
        return size

    def close(self):
        self.raw.close()
        super().close()


class _DeadlineSocket:
    def __init__(self, sock, deadline):
        self.sock = sock
        self.deadline = deadline

    def sendall(self, data):
        self.sock.settimeout(_remaining(self.deadline))
        self.sock.sendall(data)
        _remaining(self.deadline)

    def makefile(self, mode):
        if mode != "rb":
            raise ValueError
        return BufferedReader(_DeadlineRead(self.sock, self.deadline))

    def close(self):
        self.sock.close()


def _transport_arguments(api_base, capability, timeout_seconds):
    try:
        if not isinstance(api_base, str) or any(ord(c) <= 32 for c in api_base):
            raise ValueError
        url = urlsplit(api_base)
        if (
            url.scheme != "http"
            or url.hostname not in ("127.0.0.1", "::1", "localhost")
            or url.username is not None
            or url.password is not None
            or url.path
            or "?" in api_base
            or "#" in api_base
            or not re.fullmatch(
                r"(?:127\.0\.0\.1|localhost|\[::1\])(?::[0-9]+)?", url.netloc, re.IGNORECASE
            )
        ):
            raise ValueError
        port = 80 if url.port is None else url.port
        if not 1 <= port <= 65535 or url.netloc.endswith(":"):
            raise ValueError
        if not isinstance(capability, str) or not re.fullmatch(r"[\x21-\x7e]{32,256}", capability):
            raise ValueError
        if (
            isinstance(timeout_seconds, bool)
            or not isinstance(timeout_seconds, (int, float))
            or not math.isfinite(timeout_seconds)
            or timeout_seconds <= 0
            or timeout_seconds > 35
        ):
            raise ValueError
        return "127.0.0.1" if url.hostname == "localhost" else url.hostname, port
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None


def _source_api_version(contract):
    if not isinstance(contract, SourceImportContract):
        raise ImportClientError("INVALID_ARGUMENT")
    return contract.api_version


def _arguments(
    api_base, capability, command_bytes, expected_scope, timeout_seconds, source_contract=None
):
    host, port = _transport_arguments(api_base, capability, timeout_seconds)
    try:
        scope = Scope()
        scope.CopyFrom(expected_scope)
        scope = _decode_closed(scope.SerializeToString(deterministic=True), Scope)
        _scope(scope)
        decoder = {
            None: decode_verified_import_request,
            SourceImportContract.PARTICIPANT: decode_source_import_request,
            SourceImportContract.PERSONAL: decode_personal_source_import_request,
        }[source_contract]
        expected = decoder(command_bytes)
        return host, port, expected, scope
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None


def reconcile_verified_import(
    api_base: str,
    capability: str,
    idempotency_key: str,
    command_bytes: bytes,
    expected_scope: Scope,
    *,
    timeout_seconds: float = 35.0,
) -> VerifiedImportReceipt:
    if not isinstance(idempotency_key, str) or not re.fullmatch(
        r"[A-Za-z0-9._:-]{1,128}", idempotency_key
    ):
        raise ImportClientError("INVALID_ARGUMENT")
    return _exchange(
        api_base,
        capability,
        command_bytes,
        expected_scope,
        timeout_seconds,
        "POST",
        "/v2/homewalk/imports",
        idempotency_key,
    )


def get_verified_import(
    api_base: str,
    capability: str,
    import_id: str,
    command_bytes: bytes,
    expected_scope: Scope,
    *,
    timeout_seconds: float = 35.0,
) -> VerifiedImportReceipt:
    try:
        identity = UUID(import_id)
        if identity.version != 7 or str(identity) != import_id:
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    return _exchange(
        api_base,
        capability,
        command_bytes,
        expected_scope,
        timeout_seconds,
        "GET",
        "/v2/homewalk/imports/" + import_id,
        None,
        identity.bytes,
    )


def reconcile_source_import(
    api_base: str,
    capability: str,
    idempotency_key: str,
    command_bytes: bytes,
    expected_scope: Scope,
    *,
    timeout_seconds: float = 35.0,
) -> SourceImportReceipt:
    """Submit the explicit source-only command; this never fabricates review fields."""
    return _reconcile_source_import(
        api_base,
        capability,
        idempotency_key,
        command_bytes,
        expected_scope,
        timeout_seconds,
        SourceImportContract.PARTICIPANT,
    )


def reconcile_personal_source_import(
    api_base, capability, idempotency_key, command_bytes, expected_scope, *, timeout_seconds=35.0
) -> SourceImportReceipt:
    """Submit only the approved personal source-import/v2 wire to its explicit route."""
    return _reconcile_source_import(
        api_base,
        capability,
        idempotency_key,
        command_bytes,
        expected_scope,
        timeout_seconds,
        SourceImportContract.PERSONAL,
    )


def _reconcile_source_import(
    api_base, capability, idempotency_key, command_bytes, expected_scope, timeout_seconds, contract
):
    if not isinstance(idempotency_key, str) or not re.fullmatch(
        r"[A-Za-z0-9._:-]{1,128}", idempotency_key
    ):
        raise ImportClientError("INVALID_ARGUMENT")
    return _exchange(
        api_base,
        capability,
        command_bytes,
        expected_scope,
        timeout_seconds,
        "POST",
        f"/{contract.api_version}/homewalk/source-imports",
        idempotency_key,
        source_contract=contract,
    )


def get_source_import(
    api_base: str,
    capability: str,
    import_id: str,
    command_bytes: bytes,
    expected_scope: Scope,
    *,
    timeout_seconds: float = 35.0,
) -> SourceImportReceipt:
    """Read correlated source-only receipt metadata, never present evidence permission."""
    return _get_source_import(
        api_base,
        capability,
        import_id,
        command_bytes,
        expected_scope,
        timeout_seconds,
        SourceImportContract.PARTICIPANT,
    )


def get_personal_source_import(
    api_base, capability, import_id, command_bytes, expected_scope, *, timeout_seconds=35.0
) -> SourceImportReceipt:
    """Read only a correlated personal v2 receipt; metadata grants no later access."""
    return _get_source_import(
        api_base,
        capability,
        import_id,
        command_bytes,
        expected_scope,
        timeout_seconds,
        SourceImportContract.PERSONAL,
    )


def _get_source_import(
    api_base, capability, import_id, command_bytes, expected_scope, timeout_seconds, contract
):
    try:
        identity = UUID(import_id)
        if identity.version != 7 or str(identity) != import_id:
            raise ValueError
    except Exception:
        raise ImportClientError("INVALID_ARGUMENT") from None
    return _exchange(
        api_base,
        capability,
        command_bytes,
        expected_scope,
        timeout_seconds,
        "GET",
        f"/{contract.api_version}/homewalk/source-imports/" + import_id,
        None,
        identity.bytes,
        source_contract=contract,
    )


def _response_wire(
    response, method, allowed_statuses, media_type, maximum, vary, *, empty_error_bodies=False
):
    def one(name):
        values = response.headers.get_all(name, [])
        if len(values) != 1:
            raise ValueError
        return values[0]

    if response.status not in allowed_statuses:
        raise ValueError
    if one("Cache-Control") != "no-store" or one("Vary") != vary:
        raise ValueError
    if response.headers.get_all("Content-Encoding"):
        raise ValueError
    lengths = response.headers.get_all("Content-Length", [])
    transfers = response.headers.get_all("Transfer-Encoding", [])
    if len(lengths) > 1 or len(transfers) > 1 or (lengths and transfers):
        raise ValueError
    if transfers and transfers[0].strip().lower() != "chunked":
        raise ValueError
    if transfers:
        # CPython's detector lowercases but does not trim legal trailing OWS.
        # Select its existing dechunker after validating the singleton coding.
        response.chunked = True
        response.chunk_left = None
    limit = maximum if response.status == 200 else 1024
    empty_failure = empty_error_bodies and response.status != 200
    if empty_failure:
        if response.headers.get_all("Content-Type"):
            raise ValueError
    elif not (response.status == 404 and method == "GET") and one("Content-Type") != (
        media_type if response.status == 200 else "application/x-protobuf"
    ):
        raise ValueError
    length = None
    if lengths:
        text = lengths[0].strip()
        if not re.fullmatch(r"[0-9]+", text) or len(text.lstrip("0")) > len(str(limit)):
            raise ValueError
        length = int(text.lstrip("0") or "0")
        if length > limit:
            raise ValueError
    # HTTPResponse owns dechunking and close-delimited EOF handling. The same
    # raw-read deadline covers headers, chunk framing and the bounded body.
    wire = response.read(limit + 1)
    if len(wire) > limit or (length is not None and len(wire) != length):
        raise ValueError
    if response.status == 404 and method == "GET":
        if wire:
            raise ValueError
        raise ImportClientError("NOT_VISIBLE", status=404)
    if response.status == 200:
        return wire
    if empty_failure:
        if wire:
            raise ValueError
        raise ImportClientError(
            "REMOTE_FAILURE",
            status=response.status,
            outcome_unknown=method == "POST" and response.status in (408, 503),
        )
    failure = decode_import_failure(wire)
    from engram.v1 import homewalk_demo_pb2 as p

    allowed = {
        400: (
            p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,
            p.HOMEWALK_FAILURE_REASON_UNSUPPORTED_CONTRACT,
        ),
        403: (p.HOMEWALK_FAILURE_REASON_UNTRUSTED_SOURCE,),
        409: (p.HOMEWALK_FAILURE_REASON_DIGEST_CONFLICT,),
        408: (p.HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE,),
        503: (p.HOMEWALK_FAILURE_REASON_RUNTIME_UNAVAILABLE,),
        413: (p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,),
        415: (p.HOMEWALK_FAILURE_REASON_INVALID_ARGUMENT,),
    }
    if failure.reason not in allowed.get(response.status, ()) or failure.retryable != (
        response.status in (408, 503)
    ):
        raise ValueError
    raise ImportClientError(
        "REMOTE_FAILURE",
        status=response.status,
        outcome_unknown=method == "POST" and response.status in (408, 503),
        failure_wire=wire,
    )


def _response(response, method, expected, scope, import_id, source_contract=None):
    allowed = (
        (200, 400, 403, 404, 408, 503)
        if method == "GET"
        else (200, 400, 403, 408, 409, 413, 415, 503)
    )
    wire = _response_wire(
        response, method, allowed, "application/x-protobuf", 1_048_576, "X-Engram-Import-Capability"
    )
    decoder = {
        None: decode_verified_import_receipt,
        SourceImportContract.PARTICIPANT: decode_source_import_receipt,
        SourceImportContract.PERSONAL: decode_personal_source_import_receipt,
    }[source_contract]
    receipt = decoder(wire, expected, scope)
    if import_id is not None and receipt.import_id != import_id:
        raise ValueError
    return SourceImportReceipt(wire) if source_contract is not None else VerifiedImportReceipt(wire)


def _exchange(
    api_base,
    capability,
    command_bytes,
    expected_scope,
    timeout_seconds,
    method,
    path,
    key,
    import_id=None,
    *,
    source_contract=None,
):
    host, port, expected, scope = _arguments(
        api_base, capability, command_bytes, expected_scope, timeout_seconds, source_contract
    )
    headers = {
        "Content-Type": "application/x-protobuf",
        "Accept": "application/x-protobuf",
        "X-Engram-Homewalk-Contract": source_contract.value
        if source_contract is not None
        else "engram.homewalk-import/v2",
        "X-Engram-Import-Capability": capability,
    }
    if key is not None:
        headers["Idempotency-Key"] = key
    return _send_request(
        host,
        port,
        timeout_seconds,
        method,
        path,
        headers,
        command_bytes if method == "POST" else None,
        lambda response: _response(response, method, expected, scope, import_id, source_contract),
    )


def _send_request(host, port, timeout_seconds, method, path, headers, body, read_response):
    connection = HTTPConnection(host, port, timeout=timeout_seconds)
    status = None
    dispatched = False
    deadline = time.monotonic() + timeout_seconds
    sock = None
    try:
        sock = socket.socket(
            socket.AF_INET6 if host == "::1" else socket.AF_INET, socket.SOCK_STREAM
        )
        sock.settimeout(_remaining(deadline))
        sock.connect((host, port))
        connection.sock = _DeadlineSocket(sock, deadline)
        dispatched = method == "POST"
        connection.request(method, path, body, headers)
        response = connection.getresponse()
        status = response.status
        with response:
            result = read_response(response)
            _remaining(deadline)
            return result
    except ImportClientError:
        raise
    except TimeoutError:
        raise ImportClientError("TIMEOUT", status=status, outcome_unknown=dispatched) from None
    except OSError:
        raise ImportClientError(
            "NETWORK_ERROR", status=status, outcome_unknown=dispatched
        ) from None
    except Exception:
        raise ImportClientError(
            "INVALID_RESPONSE", status=status, outcome_unknown=dispatched
        ) from None
    finally:
        connection.close()
        if sock is not None:
            sock.close()
