"""Independent native index hash vectors, not archive/device verification."""

import argparse
import base64
import copy
import hashlib
import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "specs/homewalk-demo/v1/fixtures"
OUTPUT = FIXTURES / "native-index-vectors.json"


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def seal(value):
    value = copy.deepcopy(value)
    frames = bytearray(b"homewalk-package-logical-content\0v1\0")

    def frame(label, content):
        label = label.encode()
        if isinstance(content, str):
            content = content.encode()
        frames.extend(struct.pack(">I", len(label)) + label)
        frames.extend(struct.pack(">Q", len(content)) + content)

    for field in (
        "session_id",
        "session_manifest_sha256",
        "privacy_label",
        "applicability",
        "degraded_state",
    ):
        frame(field, value[field] or "")
    for entry in value["entries"]:
        for field in (
            "path",
            "kind",
            "content_sha256",
            "uncompressed_size_bytes",
            "media_type",
            "artifact_id",
            "privacy_label",
            "applicability",
            "degraded_state",
        ):
            content = entry[field]
            frame(
                "entry:" + field,
                struct.pack(">Q", content) if field == "uncompressed_size_bytes" else content or "",
            )
        for parent in entry["parent_sha256"]:
            frame("entry:parent_sha256", parent)
    for key, content in sorted(value["extensions"].items()):
        frame("extension:" + key, content)
    value["content_sha256"] = hashlib.sha256(frames).hexdigest()
    value.pop("index_sha256", None)
    value["index_sha256"] = hashlib.sha256(canonical(value)).hexdigest()
    return value


def vectors():
    original = base64.b64decode((FIXTURES / "native-package-index.base64").read_bytes())
    source = json.loads(original)
    assert canonical(seal(source)) == original
    cases = []

    def add(name, value):
        result = seal(value)
        wire = canonical(result)
        cases.append(
            {
                "name": name,
                "wire_base64": base64.b64encode(wire).decode(),
                "exact_sha256": hashlib.sha256(wire).hexdigest(),
                "index_sha256": result["index_sha256"],
                "content_sha256": result["content_sha256"],
            }
        )

    add("golden", source)
    value = copy.deepcopy(source)
    value["entries"][2]["stored_size_bytes"] += 1
    add("metadata_storage_not_logical_content", value)
    value = copy.deepcopy(source)
    value["applicability"] = "DEGRADED"
    value["degraded_state"] = "é" * 128
    add("exact_256_utf8_degradation", value)
    value["degraded_state"] = "a\u0001b"
    add("native_canonical_control_escape", value)
    value = copy.deepcopy(source)
    value["applicability"] = "NOT_APPLICABLE"
    add("not_applicable_preserved", value)
    value = copy.deepcopy(source)
    value["entries"][1]["artifact_id"] = value["entries"][0]["artifact_id"]
    add("duplicate_artifact_identity_is_ambiguous", value)
    value = copy.deepcopy(source)
    value["entries"][2]["stored_size_bytes"] = 0
    value["entries"][2]["uncompressed_size_bytes"] = 0
    add("zero_metadata", value)
    value["entries"][2]["stored_size_bytes"] = 1
    value["entries"][2]["uncompressed_size_bytes"] = 100
    add("exact_compression_ratio", value)
    value = copy.deepcopy(source)
    value["entries"][0]["uncompressed_size_bytes"] = 68719476736
    value["entries"][0]["stored_size_bytes"] = 68719476736
    add("native_entry_limit_not_runtime_archive_limit", value)
    value = copy.deepcopy(source)
    value["entries"][0]["parent_sha256"] = [f"{number:064x}" for number in range(128)]
    add("exact_parent_limit", value)
    value = copy.deepcopy(source)
    extension = copy.deepcopy(value["entries"][0])
    extension.update(
        kind="EXTENSION",
        artifact_id=None,
        path="extensions/acme.example/sha256/99/" + extension["content_sha256"],
    )
    value["entries"].append(extension)
    value["entries"].sort(key=lambda entry: entry["path"])
    add("content_addressed_extension", value)
    return {
        "profile": "homewalk-fceb11b-native-index-consistency/v1",
        "qualification": "NOT_EVALUATED",
        "cases": cases,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expected = json.dumps(vectors(), indent=2, ensure_ascii=False) + "\n"
    if args.write:
        OUTPUT.write_text(expected)
    elif OUTPUT.read_text() != expected:
        raise SystemExit("native index vector drift")
    print("Native index vectors verified; no native qualification")
