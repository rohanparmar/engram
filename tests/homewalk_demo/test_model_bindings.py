"""Independent Draft binding consumer; never registers or qualifies a model."""

from pathlib import Path
import hashlib
import json
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError
from engram.homewalk_model_binding import decode_model_binding
from generate_fixtures import message, uuid
from generate_model_bindings import fixtures


class ModelBindingTests(unittest.TestCase):
    def test_shared_corpus_and_independent_manifest_wire_identity(self):
        document = json.loads(
            (ROOT / "specs/homewalk-demo/v1/fixtures/model-bindings.json").read_text()
        )
        self.assertEqual(document, fixtures())
        for case in document["cases"]:
            with self.subTest(case=case["name"]):
                try:
                    value = decode_model_binding(bytes.fromhex(case["wire_hex"]))
                except ContractError as error:
                    self.assertEqual(error.code, case["error"])
                else:
                    self.assertIsNone(case["error"])
                    self.assertEqual(
                        hashlib.sha256(
                            value.manifest.SerializeToString(deterministic=True)
                        ).hexdigest(),
                        case["manifest_wire_sha256"],
                    )

    def test_independent_exact_proposer_manifest_and_closed_fields(self):
        manifest = {
            1: [uuid(1)],
            2: ["synthetic-v1"],
            3: ["synthetic-test-only"],
            4: [bytes([2])],
            5: ["image"],
            9: ["recorded-fixture"],
            10: [1],
            11: [bytes([2])],
            13: ["NOASSERTION-fixture"],
            14: ["fixture:non-executable"],
            15: ["proposer"],
            16: [bytes([7]) * 32],
        }
        wire = lambda fields: message(
            {1: ["engram.homewalk-model-binding/v1"], 2: [message(fields)], 3: [uuid(2)]}
        )
        value = decode_model_binding(wire(manifest))
        self.assertEqual(value.SerializeToString(deterministic=True), wire(manifest))
        self.assertEqual(value.manifest.model_id, uuid(1))
        for fields in (
            manifest | {4: [bytes([99])]},
            manifest | {6: [b""]},
            manifest | {15: ["belief_writer"]},
            manifest | {12: [b""]},
            manifest | {2: ["unbounded version"]},
            manifest | {17: [1]},
        ):
            with self.subTest(fields=fields):
                with self.assertRaises(ContractError):
                    decode_model_binding(wire(fields))


if __name__ == "__main__":
    unittest.main()
