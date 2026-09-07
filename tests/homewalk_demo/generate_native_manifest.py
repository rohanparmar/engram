#!/usr/bin/env python3
"""Engram-authored synthetic manifest inputs; independent Python JSON/hash oracle."""

import argparse
import copy
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-manifest.json"
SITE = "cafe" * 8


def identifier(kind, number):
    scope = "0" * 32 if kind == "site" else SITE
    value = SITE if kind == "site" else f"{number:032x}"
    return f"hw:v2:{kind}:{scope}:{value}"


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def document():
    return {
        "schema_version": "1.0.0",
        "package_format_version": "1.0.0",
        "session_id": identifier("session", 1),
        "site_id": identifier("site", 0),
        "participant_ids": [identifier("participant", 2)],
        "device": {
            "device_ref": "device:sha256:" + "12" * 32,
            "platform": "IOS",
            "model_family": "Engram Synthetic",
            "os_version": "1.2.3",
            "capture_app_version": "1.0.0-test.1",
            "available_capabilities": ["IMU"],
        },
        "capabilities": ["IMU"],
        "clocks": [
            {
                "clock_id": "clock:imu",
                "domain": "DEVICE_MONOTONIC",
                "segments": [
                    {
                        "segment_id": 0,
                        "ticks_per_second": 1000000000,
                        "wrap_modulus_ticks": None,
                        "calibration_receipt_sha256": None,
                    }
                ],
            }
        ],
        "streams": [
            {
                "stream_id": identifier("stream", 3),
                "kind": "IMU",
                "required_capability": "IMU",
                "clock_id": "clock:imu",
                "media_type": "application/octet-stream",
                "codec": None,
                "expected_rate_hz": 100.0,
                "resolution": None,
                "artifact_id": identifier("artifact", 4),
                "applicability": "APPLICABLE",
                "degraded_state": None,
            }
        ],
        "privacy": {
            "schema_version": "1.0.0",
            "target_kind": "SESSION",
            "resource_id": identifier("session", 1),
            "privacy_label": "INTERNAL",
            "tenant_id": "tenant:engram-fixture",
            "site_id": identifier("site", 0),
            "subject_ids": [identifier("participant", 2)],
            "consent": {"state": "UNKNOWN", "receipt_sha256": None, "decided_at_utc": None},
            "allowed_purposes": ["CAPTURE"],
            "retention": {
                "policy_id": "fixture",
                "expires_at_utc": "2030-01-01T00:00:00Z",
                "action": "DELETE",
            },
            "deidentification": {
                "state": "NONE",
                "method": None,
                "transformation_receipt_sha256": None,
            },
            "source_label_sha256": [],
            "authorized_narrowing": None,
            "created_at_utc": "2026-01-01T00:00:00Z",
            "parent_receipt_sha256": None,
            "applicability": "APPLICABLE",
            "degraded_state": None,
        },
        "models": [],
        "interruptions": [],
        "artifacts": [
            {
                "artifact_id": identifier("artifact", 4),
                "role": "EVIDENCE_LOG",
                "sha256": "34" * 32,
                "size_bytes": 20,
                "stream_id": identifier("stream", 3),
                "artifact_manifest_sha256": "56" * 32,
                "parent_artifact_sha256": [],
                "privacy_label": "INTERNAL",
                "applicability": "APPLICABLE",
                "degraded_state": None,
            }
        ],
        "status": "FINALIZED",
        "created_at_utc": "2026-01-01T00:00:00Z",
        "closed_at_utc": "2026-01-01T00:01:00Z",
        "parent_receipt_sha256": None,
        "applicability": "APPLICABLE",
        "degraded_state": None,
        "extensions": {"x-note": "Synthetic café 🫖; literal -0", "x-number": -0.0},
    }


def seal(value):
    value["privacy"].pop("label_id", None)
    value["privacy"]["label_id"] = "privacy:" + digest(value["privacy"])
    value.pop("manifest_sha256", None)
    value["manifest_sha256"] = digest(value)
    return value


def receipt(value, raw, path="sessions/synthetic.json"):
    inputs = json.loads((ROOT / "specs/homewalk-demo/v1/native-manifest-inputs.json").read_text())[
        "files"
    ]
    inputs[path] = hashlib.sha256(raw.encode()).hexdigest()
    result = {
        "schema_version": "1.0.0",
        "contract_version": "1.0.0",
        "operation_id": "session-manifest-"
        + digest(
            {"version": "1.0.0", "manifest_sha256": value["manifest_sha256"], "inputs": inputs}
        )[:24],
        "status": "PASS",
        "exit_code": 0,
        "repository_root": "/source/does-not-exist-on-receiver/é",
        "manifest_path": path,
        "manifest_sha256": value["manifest_sha256"],
        "session_id": value["session_id"],
        "media_payload_reads": 0,
        "privacy_label": value["privacy"]["privacy_label"],
        "parent_receipt_sha256": value["parent_receipt_sha256"],
        "applicability": value["applicability"],
        "degraded_state": value["degraded_state"],
        "input_sha256": inputs,
    }
    for collection, count in [
        ("capabilities", "capability"),
        ("clocks", "clock"),
        ("streams", "stream"),
        ("participant_ids", "participant"),
        ("artifacts", "artifact"),
        ("models", "model"),
        ("interruptions", "interruption"),
    ]:
        result[count + "_count"] = len(value[collection])
    result["receipt_sha256"] = digest(result)
    return result


def vector(name, value):
    seal(value)
    raw = json.dumps(value, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
    result = receipt(value, raw)
    return {
        "name": name,
        "raw_json": raw,
        "raw_sha256": hashlib.sha256(raw.encode()).hexdigest(),
        "manifest_sha256": value["manifest_sha256"],
        "privacy_label_id": value["privacy"]["label_id"],
        "receipt_json": json.dumps(result, indent=2, ensure_ascii=False) + "\n",
        "receipt_sha256": result["receipt_sha256"],
    }


def raw_vector(name, raw):
    value = json.loads(raw)
    previous = value.pop("manifest_sha256")
    value["manifest_sha256"] = digest(value)
    raw = raw.replace(previous, value["manifest_sha256"])
    result = receipt(value, raw)
    return {
        "name": name,
        "raw_json": raw,
        "raw_sha256": hashlib.sha256(raw.encode()).hexdigest(),
        "manifest_sha256": value["manifest_sha256"],
        "privacy_label_id": value["privacy"]["label_id"],
        "receipt_json": json.dumps(result, indent=2, ensure_ascii=False) + "\n",
        "receipt_sha256": result["receipt_sha256"],
    }


def collection_document(family, count):
    value = document()
    if family == "participants":
        value["participant_ids"] = [identifier("participant", index + 2) for index in range(count)]
        value["privacy"]["subject_ids"] = value["participant_ids"][:]
    elif family == "clocks":
        value["clocks"] = [
            copy.deepcopy(value["clocks"][0]) | {"clock_id": f"clock:c{index:04}"}
            for index in range(count)
        ]
        value["streams"][0]["clock_id"] = "clock:c0000"
    elif family == "segments":
        segment = value["clocks"][0]["segments"][0]
        value["clocks"][0]["segments"] = [segment | {"segment_id": index} for index in range(count)]
    elif family == "streams":
        source = value["streams"][0]
        value["streams"] = [
            source
            | {
                "stream_id": identifier("stream", 100 + index),
                "artifact_id": identifier("artifact", 4) if index == 0 else None,
            }
            for index in range(count)
        ]
        value["artifacts"][0]["stream_id"] = identifier("stream", 100)
    elif family == "artifacts":
        source = value["artifacts"][0]
        value["artifacts"] = [
            source
            | {
                "artifact_id": identifier("artifact", 4 + index),
                "stream_id": identifier("stream", 3) if index == 0 else None,
            }
            for index in range(count)
        ]
        if count == 0:
            value["streams"][0]["artifact_id"] = None
    elif family == "models":
        value["models"] = [
            {
                "role": "CAPTURE_ASSIST",
                "model_manifest_sha256": f"{index:064x}",
                "runtime_manifest_sha256": "12" * 32,
                "applicability": "APPLICABLE",
                "degraded_state": None,
            }
            for index in range(count)
        ]
    elif family == "interruptions":
        value["interruptions"] = [
            {
                "started_session_time_ns": index * 2,
                "ended_session_time_ns": index * 2 + 1,
                "reason": "UNKNOWN",
                "affected_stream_ids": [identifier("stream", 3)],
                "operation_receipt_sha256": "12" * 32,
            }
            for index in range(count)
        ]
    elif family == "artifact-lineage":
        value["artifacts"][0]["parent_artifact_sha256"] = [
            f"{index:064x}" for index in range(count)
        ]
    elif family == "privacy-lineage":
        value["privacy"]["source_label_sha256"] = [f"{index:064x}" for index in range(count)]
    elif family == "extensions":
        value["extensions"] = {f"x-{index:04}": index for index in range(count)}
    else:
        raise AssertionError(family)
    return seal(value)


def collection_boundaries():
    result = []
    for family, minimum, maximum in [
        ("participants", 1, 64),
        ("clocks", 1, 32),
        ("segments", 1, 1024),
        ("streams", 1, 64),
        ("artifacts", 0, 4096),
        ("models", 0, 32),
        ("interruptions", 0, 4096),
        ("artifact-lineage", 0, 128),
        ("privacy-lineage", 0, 128),
        ("extensions", 0, 32),
    ]:
        for count in sorted({0, minimum, maximum, maximum + 1}):
            value = collection_document(family, count)
            raw = json.dumps(
                value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False
            ).encode()
            result.append(
                {
                    "family": family,
                    "count": count,
                    "valid": minimum <= count <= maximum,
                    "raw_sha256": hashlib.sha256(raw).hexdigest(),
                    "raw_bytes": len(raw),
                    "manifest_sha256": value["manifest_sha256"],
                    "privacy_label_id": value["privacy"]["label_id"],
                }
            )
    return result


def invalid_receipts(positive):
    mutations = [
        ("version", "schema_version", "2.0.0"),
        ("contract", "contract_version", "2.0.0"),
        ("status", "status", "ERROR"),
        ("exit", "exit_code", 1),
        ("media-read", "media_payload_reads", 1),
        ("unknown", "unexpected", True),
        ("operation", "operation_id", "session-manifest-" + "0" * 24),
        ("manifest", "manifest_sha256", "0" * 64),
        ("session", "session_id", identifier("session", 99)),
        ("privacy", "privacy_label", "PUBLIC"),
        ("lineage", "parent_receipt_sha256", "0" * 64),
        ("applicability", "applicability", "DEGRADED"),
        ("degraded", "degraded_state", "fabricated"),
        ("absolute-manifest-path", "manifest_path", "/sessions/synthetic.json"),
        ("parent-path", "manifest_path", "sessions/../synthetic.json"),
        ("input-path-collision", "manifest_path", "schemas/session-manifest.schema.json"),
        ("relative-root", "repository_root", "relative/root"),
        ("float-count", "capability_count", 1.0),
    ]
    for name in [
        "capability",
        "clock",
        "stream",
        "participant",
        "artifact",
        "model",
        "interruption",
    ]:
        mutations.append(("count-" + name, name + "_count", 999))
    result = []
    for name, field, replacement in mutations:
        value = json.loads(positive["receipt_json"])
        value.pop("receipt_sha256")
        value[field] = replacement
        value["receipt_sha256"] = digest(value)
        result.append({"name": name, "raw_json": json.dumps(value, ensure_ascii=False)})
    for name in ["missing", "changed", "extra", "wrong-raw"]:
        value = json.loads(positive["receipt_json"])
        value.pop("receipt_sha256")
        if name == "missing":
            value["input_sha256"].pop("schemas/privacy-label.schema.json")
        elif name == "extra":
            value["input_sha256"]["extra.json"] = "0" * 64
        else:
            key = (
                "sessions/synthetic.json"
                if name == "wrong-raw"
                else "schemas/privacy-label.schema.json"
            )
            value["input_sha256"][key] = "0" * 64
        value["operation_id"] = (
            "session-manifest-"
            + digest(
                {
                    "version": "1.0.0",
                    "manifest_sha256": value["manifest_sha256"],
                    "inputs": value["input_sha256"],
                }
            )[:24]
        )
        value["receipt_sha256"] = digest(value)
        result.append({"name": "input-" + name, "raw_json": json.dumps(value, ensure_ascii=False)})
    return result


def expected():
    positives = [vector("synthetic", document())]
    full = document()
    full["status"] = "PARTIAL"
    full["applicability"] = "DEGRADED"
    full["degraded_state"] = "Synthetic unavailable input, not qualification"
    full["models"] = [
        {
            "role": "CAPTURE_ASSIST",
            "model_manifest_sha256": "78" * 32,
            "runtime_manifest_sha256": "9a" * 32,
            "applicability": "NOT_APPLICABLE",
            "degraded_state": None,
        }
    ]
    full["interruptions"] = [
        {
            "started_session_time_ns": 3,
            "ended_session_time_ns": None,
            "reason": "USER_PAUSED",
            "affected_stream_ids": [identifier("stream", 3)],
            "operation_receipt_sha256": "bc" * 32,
        }
    ]
    full["privacy"]["consent"] = {
        "state": "DENIED",
        "receipt_sha256": "de" * 32,
        "decided_at_utc": "2025-12-31T23:00:00z",
    }
    full["privacy"]["deidentification"] = {
        "state": "PSEUDONYMIZED",
        "method": "synthetic",
        "transformation_receipt_sha256": "ef" * 32,
    }
    full["privacy"]["authorized_narrowing"] = {
        "capability": "privacy.deidentify",
        "policy_id": "fixture",
        "authorization_receipt_sha256": "ab" * 32,
        "source_label_sha256": ["34" * 32, "12" * 32],
    }
    positives.append(vector("degraded-denied-metadata-is-not-authority", full))
    opened = document()
    opened["status"] = "OPEN"
    opened["closed_at_utc"] = None
    positives.append(vector("open-preserved", opened))
    rgb = document()
    rgb["status"] = "ABORTED"
    rgb.pop("extensions")
    rgb["capabilities"] = ["RGB_VIDEO"]
    rgb["device"]["available_capabilities"] = ["RGB_VIDEO"]
    rgb["streams"][0].update(
        kind="RGB_VIDEO",
        required_capability="RGB_VIDEO",
        resolution={"width_pixels": 32768, "height_pixels": 32768},
        codec="h264",
        media_type="video/h264",
        expected_rate_hz=1000000,
    )
    rgb["clocks"][0]["segments"][0].update(
        segment_id=18446744073709551615,
        ticks_per_second=1000000000000,
        wrap_modulus_ticks=18446744073709551615,
    )
    positives.append(vector("intrinsic-pixel-rate-and-clock-endpoints", rgb))
    text_limit = document()
    text_limit["applicability"] = "DEGRADED"
    text_limit["degraded_state"] = "é" * 256
    positives.append(vector("native-character-limit-not-utf8-byte-limit", text_limit))
    truncated = document()
    truncated["created_at_utc"] = "2026-01-01T00:00:00.000000999Z"
    truncated["closed_at_utc"] = "2026-01-01T00:00:00.000000001Z"
    positives.append(vector("python-truncation-makes-distinct-nanoseconds-equal", truncated))
    numeric = document()
    numeric["clocks"][0]["segments"][0]["segment_id"] = -0.0
    numeric["artifacts"][0]["size_bytes"] = 20.0
    numeric["extensions"] = {
        "x-zero": 0,
        "x-float-zero": -0.0,
        "x-small": 1e-7,
        "x-large": 1e20,
        "x-null": None,
        "x-bool": True,
        "x-text": '\\"-0 café 🫖',
    }
    positives.append(vector("integral-floats-and-scalar-extensions", numeric))
    maximum_integer = document()
    maximum_integer["artifacts"][0]["size_bytes"] = 18446744073709551615
    positives.append(vector("u64-inclusive-maximum-is-not-archive-qualification", maximum_integer))
    for token in ["-0", "-0.0", "-0e0", "-0e-0", "1.0"]:
        positives.append(
            raw_vector(
                "extension-token-" + token,
                positives[0]["raw_json"].replace('"x-number": -0.0', '"x-number": ' + token),
            )
        )
    for name, stamp in [
        ("offset", "2026-01-01T01:30:00+01:30"),
        ("pre-epoch", "1969-12-31T23:59:59.999999999Z"),
        ("negative-offset", "1969-12-31T20:00:00.123456789-03:30"),
        ("submicrosecond", "2026-01-01t00:00:00.000000999Z"),
        ("minimum-year", "0001-01-01T00:00:00Z"),
        ("maximum-year", "9999-12-31T23:59:59.999999Z"),
        ("local-year-minimum-offset-spill", "0001-01-01T00:00:00+01:00"),
        ("local-year-maximum-offset-spill", "9999-12-31T23:59:59-01:00"),
    ]:
        timed = document()
        timed["created_at_utc"] = stamp
        timed["closed_at_utc"] = stamp
        timed["privacy"]["created_at_utc"] = stamp
        item = vector("time-" + name, timed)
        parsed = datetime.fromisoformat(stamp.replace("Z", "+00:00"))
        delta = parsed - datetime(1970, 1, 1, tzinfo=timezone.utc)
        item["created_at_micros"] = (
            delta.days * 86400 + delta.seconds
        ) * 1000000 + delta.microseconds
        positives.append(item)
    mutations = [
        ("unknown-root", ["unexpected"], True),
        ("unknown-nested", ["device", "unexpected"], True),
        ("wrong-version", ["schema_version"], "2.0.0"),
        ("wrong-package-version", ["package_format_version"], "2.0.0"),
        ("cross-session-scope", ["session_id"], identifier("session", 1).replace(SITE, "ab" * 16)),
        ("zero-id", ["participant_ids", 0], identifier("participant", 0)),
        ("noncanonical-semver", ["device", "os_version"], "01.2.3"),
        ("device-ref", ["device", "device_ref"], "device:raw:unknown"),
        ("device-family", ["device", "model_family"], " bad"),
        ("device-unavailable", ["device", "available_capabilities"], ["AUDIO"]),
        ("wrong-required-capability", ["streams", 0, "required_capability"], "AUDIO"),
        ("undeclared-active-capability", ["capabilities"], ["AUDIO"]),
        ("unknown-clock", ["streams", 0, "clock_id"], "clock:absent"),
        ("unknown-stream-artifact", ["streams", 0, "artifact_id"], identifier("artifact", 9)),
        ("unknown-artifact-stream", ["artifacts", 0, "stream_id"], identifier("stream", 9)),
        ("broken-backreference", ["artifacts", 0, "stream_id"], None),
        ("weaker-artifact-privacy", ["artifacts", 0, "privacy_label"], "PUBLIC"),
        ("wrong-clock-domain", ["clocks", 0, "domain"], "UNKNOWN"),
        ("zero-clock-rate", ["clocks", 0, "segments", 0, "ticks_per_second"], 0),
        ("clock-rate-overflow", ["clocks", 0, "segments", 0, "ticks_per_second"], 1000000000001),
        ("fractional-segment-id", ["clocks", 0, "segments", 0, "segment_id"], 0.5),
        ("invalid-wrap", ["clocks", 0, "segments", 0, "wrap_modulus_ticks"], 1),
        (
            "invalid-calibration-hash",
            ["clocks", 0, "segments", 0, "calibration_receipt_sha256"],
            "bad",
        ),
        ("invalid-media", ["streams", 0, "media_type"], "Application/octet-stream"),
        ("invalid-codec", ["streams", 0, "codec"], "UPPERCASE"),
        ("negative-rate", ["streams", 0, "expected_rate_hz"], -1),
        ("rate-overflow", ["streams", 0, "expected_rate_hz"], 1000001),
        (
            "unexpected-resolution",
            ["streams", 0, "resolution"],
            {"width_pixels": 1, "height_pixels": 1},
        ),
        ("public-session-intersection", ["privacy", "privacy_label"], "PUBLIC"),
        ("privacy-resource", ["privacy", "resource_id"], identifier("session", 99)),
        ("privacy-participants", ["privacy", "subject_ids"], []),
        ("privacy-tenant", ["privacy", "tenant_id"], "tenant:a"),
        ("capture-purpose-missing", ["privacy", "allowed_purposes"], ["REVIEW"]),
        ("unbound-granted", ["privacy", "consent", "state"], "GRANTED"),
        ("unknown-consent-has-receipt", ["privacy", "consent", "receipt_sha256"], "12" * 32),
        ("invalid-retention-action", ["privacy", "retention", "action"], "KEEP"),
        (
            "deidentification-missing-receipt",
            ["privacy", "deidentification", "state"],
            "ANONYMIZED",
        ),
        ("closed-open-status", ["status"], "OPEN"),
        ("closed-missing-time", ["closed_at_utc"], None),
        ("closed-before-created", ["closed_at_utc"], "2025-12-31T23:59:59.999999999Z"),
        ("privacy-created-late", ["privacy", "created_at_utc"], "2026-01-01T00:00:00.000001Z"),
        ("leap-second", ["created_at_utc"], "2026-01-01T00:00:60Z"),
        ("invalid-leap-day", ["created_at_utc"], "2025-02-29T00:00:00Z"),
        ("naive-time", ["created_at_utc"], "2026-01-01T00:00:00"),
        ("invalid-offset", ["created_at_utc"], "2026-01-01T00:00:00+24:00"),
        ("year-zero", ["created_at_utc"], "0000-01-01T00:00:00Z"),
        ("lowercase-z-parsed-time", ["created_at_utc"], "2026-01-01T00:00:00z"),
        ("degraded-state-missing", ["applicability"], "DEGRADED"),
        ("applicable-has-degraded-state", ["degraded_state"], "unexpected"),
        ("nested-extension", ["extensions", "x-object"], {}),
        ("unprefixed-extension", ["extensions", "not-prefixed"], 1),
        ("invalid-extension-name", ["extensions", "x-a..b"], 1),
        ("integer-positive-overflow", ["extensions", "x-number"], 18446744073709551616),
        ("integer-negative-overflow", ["extensions", "x-number"], -9223372036854775809),
    ]
    negatives = []
    for name, path, replacement in mutations:
        changed = document()
        target = changed
        for part in path[:-1]:
            target = target[part]
        target[path[-1]] = replacement
        negatives.append(vector(name, changed))
    for family, field in [
        ("participants", "participant_ids"),
        ("clocks", "clocks"),
        ("streams", "streams"),
        ("models", "models"),
        ("artifacts", "artifacts"),
        ("interruptions", "interruptions"),
    ]:
        changed = collection_document(family, 2)
        changed[field].reverse()
        if family == "participants":
            changed["privacy"]["subject_ids"] = changed[field][:]
        negatives.append(vector("unsorted-" + family, changed))
        if family != "interruptions":
            changed[field][1] = copy.deepcopy(changed[field][0])
            if family == "participants":
                changed["privacy"]["subject_ids"] = changed[field][:]
            negatives.append(vector("duplicate-" + family, changed))
    for family, path in [
        ("segments", ["clocks", 0, "segments"]),
        ("artifact-lineage", ["artifacts", 0, "parent_artifact_sha256"]),
        ("privacy-lineage", ["privacy", "source_label_sha256"]),
    ]:
        changed = collection_document(family, 2)
        target = changed
        for part in path:
            target = target[part]
        target.reverse()
        negatives.append(vector("unsorted-" + family, changed))
    for field in ["width_pixels", "height_pixels"]:
        for bad in [0, 32769]:
            changed = copy.deepcopy(rgb)
            changed["streams"][0]["resolution"][field] = bad
            negatives.append(vector(f"{field}-{bad}", changed))
    too_long = copy.deepcopy(text_limit)
    too_long["degraded_state"] += "é"
    negatives.append(vector("degraded-native-character-overflow", too_long))
    invalid_privacy = json.loads(positives[0]["raw_json"])
    invalid_privacy["privacy"]["label_id"] = "privacy:" + "0" * 64
    invalid_privacy = raw_vector(
        "valid-manifest-hash-invalid-privacy-selfhash", json.dumps(invalid_privacy)
    )
    return {
        "source_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "vectors": positives,
        "invalid": negatives,
        "invalid_receipts": invalid_receipts(positives[0]),
        "collection_boundaries": collection_boundaries(),
        "invalid_privacy_hash": invalid_privacy,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    wire = json.dumps(expected(), indent=2, ensure_ascii=False) + "\n"
    if args.write:
        OUTPUT.write_text(wire)
    elif json.loads(OUTPUT.read_text()) != json.loads(wire):
        raise SystemExit("native manifest oracle drift")
    print("native manifest oracle verified")
