"""Independent synthetic installation inputs, not authentic native builds."""

import argparse
import copy
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-installation.json"


def reference(name, raw):
    return {
        "name": name,
        "version": "synthetic-1",
        "content_sha256": hashlib.sha256(raw).hexdigest(),
    }


def fixtures():
    verifier = b"native verifier fixture\x00\xff"
    policy = b"opaque export policy fixture\x00\xfe"
    body = {
        "contract_version": "engram.homewalk-native-installation/v1",
        "name": "synthetic-installation",
        "version": "synthetic-1",
        "homewalk_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "native_profile": "homewalk-fceb11b-native-verification/v1",
        "engram_tenant_id": "01900000-0000-7000-8000-000000000001",
        "engram_site_id": "01900000-0000-7000-8000-000000000002",
        "engram_purpose": "memory-demo",
        "producer_namespace": "homewalk-synthetic",
        "source_profile_sha256": "3" * 64,
        "native_tenant_id": "tenant:synthetic",
        "native_site_id": "hw:v2:site:" + "0" * 32 + ":" + "1" * 32,
        "native_export_purpose": "EXPORT",
        "verification_actor_ids": ["01900000-0000-7000-8000-000000000003"],
        "valid_from": {"seconds": 1767225600, "nanos": 0},
        "valid_until": {"seconds": 1798761600, "nanos": 0},
        "verifier_artifact": reference("synthetic-verifier", verifier),
        "export_policy": reference("synthetic-export", policy),
        "authentication": {"mode": "SIGNED_EXPORT_ASSERTION_WITH_NATIVE_AUTH_NOT_CONFIGURED_V1"},
    }
    raw = (json.dumps(body, indent=2) + "\n").encode()
    cases = []

    def case(name, value, accepted=False, schema_valid=None, secret_bytes=None, raw_override=None):
        encoded = raw_override or (json.dumps(value, indent=2) + "\n")
        cases.append(
            {
                "name": name,
                "descriptor_utf8": encoded,
                "descriptor_reference": reference(
                    value.get("name") if isinstance(value.get("name"), str) else body["name"],
                    encoded.encode(),
                )
                | {
                    "version": value.get("version")
                    if isinstance(value.get("version"), str)
                    else body["version"]
                },
                "accepted": accepted,
                "schema_valid": accepted if schema_valid is None else schema_valid,
                "secret_bytes": secret_bytes,
            }
        )

    def changed(name, field, value, **kwargs):
        candidate = copy.deepcopy(body)
        candidate[field] = value
        case(name, candidate, **kwargs)

    case("signed_export", body, accepted=True)
    hmac_body = copy.deepcopy(body)
    hmac_body["authentication"] = {"mode": "HMAC_SHA256_V1", "key_id": "synthetic-native-key"}
    case("hmac_minimum_secret", hmac_body, accepted=True, secret_bytes=32)
    case("hmac_maximum_secret", hmac_body, accepted=True, secret_bytes=128)
    case("hmac_without_secret", hmac_body, schema_valid=True)
    case("signed_export_with_secret", body, schema_valid=True, secret_bytes=32)
    case("hmac_short_secret", hmac_body, schema_valid=True, secret_bytes=31)
    case("hmac_long_secret", hmac_body, schema_valid=True, secret_bytes=129)
    for field in body:
        missing = copy.deepcopy(body)
        del missing[field]
        case(f"missing_{field}", missing)
        changed(f"null_{field}", field, None)
        changed(f"boolean_{field}", field, True)
    changed("unknown_field", "allow", True)
    for field in ("contract_version", "homewalk_revision", "native_profile"):
        changed(f"unsupported_{field}", field, "unsupported")
        changed(f"empty_{field}", field, "")
    for field in ("engram_tenant_id", "engram_site_id"):
        changed(f"v4_{field}", field, "01900000-0000-4000-8000-000000000001")
        changed(f"noncanonical_{field}", field, "01900000000070008000000000000001")
    for name, field, value, schema_valid in [
        ("empty_name", "name", "", False),
        ("control_name", "name", "bad\x7fname", False),
        ("name_256_utf8_bytes", "name", "é" * 128, True),
        ("name_258_utf8_bytes", "name", "é" * 129, True),
        ("wildcard_purpose", "engram_purpose", "*", False),
        ("whitespace_purpose", "engram_purpose", "two words", False),
        ("empty_producer", "producer_namespace", "", False),
        ("upper_profile_digest", "source_profile_sha256", "A" * 64, False),
        ("short_profile_digest", "source_profile_sha256", "a" * 63, False),
        ("native_tenant_prefix", "native_tenant_id", "synthetic", False),
        ("native_tenant_upper", "native_tenant_id", "tenant:Synthetic", False),
        ("native_tenant_short", "native_tenant_id", "tenant:ab", False),
        ("native_site_zero", "native_site_id", "hw:v2:site:" + "0" * 32 + ":" + "0" * 32, False),
        ("native_site_parent", "native_site_id", "hw:v2:site:" + "1" * 32 + ":" + "1" * 32, False),
        ("native_site_unicode", "native_site_id", "hw:v2:site:" + "é" * 32 + ":" + "1" * 32, False),
        ("native_purpose_lower", "native_export_purpose", "export", False),
        ("actors_empty", "verification_actor_ids", [], False),
        ("actors_duplicate", "verification_actor_ids", body["verification_actor_ids"] * 2, False),
        ("actors_wrong_type", "verification_actor_ids", [True], False),
        ("actors_v4", "verification_actor_ids", ["01900000-0000-4000-8000-000000000003"], False),
    ]:
        changed(
            name, field, value, accepted=name == "name_256_utf8_bytes", schema_valid=schema_valid
        )
    actors = [f"01900000-0000-7000-8000-{index:012x}" for index in range(1, 258)]
    changed("actors_256", "verification_actor_ids", actors[:256], accepted=True)
    changed("actors_257", "verification_actor_ids", actors)
    changed("actors_unsorted", "verification_actor_ids", actors[:2][::-1], schema_valid=True)
    for field in ("valid_from", "valid_until"):
        for key, value in [
            ("seconds", -62135596801),
            ("seconds", 253402300800),
            ("nanos", -1),
            ("nanos", 1000000000),
            ("seconds", True),
            ("nanos", None),
            ("extra", 1),
        ]:
            timestamp = body[field] | {key: value}
            changed(f"{field}_{key}_{value}", field, timestamp)
        for key in ("seconds", "nanos"):
            timestamp = body[field].copy()
            del timestamp[key]
            changed(f"{field}_missing_{key}", field, timestamp)
    changed("empty_interval", "valid_until", body["valid_from"], schema_valid=True)
    changed("reversed_interval", "valid_until", {"seconds": 0, "nanos": 0}, schema_valid=True)
    for field in ("verifier_artifact", "export_policy"):
        for key in ("name", "version", "content_sha256"):
            modified = body[field].copy()
            del modified[key]
            changed(f"{field}_missing_{key}", field, modified)
        changed(f"{field}_unknown", field, body[field] | {"kind": "JSON"})
        changed(f"{field}_wrong_name", field, body[field] | {"name": "other"}, schema_valid=True)
        changed(
            f"{field}_wrong_version", field, body[field] | {"version": "other"}, schema_valid=True
        )
        changed(
            f"{field}_wrong_digest",
            field,
            body[field] | {"content_sha256": "f" * 64},
            schema_valid=True,
        )
    for auth in [
        {"mode": "ALLOW"},
        {"mode": "HMAC_SHA256_V1"},
        {"mode": "HMAC_SHA256_V1", "key_id": "Upper"},
        {"mode": "HMAC_SHA256_V1", "key_id": "k" * 129},
        {"mode": "HMAC_SHA256_V1", "key_id": ""},
        body["authentication"] | {"key_id": "unexpected"},
        body["authentication"] | {"allow": True},
    ]:
        changed(f"authentication_{len(cases)}", "authentication", auth)
    duplicate = raw.decode().replace(
        '"name": "synthetic-installation",',
        '"name": "synthetic-installation", "name": "synthetic-installation",',
        1,
    )
    case("duplicate_json_key", body, schema_valid=True, raw_override=duplicate)
    return {
        "provenance": "ENGRAM_SYNTHETIC_INSTALLATION_NOT_NATIVE_EXECUTION_OR_AUTHORITY",
        "descriptor_utf8": raw.decode(),
        "descriptor_reference": reference(body["name"], raw),
        "verifier_hex": verifier.hex(),
        "export_policy_hex": policy.hex(),
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native installation fixture drift")
    print("Independent native installation fixture verified")
