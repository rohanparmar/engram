import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { fromBinary } from "@bufbuild/protobuf";

import { EventEnvelopeSchema } from "../../../../gen/typescript/engram/v1/event_pb.ts";

const fixture = readFileSync(
  new URL("../../../fixtures/golden_event.pb", import.meta.url),
);

test("generated binding preserves optional zero and uint64 values", () => {
  const event = fromBinary(EventEnvelopeSchema, fixture);
  assert.equal(event.sourceSequence, 9_007_199_254_740_993n);
  assert.equal(event.evidenceRefs.length, 2);
  assert.equal(event.evidenceRefs[0]?.frameStart, 0n);
  assert.equal(event.evidenceRefs[0]?.frameEnd, 42n);
  assert.equal(event.evidenceRefs[1]?.frameStart, undefined);
  assert.equal(event.signature?.algorithm, "Ed25519");
});

test("generated binding rejects a truncated frozen event", () => {
  assert.throws(() =>
    fromBinary(EventEnvelopeSchema, fixture.subarray(0, fixture.length - 1)),
  );
});
