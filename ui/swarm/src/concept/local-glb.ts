/** Verify that a browser-selected collider is self-contained before parsing. */
export function validateLocalGlb(data: ArrayBuffer): void {
  const view = new DataView(data);
  if (
    data.byteLength < 20 ||
    view.getUint32(0, true) !== 0x46546c67 ||
    view.getUint32(4, true) !== 2
  )
    throw new Error("Invalid GLB header.");
  if (view.getUint32(8, true) !== data.byteLength)
    throw new Error("Invalid GLB length.");
  let offset = 12;
  let jsonEnd = 0;
  let binarySeen = false;
  while (offset < data.byteLength) {
    if (offset + 8 > data.byteLength)
      throw new Error("Invalid GLB chunk header.");
    const length = view.getUint32(offset, true);
    const type = view.getUint32(offset + 4, true);
    if (length % 4 !== 0 || offset + 8 + length > data.byteLength)
      throw new Error("Invalid GLB chunk length.");
    if (offset === 12) {
      if (type !== 0x4e4f534a)
        throw new Error("GLB must begin with one JSON chunk.");
      jsonEnd = offset + 8 + length;
    } else if (type === 0x004e4942 && !binarySeen) {
      binarySeen = true;
    } else {
      throw new Error(
        "Collider supports one JSON chunk and one optional binary chunk.",
      );
    }
    offset += 8 + length;
  }
  const manifest = JSON.parse(
    new TextDecoder().decode(data.slice(20, jsonEnd)),
  );
  if (
    [...(manifest.buffers ?? []), ...(manifest.images ?? [])].some(
      (asset: { uri?: string }) => asset.uri && !asset.uri.startsWith("data:"),
    )
  )
    throw new Error("Collider must embed all buffers and textures.");
}
