"""Keyed pseudonyms for application identity attributes."""

from __future__ import annotations

from dataclasses import dataclass

import blake3

from .conventions import MAX_ATTRIBUTE_BYTES, MAX_OBJECT_IDS

PSEUDONYM_PREFIX = "b3k:v1:"


class IdentityError(ValueError):
    """An identity cannot be represented safely within telemetry budgets."""


@dataclass(frozen=True, slots=True)
class SafeIdentity:
    """Pseudonymized identity; raw input values are never retained."""

    site_id: str
    robot_id: str | None
    object_ids: tuple[str, ...]

    @classmethod
    def from_raw(
        cls,
        *,
        key: bytes,
        site_id: str,
        robot_id: str | None = None,
        object_ids: tuple[str, ...] = (),
    ) -> SafeIdentity:
        if len(key) != 32:
            raise IdentityError("telemetry pseudonymization key must be exactly 32 bytes")
        _validate_raw("site_id", site_id)
        if robot_id is not None:
            _validate_raw("robot_id", robot_id)
        if len(object_ids) > MAX_OBJECT_IDS:
            raise IdentityError(f"object_ids exceeds the {MAX_OBJECT_IDS}-item limit")
        for object_id in object_ids:
            _validate_raw("object_id", object_id)
        return cls(
            site_id=_pseudonym(key, "site", site_id),
            robot_id=None if robot_id is None else _pseudonym(key, "robot", robot_id),
            object_ids=tuple(_pseudonym(key, "object", value) for value in object_ids),
        )

    def span_attributes(self) -> dict[str, str | tuple[str, ...]]:
        attributes: dict[str, str | tuple[str, ...]] = {
            "engram.site.id_hash": self.site_id,
        }
        if self.robot_id is not None:
            attributes["engram.robot.id_hash"] = self.robot_id
        if self.object_ids:
            attributes["engram.object.id_hashes"] = self.object_ids
        return attributes


def _validate_raw(field: str, value: str) -> None:
    if not value:
        raise IdentityError(f"{field} must not be empty")
    if len(value.encode("utf-8")) > MAX_ATTRIBUTE_BYTES:
        raise IdentityError(f"{field} exceeds {MAX_ATTRIBUTE_BYTES} UTF-8 bytes")


def _pseudonym(key: bytes, domain: str, value: str) -> str:
    digest = blake3.blake3(key=key)
    digest.update(domain.encode("ascii"))
    digest.update(b"\x00")
    digest.update(value.encode("utf-8"))
    return f"{PSEUDONYM_PREFIX}{digest.digest(length=16).hex()}"
