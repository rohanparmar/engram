"""Independent first-lane native + Claim aggregate-I/O boundary, no parser reuse."""

import argparse
import base64
import hashlib
import json
from pathlib import Path

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "specs/homewalk-demo/v1/fixtures/native-proposed-budget.json"
)


def fixtures():
    base_path = OUTPUT.with_name("native-mapping.json")
    base = json.loads(base_path.read_bytes())
    selected = base64.b64decode(base["selected_member_base64"], validate=True)
    terms = {
        "assertion": len(bytes.fromhex(base["assertion_hex"])),
        "consent_corpus": len(base["material"]["consent_corpus_utf8"].encode()),
        "native_documents": sum(
            len(base64.b64decode(item["base64"], validate=True))
            for item in base["material"]["documents"]
        ),
        "native_selected_member": len(selected),
        "native_selected_mcap_catalog_read": len(selected),
        "mapping_ancillary_document": len(
            base64.b64decode(base["ancillary_ar_base64"], validate=True)
        ),
        "claim_and_identity_mcap_read": len(selected),
    }
    return {
        "provenance": "INDEPENDENT_SYNTHETIC_ORIGINAL_BYTE_LENGTHS_NOT_RESOURCE_BENCHMARK",
        "source_fixture_sha256": hashlib.sha256(base_path.read_bytes()).hexdigest(),
        "terms": terms,
        "exact_max_input_bytes": sum(terms.values()),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(fixtures(), indent=2) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native proposed Claim budget fixture drift")
    print(expected, end="")
