import { blake3 } from "@noble/hashes/blake3.js";
import { clone, create, fromBinary, toBinary } from "@bufbuild/protobuf";
import {
  AnySchema,
  TimestampSchema,
  type Timestamp,
} from "@bufbuild/protobuf/wkt";
import {
  HybridLogicalClockSchema,
  PrivacyClass,
  Region2DSchema,
  Region3DSchema,
  RetentionClass,
  SignatureSchema,
  EvidenceReferenceSchema,
  type EvidenceReference,
} from "../../../../gen/typescript/engram/v1/common_pb.ts";
import {
  EvidenceKind,
  EvidenceObjectSchema,
  EventEnvelopeSchema,
  type EventEnvelope,
  type EvidenceObject,
} from "../../../../gen/typescript/engram/v1/event_pb.ts";
import {
  createPrivateKey,
  createPublicKey,
  sign as ed25519Sign,
  verify as ed25519Verify,
} from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

const PROFILE = "engram-golden-event-v1";
const HASH_DOMAIN = Buffer.from("ENGRAM\0GOLDEN_EVENT_HASH\0V1\0", "utf8");
const SIGNATURE_DOMAIN = Buffer.from(
  "ENGRAM\0GOLDEN_EVENT_SIGNATURE\0V1\0",
  "utf8",
);
const PAYLOAD_TYPE_URL = "type.googleapis.com/engram.v1.EvidenceObject";
const SIGNATURE_ALGORITHM = "Ed25519";
const SOURCE_SEQUENCE = 9_007_199_254_740_993n;
const PAYLOAD_BYTE_SIZE = 9_007_199_254_740_995n;
const OBSERVED_SECONDS = 1_785_853_800n;
const OBSERVED_NANOS = 123_456_789;
const RECORDED_SECONDS = 1_785_853_802n;
const RECORDED_NANOS = 223_456_789;
const HLC_PHYSICAL_TIME_MS = 1_785_853_800_123n;

class VerificationError extends Error {
  public constructor(
    public readonly code: string,
    detail = "",
  ) {
    super(detail === "" ? code : `${code}: ${detail}`);
  }
}

class LosslessEnvelope {
  readonly #originalWire: Uint8Array;
  readonly #typed: EventEnvelope;

  private constructor(wire: Uint8Array, typed: EventEnvelope) {
    this.#originalWire = new Uint8Array(wire);
    this.#typed = clone(EventEnvelopeSchema, typed);
  }

  public static parse(wire: Uint8Array): LosslessEnvelope {
    try {
      return new LosslessEnvelope(wire, fromBinary(EventEnvelopeSchema, wire));
    } catch (error) {
      throw new VerificationError("DECODE_ERROR", String(error));
    }
  }

  public typedView(): EventEnvelope {
    return clone(EventEnvelopeSchema, this.#typed);
  }

  public forwardBytes(): Uint8Array {
    return new Uint8Array(this.#originalWire);
  }
}

function fromHex(value: string): Uint8Array {
  return Uint8Array.from(Buffer.from(value, "hex"));
}

function toHex(value: Uint8Array): string {
  return Buffer.from(value).toString("hex");
}

function equalBytes(left: Uint8Array, right: Uint8Array): boolean {
  return Buffer.from(left).equals(Buffer.from(right));
}

function eventId(): Uint8Array {
  return fromHex("01989abc000070008000000000000001");
}

function tenantId(): Uint8Array {
  return fromHex("01989abc000070008000000000000002");
}

function siteId(): Uint8Array {
  return fromHex("01989abc000070008000000000000003");
}

function sourceActorId(): Uint8Array {
  return fromHex("01989abc000070008000000000000004");
}

function robotId(): Uint8Array {
  return fromHex("01989abc000070008000000000000005");
}

function robotBootId(): Uint8Array {
  return fromHex("01989abc000070008000000000000006");
}

function causalParentIds(): Uint8Array[] {
  return [
    fromHex("01989abc000070008000000000000007"),
    fromHex("01989abc000070008000000000000008"),
  ];
}

function evidenceIds(): [Uint8Array, Uint8Array] {
  return [
    fromHex("01989abc000070008000000000000009"),
    fromHex("01989abc00007000800000000000000a"),
  ];
}

function keyReference(): Uint8Array {
  return fromHex("01989abc00007000800000000000000b");
}

function traceId(): Uint8Array {
  return fromHex("102132435465768798a9bacbdcedfe0f");
}

function publicTestSeed(): Uint8Array {
  return fromHex(
    "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
  );
}

function publicTestKey(): Uint8Array {
  return fromHex(
    "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
  );
}

function timestamp(seconds: bigint, nanos: number): Timestamp {
  return create(TimestampSchema, { seconds, nanos });
}

function keyId(): Uint8Array {
  return blake3(publicTestKey()).slice(0, 16);
}

function privateKeyObject(): ReturnType<typeof createPrivateKey> {
  const prefix = Buffer.from("302e020100300506032b657004220420", "hex");
  return createPrivateKey({
    key: Buffer.concat([prefix, Buffer.from(publicTestSeed())]),
    format: "der",
    type: "pkcs8",
  });
}

function publicKeyObject(): ReturnType<typeof createPublicKey> {
  const prefix = Buffer.from("302a300506032b6570032100", "hex");
  return createPublicKey({
    key: Buffer.concat([prefix, Buffer.from(publicTestKey())]),
    format: "der",
    type: "spki",
  });
}

function constructUnsignedEvent(): EventEnvelope {
  const identifiers = evidenceIds();
  const payload = create(EvidenceObjectSchema, {
    evidenceId: identifiers[0],
    siteId: siteId(),
    kind: EvidenceKind.IMAGE,
    uri: "mcap://site-fixture/camera/front/000042",
    mimeType: "image/jpeg",
    byteSize: PAYLOAD_BYTE_SIZE,
    sha256: Uint8Array.from({ length: 32 }, (_, index) => index),
    createdAt: timestamp(OBSERVED_SECONDS, OBSERVED_NANOS),
    encrypted: true,
    keyReference: keyReference(),
    retentionClass: RetentionClass.TASK_WINDOW,
    privacyClass: PrivacyClass.SENSITIVE_PERSONAL,
    sourceActorId: sourceActorId(),
  });
  const first = create(EvidenceReferenceSchema, {
    evidenceId: identifiers[0],
    startTime: timestamp(OBSERVED_SECONDS, OBSERVED_NANOS),
    endTime: timestamp(OBSERVED_SECONDS + 1n, OBSERVED_NANOS),
    frameStart: 0n,
    frameEnd: 42n,
    region2d: create(Region2DSchema, {
      x: 0.125,
      y: 0.25,
      width: 0.5,
      height: 0.375,
    }),
    coordinateFrame: "camera_front_optical",
    channelOrTopic: "/camera/front/image_raw",
  });
  const second = create(EvidenceReferenceSchema, {
    evidenceId: identifiers[1],
    startTime: timestamp(OBSERVED_SECONDS, 100_000_000),
    endTime: timestamp(OBSERVED_SECONDS + 2n, 100_000_000),
    coordinateFrame: "microphone_front",
    channelOrTopic: "/microphone/front/audio",
    transcriptSpan: "sample:1200-1840",
  });
  return create(EventEnvelopeSchema, {
    eventId: eventId(),
    tenantId: tenantId(),
    siteId: siteId(),
    sourceActorId: sourceActorId(),
    robotId: robotId(),
    robotBootId: robotBootId(),
    sourceSequence: SOURCE_SEQUENCE,
    observedAt: timestamp(OBSERVED_SECONDS, OBSERVED_NANOS),
    recordedAt: timestamp(RECORDED_SECONDS, RECORDED_NANOS),
    clockUncertaintyMs: 37,
    hlc: create(HybridLogicalClockSchema, {
      physicalTimeMs: HLC_PHYSICAL_TIME_MS,
      logicalCounter: 7,
      nodeId: Buffer.from("edge-a", "utf8"),
      sourceClockUncertaintyMs: 37,
    }),
    eventType: "engram.evidence.image.observed",
    schemaVersion: "draft-0001",
    payload: create(AnySchema, {
      typeUrl: PAYLOAD_TYPE_URL,
      value: toBinary(EvidenceObjectSchema, payload),
    }),
    causalParentIds: causalParentIds(),
    evidenceRefs: [first, second],
    traceId: traceId(),
    privacyClass: PrivacyClass.SENSITIVE_PERSONAL,
    retentionClass: RetentionClass.TASK_WINDOW,
  });
}

function canonicalContent(event: EventEnvelope): Uint8Array {
  const content = fromBinary(
    EventEnvelopeSchema,
    toBinary(EventEnvelopeSchema, event, { writeUnknownFields: false }),
  );
  content.contentHash = new Uint8Array();
  content.signature = undefined;
  return toBinary(EventEnvelopeSchema, content, { writeUnknownFields: false });
}

function hashPreimage(content: Uint8Array): Uint8Array {
  const length = Buffer.alloc(8);
  length.writeBigUInt64BE(BigInt(content.length));
  return Uint8Array.from(
    Buffer.concat([HASH_DOMAIN, length, Buffer.from(content)]),
  );
}

function computeContentHash(event: EventEnvelope): Uint8Array {
  return blake3(hashPreimage(canonicalContent(event)));
}

function uint32(value: number): Buffer {
  const output = Buffer.alloc(4);
  output.writeUInt32BE(value);
  return output;
}

function int64(value: bigint): Buffer {
  const output = Buffer.alloc(8);
  output.writeBigInt64BE(value);
  return output;
}

function signaturePreimage(event: EventEnvelope): Uint8Array {
  const signature = event.signature;
  if (signature?.signedAt === undefined || event.contentHash.length !== 32) {
    throw new VerificationError("SIGNATURE_METADATA_INVALID");
  }
  const algorithm = Buffer.from(signature.algorithm, "utf8");
  return Uint8Array.from(
    Buffer.concat([
      SIGNATURE_DOMAIN,
      uint32(event.contentHash.length),
      Buffer.from(event.contentHash),
      uint32(algorithm.length),
      algorithm,
      uint32(signature.keyId.length),
      Buffer.from(signature.keyId),
      int64(signature.signedAt.seconds),
      uint32(signature.signedAt.nanos),
    ]),
  );
}

function constructSignedEvent(): EventEnvelope {
  const event = constructUnsignedEvent();
  event.contentHash = computeContentHash(event);
  event.signature = create(SignatureSchema, {
    algorithm: SIGNATURE_ALGORITHM,
    keyId: keyId(),
    signedAt: timestamp(RECORDED_SECONDS, RECORDED_NANOS),
  });
  event.signature.value = Uint8Array.from(
    ed25519Sign(
      null,
      Buffer.from(signaturePreimage(event)),
      privateKeyObject(),
    ),
  );
  return event;
}

function decodePayload(event: EventEnvelope): EvidenceObject {
  if (event.payload?.typeUrl !== PAYLOAD_TYPE_URL) {
    throw new VerificationError("UNSUPPORTED_PAYLOAD");
  }
  let payload: EvidenceObject;
  try {
    payload = fromBinary(EvidenceObjectSchema, event.payload.value);
  } catch (error) {
    throw new VerificationError("PAYLOAD_DECODE_ERROR", String(error));
  }
  const known = toBinary(EvidenceObjectSchema, payload, {
    writeUnknownFields: false,
  });
  if (!equalBytes(known, event.payload.value)) {
    throw new VerificationError(
      "NON_CANONICAL_OR_UNKNOWN_FIELDS",
      "Any payload is unknown-bearing or noncanonical",
    );
  }
  if (payload.metadata !== undefined) {
    throw new VerificationError(
      "PROFILE_VIOLATION",
      "Struct metadata is forbidden",
    );
  }
  return payload;
}

function parseAndValidateWire(wire: Uint8Array): EventEnvelope {
  let event: EventEnvelope;
  try {
    event = fromBinary(EventEnvelopeSchema, wire);
  } catch (error) {
    throw new VerificationError("DECODE_ERROR", String(error));
  }
  const known = toBinary(EventEnvelopeSchema, event, {
    writeUnknownFields: false,
  });
  if (!equalBytes(known, wire)) {
    throw new VerificationError(
      "NON_CANONICAL_OR_UNKNOWN_FIELDS",
      "outer event is unknown-bearing or noncanonical",
    );
  }
  decodePayload(event);
  for (const reference of event.evidenceRefs) {
    validateEvidenceReference(reference);
  }
  return event;
}

function validateEvidenceReference(reference: EvidenceReference): void {
  if (reference.metadata !== undefined) {
    throw new VerificationError(
      "PROFILE_VIOLATION",
      "Struct metadata is forbidden",
    );
  }
  const regions = [
    reference.region2d === undefined
      ? []
      : [
          reference.region2d.x,
          reference.region2d.y,
          reference.region2d.width,
          reference.region2d.height,
        ],
    reference.region3d === undefined
      ? []
      : [
          reference.region3d.minXM,
          reference.region3d.minYM,
          reference.region3d.minZM,
          reference.region3d.maxXM,
          reference.region3d.maxYM,
          reference.region3d.maxZM,
        ],
  ];
  if (regions.some((region) => !region.every(Number.isFinite))) {
    throw new VerificationError(
      "PROFILE_VIOLATION",
      "non-finite geometry is forbidden",
    );
  }
}

function verifyWire(wire: Uint8Array): EventEnvelope {
  const event = parseAndValidateWire(wire);
  if (
    event.contentHash.length !== 32 ||
    !equalBytes(event.contentHash, computeContentHash(event))
  ) {
    throw new VerificationError("HASH_MISMATCH");
  }
  const signature = event.signature;
  if (
    signature === undefined ||
    signature.algorithm !== SIGNATURE_ALGORITHM ||
    !equalBytes(signature.keyId, keyId()) ||
    signature.signedAt === undefined ||
    signature.value.length !== 64
  ) {
    throw new VerificationError("SIGNATURE_METADATA_INVALID");
  }
  if (
    !ed25519Verify(
      null,
      Buffer.from(signaturePreimage(event)),
      publicKeyObject(),
      Buffer.from(signature.value),
    )
  ) {
    throw new VerificationError("SIGNATURE_INVALID");
  }
  const generated = ed25519Sign(
    null,
    Buffer.from(signaturePreimage(event)),
    privateKeyObject(),
  );
  if (!equalBytes(signature.value, generated)) {
    throw new VerificationError("SIGNATURE_INVALID", "generation mismatch");
  }
  return event;
}

function required<T>(value: T | undefined, name: string): T {
  if (value === undefined) {
    throw new VerificationError("PROFILE_VIOLATION", `missing ${name}`);
  }
  return value;
}

function semanticProjection(event: EventEnvelope): string {
  const payload = decodePayload(event);
  const observed = required(event.observedAt, "observed_at");
  const recorded = required(event.recordedAt, "recorded_at");
  const hlc = required(event.hlc, "hlc");
  const created = required(payload.createdAt, "payload.created_at");
  const signature = required(event.signature, "signature");
  const signedAt = required(signature.signedAt, "signature.signed_at");
  const lines = [
    `profile=${PROFILE}`,
    `event_id=${toHex(event.eventId)}`,
    `tenant_id=${toHex(event.tenantId)}`,
    `site_id=${toHex(event.siteId)}`,
    `source_actor_id=${toHex(event.sourceActorId)}`,
    `robot_id=${toHex(event.robotId)}`,
    `robot_boot_id=${toHex(event.robotBootId)}`,
    `source_sequence=${required(event.sourceSequence, "source_sequence").toString()}`,
    `observed_at=${observed.seconds.toString()}:${observed.nanos.toString()}`,
    `recorded_at=${recorded.seconds.toString()}:${recorded.nanos.toString()}`,
    `clock_uncertainty_ms=${event.clockUncertaintyMs.toString()}`,
    `hlc=${hlc.physicalTimeMs.toString()}:${hlc.logicalCounter.toString()}:${toHex(hlc.nodeId)}:${hlc.sourceClockUncertaintyMs.toString()}`,
    `event_type=${event.eventType}`,
    `schema_version=${event.schemaVersion}`,
    `payload.type_url=${required(event.payload, "payload").typeUrl}`,
    `payload.evidence_id=${toHex(payload.evidenceId)}`,
    `payload.site_id=${toHex(payload.siteId)}`,
    `payload.kind=${payload.kind.toString()}`,
    `payload.uri=${payload.uri}`,
    `payload.mime_type=${payload.mimeType}`,
    `payload.byte_size=${payload.byteSize.toString()}`,
    `payload.sha256=${toHex(payload.sha256)}`,
    `payload.created_at=${created.seconds.toString()}:${created.nanos.toString()}`,
    `payload.encrypted=${payload.encrypted.toString()}`,
    `payload.key_reference=${toHex(payload.keyReference)}`,
    `payload.retention_class=${payload.retentionClass.toString()}`,
    `payload.privacy_class=${payload.privacyClass.toString()}`,
    `payload.source_actor_id=${toHex(payload.sourceActorId)}`,
  ];
  for (const [index, identifier] of event.causalParentIds.entries()) {
    lines.push(`causal_parent_ids[${index.toString()}]=${toHex(identifier)}`);
  }
  for (const [index, reference] of event.evidenceRefs.entries()) {
    const start = required(reference.startTime, "evidence start");
    const end = required(reference.endTime, "evidence end");
    lines.push(
      `evidence_refs[${index.toString()}].evidence_id=${toHex(reference.evidenceId)}`,
      `evidence_refs[${index.toString()}].start_time=${start.seconds.toString()}:${start.nanos.toString()}`,
      `evidence_refs[${index.toString()}].end_time=${end.seconds.toString()}:${end.nanos.toString()}`,
      `evidence_refs[${index.toString()}].frame_start=${reference.frameStart === undefined ? "absent" : `present:${reference.frameStart.toString()}`}`,
      `evidence_refs[${index.toString()}].frame_end=${reference.frameEnd === undefined ? "absent" : `present:${reference.frameEnd.toString()}`}`,
      `evidence_refs[${index.toString()}].region_2d=${reference.region2d === undefined ? "absent" : `${reference.region2d.x.toString()},${reference.region2d.y.toString()},${reference.region2d.width.toString()},${reference.region2d.height.toString()}`}`,
      `evidence_refs[${index.toString()}].coordinate_frame=${reference.coordinateFrame}`,
      `evidence_refs[${index.toString()}].channel_or_topic=${reference.channelOrTopic}`,
      `evidence_refs[${index.toString()}].transcript_span=${reference.transcriptSpan}`,
    );
  }
  lines.push(
    `trace_id=${toHex(event.traceId)}`,
    `content_hash=${toHex(event.contentHash)}`,
    `signature.algorithm=${signature.algorithm}`,
    `signature.key_id=${toHex(signature.keyId)}`,
    `signature.value=${toHex(signature.value)}`,
    `signature.signed_at=${signedAt.seconds.toString()}:${signedAt.nanos.toString()}`,
    `privacy_class=${event.privacyClass.toString()}`,
    `retention_class=${event.retentionClass.toString()}`,
  );
  return `${lines.join("\n")}\n`;
}

function selftestAlgorithms(): void {
  const expectedBlake3 = fromHex(
    "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
  );
  if (!equalBytes(blake3(new Uint8Array()), expectedBlake3)) {
    throw new Error("BLAKE3 empty-input vector mismatch");
  }
  const expectedSignature = fromHex(
    "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155" +
      "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
  );
  const derivedPublic = createPublicKey(privateKeyObject()).export({
    format: "der",
    type: "spki",
  });
  if (
    !equalBytes(
      derivedPublic.subarray(derivedPublic.length - 32),
      publicTestKey(),
    )
  ) {
    throw new Error("RFC 8032 public-key derivation mismatch");
  }
  const generated = ed25519Sign(null, Buffer.alloc(0), privateKeyObject());
  if (!equalBytes(generated, expectedSignature)) {
    throw new Error("RFC 8032 signature generation mismatch");
  }
  if (
    !ed25519Verify(
      null,
      Buffer.alloc(0),
      publicKeyObject(),
      Buffer.from(expectedSignature),
    )
  ) {
    throw new Error("RFC 8032 signature verification mismatch");
  }
  const coordinates = [
    "minXM",
    "minYM",
    "minZM",
    "maxXM",
    "maxYM",
    "maxZM",
  ] as const;
  for (const coordinate of coordinates) {
    for (const invalid of [
      Number.NaN,
      Number.POSITIVE_INFINITY,
      Number.NEGATIVE_INFINITY,
    ]) {
      const region3d = create(Region3DSchema);
      region3d[coordinate] = invalid;
      const reference = create(EvidenceReferenceSchema, { region3d });
      try {
        validateEvidenceReference(reference);
      } catch (error) {
        if (
          error instanceof VerificationError &&
          error.code === "PROFILE_VIOLATION"
        ) {
          continue;
        }
        throw new Error(`${coordinate}: unexpected error ${String(error)}`);
      }
      throw new Error(`${coordinate}: non-finite Region3D value was accepted`);
    }
  }
}

const NEGATIVE_CASES: ReadonlyArray<readonly [string, string]> = [
  ["golden_event_nonfinite_region3d.pb", "PROFILE_VIOLATION"],
  ["golden_event_tampered_actor.pb", "HASH_MISMATCH"],
  ["golden_event_tampered_evidence.pb", "HASH_MISMATCH"],
  ["golden_event_tampered_hash.pb", "HASH_MISMATCH"],
  ["golden_event_tampered_payload.pb", "HASH_MISMATCH"],
  ["golden_event_tampered_signature.pb", "SIGNATURE_INVALID"],
  ["golden_event_tampered_signature_metadata.pb", "SIGNATURE_INVALID"],
  ["golden_event_tampered_time.pb", "HASH_MISMATCH"],
  ["golden_event_truncated.pb", "DECODE_ERROR"],
  ["golden_event_unknown_any_payload.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"],
  ["golden_event_unknown_nested.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"],
  ["golden_event_unknown_top_level.pb", "NON_CANONICAL_OR_UNKNOWN_FIELDS"],
  ["golden_event_wrong_any_type.pb", "UNSUPPORTED_PAYLOAD"],
];

function negativeCaseReceipt(): string {
  return NEGATIVE_CASES.map(([filename, code]) => `${filename}=${code}\n`).join(
    "",
  );
}

async function run(fixtureDir: string, outputDir: string): Promise<void> {
  selftestAlgorithms();
  await mkdir(outputDir, { recursive: true });
  const constructed = constructSignedEvent();
  const constructedWire = toBinary(EventEnvelopeSchema, constructed, {
    writeUnknownFields: false,
  });
  const committed = new Uint8Array(
    await readFile(join(fixtureDir, "golden_event.pb")),
  );
  if (!equalBytes(constructedWire, committed)) {
    throw new Error(
      "TypeScript typed construction differs from committed golden bytes",
    );
  }
  const verified = verifyWire(committed);
  await Promise.all([
    writeFile(join(outputDir, "constructed.pb"), constructedWire),
    writeFile(
      join(outputDir, "canonical-content.pb"),
      canonicalContent(constructed),
    ),
    writeFile(join(outputDir, "semantic.txt"), semanticProjection(verified)),
    writeFile(
      join(outputDir, "hash.txt"),
      `${toHex(constructed.contentHash)}\n`,
    ),
    writeFile(
      join(outputDir, "signature.txt"),
      `${toHex(required(constructed.signature, "signature").value)}\n`,
    ),
  ]);

  for (const [filename, expected] of NEGATIVE_CASES) {
    const wire = new Uint8Array(await readFile(join(fixtureDir, filename)));
    try {
      verifyWire(wire);
    } catch (error) {
      if (error instanceof VerificationError && error.code === expected) {
        continue;
      }
      throw new Error(
        `${filename}: expected ${expected}, got ${String(error)}`,
      );
    }
    throw new Error(`negative fixture unexpectedly verified: ${filename}`);
  }
  await writeFile(join(outputDir, "negative-cases.txt"), negativeCaseReceipt());

  const unknownWire = new Uint8Array(
    await readFile(join(fixtureDir, "golden_event_unknown_top_level.pb")),
  );
  const lossless = LosslessEnvelope.parse(unknownWire);
  if (
    semanticProjection(lossless.typedView()) !== semanticProjection(verified)
  ) {
    throw new Error("unknown-bearing typed view changed known semantics");
  }
  const forwarded = lossless.forwardBytes();
  if (!equalBytes(forwarded, unknownWire)) {
    throw new Error("lossless forwarding changed original bytes");
  }
  const typedReencoded = toBinary(EventEnvelopeSchema, lossless.typedView());
  await Promise.all([
    writeFile(join(outputDir, "unknown-forwarded.pb"), forwarded),
    writeFile(join(outputDir, "unknown-typed-reencode.pb"), typedReencoded),
    writeFile(
      join(outputDir, "unknown-behavior.txt"),
      `typed_reencode_preserved=${equalBytes(typedReencoded, unknownWire).toString()}\n` +
        "forwarding_strategy=immutable-original-bytes\n",
    ),
  ]);
  process.stdout.write("PASS typescript\n");
}

function parseArguments(): { fixtureDir: string; outputDir: string } {
  let fixtureDir: string | undefined;
  let outputDir: string | undefined;
  for (let index = 2; index < process.argv.length; index += 1) {
    const argument = process.argv[index];
    if (argument === "--fixture-dir") {
      fixtureDir = process.argv[(index += 1)];
    } else if (argument === "--output-dir") {
      outputDir = process.argv[(index += 1)];
    } else {
      throw new Error(`unknown argument: ${String(argument)}`);
    }
  }
  if (fixtureDir === undefined || outputDir === undefined) {
    throw new Error("--fixture-dir and --output-dir are required");
  }
  return { fixtureDir, outputDir };
}

const { fixtureDir, outputDir } = parseArguments();
await run(fixtureDir, outputDir);
