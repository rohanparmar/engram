"""Keyed pseudonyms for application identity attributes."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Final, final

import blake3

from .conventions import MAX_ATTRIBUTE_BYTES, MAX_OBJECT_IDS

PSEUDONYM_PREFIX = "b3k:v1:"
_CONSTRUCTION_SEAL: Final = object()


class IdentityError(ValueError):
    """An identity cannot be represented safely within telemetry budgets."""


@final
@dataclass(frozen=True, slots=True, init=False)
class SafeIdentity:
    """Factory-sealed pseudonymized identity; raw input values are never retained."""

    _site_id: str
    _robot_id: str | None
    _object_ids: tuple[str, ...]
    _construction_seal: object = field(init=False, repr=False)

    def __init__(self, *_args: object, **_kwargs: object) -> None:
        raise IdentityError("SafeIdentity must be constructed with from_raw()")

    def __init_subclass__(cls, **_kwargs: object) -> None:
        raise TypeError(f"{cls.__name__} cannot subclass SafeIdentity")

    @classmethod
    def from_raw(
        cls,
        *,
        key: bytes,
        site_id: str,
        robot_id: str | None = None,
        object_ids: tuple[str, ...] = (),
    ) -> SafeIdentity:
        if not isinstance(key, bytes) or len(key) != 32:
            raise IdentityError("telemetry pseudonymization key must be exactly 32 bytes")
        _validate_raw("site_id", site_id)
        if robot_id is not None:
            _validate_raw("robot_id", robot_id)
        if len(object_ids) > MAX_OBJECT_IDS:
            raise IdentityError(f"object_ids exceeds the {MAX_OBJECT_IDS}-item limit")
        for object_id in object_ids:
            _validate_raw("object_id", object_id)

        identity = object.__new__(cls)
        object.__setattr__(identity, "_site_id", _pseudonym(key, "site", site_id))
        object.__setattr__(
            identity,
            "_robot_id",
            None if robot_id is None else _pseudonym(key, "robot", robot_id),
        )
        object.__setattr__(
            identity,
            "_object_ids",
            tuple(_pseudonym(key, "object", value) for value in object_ids),
        )
        object.__setattr__(identity, "_construction_seal", _CONSTRUCTION_SEAL)
        identity._validated_components()
        return identity

    @property
    def site_id(self) -> str:
        return self._validated_components()[0]

    @property
    def robot_id(self) -> str | None:
        return self._validated_components()[1]

    @property
    def object_ids(self) -> tuple[str, ...]:
        return self._validated_components()[2]

    def span_attributes(self) -> dict[str, str | tuple[str, ...]]:
        site_id, robot_id, object_ids = self._validated_components()
        attributes: dict[str, str | tuple[str, ...]] = {
            "engram.site.id_hash": site_id,
        }
        if robot_id is not None:
            attributes["engram.robot.id_hash"] = robot_id
        if object_ids:
            attributes["engram.object.id_hashes"] = object_ids
        return attributes

    def _validated_components(self) -> tuple[str, str | None, tuple[str, ...]]:
        if type(self) is not SafeIdentity:
            raise IdentityError("identity must be an exact SafeIdentity")
        try:
            construction_seal = self._construction_seal
        except AttributeError as error:
            raise IdentityError("SafeIdentity is not initialized") from error
        if construction_seal is not _CONSTRUCTION_SEAL:
            raise IdentityError("SafeIdentity construction seal is invalid")

        try:
            site_id = _require_pseudonym("site_id", self._site_id)
            robot_id = (
                None if self._robot_id is None else _require_pseudonym("robot_id", self._robot_id)
            )
            object_ids = self._object_ids
        except AttributeError as error:
            raise IdentityError("SafeIdentity is not initialized") from error

        if type(object_ids) is not tuple:
            raise IdentityError("object_ids is not an immutable pseudonym tuple")
        if len(object_ids) > MAX_OBJECT_IDS:
            raise IdentityError(f"object_ids exceeds the {MAX_OBJECT_IDS}-item limit")
        validated_objects = tuple(
            _require_pseudonym("object_id", object_id) for object_id in object_ids
        )
        return site_id, robot_id, validated_objects


def _validate_raw(field: str, value: str) -> None:
    if not isinstance(value, str) or not value:
        raise IdentityError(f"{field} must not be empty")
    if len(value.encode("utf-8")) > MAX_ATTRIBUTE_BYTES:
        raise IdentityError(f"{field} exceeds {MAX_ATTRIBUTE_BYTES} UTF-8 bytes")


def _require_pseudonym(field: str, value: object) -> str:
    expected_length = len(PSEUDONYM_PREFIX) + 32
    if (
        type(value) is not str
        or len(value) != expected_length
        or not value.startswith(PSEUDONYM_PREFIX)
        or any(character not in "0123456789abcdef" for character in value[len(PSEUDONYM_PREFIX) :])
    ):
        raise IdentityError(f"{field} is not a keyed identity pseudonym")
    return value


def _pseudonym(key: bytes, domain: str, value: str) -> str:
    digest = blake3.blake3(key=key)
    digest.update(domain.encode("ascii"))
    digest.update(b"\x00")
    digest.update(value.encode("utf-8"))
    return f"{PSEUDONYM_PREFIX}{digest.digest(length=16).hex()}"
