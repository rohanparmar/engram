#!/usr/bin/env python3
"""Independent synthetic corpus and Python hash oracle; no native execution."""

import argparse
import copy
import datetime as dt
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "specs/homewalk-demo/v1/fixtures/native-consent.json"
SCHEMA = ROOT / "config/schema/homewalk-consent-corpus-v1.schema.json"
PIN = "fceb11b0879f276d4a7094dfaada74a9c7df1810"
SITE = "1" * 32
OPERATIONS = [
    "BENCHMARK_SELECTION",
    "CAPTURE",
    "EXPORT",
    "MODEL_ACCESS",
    "PROCESSING",
    "RENDERING",
    "RETRIEVAL",
    "SUPPORT_PACKAGE",
]


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def digest(value):
    return hashlib.sha256(value).hexdigest()


def without(value, *keys):
    return {key: item for key, item in value.items() if key not in keys}


def scope():
    return {
        "tenant_id": "tenant:synthetic-consent",
        "site_id": f"hw:v2:site:{'0' * 32}:{SITE}",
        "session_id": f"hw:v2:session:{SITE}:{'2' * 32}",
    }


def participant(number=1):
    value = scope() | {
        "schema_version": "1.0.0",
        "participant_record_version": "1.0.0",
        "participant_id": f"hw:v2:participant:{SITE}:{number:032x}",
        "alias": {
            "value": f"person-{number:04d}",
            "scope": "SESSION",
            "source": "PARTICIPANT_CHOSEN",
        },
        "applicability": "APPLICABLE",
        "consent_inference_prohibited": True,
        "consent_requirement": "OPTIONAL",
        "created_at_utc": "2026-01-01T00:00:00Z",
        "degraded_state": None,
        "parent_lineage_sha256": ["a" * 64],
        "privacy_label": "CONFIDENTIAL",
        "role": "PARTICIPANT",
    }
    rehash_participant(value)
    return value


def rehash_participant(value):
    identity = {key: value[key] for key in ("tenant_id", "site_id", "session_id", "participant_id")}
    identity["alias"] = value["alias"]["value"]
    value["alias"]["alias_sha256"] = digest(
        b"homewalk-participant-alias\0v1\0" + canonical(identity)
    )
    value["participant_record_sha256"] = digest(
        canonical(without(value, "participant_record_sha256"))
    )


def authority(person, kind):
    return {
        "asserted_at_utc": "2026-01-01T00:00:00Z",
        "assertion_type": kind,
        "attestation_method": "IN_APP_CONFIRMATION",
        "authority_id": person["participant_id"],
        "basis": "SELF",
        "evidence_sha256": "b" * 64,
        "verification_receipt_sha256": "c" * 64,
    }


def consent(person, number=1):
    value = scope() | {
        "schema_version": "1.0.0",
        "consent_record_version": "1.0.0",
        "participant_id": person["participant_id"],
        "participant_record_sha256": person["participant_record_sha256"],
        "consent_id": f"consent:grant-{number:04d}",
        "state": "GRANTED",
        "allowed_purposes": ["EXPORT", "RECONSTRUCTION"],
        "recording_modalities": ["RGB_VIDEO"],
        "applicability": "APPLICABLE",
        "degraded_state": None,
        "authority": authority(person, "EXPLICIT_CONSENT"),
        "created_at_utc": "2026-01-01T00:00:00Z",
        "effective_at_utc": "2026-01-01T00:00:00Z",
        "expires_at_utc": "2027-01-01T00:00:00Z",
        "parent_lineage_sha256": ["a" * 64],
        "privacy_label": "RESTRICTED",
        "retention": {
            "action": "DELETE",
            "expires_at_utc": "2026-12-01T00:00:00Z",
            "policy_id": "synthetic",
        },
        "sensitive_zone_rules": [
            {"zone_id": "zone:synthetic", "decision": "ALLOW", "reason": "synthetic fixture"}
        ],
    }
    rehash_consent(value)
    return value


def rehash_consent(value):
    value["consent_record_sha256"] = digest(
        canonical(without(value, "consent_record_sha256", "operation_receipt_sha256"))
    )
    value["operation_receipt_sha256"] = digest(
        b"homewalk-explicit-consent\0v1\0"
        + value["consent_record_sha256"].encode()
        + b"\0"
        + value["authority"]["verification_receipt_sha256"].encode()
    )


def revocation(person, grant, number=1):
    value = scope() | {
        "schema_version": "1.0.0",
        "revocation_record_version": "1.0.0",
        "participant_id": person["participant_id"],
        "consent_id": grant["consent_id"],
        "consent_record_sha256": grant["consent_record_sha256"],
        "revocation_id": f"revocation:withdraw-{number:04d}",
        "scope": "ALL",
        "revoked_purposes": [],
        "block_operations": OPERATIONS,
        "applicability": "APPLICABLE",
        "degraded_state": None,
        "authority": authority(person, "EXPLICIT_REVOCATION"),
        "created_at_utc": "2026-06-01T00:00:00Z",
        "effective_at_utc": "2026-06-01T00:00:00Z",
        "effective_session_time_ns": 123456,
        "parent_lineage_sha256": ["a" * 64, "b" * 64],
        "privacy_label": "RESTRICTED",
        "reason": "synthetic withdrawal 🧪",
        "audit": {"mode": "APPEND_ONLY", "prior_audit_head_sha256": "d" * 64},
        "deletion_workflow": {
            "scope": "PARTICIPANT_EVIDENCE",
            "state": "QUEUED",
            "requested_at_utc": "2026-06-01T00:00:00Z",
        },
    }
    rehash_revocation(value)
    return value


def rehash_revocation(value):
    event = copy.deepcopy(without(value, "revocation_record_sha256", "operation_receipt_sha256"))
    event["audit"] = without(event["audit"], "event_sha256", "new_audit_head_sha256")
    event["deletion_workflow"] = without(
        event["deletion_workflow"], "deletion_request_id", "request_receipt_sha256"
    )
    audit, deletion = value["audit"], value["deletion_workflow"]
    audit["event_sha256"] = digest(b"homewalk-consent-revocation-event\0v1\0" + canonical(event))
    audit["new_audit_head_sha256"] = digest(
        b"homewalk-consent-audit-head\0v1\0"
        + audit["prior_audit_head_sha256"].encode()
        + b"\0"
        + audit["event_sha256"].encode()
    )
    deletion["deletion_request_id"] = "deletion:sha256:" + digest(
        b"homewalk-consent-deletion-request\0v1\0" + audit["event_sha256"].encode()
    )
    deletion["request_receipt_sha256"] = digest(
        b"homewalk-deletion-queue\0v1\0"
        + deletion["deletion_request_id"].encode()
        + b"\0"
        + value["participant_id"].encode()
    )
    value["revocation_record_sha256"] = digest(
        canonical(without(value, "revocation_record_sha256", "operation_receipt_sha256"))
    )
    value["operation_receipt_sha256"] = digest(
        b"homewalk-consent-revocation\0v1\0"
        + value["revocation_record_sha256"].encode()
        + b"\0"
        + deletion["request_receipt_sha256"].encode()
    )


def request(person):
    return scope() | {
        "participant_ids": [person["participant_id"]],
        "operation": "EXPORT",
        "purpose": "EXPORT",
        "zone_id": "zone:synthetic",
        "planned_at_utc": "2026-05-31T23:59:50Z",
        "commit_at_utc": "2026-05-31T23:59:59Z",
    }


def receipt(req, aliases, hashes):
    identity = {
        key: req[key]
        for key in ("operation", "purpose", "participant_ids", "zone_id", "commit_at_utc")
    }
    identity["consent_record_sha256"] = sorted(hashes)
    value = identity | {
        "schema_version": "1.0.0",
        "status": "AUTHORIZED",
        "authorized": True,
        "decision_code": "EXPLICIT_CONSENT_ACTIVE_AT_COMMIT",
        "participant_aliases": aliases,
        "planned_at_utc": req["planned_at_utc"],
        "privacy_label": "RESTRICTED",
        "operation_id": "consent-access-" + digest(canonical(identity))[:24],
    }
    value["operation_receipt_sha256"] = digest(canonical(value))
    return value


def object_schema(properties, **extra):
    return {
        "type": "object",
        "properties": properties,
        "required": list(properties),
        "additionalProperties": False,
    } | extra


def schema():
    sha = {"type": "string", "pattern": "^[0-9a-f]{64}$"}
    date = {"type": "string", "format": "date-time"}

    def enum(*values):
        return {"enum": list(values)}

    def bounded_string(low, high):
        return {"type": "string", "minLength": low, "maxLength": high}

    def sequence(item, low, high, unique=True):
        return {
            "type": "array",
            "items": item,
            "minItems": low,
            "maxItems": high,
            "uniqueItems": unique,
        }

    def identifier(kind):
        parent = "0{32}" if kind == "site" else "(?!0{32}:)[0-9a-f]{32}"
        return {"type": "string", "pattern": f"^hw:v2:{kind}:{parent}:(?!0{{32}}$)[0-9a-f]{{32}}$"}

    def named(prefix, high=96, underscore=False):
        chars = "a-z0-9._-" if underscore else "a-z0-9.-"
        return {"type": "string", "pattern": f"^{prefix}[a-z][{chars}]{{2,{high - 1}}}$"}

    purposes = enum(
        "BENCHMARK",
        "CAPTURE",
        "DELETION",
        "EXPORT",
        "RECONSTRUCTION",
        "REVIEW",
        "SIMULATION",
        "SUPPORT",
    )
    common = {
        "schema_version": {"const": "1.0.0"},
        "tenant_id": {"type": "string", "pattern": "^tenant:[a-z0-9][a-z0-9._-]{2,63}$"},
        "site_id": identifier("site"),
        "session_id": identifier("session"),
        "participant_id": identifier("participant"),
        "created_at_utc": date,
        "applicability": {"const": "APPLICABLE"},
        "degraded_state": {"type": "null"},
        "privacy_label": {"const": "RESTRICTED"},
        "parent_lineage_sha256": sequence(sha, 1, 128),
    }

    def authority_schema(assertion):
        return object_schema(
            {
                "asserted_at_utc": date,
                "assertion_type": {"const": assertion},
                "attestation_method": enum(
                    "IN_APP_CONFIRMATION", "SIGNED_FORM", "FORMAL_RECORDED_ATTESTATION"
                ),
                "authority_id": identifier("participant"),
                "basis": enum("SELF", "AUTHORIZED_REPRESENTATIVE", "GUARDIAN", "LEGAL_ORDER"),
                "evidence_sha256": sha,
                "verification_receipt_sha256": sha,
            }
        )

    person = object_schema(
        common
        | {
            "participant_record_version": {"const": "1.0.0"},
            "participant_record_sha256": sha,
            "alias": object_schema(
                {
                    "alias_sha256": sha,
                    "scope": {"const": "SESSION"},
                    "source": enum(
                        "PARTICIPANT_CHOSEN",
                        "OPERATOR_ENTERED",
                        "AUTHORIZED_REPRESENTATIVE_ENTERED",
                    ),
                    "value": bounded_string(3, 64) | {"pattern": "^[a-z][a-z0-9-]*[a-z0-9]$"},
                }
            ),
            "role": enum("RECORDER", "PARTICIPANT", "AUTHORIZED_REPRESENTATIVE", "BYSTANDER"),
            "consent_inference_prohibited": {"const": True},
            "consent_requirement": enum("REQUIRED", "OPTIONAL"),
            "privacy_label": enum("CONFIDENTIAL", "RESTRICTED"),
            "applicability": enum("APPLICABLE", "DEGRADED", "NOT_APPLICABLE"),
            "degraded_state": {"oneOf": [bounded_string(1, 256), {"type": "null"}]},
        },
        allOf=[
            {
                "if": {"properties": {"applicability": {"const": "DEGRADED"}}},
                "then": {"properties": {"degraded_state": bounded_string(1, 256)}},
                "else": {"properties": {"degraded_state": {"type": "null"}}},
            }
        ],
    )
    grant = object_schema(
        common
        | {
            "consent_record_version": {"const": "1.0.0"},
            "consent_record_sha256": sha,
            "operation_receipt_sha256": sha,
            "consent_id": named("consent:"),
            "participant_record_sha256": sha,
            "state": enum("GRANTED", "DENIED"),
            "allowed_purposes": sequence(purposes, 1, 8),
            "recording_modalities": sequence(
                enum("AUDIO", "DEPTH", "MOTION", "RGB_VIDEO", "SPATIAL"), 1, 5
            ),
            "authority": authority_schema("EXPLICIT_CONSENT"),
            "effective_at_utc": date,
            "expires_at_utc": date,
            "retention": object_schema(
                {
                    "action": enum("DELETE", "REVIEW", "LEGAL_HOLD"),
                    "expires_at_utc": date,
                    "policy_id": named("", 64, True),
                }
            ),
            "sensitive_zone_rules": sequence(
                object_schema(
                    {
                        "zone_id": named("zone:"),
                        "decision": enum("ALLOW", "DENY"),
                        "reason": bounded_string(1, 256),
                    }
                ),
                1,
                256,
                False,
            ),
        }
    )
    revoke = object_schema(
        common
        | {
            "revocation_record_version": {"const": "1.0.0"},
            "revocation_record_sha256": sha,
            "operation_receipt_sha256": sha,
            "revocation_id": named("revocation:"),
            "consent_id": named("consent:"),
            "consent_record_sha256": sha,
            "authority": authority_schema("EXPLICIT_REVOCATION"),
            "effective_at_utc": date,
            "effective_session_time_ns": {
                "type": "integer",
                "minimum": 0,
                "maximum": 9223372036854775000,
            },
            "scope": enum("ALL", "PURPOSES"),
            "revoked_purposes": sequence(purposes, 0, 8),
            "block_operations": sequence(enum(*OPERATIONS), 8, 8),
            "reason": bounded_string(1, 512),
            "parent_lineage_sha256": sequence(sha, 2, 128),
            "audit": object_schema(
                {
                    "event_sha256": sha,
                    "mode": {"const": "APPEND_ONLY"},
                    "new_audit_head_sha256": sha,
                    "prior_audit_head_sha256": sha,
                }
            ),
            "deletion_workflow": object_schema(
                {
                    "deletion_request_id": {
                        "type": "string",
                        "pattern": "^deletion:sha256:[0-9a-f]{64}$",
                    },
                    "request_receipt_sha256": sha,
                    "requested_at_utc": date,
                    "scope": {"const": "PARTICIPANT_EVIDENCE"},
                    "state": {"const": "QUEUED"},
                }
            ),
        },
        allOf=[
            {
                "if": {"properties": {"scope": {"const": "ALL"}}},
                "then": {"properties": {"revoked_purposes": {"maxItems": 0}}},
                "else": {"properties": {"revoked_purposes": {"minItems": 1}}},
            }
        ],
    )
    return {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "https://engram.dev/schemas/homewalk-consent-corpus/v1",
        "title": "Engram retained native consent corpus, not current authority",
        "$defs": {"participant": person, "consent": grant, "revocation": revoke},
    } | object_schema(
        {
            "contract_version": {"const": "engram.homewalk-consent-corpus/v1"},
            "participants": sequence({"$ref": "#/$defs/participant"}, 1, 64, False),
            "consents": sequence({"$ref": "#/$defs/consent"}, 0, 4096, False),
            "revocations": sequence({"$ref": "#/$defs/revocation"}, 0, 4096, False),
        }
    )


def vectors():
    person = participant()
    grant = consent(person)
    corpus = {
        "contract_version": "engram.homewalk-consent-corpus/v1",
        "participants": [person],
        "consents": [grant],
        "revocations": [revocation(person, grant)],
    }
    req = request(person)
    return {
        "provenance": "Engram-authored synthetic Python oracle; NOT Homewalk execution",
        "homewalk_revision": PIN,
        "corpus": corpus,
        "raw_sha256": digest(canonical(corpus)),
        "request": req,
        "expected_receipt": receipt(
            req, [person["alias"]["value"]], [grant["consent_record_sha256"]]
        ),
    }


def rebind(corpus):
    participants = {p["participant_id"]: p for p in corpus["participants"]}
    for person in participants.values():
        rehash_participant(person)
    consents = {c["consent_id"]: c for c in corpus["consents"]}
    for grant in corpus["consents"]:
        if grant["participant_id"] in participants:
            grant["participant_record_sha256"] = participants[grant["participant_id"]][
                "participant_record_sha256"
            ]
        rehash_consent(grant)
    for revoke in corpus["revocations"]:
        if revoke["consent_id"] in consents:
            revoke["consent_record_sha256"] = consents[revoke["consent_id"]][
                "consent_record_sha256"
            ]
        rehash_revocation(revoke)


def oracle_decision(corpus, req):
    """Independent Python evaluation of already shape-valid synthetic records."""

    def time(value):
        return dt.datetime.fromisoformat(value.replace("Z", "+00:00")).astimezone(dt.timezone.utc)

    planned, commit = time(req["planned_at_utc"]), time(req["commit_at_utc"])
    if not req["participant_ids"] or len(req["participant_ids"]) > 64:
        return "ResourceLimit", None
    if req["participant_ids"] != sorted(set(req["participant_ids"])):
        return "InvalidRecord", None
    if commit < planned:
        return "InvalidRecord", None
    people = {p["participant_id"]: p for p in corpus["participants"]}
    selected = []
    for participant_id in req["participant_ids"]:
        grants = [
            c
            for c in corpus["consents"]
            if c["participant_id"] == participant_id and time(c["effective_at_utc"]) <= commit
        ]
        if not grants:
            return "AbsentConsent", None
        grant = max(grants, key=lambda c: (time(c["effective_at_utc"]), c["consent_id"]))
        if grant["state"] != "GRANTED":
            return "ConsentDenied", None
        if commit >= min(time(grant["expires_at_utc"]), time(grant["retention"]["expires_at_utc"])):
            return "ConsentExpired", None
        if req["purpose"] not in grant["allowed_purposes"]:
            return "ConsentDenied", None
        if not any(
            z["zone_id"] == req["zone_id"] and z["decision"] == "ALLOW"
            for z in grant["sensitive_zone_rules"]
        ):
            return "SensitiveZoneDenied", None
        for revoked in corpus["revocations"]:
            if (
                revoked["participant_id"] == participant_id
                and time(revoked["effective_at_utc"]) <= commit
                and (revoked["scope"] == "ALL" or req["purpose"] in revoked["revoked_purposes"])
            ):
                return (
                    "RevocationRace"
                    if time(revoked["effective_at_utc"]) > planned
                    else "ConsentRevoked"
                ), None
        selected.append(grant["consent_record_sha256"])
    return "CONSISTENT", receipt(
        req, [people[p]["alias"]["value"] for p in req["participant_ids"]], selected
    )


def evaluation_vectors():
    base = vectors()
    cases = []

    def add(name, change=None):
        corpus, req = copy.deepcopy(base["corpus"]), copy.deepcopy(base["request"])
        if change:
            change(corpus, req)
        rebind(corpus)
        decision, expected = oracle_decision(corpus, req)
        cases.append(
            {
                "name": name,
                "corpus_utf8": canonical(corpus).decode(),
                "request": req,
                "expected": decision,
                "expected_receipt": expected,
            }
        )

    add("future revocation does not change historical receipt")
    add(
        "revocation at commit is a race",
        lambda c, r: r.update(commit_at_utc="2026-06-01T00:00:00Z"),
    )
    add(
        "revocation at plan is not a race",
        lambda c, r: r.update(
            planned_at_utc="2026-06-01T00:00:00Z", commit_at_utc="2026-06-01T00:00:00Z"
        ),
    )
    add(
        "optional participant still needs grant", lambda c, r: c.update(consents=[], revocations=[])
    )
    add("denied latest grant", lambda c, r: c["consents"][0].update(state="DENIED"))
    add("ungranted purpose", lambda c, r: r.update(purpose="SUPPORT"))
    add("missing explicit zone", lambda c, r: r.update(zone_id="zone:missing"))
    add(
        "explicit denied zone",
        lambda c, r: c["consents"][0]["sensitive_zone_rules"][0].update(decision="DENY"),
    )
    add(
        "exclusive retention expiry",
        lambda c, r: (c.update(revocations=[]), r.update(commit_at_utc="2026-12-01T00:00:00Z")),
    )
    add(
        "exclusive consent expiry",
        lambda c, r: (
            c.update(revocations=[]),
            c["consents"][0]["retention"].update(expires_at_utc="2027-01-01T00:00:00Z"),
            r.update(commit_at_utc="2027-01-01T00:00:00Z"),
        ),
    )
    add(
        "one microsecond before retention expiry",
        lambda c, r: (
            c.update(revocations=[]),
            r.update(commit_at_utc="2026-11-30T23:59:59.999999Z"),
        ),
    )
    add(
        "retention can end before grant but cannot permit use",
        lambda c, r: c["consents"][0]["retention"].update(expires_at_utc="2025-12-01T00:00:00Z"),
    )
    add(
        "purpose revocation does not revoke unrelated export",
        lambda c, r: (
            c["revocations"][0].update(scope="PURPOSES", revoked_purposes=["RECONSTRUCTION"]),
            r.update(commit_at_utc="2026-06-01T00:00:00Z"),
        ),
    )
    add(
        "purpose revocation blocks exact export",
        lambda c, r: (
            c["revocations"][0].update(scope="PURPOSES", revoked_purposes=["EXPORT"]),
            r.update(commit_at_utc="2026-06-01T00:00:00Z"),
        ),
    )

    def latest(c, r):
        second = copy.deepcopy(c["consents"][0])
        second.update(consent_id="consent:grant-0002", state="DENIED")
        c["consents"].append(second)

    add("same effective time uses greatest identifier", latest)

    def renewed(c, r):
        second = copy.deepcopy(c["consents"][0])
        second.update(
            consent_id="consent:grant-0002",
            created_at_utc="2026-06-02T00:00:00Z",
            effective_at_utc="2026-06-02T00:00:00Z",
        )
        c["consents"].append(second)
        r.update(planned_at_utc="2026-06-03T00:00:00Z", commit_at_utc="2026-06-03T00:00:00Z")

    add("old revocation still blocks newer grant", renewed)
    add(
        "offset equivalent plan and commit",
        lambda c, r: r.update(planned_at_utc="2026-06-01T05:29:59+05:30"),
    )
    add(
        "submicrosecond times truncate before comparison",
        lambda c, r: r.update(
            planned_at_utc="2026-05-31T23:59:59.0000009Z",
            commit_at_utc="2026-05-31T23:59:59.0000001Z",
        ),
    )
    add("actual reversed plan commit", lambda c, r: r.update(planned_at_utc="2026-06-01T00:00:00Z"))
    add(
        "duplicate revocation records preserve native consistency",
        lambda c, r: c["revocations"].append(copy.deepcopy(c["revocations"][0])),
    )
    add(
        "schema-only lowercase z participant creation",
        lambda c, r: c["participants"][0].update(created_at_utc="2026-01-01t00:00:00z"),
    )
    add(
        "schema-only participant creation UTC year spill",
        lambda c, r: c["participants"][0].update(created_at_utc="0001-01-01T00:00:00+00:01"),
    )

    def earliest(c, r):
        c.update(revocations=[])
        c["consents"][0].update(
            effective_at_utc="0001-01-01T00:00:00Z", created_at_utc="0001-01-01T00:00:00Z"
        )
        c["consents"][0]["authority"].update(asserted_at_utc="0001-01-01T00:00:00Z")
        r.update(planned_at_utc="0001-01-01T00:00:00Z", commit_at_utc="0001-01-01T00:00:00Z")

    add("inclusive earliest UTC instant", earliest)
    add(
        "pre-epoch submicrosecond comparison",
        lambda c, r: (
            earliest(c, r),
            r.update(
                planned_at_utc="1969-12-31T23:59:59.9999999Z",
                commit_at_utc="1969-12-31T23:59:59.9999991Z",
            ),
        ),
    )

    def latest_instant(c, r):
        c.update(revocations=[])
        c["consents"][0]["expires_at_utc"] = "9999-12-31T23:59:59.999999Z"
        c["consents"][0]["retention"]["expires_at_utc"] = "9999-12-31T23:59:59.999999Z"
        r.update(
            planned_at_utc="9999-12-31T23:59:59.999998Z",
            commit_at_utc="9999-12-31T23:59:59.999998Z",
        )

    add("one microsecond before last UTC instant", latest_instant)
    add(
        "last UTC instant is representable but expiry exclusive",
        lambda c, r: (latest_instant(c, r), r.update(commit_at_utc="9999-12-31T23:59:59.999999Z")),
    )

    def many(c, r):
        people = [participant(n) for n in range(1, 65)]
        c.update(
            participants=people,
            consents=[consent(p, n) for n, p in enumerate(people, 1)],
            revocations=[],
        )
        r.update(participant_ids=[p["participant_id"] for p in people])

    add("all 64 participants need individual grants", many)
    add(
        "last participant denied blocks whole operation",
        lambda c, r: (many(c, r), c["consents"][-1].update(state="DENIED")),
    )
    add(
        "65 request entries exceed cap before uniqueness",
        lambda c, r: r.update(participant_ids=r["participant_ids"] * 65),
    )
    add(
        "zero request participants exceed public minimum", lambda c, r: r.update(participant_ids=[])
    )
    add(
        "request duplicate participants fail",
        lambda c, r: r.update(participant_ids=r["participant_ids"] * 2),
    )
    return cases


def endpoint_corpus(kind, count):
    corpus = copy.deepcopy(vectors()["corpus"])
    if kind == "participants":
        corpus.update(
            participants=[participant(n + 1) for n in range(count)], consents=[], revocations=[]
        )
    elif kind == "consents":
        corpus.update(
            consents=[consent(corpus["participants"][0], n + 1) for n in range(count)],
            revocations=[],
        )
    elif kind == "revocations":
        corpus["revocations"] *= count
    elif kind == "zones":
        corpus["consents"][0]["sensitive_zone_rules"] = [
            {
                "zone_id": f"zone:synthetic-{n:04d}",
                "decision": "ALLOW",
                "reason": "synthetic fixture",
            }
            for n in range(count)
        ]
    else:
        collection = kind.removesuffix("_lineage")
        corpus[collection][0]["parent_lineage_sha256"] = [f"{n:064x}" for n in range(count)]
    rebind(corpus)
    return corpus


def endpoint_vectors():
    cases = []
    for kind, low, high in (
        ("participants", 1, 64),
        ("consents", 0, 4096),
        ("revocations", 0, 4096),
        ("zones", 1, 256),
        ("participants_lineage", 1, 128),
        ("consents_lineage", 1, 128),
        ("revocations_lineage", 2, 128),
    ):
        for count in sorted({0, low, 1, high, high + 1}):
            raw = canonical(endpoint_corpus(kind, count))
            cases.append(
                {
                    "kind": kind,
                    "count": count,
                    "accepted": low <= count <= high,
                    "raw_sha256": digest(raw),
                    "bytes": len(raw),
                }
            )
    return cases


def numeric_vectors():
    values = [
        ("zero integer", 0, True),
        ("zero float", 0.0, True),
        ("signed float zero", -0.0, True),
        ("integral float", 1.0, True),
        ("fractional", 1.5, False),
        ("negative", -1, False),
        ("boolean", True, False),
        ("maximum integer", 9223372036854775000, True),
        ("one over maximum", 9223372036854775001, False),
        ("largest accepted float", 9223372036854774784.0, True),
        ("rounded outside maximum float", 9223372036854775808.0, False),
    ]
    result = []
    for name, value, accepted in values:
        corpus = copy.deepcopy(vectors()["corpus"])
        corpus["revocations"][0]["effective_session_time_ns"] = value
        rebind(corpus)
        raw = canonical(corpus)
        result.append(
            {
                "name": name,
                "corpus_utf8": raw.decode(),
                "raw_sha256": digest(raw),
                "accepted": accepted,
            }
        )
    integer_zero = copy.deepcopy(result[0])
    integer_zero.update(
        name="signed integer zero",
        corpus_utf8=integer_zero["corpus_utf8"].replace(
            '"effective_session_time_ns":0,', '"effective_session_time_ns":-0,'
        ),
    )
    integer_zero["raw_sha256"] = digest(integer_zero["corpus_utf8"].encode())
    result.append(integer_zero)
    return result


def integrity_vectors():
    result = []
    for target in (
        "alias",
        "participant",
        "consent",
        "consent_operation",
        "revocation_event",
        "audit_head",
        "deletion_id",
        "deletion_receipt",
        "revocation",
        "revocation_operation",
    ):
        c = copy.deepcopy(vectors()["corpus"])
        p, grant, revoke = c["participants"][0], c["consents"][0], c["revocations"][0]
        bad = "0" * 64
        if target == "alias":
            p["alias"]["alias_sha256"] = bad
        p["participant_record_sha256"] = digest(canonical(without(p, "participant_record_sha256")))
        if target == "participant":
            p["participant_record_sha256"] = bad
        grant["participant_record_sha256"] = p["participant_record_sha256"]
        rehash_consent(grant)
        if target == "consent":
            grant["consent_record_sha256"] = bad
        grant["operation_receipt_sha256"] = digest(
            b"homewalk-explicit-consent\0v1\0"
            + grant["consent_record_sha256"].encode()
            + b"\0"
            + grant["authority"]["verification_receipt_sha256"].encode()
        )
        if target == "consent_operation":
            grant["operation_receipt_sha256"] = bad
        revoke["consent_record_sha256"] = grant["consent_record_sha256"]
        rehash_revocation(revoke)
        audit, deletion = revoke["audit"], revoke["deletion_workflow"]
        if target == "revocation_event":
            audit["event_sha256"] = bad
        audit["new_audit_head_sha256"] = digest(
            b"homewalk-consent-audit-head\0v1\0"
            + audit["prior_audit_head_sha256"].encode()
            + b"\0"
            + audit["event_sha256"].encode()
        )
        if target == "audit_head":
            audit["new_audit_head_sha256"] = bad
        deletion["deletion_request_id"] = "deletion:sha256:" + digest(
            b"homewalk-consent-deletion-request\0v1\0" + audit["event_sha256"].encode()
        )
        if target == "deletion_id":
            deletion["deletion_request_id"] = "deletion:sha256:" + bad
        deletion["request_receipt_sha256"] = digest(
            b"homewalk-deletion-queue\0v1\0"
            + deletion["deletion_request_id"].encode()
            + b"\0"
            + revoke["participant_id"].encode()
        )
        if target == "deletion_receipt":
            deletion["request_receipt_sha256"] = bad
        revoke["revocation_record_sha256"] = digest(
            canonical(without(revoke, "revocation_record_sha256", "operation_receipt_sha256"))
        )
        if target == "revocation":
            revoke["revocation_record_sha256"] = bad
        revoke["operation_receipt_sha256"] = digest(
            b"homewalk-consent-revocation\0v1\0"
            + revoke["revocation_record_sha256"].encode()
            + b"\0"
            + deletion["request_receipt_sha256"].encode()
        )
        if target == "revocation_operation":
            revoke["operation_receipt_sha256"] = bad
        result.append({"name": target, "corpus_utf8": canonical(c).decode()})
    return result


def version_corpus(case):
    corpus = copy.deepcopy(vectors()["corpus"])
    parts = case["path"].strip("/").split("/")
    record = corpus if len(parts) == 1 else corpus[parts[0]][0]
    if "replacement" in case:
        record[parts[-1]] = case["replacement"]
    else:
        del record[parts[-1]]
    rebind(corpus)
    return corpus


def version_vectors():
    """Hash-valid recipes distinguish version guards from shape/hash rejection."""
    result = []
    for path in (
        "/contract_version",
        "/participants/0/schema_version",
        "/participants/0/participant_record_version",
        "/consents/0/schema_version",
        "/consents/0/consent_record_version",
        "/revocations/0/schema_version",
        "/revocations/0/revocation_record_version",
    ):
        envelope = path == "/contract_version"
        values = (
            (
                "supported",
                "engram.homewalk-consent-corpus/v1" if envelope else "1.0.0",
                "CONSISTENT",
            ),
            (
                "unsupported",
                "engram.homewalk-consent-corpus/v2" if envelope else "2.0.0",
                "UnsupportedVersion",
            ),
            ("empty", "", "UnsupportedVersion"),
            ("number", 1, "InvalidRecord"),
            ("boolean", True, "InvalidRecord"),
            ("null", None, "InvalidRecord"),
            ("array", [], "InvalidRecord"),
            ("object", {}, "InvalidRecord"),
            ("missing", None, "InvalidRecord"),
        )
        for label, replacement, expected in values:
            case = {"name": path + "/" + label, "path": path, "expected": expected}
            if label != "missing":
                case["replacement"] = replacement
            raw = canonical(version_corpus(case))
            result.append(case | {"raw_sha256": digest(raw), "bytes": len(raw)})
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    data = vectors() | {
        "evaluation_cases": evaluation_vectors(),
        "endpoint_cases": endpoint_vectors(),
        "numeric_cases": numeric_vectors(),
        "integrity_cases": integrity_vectors(),
        "version_cases": version_vectors(),
    }
    for path, value in ((OUTPUT, data), (SCHEMA, schema())):
        rendered = json.dumps(value, indent=2, ensure_ascii=True) + "\n"
        if args.write:
            path.write_text(rendered)
        elif json.loads(path.read_text()) != value:
            raise SystemExit("native consent oracle/schema drift")
    print("native consent independent oracle verified")
