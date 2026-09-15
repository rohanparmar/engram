"""Independent explicit-profile oracle; synthetic wire is not native acceptance."""

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram.homewalk_demo import ContractError
from engram.homewalk_ingest import decode_aa9_source_verification, decode_source_verification
from generate_fixtures import message
from generate_ingest import verification


class Aa9ProfileTest(unittest.TestCase):
    def test_profile_pairing_preserves_original_decoder_and_closed_shape(self):
        original = verification()
        aa9 = original | {
            1: ["engram.homewalk-source-verification/v2"],
            2: ["homewalk-aa9aad6-native-verification/v1"],
        }
        self.assertEqual(
            decode_aa9_source_verification(message(aa9)).native_profile,
            "homewalk-aa9aad6-native-verification/v1",
        )
        decode_source_verification(message(original))
        for decoder, fields in (
            (decode_source_verification, aa9),
            (decode_aa9_source_verification, original),
            (decode_aa9_source_verification, aa9 | {1: original[1]}),
            (decode_aa9_source_verification, aa9 | {2: original[2]}),
            (decode_aa9_source_verification, aa9 | {8: aa9[8][:-1]}),
            (decode_aa9_source_verification, aa9 | {7: [0]}),
            (decode_aa9_source_verification, aa9 | {19: [bytes([1, 2, 3])]}),
        ):
            with self.subTest(decoder=decoder.__name__, fields=fields):
                with self.assertRaises(ContractError):
                    decoder(message(fields))
        with self.assertRaises(ContractError):
            decode_aa9_source_verification(message(aa9) + b"\xa2\x06\x00")


if __name__ == "__main__":
    unittest.main()
