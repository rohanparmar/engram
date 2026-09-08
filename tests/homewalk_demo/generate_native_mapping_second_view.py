"""Two original synthetic native OBJECT anchors; preserve the first fixture."""

import argparse
import base64
import copy
import json
from pathlib import Path

from generate_fixtures import message
from generate_native_mapping import fixtures as first_fixture
from generate_native_material import assertion
from generate_native_observations import vector
from generate_native_observed_binding import repack

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/native-mapping-second-view.json"
)


def fixtures():
    value = first_fixture()
    ar = json.loads(base64.b64decode(value["ancillary_ar_base64"], validate=True))
    ar.pop("artifact_sha256")
    ar["anchors"][0]["classification"]["label"] = "synthetic-lookalike-mug"
    other = copy.deepcopy(ar["anchors"][0])
    other["anchor_id"] = "engram-fixture-object-b"
    ar["anchors"].append(other)
    raw = vector("native-mapping-two-anchors", ar)["raw_json"].encode()
    value["material"] = repack(value["material"], raw)
    fields, selected = assertion(value["material"])
    descriptor = json.loads(value["installation"]["descriptor_utf8"])
    for field, name in ((3, "verifier_artifact"), (20, "export_policy")):
        ref = descriptor[name]
        fields[field] = [
            message(
                {
                    1: [ref["name"]],
                    2: [ref["version"]],
                    3: [bytes.fromhex(ref["content_sha256"])],
                }
            )
        ]
    value.update(
        assertion_hex=message(fields).hex(),
        selected_member_base64=base64.b64encode(selected).decode(),
        ancillary_ar_base64=base64.b64encode(raw).decode(),
        second_native_anchor_id=other["anchor_id"],
        selected_frame=0,
        provenance="ENGRAM_SYNTHETIC_TWO_ANCHOR_REVIEW_NOT_GEOMETRIC_OR_DEVICE_QUALIFICATION",
    )
    return value


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native second-view fixture drift")
    print("Two synthetic anchors; original MCAP and first mapping fixture unchanged")
