from __future__ import annotations

import unittest

from opentelemetry import trace
from opentelemetry.trace import NonRecordingSpan, SpanContext, TraceFlags

from engram.telemetry.propagation import (
    PropagationError,
    PropagationReason,
    extract_grpc_metadata,
    extract_nats_headers,
    inject_grpc_metadata,
    inject_nats_headers,
)


class PropagationTest(unittest.TestCase):
    def setUp(self) -> None:
        span_context = SpanContext(
            trace_id=0x4BF92F3577B34DA6A3CE929D0E0E4736,
            span_id=0x00F067AA0BA902B7,
            is_remote=False,
            trace_flags=TraceFlags(TraceFlags.SAMPLED),
            trace_state=trace.TraceState(),
        )
        self.context = trace.set_span_in_context(NonRecordingSpan(span_context))

    def test_grpc_to_nats_preserves_trace_without_baggage(self) -> None:
        grpc = list(inject_grpc_metadata(self.context))
        grpc.extend(
            [
                ("baggage", "tenant=raw-sensitive"),
                ("authorization", "Bearer raw-sensitive"),
                ("x-request-field", "raw-sensitive"),
            ]
        )
        extracted = extract_grpc_metadata(grpc)
        nats = inject_nats_headers(extracted)
        self.assertEqual(set(nats), {"traceparent"})
        self.assertNotIn("raw-sensitive", repr(nats))
        nats_context = extract_nats_headers(nats)
        self.assertEqual(
            trace.get_current_span(nats_context).get_span_context().trace_id,
            trace.get_current_span(self.context).get_span_context().trace_id,
        )

    def test_duplicate_mixed_case_traceparent_is_rejected(self) -> None:
        metadata = [
            ("traceparent", "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"),
            ("TraceParent", "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b8-01"),
        ]
        with self.assertRaises(PropagationError) as raised:
            extract_grpc_metadata(metadata)
        self.assertEqual(raised.exception.reason, PropagationReason.DUPLICATE_FIELD)

    def test_binary_malformed_and_oversized_contexts_are_rejected(self) -> None:
        with self.assertRaises(PropagationError) as binary:
            extract_grpc_metadata([("traceparent", b"binary")])
        self.assertEqual(binary.exception.reason, PropagationReason.BINARY_FIELD)

        with self.assertRaises(PropagationError) as malformed:
            extract_nats_headers({"traceparent": "not-w3c"})
        self.assertEqual(malformed.exception.reason, PropagationReason.INVALID_TRACE_CONTEXT)

        valid = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"
        with self.assertRaises(PropagationError) as oversized:
            extract_nats_headers({"traceparent": valid, "tracestate": "x=" + "a" * 1024})
        self.assertEqual(oversized.exception.reason, PropagationReason.BUDGET_EXCEEDED)


if __name__ == "__main__":
    unittest.main()
