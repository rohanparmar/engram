"""Independent closed input wires are not source authority or qualification."""

import json
from pathlib import Path
import unittest

from engram.homewalk_demo import ContractError
from engram.homewalk_review_inputs import (
    decode_observed_identity_declaration,
    decode_identity_mapping_effect,
    decode_predicate_teaching,
    decode_observation_measurement,
)

CORPUS = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/review-inputs.json"
DECODERS = {
    "declaration": decode_observed_identity_declaration,
    "effect": decode_identity_mapping_effect,
    "teaching": decode_predicate_teaching,
    "measurement": decode_observation_measurement,
}


class ReviewInputContracts(unittest.TestCase):
    def test_all_decoders_reject_oversized_payloads(self):
        for decoder in DECODERS.values():
            with self.subTest(decoder=decoder.__name__), self.assertRaises(ContractError):
                decoder(bytes(1_048_577))

    def test_independent_closed_assertions(self):
        for case in json.loads(CORPUS.read_text())["cases"]:
            with self.subTest(case=case["name"]):
                wire = bytes.fromhex(case["wire_hex"])
                decoder = DECODERS[case["kind"]]
                if "error" in case:
                    with self.assertRaises(ContractError) as caught:
                        decoder(wire)
                    self.assertEqual(caught.exception.code, case["error"])
                else:
                    decoder(wire)


if __name__ == "__main__":
    unittest.main()
