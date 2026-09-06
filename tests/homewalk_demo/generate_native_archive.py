"""Independent synthetic HOMEWALK_ZIP_V1 writer; no captured/native fixture copy."""

import argparse
import base64
import copy
import hashlib
import io
import json
import struct
import sys
import zipfile
import zlib

from generate_native_index_vectors import FIXTURES, canonical, seal

OUTPUT = FIXTURES / "native-archive.json"


def fixed_literals(content):
    # Precomputed RFC1951 literal codes, packed by bytes rather than bit lists.
    table = [
        (int(f"{48 + byte:08b}"[::-1], 2), 8)
        if byte < 144
        else (int(f"{400 + byte - 144:09b}"[::-1], 2), 9)
        for byte in range(256)
    ]
    output = bytearray()
    buffer, available = 3, 3
    for byte in content:
        code, width = table[byte]
        buffer |= code << available
        available += width
        while available >= 8:
            output.append(buffer & 255)
            buffer >>= 8
            available -= 8
    available += 7  # End-of-block code is seven zero bits.
    while available > 0:
        output.append(buffer & 255)
        buffer >>= 8
        available -= 8
    encoded = bytes(output)
    assert zlib.decompress(encoded, wbits=-15) == content
    return encoded


def archive(members, overrides=None):
    output = bytearray()
    central = bytearray()
    for path, content, method in members:
        name = path.encode()
        encoded = (overrides or {}).get(path)
        if encoded is None:
            encoded = content if method == 0 else fixed_literals(content)
        crc = zlib.crc32(content)
        offset = len(output)
        fields = (20, 0x800, method, 0, 33, crc, len(encoded), len(content), len(name), 0)
        output.extend(struct.pack("<I5H3I2H", 0x04034B50, *fields) + name + encoded)
        central.extend(
            struct.pack("<I6H3I5H2I", 0x02014B50, 0x32D, *fields, 0, 0, 0, 0o100600 << 16, offset)
            + name
        )
    offset = len(output)
    output.extend(central)
    end = len(output)
    count = len(members)
    output.extend(
        struct.pack("<IQ2H2I4Q", 0x06064B50, 44, 45, 45, 0, 0, count, count, len(central), offset)
    )
    output.extend(struct.pack("<IIQI", 0x07064B50, 0, end, 1))
    output.extend(struct.pack("<I4H2IH", 0x06054B50, 0, 0, 65535, 65535, 0xFFFFFFFF, 0xFFFFFFFF, 0))
    wire = bytes(output)
    with zipfile.ZipFile(io.BytesIO(wire)) as parsed:
        assert [(item.filename, parsed.read(item)) for item in parsed.infolist()] == [
            (path, content) for path, content, _ in members
        ]
    return wire


def package(artifacts=None):
    source = json.loads(base64.b64decode((FIXTURES / "native-package-index.base64").read_bytes()))
    entries = []
    members = []
    template = source["entries"][0]
    artifacts = (
        [bytes(range(256)), b"independent second artifact"] if artifacts is None else artifacts
    )
    contents = [
        ("SESSION_MANIFEST", "manifest", b'{"synthetic_session":"engram-only"}', 8),
        ("CLOCK_MAPPING", "clock", '{"synthetic_clock":"é☃ not-qualified"}'.encode(), 8),
    ] + [("ARTIFACT", "artifacts", content, 0) for content in artifacts]
    for kind, prefix, content, method in contents:
        digest = hashlib.sha256(content).hexdigest()
        entry = copy.deepcopy(template)
        path = {
            "SESSION_MANIFEST": "manifest/session.json",
            "CLOCK_MAPPING": f"clocks/{digest}.json",
        }.get(kind, f"{prefix}/sha256/{digest[:2]}/{digest}")
        entry.update(
            kind=kind,
            path=path,
            content_sha256=digest,
            artifact_id=template["artifact_id"] if kind == "ARTIFACT" else None,
            compression="STORE" if method == 0 else "DEFLATE_FIXED_V1",
            media_type="application/octet-stream" if method == 0 else "application/json",
            stored_size_bytes=len(content if method == 0 else fixed_literals(content)),
            uncompressed_size_bytes=len(content),
            parent_sha256=[],
        )
        entries.append(entry)
        members.append((entry["path"], content, method))
        if kind == "SESSION_MANIFEST":
            source["session_manifest_sha256"] = digest
    source["entries"] = sorted(entries, key=lambda entry: entry["path"])
    index = canonical(seal(source))
    return [("index/package-index.json", index, 8)] + sorted(members)


def expected():
    members = package()
    wire = archive(members)
    return {
        "provenance": "Engram-authored synthetic bytes; not native execution/capture/qualification",
        "archive_base64": base64.b64encode(wire).decode(),
        "archive_sha256": hashlib.sha256(wire).hexdigest(),
        "decoded_bytes": sum(len(content) for _, content, _ in members),
        "members": [
            {
                "path": path,
                "decoded_base64": base64.b64encode(content).decode(),
                "stored_base64": base64.b64encode(
                    content if method == 0 else fixed_literals(content)
                ).decode(),
            }
            for path, content, method in members
        ],
        "cases": negative_cases(members),
    }


def negative_cases(members):
    cases = []

    def add(name, changed, error, overrides=None):
        cases.append(
            {
                "name": name,
                "error": error,
                "archive_base64": base64.b64encode(archive(changed, overrides)).decode(),
            }
        )

    add("missing_last_member", members[:-1], "MemberMismatch")
    add("extra_member", members + [("zz-unindexed", b"extra", 0)], "MemberMismatch")
    add("duplicate_member", members[:2] + members[1:], "NonCanonical")
    add("unsorted_members", members[:1] + list(reversed(members[1:])), "NonCanonical")
    add("index_not_first", members[1:] + members[:1], "NonCanonical")
    add("stored_index", [(members[0][0], members[0][1], 0)] + members[1:], "NonCanonical")
    changed = list(members)
    path, content, method = changed[1]
    changed[1] = (path, b"!" + content[1:], method)
    add("changed_member_valid_crc", changed, "MemberMismatch")
    for name, settings in [
        ("dynamic_deflate", (9, zlib.Z_DEFAULT_STRATEGY)),
        ("stored_deflate", (0, zlib.Z_DEFAULT_STRATEGY)),
        ("fixed_lz_deflate", (9, zlib.Z_FIXED)),
    ]:
        compressor = zlib.compressobj(settings[0], zlib.DEFLATED, -15, 8, settings[1])
        encoded = compressor.compress(members[0][1]) + compressor.flush()
        assert encoded != fixed_literals(members[0][1])
        assert (encoded[0] >> 1) & 3 == {
            "dynamic_deflate": 2,
            "stored_deflate": 0,
            "fixed_lz_deflate": 1,
        }[name]
        add(name, members, "UnsupportedCompression", {members[0][0]: encoded})
    encoded = fixed_literals(members[0][1])
    add("extra_zero_after_deflate", members, "MemberMismatch", {members[0][0]: encoded + b"\0"})
    assert encoded[-1] & 0x80 == 0
    add(
        "nonzero_deflate_padding",
        members,
        "NonCanonical",
        {members[0][0]: encoded[:-1] + bytes([encoded[-1] | 0x80])},
    )
    index = json.loads(members[0][1])
    index["entries"][0]["stored_size_bytes"] += 1
    # Stored-size contradiction is forbidden by index owner before member use.
    add(
        "invalid_index_storage", [(members[0][0], canonical(seal(index)), 8)] + members[1:], "Index"
    )
    index = json.loads(members[0][1])
    index["index_sha256"] = "f" * 64
    add("wrong_index_hash", [(members[0][0], canonical(index), 8)] + members[1:], "Index")
    for name, mutate in [
        (
            "index_scope_drift",
            lambda value: value.update(
                session_id=value["session_id"].replace("00112233", "11112233")
            ),
        ),
        (
            "index_privacy_drift",
            lambda value: (
                value.update(privacy_label="RESTRICTED"),
                value["entries"][0].update(privacy_label="PUBLIC"),
            ),
        ),
        ("index_unknown_critical_field", lambda value: value.update(permission=True)),
    ]:
        index = json.loads(members[0][1])
        mutate(index)
        add(name, [(members[0][0], canonical(seal(index)), 8)] + members[1:], "Index")
    return cases


def boundary(name):
    if name in {"members", "members-over-limit"}:
        artifacts = 65533 if name == "members" else 65534
        wire = archive(package([number.to_bytes(4, "big") for number in range(artifacts)]))
        assert len(wire) < 67108864
        return wire
    length = 67100000
    for _ in range(3):
        members = package([b"x" * length])
        wire = archive(members)
        if len(wire) == 67108864:
            return wire
        length += 67108864 - len(wire)
    raise AssertionError("exact archive ceiling fixture did not converge")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--boundary", choices=["archive", "members", "members-over-limit"])
    args = parser.parse_args()
    if args.boundary:
        sys.stdout.buffer.write(boundary(args.boundary))
        raise SystemExit(0)
    value = expected()
    if args.write:
        OUTPUT.write_text(json.dumps(value, indent=2) + "\n")
    elif json.loads(OUTPUT.read_text()) != value:
        raise SystemExit("native archive fixture drift")
    print("Synthetic native archive: independent Python ZIP/DEFLATE/CRC oracle PASS")
