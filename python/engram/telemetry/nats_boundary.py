"""Raw NATS header validation before nats-py normalizes an HMSG block."""

from __future__ import annotations

from enum import StrEnum
from typing import override

from nats.aio.client import Client as NatsClient

from .conventions import MAX_PROPAGATION_BYTES
from .propagation import PropagationError, TRACEPARENT, TRACESTATE, extract_nats_headers

_NATS_HEADER_PREFIX = b"NATS/1.0\r\n"
_NATS_HEADER_SUFFIX = b"\r\n\r\n"
_HEADER_SEPARATOR = b": "
_MAX_RAW_HEADER_BYTES = (
    len(_NATS_HEADER_PREFIX)
    + MAX_PROPAGATION_BYTES
    + len(_HEADER_SEPARATOR)
    + len(_NATS_HEADER_SUFFIX)
)


class NatsHeaderRejection(StrEnum):
    """Value-free reasons retained after a hostile raw header is discarded."""

    MISSING = "MISSING"
    MALFORMED = "MALFORMED"
    DUPLICATE = "DUPLICATE"
    NON_CANONICAL = "NON_CANONICAL"
    FORBIDDEN = "FORBIDDEN"
    INVALID_TEXT = "INVALID_TEXT"
    INVALID_TRACE_CONTEXT = "INVALID_TRACE_CONTEXT"
    BUDGET_EXCEEDED = "BUDGET_EXCEEDED"


class RawValidatedNatsHeaders(dict[str, str]):
    """Canonical headers or one safe rejection reason, never rejected bytes."""

    __slots__ = ("rejection",)

    def __init__(
        self,
        values: dict[str, str] | None = None,
        *,
        rejection: NatsHeaderRejection | None = None,
    ) -> None:
        super().__init__(values or {})
        self.rejection = rejection


class StrictNatsClient(NatsClient):
    """Core-NATS client that validates private hello headers before collapse."""

    @override
    async def _process_headers(  # pyright: ignore[reportIncompatibleMethodOverride]
        self, headers: bytes | None
    ) -> RawValidatedNatsHeaders:
        # This private hook is intentional and bound to the exact nats-py pin.
        # Raising would terminate nats-py's reader loop, so rejection is carried
        # value-free to the private consumer on an ordinary delivered message.
        return validate_raw_nats_headers(headers)


def validate_raw_nats_headers(headers: bytes | None) -> RawValidatedNatsHeaders:
    """Validate one complete raw core-NATS HMSG header block."""

    if not headers:
        return _rejected(NatsHeaderRejection.MISSING)
    if len(headers) > _MAX_RAW_HEADER_BYTES:
        return _rejected(NatsHeaderRejection.BUDGET_EXCEEDED)
    if not headers.startswith(_NATS_HEADER_PREFIX) or not headers.endswith(
        _NATS_HEADER_SUFFIX
    ):
        return _rejected(NatsHeaderRejection.MALFORMED)

    body = headers[len(_NATS_HEADER_PREFIX) : -len(_NATS_HEADER_SUFFIX)]
    if not body:
        return _rejected(NatsHeaderRejection.MISSING)

    raw_pairs: list[tuple[bytes, bytes]] = []
    for line in body.split(b"\r\n"):
        if not line or line.count(_HEADER_SEPARATOR) != 1:
            return _rejected(NatsHeaderRejection.MALFORMED)
        name, value = line.split(_HEADER_SEPARATOR, maxsplit=1)
        if not name or not value:
            return _rejected(NatsHeaderRejection.INVALID_TEXT)
        if not all(0x21 <= byte <= 0x7E for byte in name) or not all(
            0x20 <= byte <= 0x7E for byte in value
        ):
            return _rejected(NatsHeaderRejection.INVALID_TEXT)
        raw_pairs.append((name, value))

    lowered_names = [name.lower() for name, _ in raw_pairs]
    if len(set(lowered_names)) != len(lowered_names):
        return _rejected(NatsHeaderRejection.DUPLICATE)

    normalized: dict[str, str] = {}
    for (name, value), lowered in zip(raw_pairs, lowered_names, strict=True):
        if lowered == TRACESTATE.encode("ascii"):
            return _rejected(NatsHeaderRejection.FORBIDDEN)
        if lowered != TRACEPARENT.encode("ascii") or name != lowered:
            return _rejected(NatsHeaderRejection.NON_CANONICAL)
        normalized[TRACEPARENT] = value.decode("ascii")

    if TRACEPARENT not in normalized:
        return _rejected(NatsHeaderRejection.MISSING)
    if sum(len(key) + len(value) for key, value in normalized.items()) > MAX_PROPAGATION_BYTES:
        return _rejected(NatsHeaderRejection.BUDGET_EXCEEDED)
    try:
        extract_nats_headers(normalized)
    except PropagationError:
        return _rejected(NatsHeaderRejection.INVALID_TRACE_CONTEXT)
    return RawValidatedNatsHeaders(normalized)


def _rejected(reason: NatsHeaderRejection) -> RawValidatedNatsHeaders:
    return RawValidatedNatsHeaders(rejection=reason)
