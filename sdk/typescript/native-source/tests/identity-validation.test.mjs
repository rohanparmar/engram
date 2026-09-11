import assert from "node:assert/strict";
import test from "node:test";
import {
  openNativeIdentityReport,
  validateNativeIdentityReport,
} from "../client.js";

const id = "01950000-0000-7000-8000-000000000990";
const capability = "identity-client-test-capability-0123456789";
function report() {
  return {
    contract_version: "engram.native-identity-explanation/draft-v1",
    import_id: id,
    checked_at: {
      seconds: "0",
      nanos: 123456789,
      rfc3339: "1970-01-01T00:00:00.123456789Z",
    },
    canonical_observations_available: false,
    identity_checks: [
      {
        candidate_id: "source",
        external_identity_id: "opaque",
        status: "CURRENT",
        observed_entity_id: id,
        resolved_entity_id: id,
        hypothesis_id: id,
        review_hypothesis_id: id,
      },
    ],
  };
}

for (const [name, change] of [
  ["root extra", (p) => (p.private_source = "must not escape")],
  ["check extra", (p) => (p.identity_checks[0].authority = true)],
  ["time extra", (p) => (p.checked_at.clock_profile = "private")],
  ["numeric seconds", (p) => (p.checked_at.seconds = 0)],
  ["inconsistent seconds", (p) => (p.checked_at.seconds = "1")],
  ["inconsistent nanos", (p) => (p.checked_at.nanos = 123456788)],
  [
    "invalid calendar date",
    (p) => (p.checked_at.rfc3339 = "1970-02-30T00:00:00.123456789Z"),
  ],
  ["out of range seconds", (p) => (p.checked_at.seconds = "253402300800")],
  ["padded import", (p) => (p.import_id = ` ${id}`)],
  ...[
    "observed_entity_id",
    "resolved_entity_id",
    "hypothesis_id",
    "review_hypothesis_id",
  ].map((field) => [
    `padded ${field}`,
    (p) => {
      p.identity_checks[0][field] = ` ${id} `;
      if (field === "hypothesis_id")
        p.identity_checks[0].review_hypothesis_id = p.identity_checks[0][field];
      if (field === "review_hypothesis_id")
        p.identity_checks[0].hypothesis_id = p.identity_checks[0][field];
    },
  ]),
]) {
  test(`identity reader refuses ${name} without returning the original payload`, async () => {
    const payload = report();
    change(payload);
    assert.throws(() => validateNativeIdentityReport(payload));
    await assert.rejects(
      openNativeIdentityReport(
        "http://localhost",
        id,
        capability,
        async () => new Response(JSON.stringify(payload)),
      ),
    );
  });
}

test("identity retains exact UTC time at supported precision and range endpoints", () => {
  for (const checked_at of [
    { seconds: "0", nanos: 0, rfc3339: "1970-01-01T00:00:00Z" },
    { seconds: "0", nanos: 100000000, rfc3339: "1970-01-01T00:00:00.1Z" },
    {
      seconds: "-62135596800",
      nanos: 0,
      rfc3339: "0001-01-01T00:00:00.000000000Z",
    },
    {
      seconds: "253402300799",
      nanos: 999999999,
      rfc3339: "9999-12-31T23:59:59.999999999Z",
    },
  ]) {
    const payload = report();
    payload.checked_at = checked_at;
    assert.equal(validateNativeIdentityReport(payload, id), payload);
  }
});
