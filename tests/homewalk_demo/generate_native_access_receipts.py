"""Independent synthetic oracle for pinned per-request consent/export receipts.

These are Engram-authored test values, not Homewalk execution or current consent.
Only Python standard-library JSON and SHA256 implement the source hash recipes.
"""

import argparse
import datetime as dt
import hashlib
import json
from pathlib import Path

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/native-access-receipts.json"
)


def digest(value):
    wire = json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return hashlib.sha256(wire.encode()).hexdigest()


def consent_receipt():
    participants = [f"hw:v2:participant:{'1' * 32}:{index:032x}" for index in (2, 3)]
    record_hashes = ["4" * 64, "5" * 64]
    identity = {
        "operation": "EXPORT",
        "purpose": "RECONSTRUCTION",
        "participant_ids": participants,
        "consent_record_sha256": record_hashes,
        "zone_id": "zone:synthetic-room",
        "commit_at_utc": "2026-01-02T12:00:00Z",
    }
    receipt = {
        "schema_version": "1.0.0",
        "status": "AUTHORIZED",
        "authorized": True,
        "decision_code": "EXPLICIT_CONSENT_ACTIVE_AT_COMMIT",
        **identity,
        "participant_aliases": ["person-one", "person-two"],
        "planned_at_utc": "2026-01-02T11:59:59.1234567Z",
        "privacy_label": "RESTRICTED",
        "operation_id": f"consent-access-{digest(identity)[:24]}",
    }
    receipt["operation_receipt_sha256"] = digest(receipt)
    return receipt


def export_receipt():
    receipt = {
        "schema_version": "1.0.0",
        "label_sha256": "6" * 64,
        "operation": "EXPORT",
        "purpose": "RECONSTRUCTION",
        "tenant_id": "tenant:synthetic",
        "site_id": f"hw:v2:site:{'0' * 32}:{'1' * 32}",
        "evaluated_at_utc": "2026-01-02T12:00:00Z",
        "authorized": True,
        "decision_code": "AUTHORIZED",
    }
    receipt["operation_receipt_sha256"] = digest(receipt)
    return receipt


def rehash(receipt):
    receipt.pop("operation_receipt_sha256", None)
    if "operation_id" in receipt:
        identity = {
            key: receipt[key]
            for key in (
                "operation",
                "purpose",
                "participant_ids",
                "consent_record_sha256",
                "zone_id",
                "commit_at_utc",
            )
        }
        receipt["operation_id"] = f"consent-access-{digest(identity)[:24]}"
    receipt["operation_receipt_sha256"] = digest(receipt)
    return receipt


def fixtures():
    cases, negative = [], []

    def record(family, name, receipt, error=None):
        wire = json.dumps(receipt, indent=2, allow_nan=False) + "\n"
        (negative if error else cases).append(
            {
                "family": family,
                "name": name,
                "wire": wire,
                "exact_sha256": hashlib.sha256(wire.encode()).hexdigest(),
                "operation_receipt_sha256": receipt["operation_receipt_sha256"],
                "operation_id": receipt.get("operation_id"),
                "expected_error": error,
            }
        )

    for family, base in (("consent", consent_receipt()), ("export", export_receipt())):
        record(family, "base", base)
        for purpose in (
            "BENCHMARK",
            "CAPTURE",
            "DELETION",
            "EXPORT",
            "RECONSTRUCTION",
            "REVIEW",
            "SIMULATION",
            "SUPPORT",
        ):
            record(family, f"purpose-{purpose}", rehash(base | {"purpose": purpose}))
        for field, value in (
            ("schema_version", "1.0.1"),
            ("operation", "PROCESSING"),
            ("purpose", "UNKNOWN"),
            ("authorized", False),
            ("decision_code", "PASS"),
        ):
            record(family, f"invalid-{field}", rehash(base | {field: value}), "InvalidReceipt")
        record(
            family,
            "wrong-receipt-hash",
            base | {"operation_receipt_sha256": "0" * 64},
            "HashMismatch",
        )
        field = "commit_at_utc" if family == "consent" else "evaluated_at_utc"
        for value in (
            "2026-01-02T12:00:00z",
            "2026-01-02T12:00:00",
            "2026-02-30T12:00:00Z",
            "2026-01-02T12:00:60Z",
            "2026-01-02T24:00:00Z",
            "0000-01-02T12:00:00Z",
            "2026-01-02T12:00:00+24:00",
            "2026-01-02 12:00:00+00:00",
        ):
            record(
                family, f"unsupported-time-{value}", rehash(base | {field: value}), "InvalidReceipt"
            )

    base = consent_receipt()
    for count in (0, 1, 64, 65):
        value = base | {
            "participant_ids": [f"hw:v2:participant:{'1' * 32}:{i + 1:032x}" for i in range(count)],
            "participant_aliases": [f"person-{i:02}" for i in range(count)],
            "consent_record_sha256": [f"{i:064x}" for i in range(count)],
        }
        record(
            "consent",
            f"participants-{count}",
            rehash(value),
            None if 1 <= count <= 64 else "ResourceLimit",
        )
    for name, changes in (
        ("duplicate-participant", {"participant_ids": [base["participant_ids"][0]] * 2}),
        ("unordered-participant", {"participant_ids": list(reversed(base["participant_ids"]))}),
        (
            "cross-site",
            {
                "participant_ids": [
                    base["participant_ids"][0],
                    f"hw:v2:participant:{'2' * 32}:{'3' * 32}",
                ]
            },
        ),
        (
            "zero-participant",
            {
                "participant_ids": [
                    f"hw:v2:participant:{'1' * 32}:{'0' * 32}",
                    base["participant_ids"][1],
                ]
            },
        ),
        (
            "zero-site",
            {"participant_ids": [f"hw:v2:participant:{'0' * 32}:{i:032x}" for i in (2, 3)]},
        ),
        ("duplicate-alias", {"participant_aliases": ["person-one"] * 2}),
        ("missing-alias", {"participant_aliases": ["person-one"]}),
        ("alias-upper", {"participant_aliases": ["Person-one", "person-two"]}),
        ("alias-short", {"participant_aliases": ["ab", "person-two"]}),
        ("alias-long", {"participant_aliases": ["a" * 65, "person-two"]}),
        ("alias-end", {"participant_aliases": ["person-one-", "person-two"]}),
        ("alias-unicode", {"participant_aliases": ["person-é", "person-two"]}),
        ("missing-record", {"consent_record_sha256": ["4" * 64]}),
        ("unordered-record", {"consent_record_sha256": ["5" * 64, "4" * 64]}),
        ("upper-record", {"consent_record_sha256": ["A" * 64, "B" * 64]}),
        ("zone-short", {"zone_id": "zone:ab"}),
        ("zone-long", {"zone_id": "zone:" + "a" * 97}),
        ("zone-slash", {"zone_id": "zone:abc/def"}),
        ("wrong-status", {"status": "PASS"}),
        ("privacy-downgrade", {"privacy_label": "PUBLIC"}),
        ("reversed-time", {"planned_at_utc": "2026-01-02T12:00:00.000001Z"}),
    ):
        record("consent", name, rehash(base | changes), "InvalidReceipt")
    record(
        "consent",
        "wrong-operation-identity",
        rehash(base) | {"operation_id": "consent-access-" + "0" * 24},
        "HashMismatch",
    )
    changed = base | {"operation_id": "consent-access-" + "0" * 24}
    changed.pop("operation_receipt_sha256")
    changed["operation_receipt_sha256"] = digest(changed)
    record("consent", "wrong-identity-valid-outer-hash", changed, "HashMismatch")
    for name, changes in (
        ("duplicate-digest-is-not-inferred-authority", {"consent_record_sha256": ["4" * 64] * 2}),
        ("alias-order-follows-participants", {"participant_aliases": ["z-last", "a-first"]}),
        ("alias-limits", {"participant_aliases": ["abc", "z" * 64]}),
        ("zone-minimum", {"zone_id": "zone:abc"}),
        ("zone-maximum", {"zone_id": "zone:" + "a" * 96}),
    ):
        record("consent", name, rehash(base | changes))
    times = (
        ("offset-order", "2026-01-02T13:00:00+02:00", "2026-01-02T12:00:00Z"),
        (
            "preepoch-microsecond-equal",
            "1969-12-31T23:59:59.9999999Z",
            "1970-01-01T00:59:59.9999990+01:00",
        ),
        ("submicrosecond-equal", "2026-01-02T12:00:00.0000009Z", "2026-01-02T12:00:00.0000001Z"),
        ("leap-date", "2024-02-29T12:00:00Z", "2024-02-29T12:00:00Z"),
    )
    for name, plan, commit in times:
        assert dt.datetime.fromisoformat(plan) <= dt.datetime.fromisoformat(commit)
        record("consent", name, rehash(base | {"planned_at_utc": plan, "commit_at_utc": commit}))
        record("export", name, rehash(export_receipt() | {"evaluated_at_utc": commit}))
    for value in ("0001-01-01T00:00:00+01:00", "9999-12-31T23:59:59-01:00"):
        try:
            dt.datetime.fromisoformat(value).astimezone(dt.UTC)
        except OverflowError:
            pass
        else:
            raise AssertionError("consent UTC conversion must overflow")
        record(
            "consent",
            f"utc-year-spill-{value}",
            rehash(consent_receipt() | {"planned_at_utc": value, "commit_at_utc": value}),
            "InvalidReceipt",
        )
        record(
            "export",
            f"local-year-spill-valid-{value}",
            rehash(export_receipt() | {"evaluated_at_utc": value}),
        )

    base = export_receipt()
    for name, changes in (
        ("tenant-short", {"tenant_id": "tenant:ab"}),
        ("tenant-long", {"tenant_id": "tenant:" + "a" * 65}),
        ("tenant-upper", {"tenant_id": "tenant:ABC"}),
        ("tenant-start", {"tenant_id": "tenant:-abc"}),
        ("site-parent", {"site_id": f"hw:v2:site:{'1' * 32}:{'1' * 32}"}),
        ("site-zero", {"site_id": f"hw:v2:site:{'0' * 32}:{'0' * 32}"}),
        ("site-kind", {"site_id": f"hw:v2:session:{'0' * 32}:{'1' * 32}"}),
        ("site-components", {"site_id": base["site_id"] + ":extra"}),
        ("invalid-label", {"label_sha256": "G" * 64}),
    ):
        record("export", name, rehash(base | changes), "InvalidReceipt")
    for tenant in ("tenant:0ab", "tenant:" + "a" * 64):
        record("export", f"tenant-endpoint-{len(tenant)}", rehash(base | {"tenant_id": tenant}))
    return {
        "provenance": "Engram-authored synthetic values; no native execution or current consent",
        "source_revision": "fceb11b0879f276d4a7094dfaada74a9c7df1810",
        "cases": cases,
        "negative_cases": negative,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    arguments = parser.parse_args()
    expected = fixtures()
    if arguments.write:
        OUTPUT.write_text(json.dumps(expected, indent=2) + "\n")
    elif json.loads(OUTPUT.read_text()) != expected:
        raise SystemExit("Native access receipt oracle drift")
    print(
        f"Native historical access receipt oracle verified: {len(expected['cases'])} positive, {len(expected['negative_cases'])} negative"
    )
