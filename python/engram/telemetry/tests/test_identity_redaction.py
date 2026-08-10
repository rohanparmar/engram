from __future__ import annotations

import json
import unittest
from dataclasses import replace

from opentelemetry import trace
from opentelemetry.trace import NonRecordingSpan, SpanContext, TraceFlags

from engram.telemetry.identity import IdentityError, SafeIdentity
from engram.telemetry.redaction import LogEvent, LogLevel, Redactor, SafeJsonLog, SafeLogError


class IdentityAndRedactionTest(unittest.TestCase):
    def setUp(self) -> None:
        self.identity = SafeIdentity.from_raw(
            key=b"k" * 32,
            site_id="site-SENSITIVE",
            robot_id="robot-SENSITIVE",
            object_ids=("object-SENSITIVE",),
        )
        span_context = SpanContext(
            trace_id=0x4BF92F3577B34DA6A3CE929D0E0E4736,
            span_id=0x00F067AA0BA902B7,
            is_remote=False,
            trace_flags=TraceFlags(TraceFlags.SAMPLED),
            trace_state=trace.TraceState(),
        )
        self.context = trace.set_span_in_context(NonRecordingSpan(span_context))

    def test_raw_identity_is_not_retained_and_domains_are_separate(self) -> None:
        rendered = repr(self.identity)
        self.assertNotIn("SENSITIVE", rendered)
        self.assertTrue(self.identity.site_id.startswith("b3k:v1:"))
        self.assertEqual(len(self.identity.site_id), len("b3k:v1:") + 32)
        self.assertNotEqual(self.identity.robot_id, self.identity.object_ids[0])

    def test_public_construction_cannot_label_raw_identity_as_a_hash(self) -> None:
        sentinel = "RAW-IDENTITY-SENTINEL"

        with self.assertRaises(IdentityError):
            SafeIdentity(site_id=sentinel, robot_id=sentinel, object_ids=(sentinel,))
        with self.assertRaises(IdentityError):
            replace(self.identity, _site_id=sentinel)
        with self.assertRaises(TypeError):
            type("UnsafeIdentity", (SafeIdentity,), {})

    def test_safe_log_rejects_duck_typed_identity(self) -> None:
        sentinel = "RAW-IMPOSTOR-SENTINEL"

        class Impostor:
            site_id = sentinel
            robot_id = sentinel
            object_ids = (sentinel,)

        record = SafeJsonLog(
            level=LogLevel.INFO,
            service="engram-hello",
            version="0.0.0",
            identity=Impostor(),
            reason_code="HELLO_OK",
            event=LogEvent.HELLO_COMPLETED,
        )
        with self.assertRaisesRegex(SafeLogError, "exact SafeIdentity"):
            record.render(context=self.context, timestamp_ns=42)

    def test_forged_or_tampered_construction_seal_fails_closed(self) -> None:
        pseudonym = f"b3k:v1:{'a' * 32}"
        forged = object.__new__(SafeIdentity)
        object.__setattr__(forged, "_site_id", pseudonym)
        object.__setattr__(forged, "_robot_id", pseudonym)
        object.__setattr__(forged, "_object_ids", (pseudonym,))

        with self.subTest(seal="missing"):
            self._assert_identity_rejected(forged)

        object.__setattr__(forged, "_construction_seal", object())
        with self.subTest(seal="wrong"):
            self._assert_identity_rejected(forged)

        tampered = SafeIdentity.from_raw(key=b"k" * 32, site_id="site")
        object.__setattr__(tampered, "_construction_seal", object())
        with self.subTest(seal="tampered-after-factory"):
            self._assert_identity_rejected(tampered)

    def test_emission_revalidates_the_sealed_identity(self) -> None:
        sentinel = "RAW-IDENTITY-SENTINEL"
        with self.assertRaises(IdentityError):
            object.__new__(SafeIdentity).span_attributes()

        field_values = {
            "_site_id": sentinel,
            "_robot_id": sentinel,
            "_object_ids": (sentinel,),
        }

        for field, value in field_values.items():
            with self.subTest(field=field):
                unsafe = SafeIdentity.from_raw(
                    key=b"k" * 32,
                    site_id="site",
                    robot_id="robot",
                    object_ids=("object",),
                )
                object.__setattr__(unsafe, field, value)

                self._assert_identity_rejected(unsafe)

    def test_key_and_cardinality_fail_closed(self) -> None:
        with self.assertRaises(IdentityError):
            SafeIdentity.from_raw(key=b"short", site_id="site")
        with self.assertRaises(IdentityError):
            SafeIdentity.from_raw(
                key=b"k" * 32,
                site_id="site",
                object_ids=tuple(f"object-{index}" for index in range(17)),
            )

    def test_default_log_is_correlated_and_payload_free(self) -> None:
        line = SafeJsonLog(
            level=LogLevel.INFO,
            service="engram-hello",
            version="0.0.0",
            identity=self.identity,
            reason_code="HELLO_OK",
            event=LogEvent.HELLO_COMPLETED,
        ).render(context=self.context, timestamp_ns=42)
        parsed = json.loads(line)
        self.assertEqual(parsed["trace_id"], "4bf92f3577b34da6a3ce929d0e0e4736")
        self.assertEqual(parsed["span_id"], "00f067aa0ba902b7")
        self.assertEqual(parsed["timestamp"], "42")
        self.assertNotIn("message", parsed)
        self.assertNotIn("SENSITIVE", line)

    def test_default_log_requires_trace_and_typed_reason_code(self) -> None:
        record = SafeJsonLog(
            level=LogLevel.INFO,
            service="engram-hello",
            version="0.0.0",
            identity=self.identity,
            reason_code="raw user message is forbidden",
            event=LogEvent.OPERATION_FAILED,
        )
        with self.assertRaises(SafeLogError):
            record.render(context=self.context)

    def test_recursive_redaction_is_case_insensitive_and_bounded(self) -> None:
        redacted = Redactor.redact(
            {
                "safe": "ok",
                "nested": {
                    "Authorization": "Bearer abc",
                    "payload": {"body": "private"},
                    "ordinary": "token=private",
                },
                "binary": b"private",
            }
        )
        rendered = json.dumps(redacted)
        self.assertIn("ok", rendered)
        self.assertNotIn("abc", rendered)
        self.assertNotIn("private", rendered)
        self.assertGreaterEqual(rendered.count("[REDACTED]"), 4)

    def _assert_identity_rejected(self, identity: SafeIdentity) -> None:
        with self.assertRaises(IdentityError):
            identity.site_id
        with self.assertRaises(IdentityError):
            identity.robot_id
        with self.assertRaises(IdentityError):
            identity.object_ids
        with self.assertRaises(IdentityError):
            identity.span_attributes()
        with self.assertRaises(IdentityError):
            SafeJsonLog(
                level=LogLevel.INFO,
                service="engram-hello",
                version="0.0.0",
                identity=identity,
                reason_code="HELLO_OK",
                event=LogEvent.HELLO_COMPLETED,
            ).render(context=self.context, timestamp_ns=42)


if __name__ == "__main__":
    unittest.main()
