"""Structured JSON logs with bounded, default-deny content."""

from __future__ import annotations

import json
import re
import time
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from enum import StrEnum
from typing import Final

from opentelemetry import trace
from opentelemetry.context import Context

from .conventions import FORBIDDEN_KEY_FRAGMENTS, MAX_ATTRIBUTE_BYTES
from .identity import SafeIdentity

REDACTED: Final = "[REDACTED]"
_IDENTIFIER = re.compile(r"^[A-Za-z0-9._-]{1,128}$")
_REASON_CODE = re.compile(r"^[A-Z0-9_]{1,64}$")


class LogLevel(StrEnum):
    DEBUG = "DEBUG"
    INFO = "INFO"
    WARN = "WARN"
    ERROR = "ERROR"


class LogEvent(StrEnum):
    HELLO_STARTED = "hello.started"
    HELLO_COMPLETED = "hello.completed"
    PROPAGATION_REJECTED = "propagation.rejected"
    OPERATION_FAILED = "operation.failed"


class SafeLogError(ValueError):
    """Default structured log input was unsafe or lacked trace correlation."""


@dataclass(frozen=True, slots=True)
class SafeJsonLog:
    level: LogLevel
    service: str
    version: str
    identity: SafeIdentity
    reason_code: str
    event: LogEvent

    def render(self, *, context: Context | None = None, timestamp_ns: int | None = None) -> str:
        if type(self.identity) is not SafeIdentity:
            raise SafeLogError("identity must be an exact SafeIdentity")
        site_id, robot_id, object_ids = self.identity._validated_components()
        if _IDENTIFIER.fullmatch(self.service) is None:
            raise SafeLogError("service must be a bounded telemetry identifier")
        if _IDENTIFIER.fullmatch(self.version) is None:
            raise SafeLogError("version must be a bounded telemetry identifier")
        if _REASON_CODE.fullmatch(self.reason_code) is None:
            raise SafeLogError("reason_code must be bounded uppercase snake case")

        span_context = trace.get_current_span(context).get_span_context()
        if not span_context.is_valid:
            raise SafeLogError("a valid trace/span context is required")
        record: dict[str, object] = {
            "timestamp": str(time.time_ns() if timestamp_ns is None else timestamp_ns),
            "level": self.level.value,
            "service": self.service,
            "version": self.version,
            "trace_id": trace.format_trace_id(span_context.trace_id),
            "span_id": trace.format_span_id(span_context.span_id),
            "site_id": site_id,
            "object_ids": list(object_ids),
            "reason_code": self.reason_code,
            "event": self.event.value,
        }
        if robot_id is not None:
            record["robot_id"] = robot_id
        return json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


class Redactor:
    """Defense-in-depth redaction for explicitly non-default diagnostics."""

    @classmethod
    def redact(cls, value: object) -> object:
        return cls._redact(value, key=None, depth=0)

    @classmethod
    def _redact(cls, value: object, *, key: str | None, depth: int) -> object:
        if key is not None and _forbidden_key(key):
            return REDACTED
        if depth > 8:
            return REDACTED
        if isinstance(value, Mapping):
            return {
                str(child_key): cls._redact(child_value, key=str(child_key), depth=depth + 1)
                for child_key, child_value in list(value.items())[:32]
            }
        if isinstance(value, Sequence) and not isinstance(value, (str, bytes, bytearray)):
            return [cls._redact(item, key=key, depth=depth + 1) for item in value[:32]]
        if isinstance(value, (bytes, bytearray)):
            return REDACTED
        if isinstance(value, str):
            lower = value.lower()
            if any(marker in lower for marker in ("bearer ", "password=", "token=", "-----begin ")):
                return REDACTED
            encoded = value.encode("utf-8")
            if len(encoded) > MAX_ATTRIBUTE_BYTES:
                prefix = encoded[:MAX_ATTRIBUTE_BYTES].decode("utf-8", errors="ignore")
                return f"{prefix}..."
        return value


def _forbidden_key(key: str) -> bool:
    normalized = key.lower()
    return any(fragment in normalized for fragment in FORBIDDEN_KEY_FRAGMENTS)
