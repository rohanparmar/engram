"""Independent synthetic native OBJECT input; no original fixture is changed."""

import argparse
import base64
import io
import json
from pathlib import Path
import zipfile

from generate_fixtures import message
from generate_native_import import fixtures as import_fixture
from generate_native_material import assertion
from generate_native_observations import vector
from generate_native_observed_binding import repack

OUTPUT = Path(__file__).resolve().parents[2] / "specs/homewalk-demo/v1/fixtures/native-mapping.json"


def fixtures():
    original = import_fixture()
    material = original["material"]
    archive_raw = base64.b64decode(material["documents"][0]["base64"], validate=True)
    with zipfile.ZipFile(io.BytesIO(archive_raw)) as archive:
        ar = json.loads(archive.read(material["member_paths"]["anchor"]))
    ar.pop("artifact_sha256")
    ar["anchors"][0]["kind"] = "OBJECT"
    ar["anchors"][0]["anchor_id"] = "engram-fixture-object-a"
    raw = vector("native-mapping-object", ar)["raw_json"].encode()
    original["material"] = repack(material, raw)
    fields, selected = assertion(original["material"])
    descriptor = json.loads(original["installation"]["descriptor_utf8"])
    for field, name in ((3, "verifier_artifact"), (20, "export_policy")):
        ref = descriptor[name]
        fields[field] = [
            message(
                {1: [ref["name"]], 2: [ref["version"]], 3: [bytes.fromhex(ref["content_sha256"])]}
            )
        ]
    original.update(
        provenance="ENGRAM_SYNTHETIC_REVIEWED_OBJECT_MAPPING_NOT_NATIVE_EXECUTION",
        assertion_hex=message(fields).hex(),
        selected_member_base64=base64.b64encode(selected).decode(),
        ancillary_ar_base64=base64.b64encode(raw).decode(),
        native_anchor_id="engram-fixture-object-a",
        review_decision=1,
        extra_bridge_event_types=[
            "engram.homewalk.identity.mapping.recorded",
            "engram.homewalk.model.binding.recorded",
            "engram.homewalk.identity.observed",
        ],
    )
    return original


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native mapping fixture drift")
    print("Synthetic native OBJECT and selected manifest parent retained; no qualification")
