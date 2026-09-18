import assert from "node:assert/strict";
import test from "node:test";
import { validateLocalGlb } from "../../../ui/swarm/src/concept/local-glb.ts";

function glb(manifests: object[]): ArrayBuffer {
  const chunks = manifests.map((value) => {
    const text = JSON.stringify(value);
    return Buffer.from(text.padEnd(Math.ceil(text.length / 4) * 4, " "));
  });
  const bytes = Buffer.alloc(
    12 + chunks.reduce((sum, chunk) => sum + 8 + chunk.length, 0),
  );
  bytes.writeUInt32LE(0x46546c67, 0);
  bytes.writeUInt32LE(2, 4);
  bytes.writeUInt32LE(bytes.length, 8);
  let offset = 12;
  for (const chunk of chunks) {
    bytes.writeUInt32LE(chunk.length, offset);
    bytes.writeUInt32LE(0x4e4f534a, offset + 4);
    chunk.copy(bytes, offset + 8);
    offset += 8 + chunk.length;
  }
  return bytes.buffer.slice(
    bytes.byteOffset,
    bytes.byteOffset + bytes.byteLength,
  );
}

test("local collider accepts embedded material and rejects external resources", () => {
  assert.doesNotThrow(() =>
    validateLocalGlb(
      glb([{ asset: { version: "2.0" }, buffers: [{ byteLength: 0 }] }]),
    ),
  );
  for (const uri of [
    "https://example.invalid/a.bin",
    "relative.bin",
    "//example.invalid/a.png",
  ]) {
    assert.throws(
      () =>
        validateLocalGlb(
          glb([{ asset: { version: "2.0" }, images: [{ uri }] }]),
        ),
      /embed/,
    );
  }
});

test("GLB cannot hide a second JSON chunk from the local-resource guard", () => {
  assert.throws(
    () =>
      validateLocalGlb(
        glb([
          { asset: { version: "2.0" } },
          {
            asset: { version: "2.0" },
            buffers: [{ uri: "https://example.invalid/hidden.bin" }],
          },
        ]),
      ),
    /JSON|chunk/,
  );
  const truncated = glb([{ asset: { version: "2.0" } }]).slice(0, -4);
  assert.throws(() => validateLocalGlb(truncated), /length|structure/);
});
