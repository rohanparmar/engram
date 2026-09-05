"""Closed local model metadata. Decoding grants no registration or activation."""

from engram.v1.homewalk_model_binding_pb2 import HomewalkModelBinding
from engram.homewalk_demo import _decode_closed, _require, _uuid_v7

BINDING_VERSION = "engram.homewalk-model-binding/v1"


def _token(value):
    return 1 <= len(value) <= 256 and all(0x21 <= ord(char) <= 0x7E for char in value)


def _ordered(values):
    return all(left < right for left, right in zip(values, values[1:]))


def _preflight(wire):
    _require(0 < len(wire) <= 1_048_576)
    count = 0

    def item():
        nonlocal count
        count += 1
        _require(count <= 4096)

    def varint(data, position):
        value = 0
        for shift in range(0, 70, 7):
            _require(position < len(data))
            byte = data[position]
            position += 1
            _require(shift < 63 or byte <= 1)
            value |= (byte & 127) << shift
            if byte < 128:
                return value, position
        _require(False)

    def scan(data, manifest=False):
        position = 0
        while position < len(data):
            item()
            key, position = varint(data, position)
            tag, kind = key >> 3, key & 7
            allowed = {1, 2, 3, 4, 5, 9, 11, 13, 14, 15, 16} if manifest else {1, 2, 3}
            _require(tag in allowed or (manifest and tag == 10))
            _require(kind == (0 if manifest and tag == 10 else 2))
            value, position = varint(data, position)
            if kind == 0:
                continue
            end = position + value
            _require(end <= len(data))
            nested = memoryview(data)[position:end]
            position = end
            if not manifest and tag == 2:
                scan(nested, True)
            elif manifest and tag in (4, 11):
                offset = 0
                while offset < len(nested):
                    item()
                    _, offset = varint(nested, offset)
            else:
                _require(value <= 256)

    scan(wire)


def decode_model_binding(wire: bytes) -> HomewalkModelBinding:
    """Validate bounded exact wire, never fetch or qualify its metadata."""
    _preflight(wire)
    value = _decode_closed(wire, HomewalkModelBinding)
    _require(value.contract_version == BINDING_VERSION, "unsupported_contract")
    _require(value.HasField("manifest"))
    manifest = value.manifest
    _require(
        _uuid_v7(value.proposing_actor_id)
        and _uuid_v7(manifest.model_id)
        and _token(manifest.version)
        and len(manifest.content_hash) == 32
        and 1 <= len(manifest.capabilities) <= 12
        and 2 in manifest.capabilities
        and all(1 <= capability <= 12 for capability in manifest.capabilities)
        and _ordered(manifest.capabilities)
        and list(manifest.allowed_roles) == ["proposer"]
        and not any(
            manifest.HasField(field)
            for field in ("context_limits", "latency_profile", "cost_profile")
        )
        and not manifest.calibration_profiles
        and manifest.structured_output_supported
        and all(
            _token(field)
            for field in (
                manifest.provider,
                manifest.serving_protocol,
                manifest.license,
                manifest.weight_location,
            )
        )
        and 1 <= len(manifest.modalities) <= 16
        and all(_token(field) for field in manifest.modalities)
        and _ordered(manifest.modalities)
        and 1 <= len(manifest.allowed_privacy_classes) <= 8
        and all(1 <= privacy <= 6 for privacy in manifest.allowed_privacy_classes)
        and _ordered(manifest.allowed_privacy_classes)
    )
    return value
