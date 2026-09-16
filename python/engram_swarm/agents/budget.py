"""Durable operator time accounting, separate from canonical mission state.

One coordinator holds a reserved LIVE window across all its model processes.
The caller must stop every child before finish(); an unclean exit charges the
whole reservation. This module accounts time; the driver enforces deadlines.
"""

from __future__ import annotations

from dataclasses import dataclass
import fcntl
import json
import math
import os
from pathlib import Path
import stat
import time

NANOSECONDS = 1_000_000_000


class BudgetError(ValueError):
    """Typed refusal; a failed check never initializes another allowance."""


def _unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise BudgetError("INVALID_BUDGET_STATE: duplicate field")
        result[key] = value
    return result


@dataclass(frozen=True)
class OperatorLimits:
    driver: str
    model: str
    total_live_seconds: int
    future_api_spend_cap_usd: str
    future_api_key_source: None

    @classmethod
    def load(cls, path: Path) -> OperatorLimits:
        try:
            raw = path.read_bytes()
            if len(raw) > 4096:
                raise ValueError("oversize limits")
            value = json.loads(raw, object_pairs_hook=_unique_object)
            if set(value) != {"schema_version", *cls.__dataclass_fields__}:
                raise ValueError("unexpected limits fields")
            if value.pop("schema_version") != "engram.swarm-demo/operator-limits.v1":
                raise ValueError("unsupported limits version")
            if (
                value["driver"] != "codex-app-server"
                or value["model"] != "gpt-6-astra"
                or type(value["total_live_seconds"]) is not int
                or not 0 < value["total_live_seconds"] <= 1800
                or value["future_api_spend_cap_usd"] != "100.00"
                or value["future_api_key_source"] is not None
            ):
                raise ValueError("unsupported operator limits")
            return cls(**value)
        except (OSError, ValueError, TypeError, KeyError) as error:
            raise BudgetError("INVALID_OPERATOR_LIMITS") from error


def _duration_ns(seconds: float) -> int:
    if type(seconds) not in (int, float) or not math.isfinite(seconds) or not 0 < seconds <= 1800:
        raise BudgetError("INVALID_DURATION")
    value = math.ceil(seconds * NANOSECONDS)
    if value <= 0:
        raise BudgetError("INVALID_DURATION")
    return value


class LiveBudget:
    """Exclusive, crash-conservative reservation against one operator allowance."""

    @classmethod
    def reserve(cls, path: Path, *, total_seconds: float, window_seconds: float) -> LiveBudget:
        total, reserved = _duration_ns(total_seconds), _duration_ns(window_seconds)
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        flags = os.O_RDWR | os.O_CLOEXEC | os.O_NOFOLLOW
        try:
            try:
                descriptor = os.open(path, flags | os.O_CREAT | os.O_EXCL, 0o600)
                created = True
            except FileExistsError:
                descriptor = os.open(path, flags)
                created = False
        except OSError as error:
            raise BudgetError("INVALID_BUDGET_FILE") from error
        try:
            info = os.fstat(descriptor)
            if not stat.S_ISREG(info.st_mode) or info.st_uid != os.getuid():
                raise BudgetError("INVALID_BUDGET_FILE")
            try:
                fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError as error:
                raise BudgetError("BUDGET_IN_USE") from error
            if created:
                state = {"schema_version": 1, "limit_ns": total, "charged_ns": 0, "windows": 0}
            else:
                try:
                    raw = os.read(descriptor, 4097)
                    if len(raw) > 4096:
                        raise ValueError("oversize budget")
                    state = json.loads(raw, object_pairs_hook=_unique_object)
                    if (
                        set(state) != {"schema_version", "limit_ns", "charged_ns", "windows"}
                        or any(type(value) is not int or value < 0 for value in state.values())
                        or state["schema_version"] != 1
                        or state["limit_ns"] <= 0
                    ):
                        raise ValueError("invalid retained budget")
                except (ValueError, TypeError, AttributeError) as error:
                    raise BudgetError("INVALID_BUDGET_STATE") from error
            if state["limit_ns"] != total:
                raise BudgetError("LIMIT_CHANGED")
            if reserved > total - state["charged_ns"]:
                raise BudgetError("BUDGET_EXHAUSTED")
            instance = cls()
            instance._descriptor = descriptor
            instance._path = path
            instance._identity = (info.st_dev, info.st_ino)
            instance._state = state
            instance._reserved_ns = reserved
            instance._finished = False
            instance._started_ns = time.monotonic_ns()
            instance.deadline_ns = instance._started_ns + reserved
            state["charged_ns"] += reserved
            state["windows"] += 1
            instance._write()
            if created:
                parent = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
                try:
                    os.fsync(parent)
                finally:
                    os.close(parent)
            return instance
        except BaseException:
            os.close(descriptor)
            raise

    def _write(self) -> None:
        info = self._path.lstat()
        if (info.st_dev, info.st_ino) != self._identity:
            raise BudgetError("INVALID_BUDGET_FILE: replaced during reservation")
        data = (json.dumps(self._state, sort_keys=True) + "\n").encode()
        # Persist an invalid state before overwriting. A short refund write must
        # never combine new digits with an old charge into valid, lower usage.
        # Keep the same inode so the reservation lock remains authoritative.
        os.ftruncate(self._descriptor, 0)
        os.fsync(self._descriptor)
        os.lseek(self._descriptor, 0, os.SEEK_SET)
        written = 0
        while written < len(data):
            count = os.write(self._descriptor, data[written:])
            if count <= 0:
                raise BudgetError("BUDGET_WRITE_FAILED")
            written += count
        os.fsync(self._descriptor)

    @property
    def unreserved_seconds(self) -> float:
        return (self._state["limit_ns"] - self._state["charged_ns"]) / NANOSECONDS

    def require_time(self) -> float:
        if self._descriptor is None or self._finished:
            raise BudgetError("BUDGET_CLOSED")
        remaining = (self.deadline_ns - time.monotonic_ns()) / NANOSECONDS
        if remaining <= 0:
            raise BudgetError("BUDGET_EXHAUSTED")
        return remaining

    def finish(self) -> float:
        """Finalize only after all provider processes have exited."""
        if self._descriptor is None or self._finished:
            raise BudgetError("BUDGET_CLOSED")
        elapsed = time.monotonic_ns() - self._started_ns
        if elapsed > self._reserved_ns:
            self._state["charged_ns"] += elapsed - self._reserved_ns
            self._write()
            self._finished = True
            raise BudgetError("DEADLINE_OVERRUN")
        self._state["charged_ns"] -= self._reserved_ns - elapsed
        self._write()
        self._finished = True
        return elapsed / NANOSECONDS

    def __enter__(self) -> LiveBudget:
        return self

    def __exit__(self, *_exception) -> None:
        if self._descriptor is not None:
            os.close(self._descriptor)
            self._descriptor = None
