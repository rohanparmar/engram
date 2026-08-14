#!/usr/bin/env python3
"""Runtime shape checks for the generated Draft sync Protobuf binding."""

from __future__ import annotations

import hashlib
from pathlib import Path
import struct
import sys
import unittest


ROOT = Path(__file__).resolve().parents[1]
GEN_PYTHON = ROOT / "gen/python"
sys.path.insert(0, str(GEN_PYTHON))

from engram.v1 import common_pb2, event_pb2, sync_pb2  # noqa: E402


def round_trip(message: sync_pb2.SyncMessage) -> sync_pb2.SyncMessage:
    wire = message.SerializeToString(deterministic=True)
    parsed = sync_pb2.SyncMessage()
    parsed.ParseFromString(wire)
    return parsed


def event_batch_hash(event_wires: list[bytes]) -> bytes:
    preimage = [
        b"engram.append-events.batch-hash/draft-v1\0",
        struct.pack(">Q", len(event_wires)),
    ]
    for event_wire in event_wires:
        preimage.extend((struct.pack(">Q", len(event_wire)), event_wire))
    return hashlib.sha256(b"".join(preimage)).digest()


def operation_digest(message: sync_pb2.SyncMessage) -> bytes:
    body_name = message.WhichOneof("body")
    if body_name is None:
        raise AssertionError("operation digest requires one body")
    field_number = message.DESCRIPTOR.fields_by_name[body_name].number
    body_wire = getattr(message, body_name).SerializeToString(deterministic=True)
    preimage = b"".join(
        (
            b"ENGRAM\0SYNC_OPERATION\0DRAFT1\0",
            struct.pack(">I", (field_number << 3) | 2),
            struct.pack(">Q", len(body_wire)),
            body_wire,
        )
    )
    return hashlib.sha256(preimage).digest()


def validate_event_ack(
    ack: sync_pb2.SyncEventAck,
    batch_id: bytes,
    event_wires: list[bytes],
    session_id: bytes,
) -> None:
    if ack.batch_id != batch_id or ack.batch_hash != event_batch_hash(event_wires):
        raise AssertionError("Event acknowledgement does not bind the exact batch")
    if len(ack.sync_results) != len(event_wires):
        raise AssertionError("Event acknowledgement cardinality differs from the batch")
    for index, (result, event_wire) in enumerate(zip(ack.sync_results, event_wires)):
        event = event_pb2.EventEnvelope()
        event.ParseFromString(event_wire)
        event_digest = hashlib.sha256(event_wire).digest()
        receipt = result.durability_receipt
        if (
            result.input_index != index
            or result.event_id != event.event_id
            or result.event_wire_sha256 != event_digest
        ):
            raise AssertionError("Event result order, decoded ID, or exact-wire hash differs")
        if result.status not in {
            sync_pb2.EVENT_APPEND_STATUS_ACCEPTED,
            sync_pb2.EVENT_APPEND_STATUS_DUPLICATE,
        }:
            raise AssertionError("fixture result is not cursor-advancing")
        if (
            receipt.operation_id != batch_id
            or receipt.object_digest != event_digest
            or list(receipt.durable_object_ids) != [result.event_id]
            or receipt.session_id != session_id
            or receipt.authority != sync_pb2.HUB_DURABILITY_AUTHORITY_AUTHENTICATED_HUB
            or not receipt.HasField("persisted_at")
            or not receipt.HasField("signature")
            or receipt.signature.algorithm != "Ed25519"
            or not receipt.signature.key_id
            or not receipt.signature.value
            or not receipt.signature.HasField("signed_at")
            or receipt.signature.signed_at != receipt.persisted_at
        ):
            raise AssertionError("item receipt does not bind its Event result")


class SyncGeneratedContractsTest(unittest.TestCase):
    def test_sequence_zero_cursor_presence_survives_round_trip(self) -> None:
        message = sync_pb2.SyncMessage(message_id=b"hello-1")
        message.hello.protocol_versions.add(canonical_semver="1.0.0-draft.1")
        message.hello.resume_cursor.opaque_token = b"cursor"
        message.hello.resume_cursor.durably_resolved_through_source_sequence = 0
        message.operation_digest = operation_digest(message)

        parsed = round_trip(message)

        self.assertEqual(parsed.WhichOneof("body"), "hello")
        self.assertTrue(
            parsed.hello.resume_cursor.HasField("durably_resolved_through_source_sequence")
        )
        self.assertEqual(parsed.hello.resume_cursor.durably_resolved_through_source_sequence, 0)
        self.assertEqual(parsed.operation_digest, operation_digest(parsed))

    def test_exact_wire_partial_ack_binds_each_durable_result(self) -> None:
        event_id = bytes.fromhex("018f05d9e12370008000000000000001")
        session_id = bytes.fromhex("018f05d9e12370008000000000000002")
        event = event_pb2.EventEnvelope(event_id=event_id)
        event.source_sequence = 0
        event_wires = [event.SerializeToString(deterministic=True)]
        message = sync_pb2.SyncMessage(
            message_id=b"ack-1",
            session_id=session_id,
            in_reply_to_message_id=b"batch-1",
        )
        message.event_ack.batch_id = b"batch-1"
        message.event_ack.batch_hash = event_batch_hash(event_wires)
        message.event_ack.committed_cursor.opaque_token = b"cursor-1"
        result = message.event_ack.sync_results.add(
            input_index=0,
            event_id=event_id,
            event_wire_sha256=hashlib.sha256(event_wires[0]).digest(),
            status=sync_pb2.EVENT_APPEND_STATUS_ACCEPTED,
        )
        result.durability_receipt.receipt_id = b"receipt-0"
        result.durability_receipt.operation_id = b"batch-1"
        result.durability_receipt.object_digest = hashlib.sha256(event_wires[0]).digest()
        result.durability_receipt.durable_object_ids.append(event_id)
        result.durability_receipt.session_id = session_id
        result.durability_receipt.persisted_at.seconds = 1_723_456_789
        result.durability_receipt.authority = sync_pb2.HUB_DURABILITY_AUTHORITY_AUTHENTICATED_HUB
        result.durability_receipt.signature.algorithm = "Ed25519"
        result.durability_receipt.signature.key_id = b"draft-hub-key"
        result.durability_receipt.signature.value = b"draft-signature-shape"
        result.durability_receipt.signature.signed_at.CopyFrom(
            result.durability_receipt.persisted_at
        )
        message.operation_digest = operation_digest(message)

        parsed = round_trip(message)
        self.assertEqual(parsed.operation_digest, operation_digest(parsed))
        validate_event_ack(parsed.event_ack, b"batch-1", event_wires, session_id)

        self.assertEqual(parsed.WhichOneof("body"), "event_ack")
        self.assertEqual(len(parsed.event_ack.sync_results), 1)
        self.assertEqual(parsed.event_ack.sync_results[0].input_index, 0)
        self.assertEqual(
            list(parsed.event_ack.sync_results[0].durability_receipt.durable_object_ids),
            [event_id],
        )

        other_event_id = bytes.fromhex("018f05d9e12370008000000000000003")
        parsed.event_ack.sync_results[0].event_id = other_event_id
        parsed.event_ack.sync_results[0].durability_receipt.durable_object_ids[0] = other_event_id
        with self.assertRaisesRegex(AssertionError, "decoded ID"):
            validate_event_ack(parsed.event_ack, b"batch-1", event_wires, session_id)

        parsed.event_ack.sync_results[0].event_id = event_id
        parsed.event_ack.sync_results[0].durability_receipt.durable_object_ids[0] = event_id
        parsed.event_ack.sync_results[0].durability_receipt.operation_id = b"other-batch"
        with self.assertRaisesRegex(AssertionError, "item receipt"):
            validate_event_ack(parsed.event_ack, b"batch-1", event_wires, session_id)

    def test_every_added_ack_is_a_distinct_stream_body(self) -> None:
        candidates = {
            "evidence_manifest_ack": sync_pb2.SyncMessage(
                evidence_manifest_ack=sync_pb2.EvidenceManifestAck(manifest_id=b"manifest")
            ),
            "evidence_upload_complete": sync_pb2.SyncMessage(
                evidence_upload_complete=sync_pb2.EvidenceUploadComplete(ticket_id=b"ticket")
            ),
            "evidence_durability_ack": sync_pb2.SyncMessage(
                evidence_durability_ack=sync_pb2.EvidenceDurabilityAck(evidence_id=b"evidence")
            ),
            "artifact_package_ack": sync_pb2.SyncMessage(
                artifact_package_ack=sync_pb2.ArtifactPackageAck(
                    package_id=b"package",
                    status=sync_pb2.ARTIFACT_PACKAGE_STATUS_STAGED,
                )
            ),
            "backpressure_ack": sync_pb2.SyncMessage(
                backpressure_ack=sync_pb2.SyncBackpressureAck(
                    directive_id=b"directive",
                    status=sync_pb2.SYNC_DIRECTIVE_STATUS_APPLIED,
                )
            ),
        }
        for expected, message in candidates.items():
            with self.subTest(body=expected):
                self.assertEqual(round_trip(message).WhichOneof("body"), expected)

    def test_error_code_used_for_operation_digest_conflict_is_allocated(self) -> None:
        self.assertEqual(common_pb2.ENGRAM_ERROR_CODE_HASH_MISMATCH, 12)


if __name__ == "__main__":
    unittest.main()
